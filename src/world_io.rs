//! Reflect scene IO (stage 06): `.scn.json` = `DynamicWorld` of the editor objects + world resources,
//! plus a `<file>.heights` sidecar (raw little-endian f32 heightfield).
//!
//! Any `#[derive(Reflect)]` component registered with `App::register_scene_component::<T>()` is saved on
//! editor objects and restored on load without further code (gameplay components of later stages).

use std::any::TypeId;

use bevy::asset::AssetServer;
use bevy::ecs::reflect::{AppTypeRegistry, ReflectComponent};
use bevy::ecs::system::{SystemParam, SystemState};
use bevy::prelude::*;
use bevy::reflect::{FromReflect, GetTypeRegistration, PartialReflect, TypeRegistry};
use bevy::world_serialization::serde::{DynamicWorldSerializer, WorldDeserializer};
use bevy::world_serialization::{DynamicWorld, DynamicWorldBuilder, WorldFilter};
use serde::de::DeserializeSeed;

use crate::arc_core::*;
use crate::mcp_commands::StudioCommandQueue;
use crate::props::{PreparedSpawn, UserProp};
use crate::selection::{Deleted, EditorSelection};
use crate::studio::{Spawner, StudioState};
use crate::terrain_render::{PendingHeights, TerrainGrid};

/// v1: legacy `.json`; v2: reflect `DynamicWorld`; v3: `ChildOf` hierarchy + `SceneMeta` version resource.
pub const SCENE_FORMAT_VERSION: u32 = 3;

/// Format version stamped into every saved scene (as a world resource). Files without it are v2.
#[derive(Resource, Reflect, Clone, Debug)]
#[reflect(Resource, Default)]
pub struct SceneMeta {
    pub version: u32,
}

impl Default for SceneMeta {
    fn default() -> Self {
        Self { version: SCENE_FORMAT_VERSION }
    }
}

/// Version recorded in a loaded scene (2 when the file predates `SceneMeta`); rejects scenes from a newer editor.
pub fn scene_version(dw: &DynamicWorld) -> Result<u32, String> {
    // FromReflect is structural. StudioGraph also has a version field.
    let v = dw.resources.iter().find(|r| r.represents::<SceneMeta>())
        .and_then(|r| SceneMeta::from_reflect(r.as_ref())).map_or(2, |m| m.version);
    if v > SCENE_FORMAT_VERSION {
        return Err(format!("scene format v{v} is newer than this editor (v{SCENE_FORMAT_VERSION})"));
    }
    // v2 -> v3 only adds data (hierarchy, meta): nothing to rewrite. Future breaking versions migrate `dw` here.
    Ok(v)
}

/// True for the reflect format (`*.scn.json`); other `.json` paths use the legacy v1 loader.
pub fn is_reflect_path(path: &str) -> bool {
    path.ends_with(".scn.json")
}

fn heights_path(path: &str) -> String {
    format!("{path}.heights")
}

/// Component types stored on editor objects in addition to `Transform` + `UserProp`.
#[derive(Resource, Default)]
pub struct SceneComponentRegistry {
    ids: Vec<TypeId>,
}

impl SceneComponentRegistry {
    pub fn ids(&self) -> &[TypeId] {
        &self.ids
    }
    pub fn contains(&self, id: TypeId) -> bool {
        self.ids.contains(&id)
    }
}

pub trait SceneComponentAppExt {
    /// Register a reflected component so it is saved/loaded with editor objects.
    fn register_scene_component<T: Component + Reflect + GetTypeRegistration>(&mut self) -> &mut Self;
}

impl SceneComponentAppExt for App {
    fn register_scene_component<T: Component + Reflect + GetTypeRegistration>(&mut self) -> &mut Self {
        self.register_type::<T>();
        self.world_mut().get_resource_or_insert_with(SceneComponentRegistry::default).ids.push(TypeId::of::<T>());
        // also listed in the inspector's [+ Add Component] menu
        self.world_mut().get_resource_or_insert_with(crate::editor_registry::EditorRegistry::default).register_scene_component::<T>();
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SceneIo {
    Save(String),
    Load(String),
    LoadConfirmed(String),
    LoadProject(String),
    Switch(String),
}

#[derive(Resource, Default)]
pub struct SceneIoQueue(pub Vec<SceneIo>);

#[derive(Resource, Default)]
pub struct ResumeAfterScene(pub bool);

pub struct WorldIoPlugin;

impl Plugin for WorldIoPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ResumeAfterScene>()
            .init_resource::<SceneIoQueue>()
            .init_resource::<SceneComponentRegistry>()
            .register_type::<UnitScale>()
            .init_resource::<UnitScale>()
            .register_type::<SceneMeta>()
            .init_resource::<SceneMeta>()
            .add_systems(PostUpdate, crate::scene_file::track_changes)
            .add_systems(Update, (save_scene, load_scene).chain().after(crate::mcp_commands::execute_commands));
    }
}

