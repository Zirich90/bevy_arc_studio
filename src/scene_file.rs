//! Editor document state. The active path changes only at an I/O commit.
use crate::mcp_commands::{StudioCommand as Cmd, StudioCommandQueue};
use crate::studio::StudioState;
use bevy::prelude::*;

#[derive(Debug, Clone, PartialEq)]
pub enum Next {
    Command(Cmd),
    Close(Entity),
    Recover(std::path::PathBuf),
    Project(crate::projects::Request),
}

#[derive(Debug, Default, PartialEq)]
pub enum Dialog {
    #[default]
    None,
    Open(String),
    SaveAs(String),
    Replace(String),
    Unsaved,
    Recovery,
    Saving(String),
}

#[derive(Debug, Default)]
pub struct FileState {
    pub dialog: Dialog,
    pub pending: Option<Next>,
    pub ready: Option<Next>,
    pub reset_baseline: bool,
    // Session-only milestones. Undo, autosave and failed I/O must not count as a save.
    pub(crate) loads: u64,
    pub(crate) saves: u64,
    pub(crate) recovered: bool,
    pub(crate) digest: Option<u64>,
    pub focus_path: bool,
    pub save_failed: bool,
}

pub fn save_path(input: &str) -> Option<String> {
    let path = input.trim();
    if path.is_empty()
        || path.ends_with(['/', '\\'])
        || std::path::Path::new(path).file_name().is_none()
    {
        return None;
    }
    Some(if path.ends_with(".scn.json") {
        path.into()
    } else {
        format!("{}.scn.json", path.strip_suffix(".json").unwrap_or(path))
    })
}

impl StudioState {
    pub fn request_scene_action(&mut self, next: Next) {
        if self.file.pending.is_some() || self.file.ready.is_some() {
            return;
        }
        if self.scene_dirty {
            self.file.pending = Some(next);
            self.file.dialog = Dialog::Unsaved;
        } else {
            self.file.ready = Some(next);
        }
    }

    pub fn cancel_file_action(&mut self) {
        self.file.pending = None;
        self.file.dialog = Dialog::None;
    }

    pub fn discard_changes(&mut self) {
        // Leave the dirty marker intact until the replacement actually succeeds.
        self.file.ready = self.file.pending.take();
        self.file.dialog = Dialog::None;
    }

    pub fn open_scene_dialog(&mut self) {
        self.file.focus_path = true;
        self.file.dialog = Dialog::Open(self.scene_path.clone());
    }

    pub fn save_as(&mut self) {
        self.file.focus_path = true;
        self.file.save_failed = false;
        let draft = if self.scene_path.is_empty() {
            "scenes/".into()
        } else {
            self.scene_path.clone()
        };
        self.file.dialog = Dialog::SaveAs(draft);
    }

    pub fn save_to(&mut self, path: String, queue: &mut StudioCommandQueue) {
        if path.is_empty() {
            self.save_as();
            return;
        }
        self.file.dialog = Dialog::Saving(path.clone());
        queue.push(Cmd::SaveScene { path });
    }

    pub fn finish_io(&mut self, path: &str, saving: bool, ok: bool) {
        if ok {
            if saving { self.file.saves += 1; } else { self.file.loads += 1; }
            self.scene_path = path.into();
            self.scene_dirty = false;
            self.file.recovered = false;
            self.file.reset_baseline = true;
        }
        if saving && matches!(&self.file.dialog, Dialog::Saving(p) if p == path) {
            if ok {
                self.discard_changes();
            } else {
                self.file.focus_path = true;
                self.file.save_failed = true;
                self.file.dialog = Dialog::SaveAs(path.into());
            }
        }
    }
}

/// The desktop app opts out of automatic window closing to allow cancellation.
pub fn close_windows(
    mut commands: Commands,
    mut requests: MessageReader<bevy::window::WindowCloseRequested>,
    closing: Query<Entity, With<bevy::window::ClosingWindow>>,
    primary: Query<(), With<bevy::window::PrimaryWindow>>,
    mut studio: ResMut<StudioState>,
) {
    if let Some(Next::Close(window)) = studio.file.ready {
        commands.queue(|world: &mut World| {
            if let Some(mut recovery) = world.get_resource_mut::<crate::recovery::Recovery>() {
                recovery.clear_current();
            }
        });
        studio.file.ready = None;
        commands
            .entity(window)
            .try_insert(bevy::window::ClosingWindow);
    }
    for window in &closing {
        commands.entity(window).try_despawn();
    }
    for event in requests.read() {
        if primary.contains(event.window) && studio.scene_dirty {
            studio.request_scene_action(Next::Close(event.window));
        } else {
            commands
                .entity(event.window)
                .try_insert(bevy::window::ClosingWindow);
        }
    }
}

