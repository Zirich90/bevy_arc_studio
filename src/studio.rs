//! Studio-wide editor state: mode / tab, unified undo order across world, scene, terrain and component histories, view toggles.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy_egui::EguiContexts;
use serde::{Deserialize, Serialize};

use crate::arc_core::*;
use crate::gizmo_3d::{SceneHistory, apply_states};
use crate::props::{NextObjectId, PreparedSpawn, PropAssets, SceneObject, spawn_user_prop};
use crate::selection::{Deleted, EditorSelection};
use crate::terrain_render::{TerrainGrid, TerrainMesh, build_terrain_mesh};
use crate::water::Water;

#[derive(Reflect, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum StudioMode {
    #[default]
    Edit,
    /// Game systems run; changes are rolled back on Stop.
    Playing,
    /// Game systems frozen; camera and inspection stay live.
    Paused,
}

impl StudioMode {
    /// Play-in-Editor session active (Playing or Paused).
    pub fn in_session(self) -> bool {
        self != Self::Edit
    }
}

#[derive(Reflect, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum InspectorTab {
    #[default]
    Global,
    Objects,
    Brushes,
}

impl InspectorTab {
    /// Panel id in `EditorRegistry` (kept so BRP `SetTab` stays stable).
    pub fn panel_id(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Objects => "objects",
            Self::Brushes => "brushes",
        }
    }
}

#[derive(Reflect, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CamStyle {
    #[default]
    Orbit,
    Fly,
}

#[derive(Resource, Reflect, Debug)]
#[reflect(Resource)]
pub struct StudioState {
    pub mode: StudioMode,
    /// Id of the open inspector panel in `EditorRegistry`.
    pub tab: String,
    /// Id of the active viewport tool in `EditorRegistry` (`select` = gizmo).
    pub tool: String,
    pub cam_style: CamStyle,
    pub search: String,
    pub hide_scatter: bool,
    pub glb_name: String,
    pub scene_path: String,
    pub scene_dirty: bool,
    #[reflect(ignore)]
    pub file: crate::scene_file::FileState,
    pub show_water: bool,
    pub show_grass: bool,
    pub show_stats: bool,
    pub toolbar_h: f32,
    pub status: String,
}

impl Default for StudioState {
    fn default() -> Self {
        Self {
            mode: StudioMode::Edit,
            tab: "global".into(),
            tool: "select".into(),
            cam_style: CamStyle::Orbit,
            search: String::new(),
            hide_scatter: true,
            glb_name: String::new(),
            scene_path: String::new(),
            scene_dirty: false,
            file: default(),
            show_water: true,
            show_grass: true,
            show_stats: true,
            toolbar_h: 0.0,
            status: String::new(),
        }
    }
}

impl StudioState {
    /// Gizmo + click selection are live (editor mode, not sculpting).
    pub fn gizmo_active(&self) -> bool {
        self.mode == StudioMode::Edit && self.tool == crate::editor_registry::TOOL_SELECT
    }
    pub fn brush_active(&self) -> bool {
        self.mode == StudioMode::Edit && self.tool == crate::world_environment::TOOL_TERRAIN_BRUSH
    }
}

pub type TerrainHistory = UndoHistory<Vec<f32>>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HistSrc {
    World,
    Scene,
    Terrain,
    Comp,
}

/// Global chronological order of edits across the three histories (what `Undo` / `Redo` act on next).
#[derive(Resource, Default, Clone)]
pub struct UndoOrder {
    pub stack: Vec<HistSrc>,
    pub redo: Vec<HistSrc>,
    last: [(usize, usize); 4],
}

#[derive(Resource, Default)]
pub struct HistoryRequest {
    pub undo: bool,
    pub redo: bool,
}

/// Atmosphere-only preset (terrain stays as generated).
pub fn apply_preset(spec: &WorldSpec, p: WorldPreset) -> WorldSpec {
    let mut next = spec.clone();
    let preset = WorldSpec::from_preset(p);
    next.time_of_day = preset.time_of_day;
    next.fog_color = preset.fog_color;
    next.fog_density = preset.fog_density;
    next.sun_intensity = preset.sun_intensity;
    next.god_rays = preset.god_rays;
    next
}

/// Everything needed to put an editor object on the terrain.
#[derive(SystemParam)]
pub struct Spawner<'w, 's> {
    pub commands: Commands<'w, 's>,
    assets: Option<Res<'w, PropAssets>>,
    pub meshes: ResMut<'w, Assets<Mesh>>,
    mats: ResMut<'w, Assets<StandardMaterial>>,
    server: Res<'w, AssetServer>,
    next: ResMut<'w, NextObjectId>,
    kinds: Res<'w, crate::props::SpawnKinds>,
}

impl Spawner<'_, '_> {
    pub fn spawn(&mut self, grid: &HeightfieldGrid, spec: &WorldSpec, kind: &str, x: f32, z: f32, yaw: f32) -> Option<(Entity, Transform)> {
        let prepared = self.prepare(kind).ok()?;
        Some(self.spawn_prepared(grid, spec, kind, x, z, yaw, prepared))
    }

