//! RTS units: reflect components, placeholder mesh kits, spawn kinds, inspector and agent commands.
//! Units are ordinary editor objects (`SceneObject`), so gizmo, soft-delete undo and `.scn.json` save/load work.

use bevy::ecs::system::SystemState;
use bevy::prelude::*;
use bevy::reflect::PartialReflect;
use bevy_arc_studio::arc_core::WorldSpec;
use bevy_arc_studio::editor_registry::{EditorAppExt, spawn_kind};
use bevy_arc_studio::gizmo_3d::{ObjState, SceneHistory};
use bevy_arc_studio::mcp_commands::CustomCommandAppExt;
use bevy_arc_studio::movement::Mover;
use bevy_arc_studio::props::{ObjectCategory, SceneObject, SpawnKindAppExt};
use bevy_arc_studio::selection::{Deleted, EditorSelection};
use bevy_arc_studio::studio::Spawner;
use bevy_arc_studio::terrain_render::TerrainGrid;
use bevy_arc_studio::world_io::SceneComponentAppExt;
use bevy_egui::egui;
use serde::Deserialize;

use crate::control::{RtsSelection, issue_move};
use crate::data::{RtsFaction, UnitKind, UnitTemplate};
use crate::map::RtsCredits;

/// One RTS unit or building. `hp` is mutated by combat (R3); the template stem restores stats on load.
#[derive(Component, Reflect, serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
#[reflect(Component)]
pub struct RtsUnit {
    pub template: String,
    pub faction: RtsFaction,
    pub hp: f32,
    pub max_hp: f32,
}

/// Marks the faction ring under a unit.
#[derive(Component)]
struct FactionDisc;

struct Part {
    name: &'static str,
    mesh: Mesh,
    color: Color,
    metal: bool,
    glow: bool,
    tf: Transform,
}

fn part(name: &'static str, mesh: impl Into<Mesh>, color: (f32, f32, f32), tf: Transform) -> Part {
    Part { name, mesh: mesh.into(), color: Color::srgb(color.0, color.1, color.2), metal: false, glow: false, tf }
}

fn metal(mut p: Part) -> Part {
    p.metal = true;
    p
}

const STEEL: (f32, f32, f32) = (0.62, 0.64, 0.7);
const DARK: (f32, f32, f32) = (0.12, 0.1, 0.16);

/// Placeholder kits. Forward is -Z. Buildings are sized by `template.size`, units by `scale`.
fn kit_parts(t: &UnitTemplate) -> Vec<Part> {
    let at = |x: f32, y: f32, z: f32| Transform::from_xyz(x, y, z);
    let body = t.color;
    match t.kind {
        UnitKind::Infantry => vec![
            part("Body", Capsule3d::new(0.24, 0.6), body, at(0.0, 0.62, 0.0)),
            part("Head", Sphere::new(0.16), (0.85, 0.7, 0.6), at(0.0, 1.18, 0.0)),
            part("Visor", Cuboid::new(0.2, 0.06, 0.1), (0.9, 0.4, 1.0), at(0.0, 1.2, -0.12)),
            metal(part("Rifle", Cuboid::new(0.06, 0.08, 0.62), STEEL, at(0.24, 0.82, -0.28))),
        ],
        UnitKind::Vehicle => vec![
            part("Hull", Cuboid::new(1.6, 0.5, 2.6), body, at(0.0, 0.55, 0.0)),
            part("TrackL", Cuboid::new(0.34, 0.42, 2.7), DARK, at(-0.85, 0.24, 0.0)),
            part("TrackR", Cuboid::new(0.34, 0.42, 2.7), DARK, at(0.85, 0.24, 0.0)),
            metal(part("Turret", Cuboid::new(0.95, 0.36, 1.15), body, at(0.0, 0.98, 0.1))),
            metal(part("Barrel", Cylinder::new(0.07, 1.5), STEEL, at(0.0, 1.0, -1.0).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)))),
            part("GlowCore", Sphere::new(0.12), (0.8, 0.4, 1.0), at(0.0, 1.2, 0.4)),
        ],
        UnitKind::Building => {
            let (hx, hy, hz) = t.size;
            let mut v = vec![
                part("Base", Cuboid::new(hx * 2.0, hy * 2.0, hz * 2.0), body, at(0.0, hy, 0.0)),
                part("Roof", Cuboid::new(hx * 1.5, 0.3, hz * 1.5), DARK, at(0.0, hy * 2.0 + 0.15, 0.0)),
                part("Trim", Cuboid::new(hx * 2.02, 0.12, hz * 2.02), (0.75, 0.4, 1.0), at(0.0, hy * 1.7, 0.0)),
            ];
            let mut core = part("Core", Sphere::new(hx.min(hz) * 0.3), (0.8, 0.4, 1.0), at(0.0, hy * 2.0 + 0.5, 0.0));
            core.glow = true;
            v.push(core);
            if t.name.contains("Construction") {
                v.push(metal(part("Crane", Cuboid::new(0.25, hy * 2.6, 0.25), STEEL, at(hx * 0.7, hy * 1.3, hz * 0.7))));
                v.push(metal(part("CraneArm", Cuboid::new(hx * 1.6, 0.2, 0.2), STEEL, at(0.0, hy * 2.5, hz * 0.7))));
            }
            v
        }
    }
}