use crate::arc_core::{StudioGraph, UnitScale, WorldSpec};
use crate::terrain_render::{PendingHeights, TerrainGrid};
use crate::world_io::{SceneComponentRegistry, build_dynamic_world, dynamic_world_to_json};
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(Default)]
pub(crate) struct Revision {
    ticks: Option<u64>,
    baseline: Option<u64>,
}

// Reuse the scene serializer so plugin components, parenting and soft deletes
// follow the same rules as Save. Only inspect values when a tracked tick changes.
pub(crate) fn track_changes(world: &mut World, mut revision: Local<Revision>) {
    let studio = world.resource::<StudioState>();
    if studio.mode.in_session() {
        return;
    }
    let reset = studio.file.reset_baseline;
    let mut ticks = DefaultHasher::new();
    macro_rules! watch {
        ($($ty:ty),*) => {
            $(world.get_resource_change_ticks::<$ty>().map(|t| t.changed.get()).hash(&mut ticks);)*
        };
    }
    watch!(
        WorldSpec,
        UnitScale,
        StudioGraph,
        TerrainGrid,
        PendingHeights,
        crate::water::WaterBodies,
        crate::terrain_surfaces::TerrainSurfaces,
        crate::props::ScatterScales,
        crate::environment::Environment,
        crate::simulation::SimulationState
    );
    use crate::props::UserProp;
    use std::any::TypeId;
    let ids: Vec<_> = [
        TypeId::of::<Transform>(),
        TypeId::of::<UserProp>(),
        TypeId::of::<ChildOf>(),
    ]
    .into_iter()
    .chain(
        world
            .resource::<SceneComponentRegistry>()
            .ids()
            .iter()
            .copied(),
    )
    .filter_map(|ty| world.components().get_id(ty))
    .collect();
    let mut entities: Vec<_> = world
        .query_filtered::<Entity, (With<UserProp>, Without<crate::selection::Deleted>)>()
        .iter(world)
        .collect();
    entities.sort_unstable();
    for &entity in &entities {
        entity.hash(&mut ticks);
        let e = world.entity(entity);
        for &id in &ids {
            e.get_change_ticks_by_id(id)
                .map(|t| t.changed.get())
                .hash(&mut ticks);
        }
    }
    let stamp = ticks.finish();
    if !reset && revision.ticks == Some(stamp) {
        return;
    }
    revision.ticks = Some(stamp);
    let mut dw = build_dynamic_world(world, entities.into_iter());
    for res in &mut dw.resources {
        if res.represents::<WorldSpec>() {
            let mut spec = world.resource::<WorldSpec>().clone();
            if spec.auto_sun {
                spec.time_of_day = 0.;
            }
            *res = Box::new(spec);
        } else if res.represents::<crate::water::WaterBodies>() {
            let mut water = world.resource::<crate::water::WaterBodies>().clone();
            water.selected = None;
            water.picking = false;
            *res = Box::new(water);
        }
    }
    let mut hash = DefaultHasher::new();
    let json = dynamic_world_to_json(&dw, &world.resource::<AppTypeRegistry>().read());
    let Ok(json) = json else {
        let mut studio = world.resource_mut::<StudioState>();
        studio.scene_dirty = true;
        studio.file.digest = None;
        return;
    };
    json.hash(&mut hash);
    let heights = world
        .get_resource::<PendingHeights>()
        .and_then(|p| p.0.as_ref())
        .or_else(|| world.get_resource::<TerrainGrid>().map(|g| &g.0.heights));
    if let Some(heights) = heights {
        for h in heights {
            h.to_bits().hash(&mut hash);
        }
    }
    let value = hash.finish();
    if reset || revision.baseline.is_none() {
        revision.baseline = Some(value);
    }
    let mut studio = world.resource_mut::<StudioState>();
    studio.file.reset_baseline = false;
    studio.file.digest = Some(value);
    studio.scene_dirty = studio.file.recovered || revision.baseline != Some(value);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::props::UserProp;

    fn dirty() -> StudioState {
        StudioState {
            scene_path: "a.scn.json".into(),
            scene_dirty: true,
            ..default()
        }
    }

    #[test]
    fn save_as_normalizes_only_the_draft() {
        assert_eq!(save_path("  "), None);
        assert_eq!(save_path("scenes/"), None);
        for name in [" test ", "test.json", "test.scn.json"] {
            assert_eq!(save_path(name).as_deref(), Some("test.scn.json"));
        }
        let mut s = dirty();
        s.save_as();
        s.cancel_file_action();
        assert_eq!(s.scene_path, "a.scn.json");
        assert!(s.scene_dirty);
    }

    #[test]
    fn failed_save_never_resumes_close_or_changes_path() {
        let mut s = dirty();
        let close = Next::Close(Entity::PLACEHOLDER);
        s.request_scene_action(close.clone());
        assert_eq!(s.file.dialog, Dialog::Unsaved);
        let mut q = StudioCommandQueue::default();
        s.save_to("b.scn.json".into(), &mut q);
        assert!(s.file.ready.is_none());
        s.finish_io("b.scn.json", true, false);
        assert!(s.scene_dirty && s.file.ready.is_none());
        assert_eq!(s.scene_path, "a.scn.json");
        s.save_to("c.scn.json".into(), &mut q);
        s.finish_io("c.scn.json", true, true);
        assert_eq!(s.file.ready, Some(close));
        assert_eq!(s.scene_path, "c.scn.json");
        assert!(!s.scene_dirty);
    }

    #[test]
    fn cancelled_or_failed_open_keeps_document_and_next_save_uses_loaded_path() {
        let mut s = dirty();
        let next = Next::Command(Cmd::LoadScene {
            path: "other.scn.json".into(),
        });
        s.request_scene_action(next.clone());
        s.cancel_file_action();
        assert!(s.file.ready.is_none() && s.file.pending.is_none());
        s.request_scene_action(next.clone());
        s.discard_changes();
        assert_eq!(s.file.ready.take(), Some(next));
        s.finish_io("missing.scn.json", false, false);
        assert!(s.scene_dirty);
        assert_eq!(s.scene_path, "a.scn.json");
        s.finish_io("other.scn.json", false, true);
        let mut q = StudioCommandQueue::default();
        s.save_to(s.scene_path.clone(), &mut q);
        assert_eq!(
            q.commands,
            [Cmd::SaveScene {
                path: "other.scn.json".into()
            }]
        );
    }

    #[test]
    fn edits_and_undo_follow_persisted_content_only() {
        let mut app = App::new();
        app.init_resource::<StudioState>()
            .init_resource::<WorldSpec>()
            .init_resource::<SceneComponentRegistry>()
            .register_type::<WorldSpec>()
            .register_type::<UserProp>()
            .register_type::<Transform>()
            .insert_resource(TerrainGrid(crate::arc_core::HeightfieldGrid::new(2, 16.)))
            .add_systems(PostUpdate, track_changes);
        app.update();
        let dirty = |app: &App| app.world().resource::<StudioState>().scene_dirty;
        app.world_mut().resource_mut::<StudioState>().search = "camera".into();
        app.update();
        assert!(!dirty(&app));
        let id = app
            .world_mut()
            .spawn((
                UserProp {
                    kind: "pine".into(),
                },
                Transform::IDENTITY,
            ))
            .id();
        app.update();
        assert!(dirty(&app));
        app.world_mut()
            .resource_mut::<StudioState>()
            .finish_io("a.scn.json", true, true);
        app.update();
        assert!(!dirty(&app));
        app.world_mut()
            .get_mut::<Transform>(id)
            .unwrap()
            .translation
            .x = 9.;
        app.update();
        assert!(dirty(&app));
        app.world_mut()
            .get_mut::<Transform>(id)
            .unwrap()
            .translation
            .x = 0.;
        app.update();
        assert!(!dirty(&app));
        app.world_mut().resource_mut::<TerrainGrid>().0.heights[0] += 1.;
        app.update();
        assert!(dirty(&app));
    }

    #[test]
    fn primary_window_close_waits_for_a_decision() {
        use bevy::window::{ClosingWindow, PrimaryWindow, WindowCloseRequested};
        let mut app = App::new();
        app.insert_resource(dirty())
            .add_message::<WindowCloseRequested>()
            .add_systems(Last, close_windows);
        let window = app.world_mut().spawn(PrimaryWindow).id();
        app.world_mut()
            .write_message(WindowCloseRequested { window });
        app.update();
        assert_eq!(
            app.world().resource::<StudioState>().file.dialog,
            Dialog::Unsaved
        );
        app.world_mut()
            .resource_mut::<StudioState>()
            .cancel_file_action();
        app.update();
        assert!(app.world().get::<ClosingWindow>(window).is_none());
        app.world_mut()
            .write_message(WindowCloseRequested { window });
        app.update();
        app.world_mut()
            .resource_mut::<StudioState>()
            .discard_changes();
        app.update();
        assert!(app.world().get::<ClosingWindow>(window).is_some());
        app.update();
        assert!(app.world().get_entity(window).is_err());
    }
}