    pub(crate) fn prepare(&self, kind: &str) -> Result<Option<PreparedSpawn>, String> {
        let prepared = self.kinds.prepare(kind)?;
        self.assets.as_deref().ok_or("prop assets not initialized")?;
        Ok(prepared)
    }

    pub(crate) fn spawn_prepared(&mut self, grid: &HeightfieldGrid, spec: &WorldSpec, kind: &str, x: f32, z: f32, yaw: f32, prepared: Option<PreparedSpawn>) -> (Entity, Transform) {
        let assets = self.assets.as_deref().expect("prop assets checked during preparation");
        self.next.0 += 1;
        let pos = Vec3::new(x, grid.sample_height(x, z), z);
        spawn_user_prop(&mut self.commands, assets, kind, pos, yaw, self.next.0, spec, grid, &mut self.meshes, &mut self.mats, &self.server, prepared)
    }
}

pub struct StudioPlugin;

impl Plugin for StudioPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<StudioState>()
            .init_resource::<TerrainHistory>()
            .init_resource::<UndoOrder>()
            .init_resource::<HistoryRequest>()
            .register_type::<StudioState>()
            .register_type::<StudioMode>()
            .add_plugins(crate::play_mode::PlayModePlugin)
            .register_type::<InspectorTab>()
            .register_type::<CamStyle>()
            .add_systems(Update, (studio_hotkeys, process_history, track_order, apply_view_toggles).chain());
    }
}