/// Spawn a unit root with body meshes. `tf` must already stand on the terrain.
pub fn spawn_unit(commands: &mut Commands, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, so: SceneObject, template: &str, t: &UnitTemplate, faction: RtsFaction, tf: Transform, model: Option<(Handle<WorldAsset>, f32)>) -> Entity {
    let s = t.scale;
    let mobile = !matches!(t.kind, UnitKind::Building);
    let disc_r = if mobile { t.radius + 0.25 } else { t.size.0.max(t.size.2) + 0.4 };
    let disc = meshes.add(Annulus::new(disc_r, disc_r + 0.16));
    let mat_disc = mats.add(StandardMaterial { base_color: faction.color(), unlit: true, double_sided: true, cull_mode: None, ..default() });
    let unit = RtsUnit { template: template.to_string(), faction, hp: t.hp, max_hp: t.hp };
    let handles: Vec<_> = if model.is_some() { Vec::new() } else { kit_parts(t) }
        .into_iter()
        .map(|p| {
            let mat = StandardMaterial {
                base_color: p.color,
                perceptual_roughness: if p.metal { 0.35 } else { 0.7 },
                metallic: if p.metal { 0.8 } else { 0.0 },
                emissive: if p.glow { LinearRgba::rgb(3.0, 1.2, 4.5) } else { LinearRgba::BLACK },
                ..default()
            };
            (p.name, meshes.add(p.mesh), mats.add(mat), p.tf)
        })
        .collect();
    let mut e = commands.spawn((
        Name::new(t.name.clone()),
        so,
        unit,
        faction,
        tf,
        Visibility::default(),
    ));
    if mobile {
        // Mover pace = feet_to_world(speed_feet) / 3 s; the editor's GAME scale is 1 world unit per foot.
        e.insert(Mover { speed_feet: t.speed * 3.0, radius: t.radius });
    }
    e.with_children(|c| {
        if let Some((model, lift)) = model {
            c.spawn((Name::new("UnitModel"), WorldAssetRoot(model), Transform::from_xyz(0.0, lift, 0.0).with_scale(Vec3::splat(s))));
        }
        for (name, mesh, mat, mut ptf) in handles {
            ptf.translation *= s;
            ptf.scale = Vec3::splat(s);
            c.spawn((Name::new(name), Mesh3d(mesh), MeshMaterial3d(mat), ptf));
        }
        c.spawn((
            Name::new("FactionDisc"),
            FactionDisc,
            Mesh3d(disc),
            MeshMaterial3d(mat_disc),
            Transform::from_xyz(0.0, 0.05, 0.0).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
        ));
    });
    e.id()
}