/// Match the represented type before FromReflect: defaultable structs can convert from unrelated structs.
pub(crate) fn scene_object_parts(components: &[Box<dyn PartialReflect>], extras: &SceneComponentRegistry) -> Option<(String, Transform, Option<Entity>, Vec<Box<dyn PartialReflect>>)> {
    let mut kind = None;
    let mut tf = None;
    let mut parent = None;
    let mut rest = Vec::new();
    for c in components {
        if c.represents::<UserProp>() { kind = UserProp::from_reflect(c.as_ref()).map(|u|u.kind); }
        else if c.represents::<Transform>() { tf = Transform::from_reflect(c.as_ref()); }
        else if c.represents::<ChildOf>() { parent = ChildOf::from_reflect(c.as_ref()).map(|p|p.parent()); }
        else if c.get_represented_type_info().is_some_and(|i| extras.contains(i.type_id())) { rest.push(c.to_dynamic().ok()?); }
    }
    Some((kind?,tf?,parent,rest))
}

fn component_filter(extras: &SceneComponentRegistry) -> WorldFilter {
    let base = WorldFilter::deny_all().allow::<Transform>().allow::<UserProp>().allow::<ChildOf>();
    extras.ids.iter().fold(base, |f, id| f.allow_by_id(*id))
}

/// Build the serializable scene of the given editor-object entities and the world resources.
pub fn build_dynamic_world(world: &World, entities: impl Iterator<Item = Entity>) -> DynamicWorld {
    let registry = world.resource::<AppTypeRegistry>().clone();
    let registry = registry.read();
    let filter = component_filter(world.resource::<SceneComponentRegistry>());
    DynamicWorldBuilder::from_world(world, &registry)
        .with_component_filter(filter)
        .with_resource_filter(WorldFilter::deny_all().allow::<WorldSpec>().allow::<UnitScale>().allow::<SceneMeta>().allow::<crate::props::ScatterScales>().allow::<crate::water::WaterBodies>().allow::<crate::terrain_surfaces::TerrainSurfaces>().allow::<crate::environment::Environment>().allow::<crate::simulation::SimulationState>().allow::<StudioGraph>())
        .extract_entities(entities)
        .remove_empty_entities()
        .extract_resources()
        .build()
}

pub fn dynamic_world_to_json(dw: &DynamicWorld, registry: &TypeRegistry) -> Result<String, String> {
    serde_json::to_string_pretty(&DynamicWorldSerializer::new(dw, registry)).map_err(|e| e.to_string())
}

pub fn dynamic_world_from_json(json: &str, registry: &TypeRegistry, server: &mut AssetServer) -> Result<DynamicWorld, String> {
    let mut de = serde_json::Deserializer::from_str(json);
    WorldDeserializer { type_registry: registry, load_from_path: server }.deserialize(&mut de).map_err(|e| e.to_string())
}

fn report(queue: &mut StudioCommandQueue, studio: &mut StudioState, line: String) {
    studio.status = line.clone();
    queue.log.push(line);
}

// Stage both files beside their destinations. A failed height write must not
// truncate the previous JSON; restore the old heights if publishing JSON fails.
fn write_scene_pair(path: &str, json: &str, bytes: &[u8]) -> Result<(), String> {
    use std::fs;
    let heights = heights_path(path);
    let suffix = format!(".{:016x}.tmp", rand::random::<u64>());
    let staged = format!("{path}{suffix}");
    let grid = format!("{heights}{suffix}");
    let backup = format!("{grid}.bak");
    let write = || -> std::io::Result<()> {
        fs::write(&staged, json)?;
        fs::write(&grid, bytes)?;
        let previous = std::path::Path::new(&heights).is_file();
        if previous { fs::rename(&heights, &backup)?; }
        if let Err(err) = fs::rename(&grid, &heights).and_then(|_| fs::rename(&staged, path)) {
            if previous {
                fs::rename(&backup, &heights)?;
            } else if !std::path::Path::new(&grid).exists() {
                fs::remove_file(&heights)?;
            }
            return Err(err);
        }
        if previous { let _ = fs::remove_file(&backup); }
        Ok(())
    };
    write().map_err(|e| {
        let _ = fs::remove_file(&staged);
        let _ = fs::remove_file(&grid);
        format!("{path} + {heights}: {e}")
    })
}

pub(crate) fn snapshot(world: &mut World) -> Result<(String, Vec<u8>, usize), String> {
    let ents: Vec<Entity> = world.query_filtered::<Entity, (With<UserProp>, Without<Deleted>)>().iter(world).collect();
    let dw = build_dynamic_world(world, ents.iter().copied());
    let registry = world.resource::<AppTypeRegistry>().clone();
    let json = dynamic_world_to_json(&dw, &registry.read())?;
    let heights = world.get_resource::<PendingHeights>().and_then(|h| h.0.as_ref())
        .unwrap_or_else(|| &world.resource::<TerrainGrid>().0.heights);
    let bytes = heights.iter().flat_map(|h| h.to_le_bytes()).collect();
    Ok((json, bytes, dw.entities.len()))
}