fn studio_hotkeys(projects: Option<Res<crate::projects::Projects>>, keys: Res<ButtonInput<KeyCode>>, mut studio: ResMut<StudioState>, mut req: ResMut<HistoryRequest>, mut sel: ResMut<EditorSelection>, mut egui: EguiContexts) {
    if studio.mode == StudioMode::Playing {
        sel.clear();
    }
    if projects.is_some_and(|p| p.visible) || studio.file.dialog != crate::scene_file::Dialog::None || egui.ctx_mut().map(|c| c.egui_wants_keyboard_input()).unwrap_or(false) {
        return;
    }
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    if keys.just_pressed(KeyCode::Tab) {
        studio.mode = if studio.mode == StudioMode::Edit { StudioMode::Playing } else { StudioMode::Edit };
    }
    if keys.just_pressed(KeyCode::F5) {
        studio.mode = match (shift, studio.mode) {
            (true, _) => StudioMode::Edit,
            (false, StudioMode::Playing) => StudioMode::Playing,
            _ => StudioMode::Playing,
        };
    }
    if keys.just_pressed(KeyCode::F6) {
        studio.mode = match studio.mode {
            StudioMode::Playing => StudioMode::Paused,
            StudioMode::Paused => StudioMode::Playing,
            m => m,
        };
    }
    if ctrl && keys.just_pressed(KeyCode::KeyZ) && !shift {
        req.undo = true;
    } else if ctrl && (keys.just_pressed(KeyCode::KeyY) || (shift && keys.just_pressed(KeyCode::KeyZ))) {
        req.redo = true;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn process_history(
    studio: Option<ResMut<StudioState>>,
    mut req: ResMut<HistoryRequest>,
    order: Res<UndoOrder>,
    mut spec: ResMut<WorldSpec>,
    mut wh: ResMut<UndoHistory<WorldSpec>>,
    mut sh: ResMut<SceneHistory>,
    mut th: ResMut<TerrainHistory>,
    mut ch: ResMut<crate::operators::ComponentHistory>,
    mut grid: ResMut<TerrainGrid>,
    terrain: Query<&Mesh3d, With<TerrainMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
    mut q: Query<(&mut Transform, &mut Visibility)>,
) {
    let (undo, redo) = (req.undo, req.redo);
    if !undo && !redo {
        return;
    }
    *req = HistoryRequest::default();
    let src = if undo { order.stack.last() } else { order.redo.last() };
    let Some(src) = src.copied() else { return };
    if let Some(mut studio) = studio {
        studio.status = if undo { "undo" } else { "redo" }.into();
    }
    match src {
        HistSrc::World => {
            if let Some(s) = if undo { wh.undo() } else { wh.redo() } {
                *spec = s;
            }
        }
        HistSrc::Scene => {
            if let Some(s) = if undo { sh.undo() } else { sh.redo() } {
                apply_states(&s, &mut q, &mut commands);
            }
        }
        HistSrc::Comp => {
            if let Some(s) = if undo { ch.undo() } else { ch.redo() } {
                commands.queue(move |w: &mut World| crate::operators::apply_snap(w, &s));
            }
        }
        HistSrc::Terrain => {
            if let Some(h) = if undo { th.undo() } else { th.redo() } {
                if h.len() == grid.0.heights.len() {
                    grid.0.heights = h;
                    if let Ok(m) = terrain.single() {
                        let splats = grid.0.build_splatmap(&spec);
                        let _ = meshes.insert(&m.0, build_terrain_mesh(&grid.0, &splats));
                    }
                }
            }
        }
    }
}

fn track_order(
    mut wh: ResMut<UndoHistory<WorldSpec>>,
    mut sh: ResMut<SceneHistory>,
    mut th: ResMut<TerrainHistory>,
    mut ch: ResMut<crate::operators::ComponentHistory>,
    mut o: ResMut<UndoOrder>,
) {
    let lens = |wh: &UndoHistory<WorldSpec>, sh: &SceneHistory, th: &TerrainHistory, ch: &crate::operators::ComponentHistory| {
        [(wh.undo_len(), wh.redo_len()), (sh.undo_len(), sh.redo_len()), (th.undo_len(), th.redo_len()), (ch.undo_len(), ch.redo_len())]
    };
    if o.sync(lens(&wh, &sh, &th, &ch)) {
        // a fresh edit invalidates every redo, not just the one of the history it landed in
        wh.clear_redo();
        sh.clear_redo();
        th.clear_redo();
        ch.clear_redo();
        o.sync(lens(&wh, &sh, &th, &ch));
    }
}

impl UndoOrder {
    /// Fold the per-history (undo_len, redo_len) pairs, in `HistSrc` order, into the global chronological stacks.
    /// Returns true when a fresh edit (not an undo/redo) was recorded.
    pub fn sync(&mut self, now: [(usize, usize); 4]) -> bool {
        let mut fresh = false;
        for (k, src) in [HistSrc::World, HistSrc::Scene, HistSrc::Terrain, HistSrc::Comp].into_iter().enumerate() {
            let ((u, r), (lu, lr)) = (now[k], self.last[k]);
            if u > lu {
                for _ in lu..u {
                    if r < lr {
                        if let Some(p) = self.redo.iter().rposition(|s| *s == src) {
                            self.redo.remove(p);
                        }
                    } else {
                        self.redo.clear();
                        fresh = true;
                    }
                    self.stack.push(src);
                }
            } else if u < lu {
                for _ in u..lu {
                    if let Some(p) = self.stack.iter().rposition(|s| *s == src) {
                        self.stack.remove(p);
                    }
                    self.redo.push(src);
                }
            }
            self.last[k] = (u, r);
        }
        fresh
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixed_chain_undoes_in_reverse_and_redoes_forward() {
        let mut o = UndoOrder::default();
        // world edit, comp edit, terrain stroke, scene edit (each in a different history)
        o.sync([(1, 0), (0, 0), (0, 0), (0, 0)]);
        o.sync([(1, 0), (0, 0), (0, 0), (1, 0)]);
        o.sync([(1, 0), (0, 0), (1, 0), (1, 0)]);
        o.sync([(1, 0), (1, 0), (1, 0), (1, 0)]);
        assert_eq!(o.stack, [HistSrc::World, HistSrc::Comp, HistSrc::Terrain, HistSrc::Scene]);
        // undo twice: scene, then terrain
        o.sync([(1, 0), (0, 1), (1, 0), (1, 0)]);
        o.sync([(1, 0), (0, 1), (0, 1), (1, 0)]);
        assert_eq!(o.stack, [HistSrc::World, HistSrc::Comp]);
        assert_eq!(o.redo, [HistSrc::Scene, HistSrc::Terrain]);
        // redo pops the most recently undone first
        assert_eq!(o.redo.last(), Some(&HistSrc::Terrain));
        o.sync([(1, 0), (0, 1), (1, 0), (1, 0)]);
        assert_eq!(o.stack.last(), Some(&HistSrc::Terrain));
        // a new edit in another history clears the whole redo (the caller then clears the per-history redos)
        assert!(o.sync([(2, 0), (0, 1), (1, 0), (1, 0)]));
        assert!(o.redo.is_empty());
        assert_eq!(o.stack.last(), Some(&HistSrc::World));
    }
}

/// Water / grass quick toggles from the HUD.
#[allow(clippy::type_complexity)]
fn apply_view_toggles(
    studio: Res<StudioState>,
    spec: Res<WorldSpec>,
    mut water: Query<&mut Visibility, With<Water>>,
    mut terrain: Query<&mut Visibility, (With<TerrainMesh>, Without<Water>)>,
    mut props: Query<(&SceneObject, &mut Visibility), (Without<Water>, Without<TerrainMesh>, Without<Deleted>)>,
    added: Query<(), Added<SceneObject>>,
) {
    if !studio.is_changed() && !spec.is_changed() && added.is_empty() {
        return;
    }
    let vis = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    for mut v in &mut water {
        v.set_if_neq(vis(studio.show_water && spec.terrain_enabled));
    }
    for mut v in &mut terrain {
        v.set_if_neq(vis(spec.terrain_enabled));
    }
    for (so, mut v) in &mut props {
        if matches!(so.name.as_str(), "GrassClump" | "Reeds") {
            v.set_if_neq(vis(studio.show_grass));
        }
    }
}