fn model_info(name: &str, t: &UnitTemplate) -> (Vec3, Option<&'static str>) {
    let mobile = !matches!(t.kind, UnitKind::Building);
    match name {
        "lasher" => (Vec3::new(1.2, 0.85, 2.6), Some("rts/lasher.glb")),
        "initiate" => (Vec3::new(0.48, 0.96, 0.39), Some("rts/initiate.glb")),
        "archer" => (Vec3::new(0.58, 1.01, 0.72), Some("rts/archer.glb")),
        "conyard" => (Vec3::new(4.0, 2.83, 4.0), Some("rts/conyard.glb")),
        "barracks" => (Vec3::new(2.5, 2.30, 2.5), Some("rts/barracks.glb")),
        "warfactory" => (Vec3::new(2.85, 2.36, 3.5), Some("rts/warfactory.glb")),
        "bioreactor" => (Vec3::new(t.size.0, t.size.1, t.size.2), Some("rts/bioreactor.glb")),
        "orerefinery" => (Vec3::new(t.size.0, t.size.1, t.size.2), Some("rts/orerefinery.glb")),
        _ if mobile => (Vec3::new(t.radius, 0.9, t.radius), None),
        _ => (Vec3::new(t.size.0, t.size.1, t.size.2), None),
    }
}

fn placement_fit(kind: &str) -> Option<(f32, Vec2)> {
    let name = kind.strip_prefix("rts:")?;
    let t = UnitTemplate::load(name).ok()?;
    let (half, model) = model_info(name, &t);
    model?;
    Some((t.scale, if matches!(t.kind, UnitKind::Building) { half.xz() } else { Vec2::ZERO }))
}

pub struct UnitsPlugin;

impl Plugin for UnitsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(bevy_arc_studio::ui_assets::ModelFit(placement_fit))
            .register_type::<RtsUnit>()
            .register_type::<RtsFaction>()
            .register_scene_component::<RtsUnit>()
            .register_scene_component::<RtsFaction>()
            .register_template_spawn_kind("rts:", UnitTemplate::load, |sc, name, t| {
                let mobile = !matches!(t.kind, UnitKind::Building);
                let (mut half, model_path) = model_info(name, &t);
                let lift = if !mobile && model_path.is_some() {
                    sc.grid.platform_lift(sc.tf.with_scale(Vec3::splat(t.scale)), half.xz())
                } else {
                    0.0
                };
                half.y += lift / (2.0 * t.scale);
                let model = model_path.map(|path| (sc.server.load(GltfAssetLabel::Scene(0).from_asset(path)), lift));
                let category = if mobile { ObjectCategory::Actor } else { ObjectCategory::Structure };
                let so = sc.scene_object(&t.name, category, half * t.scale);
                spawn_unit(sc.commands, sc.meshes, sc.mats, so, name, &t, t.faction, sc.tf, model)
            })
            .register_inspector_override::<RtsUnit>(unit_inspector)
            .register_custom_command("rts.spawn", cmd_spawn)
            .register_custom_command("rts.state", cmd_state)
            .register_custom_command("rts.select", cmd_select)
            .register_custom_command("rts.move_selected", cmd_move_selected)
            .register_model_spawner("RTS (Epsilon)", "Initiate", "rts/initiate.glb", spawn_kind("rts:initiate"))
            .register_model_spawner("RTS (Epsilon)", "Archer", "rts/archer.glb", spawn_kind("rts:archer"))
            .register_model_spawner("RTS (Epsilon)", "Lasher Tank", "rts/lasher.glb", spawn_kind("rts:lasher"))
            .register_model_spawner("RTS (Epsilon)", "Construction Yard", "rts/conyard.glb", spawn_kind("rts:conyard"))
            .register_model_spawner("RTS (Epsilon)", "Barracks", "rts/barracks.glb", spawn_kind("rts:barracks"))
            .register_model_spawner("RTS (Epsilon)", "War Factory", "rts/warfactory.glb", spawn_kind("rts:warfactory"))
            .register_model_spawner("RTS (Epsilon)", "Bio Reactor", "rts/bioreactor.glb", spawn_kind("rts:bioreactor"))
            .register_model_spawner("RTS (Epsilon)", "Ore Refinery", "rts/orerefinery.glb", spawn_kind("rts:orerefinery"))
            .register_spawner_item("RTS (Enemy)", "Rifleman", spawn_kind("rts:enemy_rifleman"))
            .register_spawner_item("RTS (Enemy)", "Battle Tank", spawn_kind("rts:enemy_tank"));
    }
}

fn unit_inspector(ui: &mut egui::Ui, v: &mut dyn PartialReflect) -> bool {
    let Some(u) = v.try_downcast_ref::<RtsUnit>() else { return false };
    let col = if u.hp <= 0.0 { egui::Color32::from_rgb(255, 90, 80) } else { egui::Color32::from_rgb(120, 230, 150) };
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(format!("HP {}/{}", u.hp as i32, u.max_hp as i32)).strong().color(col));
        ui.label(u.faction.label());
        ui.label(format!("template: {}", u.template));
    });
    false
}