fn save_scene(world: &mut World) {
    let reqs: Vec<String> = {
        let mut io = world.resource_mut::<SceneIoQueue>();
        let (saves, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut io.0).into_iter().partition(|r| matches!(r, SceneIo::Save(_)));
        io.0 = rest;
        saves.into_iter().filter_map(|r| if let SceneIo::Save(p) = r { Some(p) } else { None }).collect()
    };
    for path in reqs {
        let res = (|| -> Result<String, String> {
            let (json, bytes, count) = snapshot(world)?;
            if let Some(dir) = std::path::Path::new(&path).parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            write_scene_pair(&path, &json, &bytes)?;
            Ok(format!("saved {path} (v{SCENE_FORMAT_VERSION}, {count} objects)"))
        })();
        world.resource_mut::<StudioState>().finish_io(&path, true, res.is_ok());
        if res.is_ok() {
            crate::projects::remember_scene(world, &path);
            if let Some(mut browser) = world.get_resource_mut::<crate::ui_assets::AssetBrowserState>() {
                browser.invalidate_index();
            }
        }
        let line = res.unwrap_or_else(|e| format!("ERR {e}"));
        let mut q = world.resource_mut::<StudioCommandQueue>();
        q.log.push(line.clone());
        world.resource_mut::<StudioState>().status = line;
    }
}

struct PreparedObject {
    source: Entity,
    kind: String,
    tf: Transform,
    parent: Option<Entity>,
    rest: Vec<Box<dyn PartialReflect>>,
    spawn: Option<PreparedSpawn>,
}

struct PreparedScene {
    dw: DynamicWorld,
    version: u32,
    graph: StudioGraph,
    heights: Vec<f32>,
    objects: Vec<PreparedObject>,
}

fn prepare_scene(path: &str, project: bool, json: &str, hbytes: &[u8], params: &SceneLoad) -> Result<PreparedScene, String> {
    let SceneLoad { registry, server, extras, spawner, .. } = params;
    let server: &AssetServer = server;
    let mut srv = (*server).clone();
    let reg = registry.read();
    let dw = dynamic_world_from_json(json, &reg, &mut srv).map_err(|e| format!("{path}: {e}"))?;
    let version = scene_version(&dw).map_err(|e| format!("{path}: {e}"))?;
    let graph = match dw.resources.iter().find(|r| r.represents::<StudioGraph>()) {
        Some(r) => StudioGraph::from_reflect(r.as_ref()).ok_or("invalid StudioGraph resource")?,
        None => StudioGraph::template(false),
    };
    let graph = graph.migrate()?;
    if let Some(state)=dw.resources.iter().find_map(|r|r.represents::<crate::simulation::SimulationState>().then(||crate::simulation::SimulationState::from_reflect(r.as_ref())).flatten()) {state.validate()?;}
    if let Some(env) = dw.resources.iter().find_map(|r| r.represents::<crate::environment::Environment>().then(|| crate::environment::Environment::from_reflect(r.as_ref())).flatten()) { env.validate()?; }
    let heights: Vec<f32> = hbytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    if project {
        crate::projects::validate_scene(&dw, &heights, hbytes.len())?;
    }
    let objects = dw.entities.iter().filter_map(|de| {
        let (kind, tf, parent, rest) = scene_object_parts(&de.components, extras)?;
        let spawn = if kind == "level" { Ok(None) } else { spawner.prepare(&kind) };
        Some(spawn.map(|spawn| PreparedObject { source: de.entity, kind, tf, parent, rest, spawn }))
    }).collect::<Result<Vec<_>, _>>().map_err(|e| format!("{path}: {e}"))?;
    Ok(PreparedScene { dw, version, graph, heights, objects })
}

#[derive(SystemParam)]
pub(crate) struct SceneLoad<'w, 's> {
    spec: ResMut<'w, WorldSpec>,
    units: ResMut<'w, UnitScale>,
    water: ResMut<'w, crate::water::WaterBodies>,
    pending: ResMut<'w, PendingHeights>,
    sel: ResMut<'w, EditorSelection>,
    grid: Res<'w, TerrainGrid>,
    registry: Res<'w, AppTypeRegistry>,
    extras: Res<'w, SceneComponentRegistry>,
    server: Res<'w, AssetServer>,
    users: Query<'w, 's, Entity, With<UserProp>>,
    spawner: Spawner<'w, 's>,
}

