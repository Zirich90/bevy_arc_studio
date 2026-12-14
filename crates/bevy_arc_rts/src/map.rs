//! The arena pilot map: `rts.start_map` enters Play mode, shapes a flat arena and spawns both forces.
//! Stop (editor rollback) removes everything spawned here and restores the previous world.

use bevy::ecs::system::SystemState;
use bevy::prelude::*;
use bevy_arc_studio::arc_core::{UndoHistory, WorldSpec};
use bevy_arc_studio::gizmo_3d::{ObjState, SceneHistory};
use bevy_arc_studio::mcp_commands::CustomCommandAppExt;
use bevy_arc_studio::studio::{Spawner, StudioMode, StudioState};
use bevy_arc_studio::selection::Deleted;
use bevy_arc_studio::camera::{CameraInputLock, EditorCamera};
use bevy_arc_studio::movement::MoveInputLock;
use bevy_arc_studio::modules::ModuleRegistry;
use crate::data::UnitTemplate;
use bevy_arc_studio::terrain_render::generate_world;

use crate::control::RtsSelection;
use crate::units::RtsUnit;

#[derive(Resource, Default)]
pub struct RtsCredits {
    pub amount: u32,
}

#[derive(Resource, Default)]
pub struct RtsSession {
    pub active: bool,
    pub elapsed: f32,
    previous_credits: u32,
}

pub fn running(session: Res<RtsSession>, studio: Res<StudioState>) -> bool {
    session.active && studio.mode.in_session()
}

pub(crate) fn finish_session(w: &mut World) {
    let session = std::mem::take(&mut *w.resource_mut::<RtsSession>());
    if !session.active { return; }
    w.resource_mut::<RtsCredits>().amount = session.previous_credits;
    w.resource_mut::<MoveInputLock>().0 = false;
    w.resource_mut::<CameraInputLock>().0 = false;
    w.resource_mut::<RtsSelection>().units.clear();
    *w.resource_mut::<crate::control::RtsDrag>() = default();
}

fn session_lifecycle(w: &mut World) {
    if w.resource::<RtsSession>().active && w.resource::<StudioState>().mode == StudioMode::Edit {
        finish_session(w);
    }
}

pub struct MapPlugin;

impl Plugin for MapPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RtsCredits>().init_resource::<RtsSession>()
            .register_custom_command("rts.start_map", cmd_start_map)
            .add_systems(PreUpdate, session_lifecycle);
    }
}

/// Arena spec: gentle hills, no lake, sparse scatter, midday light. Keeps the current atmosphere/quality fields.
fn arena_spec(base: &WorldSpec) -> WorldSpec {
    let mut s = base.clone();
    s.terrain_enabled = true;
    s.seed = 7;
    s.size = 160.0;
    s.resolution = 129;
    s.base_height = 2.0;
    s.mountain_height = 6.0;
    s.max_height = 12.0;
    s.noise_frequency = 2.0;
    s.warp_amount = 0.05;
    s.erosion_droplets = 0;
    s.thermal_iterations = 0;
    s.lake_radius = 0.0;
    s.lake_depth = 0.0;
    s.water_level = -100.0;
    s.clearing_radius = 0.0;
    // shortcut: no blocking scatter until placement respects building footprints.
    s.forest_density = 0.0;
    s.boulder_density = 0.0;
    s.grass_density = 0.4;
    s.time_of_day = 13.0;
    s.auto_sun = false;
    s.fog_density = 0.0015;
    s.sanitize();
    s
}

/// Player base (south-west) and enemy squad (north-east) of the pilot map.
const PLAYER_SPAWNS: &[(&str, f32, f32)] = &[
    ("rts:conyard", -52.0, -52.0),
    ("rts:barracks", -43.0, -55.0),
    ("rts:warfactory", -55.0, -42.0),
    ("rts:initiate", -45.0, -47.0),
    ("rts:initiate", -42.0, -45.0),
    ("rts:initiate", -39.0, -43.0),
    ("rts:lasher", -49.0, -44.0),
];

const ENEMY_SPAWNS: &[(&str, f32, f32)] = &[
    ("rts:enemy_rifleman", 46.0, 48.0),
    ("rts:enemy_rifleman", 50.0, 50.0),
    ("rts:enemy_rifleman", 54.0, 48.0),
    ("rts:enemy_rifleman", 58.0, 50.0),
    ("rts:enemy_tank", 50.0, 54.0),
    ("rts:enemy_tank", 54.0, 54.0),
];