/// `rts.spawn {"template":"initiate","pos":[x,0,z],"faction":"Enemy"}` — spawns on the terrain below `pos`, one undo step.
fn cmd_spawn(w: &mut World, args: &str) -> Result<String, String> {
    #[derive(Deserialize)]
    struct Args {
        template: String,
        pos: [f32; 3],
        #[serde(default)]
        faction: Option<RtsFaction>,
    }
    let a: Args = serde_json::from_str(args).map_err(|e| format!("rts.spawn args: {e}"))?;
    let t = UnitTemplate::load(&a.template)?;
    let mut state = SystemState::<(Spawner, Res<TerrainGrid>, Res<WorldSpec>, ResMut<SceneHistory>, ResMut<EditorSelection>)>::new(w);
    let msg = {
        let (mut spawner, grid, spec, mut sh, mut sel) = state.get_mut(w).map_err(|e| e.to_string())?;
        let half = grid.0.size * 0.5;
        let (x, z) = (a.pos[0].clamp(-half, half), a.pos[2].clamp(-half, half));
        let kind = format!("rts:{}", a.template);
        let (e, tf) = spawner.spawn(&grid.0, &spec, &kind, x, z, 0.0).ok_or_else(|| format!("cannot spawn '{kind}'"))?;
        if let Some(f) = a.faction {
            spawner.commands.entity(e).insert((f, RtsUnit { template: a.template.clone(), faction: f, hp: t.hp, max_hp: t.hp }));
        }
        sh.record(format!("Spawn {}", a.template), vec![ObjState { entity: e, tf, alive: false }], vec![ObjState { entity: e, tf, alive: true }]);
        sel.set_one(e);
        format!("spawned {} at ({x:.1}, {z:.1})", t.name)
    };
    state.apply(w);
    Ok(msg)
}

/// JSON snapshot for agents / BRP tests: mode, credits, selection and every RTS unit.
fn cmd_state(w: &mut World, _args: &str) -> Result<String, String> {
    let mut state = SystemState::<(
        Res<bevy_arc_studio::studio::StudioState>,
        Res<RtsCredits>,
        Res<RtsSelection>,
        Query<(Entity, &RtsUnit, &Transform), Without<Deleted>>,
    )>::new(w);
    let (studio, credits, sel, units) = state.get(w).map_err(|e| e.to_string())?;
    let list: Vec<_> = units
        .iter()
        .map(|(e, u, tf)| {
            serde_json::json!({
                "entity": e.to_bits(), "template": u.template, "faction": u.faction.label(),
                "hp": u.hp, "pos": tf.translation.to_array(),
            })
        })
        .collect();
    Ok(serde_json::json!({
        "mode": format!("{:?}", studio.mode),
        "credits": credits.amount,
        "selection": sel.units.iter().map(|e| e.to_bits()).collect::<Vec<_>>(),
        "units": list,
    })
    .to_string())
}

/// `rts.select {"entities":[<bits>...],"add":false}` — programmatic selection (same resource the mouse writes).
fn cmd_select(w: &mut World, args: &str) -> Result<String, String> {
    #[derive(Deserialize)]
    struct Args {
        entities: Vec<u64>,
        #[serde(default)]
        add: bool,
    }
    let a: Args = serde_json::from_str(args).map_err(|e| format!("rts.select args: {e}"))?;
    let valid: Vec<Entity> = a.entities.iter().filter_map(|b| Entity::try_from_bits(*b)).filter(|e| w.get::<RtsUnit>(*e).is_some() && w.get::<Deleted>(*e).is_none()).collect();
    let mut sel = w.resource_mut::<RtsSelection>();
    if !a.add {
        sel.units.clear();
    }
    for e in valid {
        if !sel.units.contains(&e) {
            sel.units.push(e);
        }
    }
    Ok(format!("selected {} units", sel.units.len()))
}