impl SceneLoad<'_, '_> {
    fn commit(self, PreparedScene { dw, graph, heights, objects, .. }: PreparedScene) -> usize {
        let Self { mut spec, mut units, mut water, mut pending, mut sel, grid, users, mut spawner, .. } = self;
        *water = default(); // scenes saved before water bodies existed carry none
        spawner.commands.insert_resource(graph);
        let scales = dw.resources.iter().find(|r| r.represents::<crate::props::ScatterScales>())
            .and_then(|r| crate::props::ScatterScales::from_reflect(r.as_ref())).unwrap_or_default();
        spawner.commands.insert_resource(scales);
        spawner.commands.insert_resource(crate::terrain_surfaces::TerrainSurfaces::default());
        spawner.commands.insert_resource(crate::environment::Environment::default());
        spawner.commands.insert_resource(crate::simulation::SimulationState::default());
        for res in &dw.resources {
            if let Some(state)=res.represents::<crate::simulation::SimulationState>().then(||crate::simulation::SimulationState::from_reflect(res.as_ref())).flatten() {
                spawner.commands.insert_resource(state);
            } else if let Some(env) = res.represents::<crate::environment::Environment>().then(|| crate::environment::Environment::from_reflect(res.as_ref())).flatten() {
                spawner.commands.insert_resource(env);
            } else if let Some(s) = res.represents::<crate::terrain_surfaces::TerrainSurfaces>().then(|| crate::terrain_surfaces::TerrainSurfaces::from_reflect(res.as_ref())).flatten() {
                spawner.commands.insert_resource(s);
            } else if let Some(b) = res.represents::<crate::water::WaterBodies>().then(|| crate::water::WaterBodies::from_reflect(res.as_ref())).flatten() {
                *water = crate::water::WaterBodies { items: b.items, material: b.material, ..default() };
            } else if let Some(s) = res.represents::<WorldSpec>().then(|| WorldSpec::from_reflect(res.as_ref())).flatten() {
                *spec = s;
                spec.sanitize();
            } else if let Some(u) = res.represents::<UnitScale>().then(|| UnitScale::from_reflect(res.as_ref())).flatten() {
                *units = u;
            }
        }
        for e in &users {
            spawner.commands.entity(e).despawn();
        }
        // Linked grid members are rebuilt by their prefab root, not independent scene objects.
        spawner.commands.queue(|w: &mut World| {
            let tiles: Vec<Entity> = w.query_filtered::<Entity, With<crate::prefabs::PrefabTile>>().iter(w).collect();
            for e in tiles { if let Ok(e) = w.get_entity_mut(e) { e.despawn(); } }
        });
        sel.clear();
        pending.0 = Some(heights);

        let mut n = 0;
        let mut spawned: std::collections::HashMap<Entity, Entity> = default();
        let mut parents: Vec<(Entity, Entity)> = Vec::new();
        for PreparedObject { source, kind, tf, parent, rest, spawn } in objects {
            if kind == "level" {
                let tile = rest.iter().filter(|c| c.represents::<crate::level_builder::LevelTile>()).find_map(|c| crate::level_builder::LevelTile::from_reflect(c.as_ref()));
                let door = rest.iter().filter(|c| c.represents::<crate::level_builder::Door>()).find_map(|c| crate::level_builder::Door::from_reflect(c.as_ref()));
                if let Some(tile) = tile {
                    spawner.commands.queue(move |world: &mut World| {
                        let e = crate::level_builder::spawn_loaded_tile(world, tile, door, Some(tf));
                        let registry = world.resource::<AppTypeRegistry>().clone();
                        let registry = registry.read();
                        for c in &rest {
                            let Some(info) = c.get_represented_type_info() else { continue };
                            let Some(rc) = registry.get(info.type_id()).and_then(|r| r.data::<ReflectComponent>()) else { continue };
                            rc.insert(&mut world.entity_mut(e), c.as_ref(), &registry);
                        }
                    });
                    n += 1;
                }
                continue;
            }
            let yaw = tf.rotation.to_euler(EulerRot::YXZ).0;
            let (e, _) = spawner.spawn_prepared(&grid.0, &spec, &kind, tf.translation.x, tf.translation.z, yaw, spawn);
            spawner.commands.entity(e).insert(tf);
            spawned.insert(source, e);
            if let Some(p) = parent {
                parents.push((e, p));
            }
            if !rest.is_empty() {
                spawner.commands.queue(move |world: &mut World| {
                    let registry = world.resource::<AppTypeRegistry>().clone();
                    let registry = registry.read();
                    for c in &rest {
                        let Some(info) = c.get_represented_type_info() else { continue };
                        let Some(rc) = registry.get(info.type_id()).and_then(|r| r.data::<ReflectComponent>()) else { continue };
                        rc.insert(&mut world.entity_mut(e), c.as_ref(), &registry);
                    }
                });
            }
            n += 1;
        }
        // saved transforms are local: relink after every object exists, in any file order
        let links: Vec<(Entity, Entity)> = parents.into_iter().filter_map(|(c, p)| spawned.get(&p).map(|&p| (c, p))).collect();
        if !links.is_empty() {
            spawner.commands.queue(move |world: &mut World| {
                for (c, p) in links {
                    if world.get_entity(c).is_ok() && world.get_entity(p).is_ok() {
                        world.entity_mut(c).insert(ChildOf(p));
                    }
                }
            });
        }
        n
    }
}