fn cmd_start_map(w: &mut World, _args: &str) -> Result<String, String> {
    if w.resource::<StudioState>().mode != StudioMode::Edit {
        return Err("Stop the current session before starting the RTS map".into());
    }
    if w.resource::<ModuleRegistry>().is_active("pf2e") {
        return Err("Disable PF2e in Modules before starting the RTS map".into());
    }
    for (kind, ..) in PLAYER_SPAWNS.iter().chain(ENEMY_SPAWNS) {
        UnitTemplate::load(&kind["rts:".len()..])?;
    }
    let mut state = SystemState::<(Spawner, ResMut<SceneHistory>)>::new(w);
    state.get_mut(w).map_err(|e| e.to_string())?;
    // Snapshot the editor state first: Stop then rolls back the map, the forces and the credits.
    bevy_arc_studio::play_mode::cmd_set_play_mode(w, StudioMode::Playing)?;
    w.insert_resource(RtsSession { active: true, elapsed: 0.0, previous_credits: w.resource::<RtsCredits>().amount });

    let old = w.resource::<WorldSpec>().clone();
    let next = arena_spec(&old);
    w.resource_mut::<UndoHistory<WorldSpec>>().record("RTS map", old, next.clone());
    *w.resource_mut::<WorldSpec>() = next.clone();

    let old: Vec<Entity> = w.query_filtered::<Entity, With<RtsUnit>>().iter(w).collect();
    for e in old {
        w.entity_mut(e).insert((Deleted, Visibility::Hidden));
    }
    w.resource_mut::<RtsSelection>().units.clear();

    let grid = generate_world(&next);
    let mut spawned = 0;
    let result = (|| -> Result<String, String> {
        let (mut spawner, mut sh) = state.get_mut(w).map_err(|e| e.to_string())?;
        let mut before = Vec::new();
        let mut after = Vec::new();
        for (kind, x, z) in PLAYER_SPAWNS.iter().chain(ENEMY_SPAWNS) {
            let (e, tf) = spawner.spawn(&grid, &next, kind, *x, *z, 0.0).ok_or_else(|| format!("cannot spawn '{kind}'"))?;
            before.push(ObjState { entity: e, tf, alive: false });
            after.push(ObjState { entity: e, tf, alive: true });
            spawned += 1;
        }
        sh.record("RTS start map", before, after);
        Ok(format!("RTS map: {spawned} units spawned, credits 5000, mode Playing"))
    })();
    state.apply(w);
    if result.is_err() {
        bevy_arc_studio::play_mode::cmd_set_play_mode(w, StudioMode::Edit)?;
        finish_session(w);
        return result;
    }
    w.resource_mut::<RtsCredits>().amount = 5000;
    w.resource_mut::<MoveInputLock>().0 = true;
    w.resource_mut::<CameraInputLock>().0 = true;
    for mut camera in w.query::<&mut EditorCamera>().iter_mut(w) {
        camera.pivot = Vec3::new(-46.0, grid.sample_height(-46.0, -46.0), -46.0);
        camera.distance = 55.0;
        camera.yaw = 0.0;
        camera.pitch = 0.95;
        camera.mode = None;
        camera.focus = None;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_rejects_existing_sessions_before_mutation() {
        let mut w = World::new();
        w.init_resource::<StudioState>();
        for mode in [StudioMode::Playing, StudioMode::Paused] {
            w.resource_mut::<StudioState>().mode = mode;
            assert!(cmd_start_map(&mut w, "{}").unwrap_err().contains("Stop"));
            assert_eq!(w.resource::<StudioState>().mode, mode);
        }
    }

    #[test]
    fn finish_restores_credits_and_releases_only_an_active_session() {
        let mut w = World::new();
        let e = w.spawn_empty().id();
        w.insert_resource(RtsSession { active: true, elapsed: 42.0, previous_credits: 123 });
        w.insert_resource(RtsCredits { amount: 5000 });
        w.insert_resource(MoveInputLock(true));
        w.insert_resource(CameraInputLock(true));
        w.insert_resource(RtsSelection { units: vec![e] });
        w.insert_resource(crate::control::RtsDrag { start: Some(Vec2::ONE), cur: Vec2::ONE });
        finish_session(&mut w);
        assert_eq!(w.resource::<RtsCredits>().amount, 123);
        assert!(!w.resource::<MoveInputLock>().0);
        assert!(!w.resource::<CameraInputLock>().0);
        assert!(w.resource::<RtsSelection>().units.is_empty());
        assert!(w.resource::<crate::control::RtsDrag>().start.is_none());
        assert!(!w.resource::<RtsSession>().active);
        assert_eq!(w.resource::<RtsSession>().elapsed, 0.0);
        w.resource_mut::<MoveInputLock>().0 = true;
        w.resource_mut::<RtsCredits>().amount = 99;
        finish_session(&mut w);
        assert!(w.resource::<MoveInputLock>().0);
        assert_eq!(w.resource::<RtsCredits>().amount, 99);
    }

    #[test]
    fn arena_is_dry_and_reasonable() {
        let s = arena_spec(&WorldSpec::default());
        assert!(s.water_level < s.base_height - s.lake_depth);
        assert_eq!(s.erosion_droplets, 0);
        assert!(s.size >= 32.0 && s.resolution >= 33);
        assert!(s.time_of_day >= 0.0 && s.time_of_day < 24.0);
    }

    #[test]
    fn spawns_are_inside_the_arena_and_apart() {
        let half = 80.0;
        for (kind, x, z) in PLAYER_SPAWNS.iter().chain(ENEMY_SPAWNS) {
            assert!(x.abs() < half && z.abs() < half, "{kind} outside map");
        }
        for group in [PLAYER_SPAWNS, ENEMY_SPAWNS] {
            for (i, a) in group.iter().enumerate() {
                for b in &group[i + 1..] {
                    let d = Vec2::new(a.1 - b.1, a.2 - b.2).length();
                    assert!(d > 3.0, "{} and {} overlap", a.0, b.0);
                }
            }
        }
    }
}