/// `rts.move_selected {"to":[x,z]}` — formation move order through the shared `MoveActor` command.
fn cmd_move_selected(w: &mut World, args: &str) -> Result<String, String> {
    #[derive(Deserialize)]
    struct Args {
        to: [f32; 2],
    }
    let a: Args = serde_json::from_str(args).map_err(|e| format!("rts.move_selected args: {e}"))?;
    if w.resource::<bevy_arc_studio::studio::StudioState>().mode != bevy_arc_studio::studio::StudioMode::Playing || !w.resource::<crate::map::RtsSession>().active {
        return Err("RTS session is not playing".into());
    }
    let units: Vec<Entity> = w.resource::<RtsSelection>().units.iter().copied()
        .filter(|e| w.get::<Mover>(*e).is_some() && w.get::<Deleted>(*e).is_none() && w.get::<RtsUnit>(*e).is_some_and(|u| u.faction == RtsFaction::Epsilon)).collect();
    if units.is_empty() {
        return Err("no mobile Epsilon units selected".into());
    }
    let n = units.len();
    issue_move(&mut w.resource_mut::<bevy_arc_studio::mcp_commands::StudioCommandQueue>(), &units, Vec3::new(a.to[0], 0.0, a.to[1]));
    Ok(format!("move order: {n} units to ({:.1}, {:.1})", a.to[0], a.to[1]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_arc_studio::mcp_commands::{StudioCommand, StudioCommandQueue};
    use bevy_arc_studio::studio::{StudioMode, StudioState};
    use crate::map::RtsSession;

    fn unit(faction: RtsFaction) -> RtsUnit {
        RtsUnit { template: "test".into(), faction, hp: 100.0, max_hp: 100.0 }
    }

    #[test]
    fn selection_ignores_invalid_deleted_and_duplicate_entities() {
        let mut w = World::new();
        w.init_resource::<RtsSelection>();
        let live = w.spawn(unit(RtsFaction::Epsilon)).id();
        let deleted = w.spawn((unit(RtsFaction::Epsilon), Deleted)).id();
        let unrelated = w.spawn_empty().id();
        let args = serde_json::json!({"entities": [live.to_bits(), live.to_bits(), deleted.to_bits(), unrelated.to_bits(), u64::MAX]}).to_string();
        cmd_select(&mut w, &args).unwrap();
        assert_eq!(w.resource::<RtsSelection>().units, vec![live]);
        cmd_select(&mut w, &serde_json::json!({"entities": [live.to_bits()], "add": true}).to_string()).unwrap();
        assert_eq!(w.resource::<RtsSelection>().units, vec![live]);
        cmd_select(&mut w, r#"{"entities":[]}"#).unwrap();
        assert!(w.resource::<RtsSelection>().units.is_empty());
    }

    #[test]
    fn move_orders_require_playing_session_and_mobile_friendly_units() {
        let mut w = World::new();
        w.init_resource::<StudioState>();
        w.init_resource::<RtsSession>();
        w.init_resource::<StudioCommandQueue>();
        let mobile = w.spawn((unit(RtsFaction::Epsilon), Mover::default())).id();
        let enemy = w.spawn((unit(RtsFaction::Enemy), Mover::default())).id();
        let building = w.spawn(unit(RtsFaction::Epsilon)).id();
        let deleted = w.spawn((unit(RtsFaction::Epsilon), Mover::default(), Deleted)).id();
        w.insert_resource(RtsSelection { units: vec![mobile, enemy, building, deleted] });
        let args = r#"{"to":[10.0,20.0]}"#;
        for mode in [StudioMode::Edit, StudioMode::Paused, StudioMode::Playing] {
            w.resource_mut::<StudioState>().mode = mode;
            assert!(cmd_move_selected(&mut w, args).is_err());
        }
        w.resource_mut::<RtsSession>().active = true;
        cmd_move_selected(&mut w, args).unwrap();
        let queue = w.resource::<StudioCommandQueue>();
        assert_eq!(queue.commands.len(), 1);
        assert!(matches!(&queue.commands[0], StudioCommand::MoveActor { entity, to } if *entity == mobile && *to == Vec3::new(10.0, 0.0, 20.0)));
        w.resource_mut::<StudioCommandQueue>().commands.clear();
        w.resource_mut::<RtsSelection>().units = vec![enemy, building, deleted];
        assert!(cmd_move_selected(&mut w, args).is_err());
        assert!(w.resource::<StudioCommandQueue>().commands.is_empty());
    }
}