pub(crate) fn load_scene(world: &mut World, state: &mut SystemState<SceneLoad>) {
    if let Some(crate::scene_file::Next::Recover(path)) = world.resource::<StudioState>().file.ready.clone() {
        world.resource_mut::<StudioState>().file.ready = None;
        let result = crate::recovery::read(&path).and_then(|(meta, json, bytes, file)| {
            if world.resource::<StudioState>().mode.in_session() {
                return Err("Stop the current session before recovery".into());
            }
            let params = state.get_mut(world).map_err(|e| e.to_string())?;
            let scene = prepare_scene("autosave", true, &json, &bytes, &params)?;
            params.commit(scene);
            state.apply(world);
            Ok((meta, file))
        });
        crate::recovery::finish(world, path, result);
    }
    let (loads, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut world.resource_mut::<SceneIoQueue>().0)
        .into_iter().partition(|r| !matches!(r, SceneIo::Save(_)));
    world.resource_mut::<SceneIoQueue>().0 = rest;
    for request in loads {
        let project = matches!(request, SceneIo::LoadProject(_));
        let (path, switch, confirmed) = match request {
            SceneIo::Load(path) => (path, false, false),
            SceneIo::LoadConfirmed(path) | SceneIo::LoadProject(path) => (path, false, true),
            SceneIo::Switch(path) => (path, true, false),
            SceneIo::Save(_) => unreachable!(),
        };
        let resume = std::mem::take(&mut world.resource_mut::<ResumeAfterScene>().0);
        let prepared = state.get_mut(world).map_err(|e| format!("{path}: {e}")).and_then(|params| {
            let json = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
            let bytes = std::fs::read(heights_path(&path)).map_err(|e| format!("{}: {e}", heights_path(&path)))?;
            prepare_scene(&path, project, &json, &bytes, &params)
        });
        let res = prepared.and_then(|scene| {
            let studio = world.resource::<StudioState>();
            if !confirmed && studio.scene_dirty && !studio.mode.in_session() {
                return Err("Unsaved changes: save the scene or confirm replacement in the editor".into());
            }
            if switch {
                crate::play_mode::cmd_set_play_mode(world, crate::studio::StudioMode::Edit)?;
            }
            let version = scene.version;
            let n = state.get_mut(world).expect("scene resources validated before commit").commit(scene);
            state.apply(world);
            world.resource_mut::<StudioState>().finish_io(&path, false, true);
            if switch || resume {
                crate::play_mode::cmd_set_play_mode(world, crate::studio::StudioMode::Playing)?;
            }
            Ok(format!("loaded {path} (v{version}, {n} objects)"))
        });
        if project {
            crate::projects::loaded(world, &path, &res);
        } else if res.is_ok() && !switch && !resume && !world.resource::<StudioState>().mode.in_session() {
            crate::projects::remember_scene(world, &path);
        }
        let line = res.unwrap_or_else(|e| format!("ERR {e}"));
        world.resource_scope(|world, mut queue: Mut<StudioCommandQueue>| {
            report(&mut queue, &mut world.resource_mut::<StudioState>(), line);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Component, Reflect, Default, Clone, PartialEq, Debug)]
    #[reflect(Component)]
    struct Marker {
        hp: i32,
        tag: String,
    }

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_plugins(AssetPlugin::default());
        app.init_resource::<SceneComponentRegistry>()
            .register_type::<WorldSpec>()
            .register_type::<UnitScale>()
            .register_type::<UserProp>()
            .register_type::<ChildOf>()
            .register_type::<SceneMeta>()
            .register_scene_component::<Marker>();
        app.init_resource::<WorldSpec>().init_resource::<UnitScale>().init_resource::<SceneMeta>();
        app
    }

    #[test]
    fn scene_load_rejects_missing_or_broken_template_without_replacing_live_scene() {
        use crate::play_mode::{PlayModePlugin, cmd_set_play_mode};
        use crate::props::{NextObjectId, SpawnKindAppExt, build_assets};
        use crate::studio::StudioMode;

        struct FixtureDir(std::path::PathBuf);
        impl Drop for FixtureDir {
            fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
        }
        let dir = FixtureDir(std::env::temp_dir().join(format!("arc-bug014-{}-{}", std::process::id(), rand::random::<u64>())));
        std::fs::create_dir(&dir.0).unwrap();
        let path = dir.0.join("incoming.scn.json").to_str().unwrap().to_owned();
        let template = dir.0.join("unit.ron");

        let mut source = test_app();
        source.register_type::<Transform>();
        source.world_mut().resource_mut::<WorldSpec>().seed = 42;
        let incoming = source.world_mut().spawn((Transform::from_xyz(8.0, 0.0, 0.0), UserProp { kind: "fixture:unit".into() })).id();
        let dw = build_dynamic_world(source.world(), std::iter::once(incoming));
        let registry = source.world().resource::<AppTypeRegistry>().read();
        std::fs::write(&path, dynamic_world_to_json(&dw, &registry).unwrap()).unwrap();
        std::fs::write(heights_path(&path), [0_u8; 16]).unwrap();

        let mut app = test_app();
        app.add_plugins((WorldIoPlugin, PlayModePlugin))
            .register_type::<Transform>()
            .init_resource::<StudioState>()
            .init_resource::<StudioCommandQueue>()
            .init_resource::<EditorSelection>()
            .init_resource::<NextObjectId>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<crate::water::WaterBodies>()
            .insert_resource(PendingHeights(Some(vec![7.0])))
            .insert_resource(TerrainGrid(HeightfieldGrid::new(2, 16.0)))
            .add_systems(Startup, build_assets)
            .register_template_spawn_kind("fixture:", {
                let dir = dir.0.clone();
                move |name| {
                    let file = dir.join(format!("{name}.ron"));
                    let contents = std::fs::read_to_string(&file).map_err(|e| format!("read {}: {e}", file.display()))?;
                    ron::from_str::<u32>(&contents).map_err(|e| format!("parse {}: {e}", file.display()))
                }
            }, |ctx, name, hp| ctx.commands.spawn((ctx.tf, Marker { hp: hp as i32, tag: name.into() })).id());

        let old_tf = Transform::from_xyz(1.0, 2.0, 3.0);
        let world = app.world_mut();
        let old = world.spawn((old_tf, UserProp { kind: "pine".into() })).id();
        let old_seed = world.resource::<WorldSpec>().seed;
        let old_id = world.resource::<NextObjectId>().0;

        for (contents, error, mode) in [(None, "read", StudioMode::Edit), (Some("invalid RON"), "parse", StudioMode::Playing)] {
            let world = app.world_mut();
            let request = if let Some(contents) = contents {
                std::fs::write(&template, contents).unwrap();
                cmd_set_play_mode(world, mode).unwrap();
                SceneIo::Switch(path.clone())
            } else {
                SceneIo::Load(path.clone())
            };
            world.resource_mut::<EditorSelection>().set_one(old);
            world.resource_mut::<SceneIoQueue>().0.push(request);
            app.update();

            let world = app.world();
            let report = world.resource::<StudioCommandQueue>().log.last().unwrap();
            assert!(report.starts_with("ERR ") && report.contains("fixture:unit") && report.contains(error) && report.contains("unit.ron"), "{report}");
            assert_eq!(world.resource::<StudioState>().mode, mode);
            assert_eq!(world.resource::<WorldSpec>().seed, old_seed);
            assert_eq!(world.resource::<PendingHeights>().0.as_deref(), Some(&[7.0][..]));
            assert_eq!(world.resource::<EditorSelection>().primary, Some(old));
            assert_eq!(world.resource::<NextObjectId>().0, old_id);
            assert_eq!(world.get::<Transform>(old), Some(&old_tf));
            assert_eq!(world.get::<UserProp>(old).unwrap().kind, "pine");
            let world = app.world_mut();
            assert_eq!(world.query::<&UserProp>().iter(world).count(), 1);
        }

        std::fs::write(&template, "17").unwrap();
        app.world_mut().resource_mut::<SceneIoQueue>().0.push(SceneIo::Switch(path));
        app.update();
        let world = app.world_mut();
        assert!(world.get_entity(old).is_err());
        assert_eq!(world.resource::<StudioState>().mode, StudioMode::Playing);
        assert_eq!(world.resource::<WorldSpec>().seed, 42);
        let (kind, marker) = world.query::<(&UserProp, &Marker)>().single(world).unwrap();
        assert_eq!(kind.kind, "fixture:unit");
        assert_eq!(marker.hp, 17);
    }

    #[test]
    fn reflect_scene_roundtrip() {
        let mut app = test_app();
        let e = app.world_mut().spawn((Transform::from_xyz(1.0, 2.0, 3.0), UserProp { kind: "pine".into() }, Marker { hp: 7, tag: "npc".into() })).id();
        app.world_mut().resource_mut::<UnitScale>().world_per_foot = 0.3048;

        let dw = build_dynamic_world(app.world(), std::iter::once(e));
        assert_eq!(dw.entities.len(), 1);
        assert_eq!(dw.entities[0].components.len(), 3);
        let registry = app.world().resource::<AppTypeRegistry>().clone();
        let json = dynamic_world_to_json(&dw, &registry.read()).unwrap();

        let mut server = app.world().resource::<AssetServer>().clone();
        let back = dynamic_world_from_json(&json, &registry.read(), &mut server).unwrap();
        assert_eq!(back.entities.len(), 1);
        let found: Vec<_> = back.entities[0].components.iter().filter_map(|c| Marker::from_reflect(c.as_ref())).collect();
        assert_eq!(found, vec![Marker { hp: 7, tag: "npc".into() }]);
        assert!(back.resources.iter().any(|r| UnitScale::from_reflect(r.as_ref()).is_some_and(|u| u.world_per_foot == 0.3048)));
    }

    #[test]
    fn graph_and_quillshade_binding_roundtrip() {
        use crate::quillshade_bridge::{QuillshadeBinding, MaterialParameter, MaterialValue};
        let mut app = test_app();
        let graph = StudioGraph::template(true);
        app.register_type::<StudioGraph>().insert_resource(graph.clone())
            .register_type::<QuillshadeBinding>().register_scene_component::<QuillshadeBinding>();
        let binding = QuillshadeBinding { material: "env/water".into(), layout: "SG_LAYOUT_test".into(), parameters: vec![MaterialParameter { name: "inp_deep_color".into(), value: MaterialValue::Vector([0.1, 0.2, 0.3, 1.0]) }] };
        let e = app.world_mut().spawn((Transform::default(), UserProp { kind: "pine".into() }, binding.clone())).id();
        let dw = build_dynamic_world(app.world(), std::iter::once(e));
        let registry = app.world().resource::<AppTypeRegistry>().clone();
        let json = dynamic_world_to_json(&dw, &registry.read()).unwrap();
        let mut server = app.world().resource::<AssetServer>().clone();
        let back = dynamic_world_from_json(&json, &registry.read(), &mut server).unwrap();
        assert!(back.resources.iter().any(|r| StudioGraph::from_reflect(r.as_ref()) == Some(graph.clone())));
        assert!(back.entities[0].components.iter().any(|c| QuillshadeBinding::from_reflect(c.as_ref()) == Some(binding.clone())));
    }

    #[test]
    fn unregistered_components_not_saved() {
        let mut app = test_app();
        let e = app.world_mut().spawn((Transform::default(), UserProp { kind: "pine".into() }, Name::new("x"))).id();
        let dw = build_dynamic_world(app.world(), std::iter::once(e));
        assert_eq!(dw.entities[0].components.len(), 2);
    }

    #[test]
    fn save_and_load_scene_preserves_level_tiles() {
        use crate::level_builder::{Door, GridSettings, LevelTile, TileKind, spawn_loaded_tile};
        let mut app = test_app();
        app.register_type::<LevelTile>().register_scene_component::<LevelTile>().register_scene_component::<Door>();
        app.init_resource::<GridSettings>().init_resource::<crate::props::NextObjectId>();
        let tile = LevelTile { kind: TileKind::Doorway, grid_pos: IVec3::new(2, 0, -3), ..Default::default() };
        let door = Door { is_open: true, is_locked: false };
        let e = app.world_mut().spawn((Transform::default(), UserProp { kind: "level".into() }, tile, door)).id();

        let dw = build_dynamic_world(app.world(), std::iter::once(e));
        let registry = app.world().resource::<AppTypeRegistry>().clone();
        let json = dynamic_world_to_json(&dw, &registry.read()).unwrap();
        let mut server = app.world().resource::<AssetServer>().clone();
        let back = dynamic_world_from_json(&json, &registry.read(), &mut server).unwrap();
        let comps = &back.entities[0].components;
        let t = comps.iter().filter(|c| c.represents::<LevelTile>()).find_map(|c| LevelTile::from_reflect(c.as_ref())).expect("tile saved");
        let d = comps.iter().filter(|c| c.represents::<Door>()).find_map(|c| Door::from_reflect(c.as_ref()));
        assert_eq!((t, d), (tile, Some(door)));

        let n = spawn_loaded_tile(app.world_mut(), t, d, None);
        let w = app.world();
        assert_eq!(w.get::<LevelTile>(n), Some(&tile));
        assert_eq!(w.get::<Door>(n), Some(&door));
        assert!(w.get::<crate::props::SceneObject>(n).is_some());
    }

    #[test]
    fn water_bodies_roundtrip_in_scene() {
        use crate::water::{WaterBodies, WaterBody};
        use crate::quillshade_bridge::{QuillshadeBinding, MaterialParameter, MaterialValue};
        let mut app = test_app();
        app.register_type::<WaterBodies>().register_type::<WaterBody>().init_resource::<WaterBodies>();
        app.register_type::<QuillshadeBinding>();
        let binding = QuillshadeBinding { material: "env/water".into(), parameters: vec![MaterialParameter { name: "inp_color".into(), value: MaterialValue::Vector([0.1, 0.2, 0.3, 1.0]) }], ..default() };
        app.world_mut().resource_mut::<WaterBodies>().items = vec![WaterBody { seed: [3.0, -4.0], level: 9.5, material: Some(binding.clone()) }];
        app.world_mut().resource_mut::<WaterBodies>().material = Some(binding.clone());
        let dw = build_dynamic_world(app.world(), std::iter::empty());
        let registry = app.world().resource::<AppTypeRegistry>().clone();
        let json = dynamic_world_to_json(&dw, &registry.read()).unwrap();
        let mut server = app.world().resource::<AssetServer>().clone();
        let back = dynamic_world_from_json(&json, &registry.read(), &mut server).unwrap();
        let got = back.resources.iter().filter(|r| r.represents::<WaterBodies>()).find_map(|r| WaterBodies::from_reflect(r.as_ref())).expect("bodies saved");
        assert_eq!(got.items, vec![WaterBody { seed: [3.0, -4.0], level: 9.5, material: Some(binding.clone()) }]);
        assert_eq!(got.material, Some(binding));
    }

    #[test]
    fn generated_scales_roundtrip_without_spawning_duplicate_user_props() {
        use crate::props::ScatterScales;
        let mut app = test_app();
        let mut scales = ScatterScales::default();
        scales.0.insert("Reed:00000000:00000000".into(), Vec3::new(0.8, 1.2, 0.8));
        app.register_type::<ScatterScales>().insert_resource(scales.clone());
        let dw = build_dynamic_world(app.world(), std::iter::empty());
        let registry = app.world().resource::<AppTypeRegistry>().clone();
        let json = dynamic_world_to_json(&dw, &registry.read()).unwrap();
        let mut server = app.world().resource::<AssetServer>().clone();
        let back = dynamic_world_from_json(&json, &registry.read(), &mut server).unwrap();
        assert!(back.entities.is_empty());
        assert_eq!(back.resources.iter().find_map(|r| ScatterScales::from_reflect(r.as_ref())), Some(scales));
    }

    #[test]
    fn terrain_surface_slots_roundtrip_in_scene() {
        use crate::{terrain_surfaces::TerrainSurfaces, quillshade_bridge::QuillshadeBinding};
        let mut app = test_app();
        app.register_type::<TerrainSurfaces>().register_type::<QuillshadeBinding>();
        let binding = QuillshadeBinding { material: "env/rock_wet".into(), ..default() };
        let mut surfaces = TerrainSurfaces { master: Some(binding.clone()), ..default() };
        surfaces.layers[5] = Some(binding);
        app.insert_resource(surfaces.clone());
        let dw = build_dynamic_world(app.world(), std::iter::empty());
        let registry = app.world().resource::<AppTypeRegistry>().clone();
        let json = dynamic_world_to_json(&dw, &registry.read()).unwrap();
        let mut server = app.world().resource::<AssetServer>().clone();
        let back = dynamic_world_from_json(&json, &registry.read(), &mut server).unwrap();
        let got = back.resources.iter().find_map(|r| r.represents::<TerrainSurfaces>().then(|| TerrainSurfaces::from_reflect(r.as_ref())).flatten()).unwrap();
        assert_eq!(got, surfaces);
    }

    #[test]
    fn hierarchy_and_version_are_saved() {
        let mut app = test_app();
        let w = app.world_mut();
        let parent = w.spawn((Transform::default(), UserProp { kind: "pine".into() })).id();
        let child = w.spawn((Transform::from_xyz(1.0, 0.0, 0.0), UserProp { kind: "pine".into() }, ChildOf(parent))).id();
        let dw = build_dynamic_world(app.world(), [parent, child].into_iter());
        let registry = app.world().resource::<AppTypeRegistry>().clone();
        let json = dynamic_world_to_json(&dw, &registry.read()).unwrap();
        let mut server = app.world().resource::<AssetServer>().clone();
        let back = dynamic_world_from_json(&json, &registry.read(), &mut server).unwrap();
        assert_eq!(scene_version(&back), Ok(SCENE_FORMAT_VERSION));
        let links: Vec<Entity> = back.entities.iter().flat_map(|e| e.components.iter()).filter_map(|c| ChildOf::from_reflect(c.as_ref())).map(|c| c.parent()).collect();
        assert_eq!(links.len(), 1);
        assert!(back.entities.iter().any(|e| e.entity == links[0]), "parent id points at a saved entity");
    }

    #[test]
    fn graph_version_cannot_mask_a_newer_scene_format() {
        let mut dw = DynamicWorld::default();
        dw.resources.push(Box::new(StudioGraph::template(false)).into_partial_reflect());
        dw.resources.push(Box::new(SceneMeta::default()).into_partial_reflect());
        assert_eq!(scene_version(&dw), Ok(SCENE_FORMAT_VERSION));
        dw.resources.pop();
        dw.resources.push(Box::new(SceneMeta { version: SCENE_FORMAT_VERSION + 1 }).into_partial_reflect());
        assert!(scene_version(&dw).is_err());
    }

    #[test]
    fn scene_without_meta_is_v2_and_newer_is_rejected() {
        let mut dw = DynamicWorld::default();
        assert_eq!(scene_version(&dw), Ok(2));
        dw.resources.push(Box::new(SceneMeta { version: SCENE_FORMAT_VERSION + 1 }).into_partial_reflect());
        assert!(scene_version(&dw).is_err());
    }

    #[test]
    fn failed_scene_pair_write_preserves_previous_file() {
        let dir = std::env::temp_dir().join(format!("arc-ux01-{}", rand::random::<u64>()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("scene.scn.json").to_str().unwrap().to_owned();
        let heights = heights_path(&path);
        std::fs::write(&path, "before").unwrap();
        std::fs::create_dir(&heights).unwrap();
        assert!(write_scene_pair(&path, "after", &[1]).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "before");
        std::fs::remove_dir(&heights).unwrap();
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        std::fs::write(&heights, [7]).unwrap();
        assert!(write_scene_pair(&path, "after", &[1]).is_err());
        assert_eq!(std::fs::read(&heights).unwrap(), [7]);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reflect_path_detection() {
        assert!(is_reflect_path("scenes/a.scn.json"));
        assert!(!is_reflect_path("scenes/a.json"));
    }
}
