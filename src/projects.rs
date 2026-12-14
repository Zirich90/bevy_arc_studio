//! Desktop project launcher. Only the normal scene loader commits a project to the live world.
use crate::{
    arc_core::{UnitScale, WorldPreset, WorldSpec},
    scene_file::Next,
    studio::StudioState,
    world_io::{SceneIo, SceneIoQueue, SceneMeta, dynamic_world_to_json},
};
use bevy::{prelude::*, world_serialization::DynamicWorld};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

const MANIFEST: &str = "arc.project.json";
const MAIN: &str = "scenes/main.scn.json";
const LIMIT: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Template {
    #[default]
    Grid,
    Alpine,
    Strategy,
    Camp,
}

impl Template {
    fn spec(self) -> WorldSpec {
        let mut spec = WorldSpec::from_preset(match self {
            Self::Camp => WorldPreset::MidnightCampfire,
            _ => WorldPreset::SunnyAlpineNoon,
        });
        if matches!(self, Self::Grid | Self::Strategy) {
            spec.terrain_enabled = false;
            spec.size = if self == Self::Grid { 128. } else { 512. };
        }
        spec
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Create {
        parent: PathBuf,
        name: String,
        template: Template,
    },
    Open(PathBuf),
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    version: u32,
    name: String,
    template: Template,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub(crate) struct Project {
    pub name: String,
    pub root: PathBuf,
    pub template: Template,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) last_scene: Option<PathBuf>,
}

impl Project {
    fn scene(&self) -> Result<String, String> {
        self.root
            .join(self.last_scene.as_deref().unwrap_or(Path::new(MAIN)))
            .into_os_string()
            .into_string()
            .map_err(|_| "Invalid project path".into())
    }

    pub(crate) fn scenes(&self) -> PathBuf {
        self.root.join("scenes")
    }

    // A recent entry is user-editable. Never resume an external path or a symlink escape.
    fn local_scene(&self, file: &Path) -> Option<PathBuf> {
        let real = file.canonicalize().ok()?;
        if !real.starts_with(self.scenes()) || !real.to_str()?.ends_with(".scn.json") {
            return None;
        }
        Some(real.strip_prefix(&self.root).ok()?.to_owned())
    }

    fn open(path: &Path) -> Result<Self, String> {
        let dir = if path.file_name().is_some_and(|s| s == MANIFEST) && path.is_file() {
            path.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
        } else {
            path
        };
        let root = fs::canonicalize(dir).map_err(|e| format!("{} — {e}", dir.display()))?;
        let file = root.join(MANIFEST);
        let bytes = fs::read(&file).map_err(|e| format!("{} — {e}", file.display()))?;
        let meta: Manifest =
            serde_json::from_slice(&bytes).map_err(|e| format!("{MANIFEST} — {e}"))?;
        if meta.version != 1 || !valid_name(&meta.name) {
            return Err("Invalid or unsupported project".into());
        }
        Ok(Self {
            last_scene: None,
            root,
            name: meta.name,
            template: meta.template,
        })
    }

    fn create(
        parent: &Path,
        name: &str,
        template: Template,
        registry: &AppTypeRegistry,
    ) -> Result<Self, String> {
        let name = name.trim();
        if !valid_name(name) || parent.as_os_str().is_empty() {
            return Err("Invalid project name or folder".into());
        }
        let spec = template.spec();
        let grid = crate::terrain_render::generate_world(&spec);
        let scene = DynamicWorld {
            resources: vec![
                Box::new(SceneMeta::default()),
                Box::new(spec),
                Box::new(UnitScale::default()),
            ],
            entities: vec![],
        };
        let json = dynamic_world_to_json(&scene, &registry.read())?;
        let meta = serde_json::to_vec_pretty(&Manifest {
            version: 1,
            name: name.into(),
            template,
        })
        .map_err(|e| e.to_string())?;
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let root = fs::canonicalize(parent)
            .map_err(|e| e.to_string())?
            .join(name);
        // Reserve a new directory exclusively. Never adopt or replace existing user files.
        fs::create_dir(&root).map_err(|e| format!("{} — {e}", root.display()))?;
        let write = || -> std::io::Result<()> {
            fs::create_dir(root.join("scenes"))?;
            fs::write(root.join(MAIN), json)?;
            let bytes: Vec<_> = grid.heights.iter().flat_map(|h| h.to_le_bytes()).collect();
            fs::write(root.join(format!("{MAIN}.heights")), bytes)?;
            fs::write(root.join(MANIFEST), meta)
        };
        if let Err(error) = write() {
            for path in [
                root.join(MANIFEST),
                root.join(MAIN),
                root.join(format!("{MAIN}.heights")),
            ] {
                let _ = fs::remove_file(path);
            }
            let _ = fs::remove_dir(root.join("scenes"));
            let _ = fs::remove_dir(&root);
            return Err(error.to_string());
        }
        Ok(Self {
            last_scene: None,
            root,
            name: name.into(),
            template,
        })
    }
}

pub(crate) fn valid_name(name: &str) -> bool {
    !name.trim().is_empty()
        && !name.ends_with('.')
        && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        && !name.chars().any(char::is_control)
}

#[derive(Resource)]
pub struct Projects {
    pub visible: bool,
    pub(crate) name: String,
    pub(crate) parent: String,
    pub(crate) template: Template,
    pub(crate) open_path: String,
    pub(crate) recent: Vec<Project>,
    pub(crate) active: Option<Project>,
    pub(crate) loading: Option<Project>,
    pub(crate) error: String,
    config: Option<PathBuf>,
}

impl Default for Projects {
    fn default() -> Self {
        Self::read(crate::ui::layout::config_dir().map(|p| p.join("recent-projects.json")))
    }
}

impl Projects {
    fn read(config: Option<PathBuf>) -> Self {
        let mut recent: Vec<Project> = config
            .as_deref()
            .and_then(|p| fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        recent.truncate(LIMIT);
        Self {
            visible: false,
            name: String::new(),
            parent: "projects".into(),
            template: Template::Grid,
            open_path: String::new(),
            recent,
            active: None,
            loading: None,
            error: String::new(),
            config,
        }
    }

    fn reopen(&self, path: &Path) -> Result<Project, String> {
        let mut project = Project::open(path)?;
        if let Some(last) = self
            .recent
            .iter()
            .find(|p| p.root == project.root)
            .and_then(|p| p.last_scene.as_deref())
            .filter(|path| path.is_relative())
        {
            project.last_scene = project.local_scene(&project.root.join(last));
        }
        Ok(project)
    }

    fn remember(&mut self, project: Project) -> std::io::Result<()> {
        self.recent.retain(|p| p.root != project.root);
        self.recent.insert(0, project);
        self.recent.truncate(LIMIT);
        self.persist()
    }

    pub(crate) fn forget(&mut self, index: usize) {
        self.recent.remove(index);
        if let Err(e) = self.persist() {
            self.error = e.to_string();
        }
    }

    fn persist(&self) -> std::io::Result<()> {
        let Some(path) = &self.config else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, serde_json::to_vec_pretty(&self.recent)?)?;
        fs::rename(tmp, path)
    }
}

pub(crate) fn remember_scene(world: &mut World, path: &str) {
    let Some(mut home) = world.get_resource_mut::<Projects>() else {
        return;
    };
    let Some(project) = home.active.as_mut() else {
        return;
    };
    let Some(relative) = project.local_scene(Path::new(path)) else {
        return;
    };
    let last = (relative != Path::new(MAIN)).then_some(relative);
    if project.last_scene == last {
        return;
    }
    project.last_scene = last;
    let updated = project.clone();
    if let Err(e) = home.remember(updated) {
        home.error = format!("Recent projects — {e}");
        warn!("{}", home.error);
    }
}

pub(crate) fn validate_scene(
    scene: &DynamicWorld,
    heights: &[f32],
    bytes: usize,
) -> Result<(), String> {
    let spec = scene
        .resources
        .iter()
        .find(|r| r.represents::<WorldSpec>())
        .and_then(|r| WorldSpec::from_reflect(r.as_ref()))
        .ok_or("Missing project WorldSpec")?;
    if !(33..=1025).contains(&spec.resolution)
        || heights.len() != (spec.resolution as usize).pow(2)
        || bytes != std::mem::size_of_val(heights)
        || heights.iter().any(|h| !h.is_finite())
    {
        return Err("Invalid project height data".into());
    }
    Ok(())
}

pub(crate) fn start(
    mut studio: ResMut<StudioState>,
    mut projects: ResMut<Projects>,
    registry: Res<AppTypeRegistry>,
    mut io: ResMut<SceneIoQueue>,
) {
    if !matches!(studio.file.ready, Some(Next::Project(_))) {
        return;
    }
    let Some(Next::Project(request)) = studio.file.ready.take() else {
        return;
    };
    let result = match request {
        Request::Create {
            parent,
            name,
            template,
        } => Project::create(&parent, &name, template, &registry),
        Request::Open(path) => projects.reopen(&path),
    };
    match result.and_then(|p| Ok((p.scene()?, p))) {
        Ok((path, project)) => {
            projects.loading = Some(project);
            io.0.push(SceneIo::LoadProject(path));
        }
        Err(e) => projects.error = e,
    }
}

pub(crate) fn loaded(world: &mut World, path: &str, result: &Result<String, String>) {
    let Some(mut projects) = world.get_resource_mut::<Projects>() else {
        return;
    };
    if projects
        .loading
        .as_ref()
        .and_then(|p| p.scene().ok())
        .as_deref()
        != Some(path)
    {
        return;
    }
    let mut project = projects.loading.take().unwrap();
    if let Err(e) = result {
        // Preparation failed before commit. Try main once, retaining the active world until success.
        if project.last_scene.take().is_some()
            && let Ok(main) = project.scene()
        {
            warn!("Could not reopen {path}: {e}. Trying {main}");
            projects.loading = Some(project);
            world
                .resource_mut::<SceneIoQueue>()
                .0
                .push(SceneIo::LoadProject(main));
            return;
        }
        projects.error = e.clone();
        return;
    }
    projects.visible = false;
    projects.error.clear();
    projects.name.clear();
    projects.active = Some(project.clone());
    if let Err(err) = projects.remember(project.clone()) {
        projects.error = format!("Recent projects — {err}");
        warn!("{}", projects.error);
    }
    reset_history(world);
    if let Some(mut layout) = world.get_resource_mut::<crate::ui::layout::LayoutState>() {
        layout.project_context(project.template);
    }
    if let Ok(mut camera) = world
        .query::<&mut crate::camera::EditorCamera>()
        .single_mut(world)
    {
        *camera = default();
        camera.pitch = 0.65;
        camera.distance = 55.;
        if project.template == Template::Strategy {
            camera.pitch = 1.0;
            camera.distance = 100.;
        }
    }
}

pub(crate) fn reset_history(world: &mut World) {
    // An undo entry can contain entity IDs and height buffers from the previous project.
    world.insert_resource(crate::studio::UndoOrder::default());
    world.insert_resource(crate::studio::HistoryRequest::default());
    world.insert_resource(crate::arc_core::UndoHistory::<WorldSpec>::default());
    world.insert_resource(crate::studio::TerrainHistory::default());
    world.insert_resource(crate::gizmo_3d::SceneHistory::default());
    world.insert_resource(crate::operators::ComponentHistory::default());
    world.insert_resource(crate::ui_inspector::InspectorDraft::default());
    if let Some(mut browser) = world.get_resource_mut::<crate::ui_assets::AssetBrowserState>() {
        browser.placing = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);
    impl Folder {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("arc-ux02-{}", rand::random::<u64>()));
            fs::create_dir(&root).unwrap();
            Self(root)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn registry() -> AppTypeRegistry {
        let mut app = App::new();
        app.register_type::<WorldSpec>()
            .register_type::<SceneMeta>()
            .register_type::<UnitScale>();
        app.world().resource::<AppTypeRegistry>().clone()
    }

    #[test]
    fn last_scene_survives_restart_is_scoped_to_project_and_falls_back_when_missing() {
        let dir = Folder::new();
        let config = Some(dir.0.join("recent.json"));
        let a = Project::create(&dir.0, "first", Template::Grid, &registry()).unwrap();
        let b = Project::create(&dir.0, "second", Template::Grid, &registry()).unwrap();
        let mut home = Projects::read(config.clone());
        home.active = Some(a.clone());
        home.remember(a.clone()).unwrap();
        let mut world = World::new();
        world.insert_resource(home);
        let other = a.scenes().join("levels/second.scn.json");
        fs::create_dir(other.parent().unwrap()).unwrap();
        fs::copy(a.scene().unwrap(), &other).unwrap();
        remember_scene(&mut world, other.to_str().unwrap());
        remember_scene(&mut world, &b.scene().unwrap());
        let home = Projects::read(config.clone());
        assert_eq!(
            home.reopen(&a.root.join(MANIFEST))
                .unwrap()
                .scene()
                .unwrap(),
            other.to_str().unwrap()
        );
        assert_eq!(home.reopen(&b.root).unwrap(), b);
        fs::remove_file(&other).unwrap();
        assert_eq!(home.reopen(&a.root).unwrap(), a);
        remember_scene(&mut world, &a.scene().unwrap());
        assert_eq!(Projects::read(config).recent[0].last_scene, None);
    }

    #[test]
    fn broken_last_scene_retries_main_once_without_replacing_the_active_project() {
        let dir = Folder::new();
        let a = Project::create(&dir.0, "active", Template::Grid, &registry()).unwrap();
        let mut b = Project::create(&dir.0, "next", Template::Grid, &registry()).unwrap();
        let main = b.scene().unwrap();
        b.last_scene = Some("scenes/corrupt.scn.json".into());
        let bad = b.scene().unwrap();
        let mut home = Projects::read(None);
        home.active = Some(a.clone());
        home.loading = Some(b);
        let mut world = World::new();
        world.insert_resource(home);
        world.init_resource::<SceneIoQueue>();
        loaded(&mut world, &bad, &Err("invalid JSON".into()));
        assert_eq!(
            world.resource::<SceneIoQueue>().0,
            [SceneIo::LoadProject(main.clone())]
        );
        loaded(&mut world, &main, &Err("no heights".into()));
        assert_eq!(world.resource::<SceneIoQueue>().0.len(), 1);
        let home = world.resource::<Projects>();
        assert_eq!(home.active.as_ref(), Some(&a));
        assert!(home.loading.is_none());
        assert_eq!(home.error, "no heights");
    }

    #[test]
    fn older_recent_entries_and_escaped_scene_paths_open_main() {
        let dir = Folder::new();
        let a = Project::create(&dir.0, "game", Template::Grid, &registry()).unwrap();
        let file = dir.0.join("old.json");
        fs::write(&file, serde_json::to_vec(&[&a]).unwrap()).unwrap();
        let mut home = Projects::read(Some(file));
        assert_eq!(home.reopen(&a.root).unwrap(), a);
        let outside = dir.0.join("outside.scn.json");
        fs::write(&outside, "{}").unwrap();
        for path in [outside, PathBuf::from("scenes/../../outside.scn.json")] {
            home.recent[0].last_scene = Some(path);
            assert_eq!(home.reopen(&a.root).unwrap(), a);
        }
    }

    #[test]
    fn project_is_self_contained_and_never_overwrites() {
        let folder = Folder::new();
        let registry = registry();
        let p = Project::create(&folder.0, "Тест", Template::Grid, &registry).unwrap();
        let file = p.root.join(MANIFEST);
        assert_eq!(Project::open(&file).unwrap(), p);
        assert_eq!(Project::open(&p.root).unwrap(), p);
        let json = fs::read_to_string(p.scene().unwrap()).unwrap();
        assert!(json.contains("WorldSpec") && json.contains("terrain_enabled"));
        let grid = fs::read(p.root.join(format!("{MAIN}.heights"))).unwrap();
        assert_eq!(
            grid.len(),
            4 * (Template::Grid.spec().resolution as usize).pow(2)
        );
        assert!(grid.iter().all(|b| *b == 0));
        assert!(Project::create(&folder.0, "Тест", Template::Strategy, &registry).is_err());
        assert_eq!(fs::read_to_string(p.scene().unwrap()).unwrap(), json);
        for invalid in [
            "",
            "..",
            ".",
            "abc/def",
            "../escape",
            "a\\b",
            "C:drive",
            "bad\nname",
        ] {
            assert!(!valid_name(invalid));
        }
    }

    #[test]
    fn incomplete_project_terrain_is_rejected_before_commit() {
        let mut dw = DynamicWorld::default();
        assert!(validate_scene(&dw, &[], 0).is_err());
        dw.resources.push(Box::new(WorldSpec {
            resolution: 33,
            ..default()
        }));
        let mut heights = vec![0.; 33 * 33];
        let bytes = heights.len() * 4;
        assert!(validate_scene(&dw, &heights, bytes).is_ok());
        assert!(validate_scene(&dw, &heights, bytes + 1).is_err());
        assert!(validate_scene(&dw, &heights[1..], bytes - 4).is_err());
        heights[1] = f32::NAN;
        assert!(validate_scene(&dw, &heights, bytes).is_err());
    }

    #[test]
    fn flat_templates_do_not_spawn_demo_models() {
        use crate::props::{ModelLibrary, SceneObject, build_assets, sync_props};
        use crate::terrain_render::{TerrainGrid, TerrainVersion};
        for template in [Template::Grid, Template::Strategy] {
            let mut app = App::new();
            let spec = template.spec();
            app.init_resource::<Assets<Mesh>>()
                .init_resource::<Assets<StandardMaterial>>()
                .init_resource::<TerrainVersion>()
                .insert_resource(ModelLibrary {
                    models: vec![("Duck".into(), Handle::default())],
                })
                .insert_resource(TerrainGrid(crate::arc_core::HeightfieldGrid::new(
                    33, spec.size,
                )))
                .insert_resource(spec)
                .add_systems(Startup, build_assets)
                .add_systems(Update, sync_props);
            app.update();
            let w = app.world_mut();
            assert_eq!(w.query::<&SceneObject>().iter(w).count(), 0);
        }
    }

    #[test]
    fn templates_have_distinct_terrain_and_lighting() {
        let [grid, alpine, strategy, camp] = [
            Template::Grid,
            Template::Alpine,
            Template::Strategy,
            Template::Camp,
        ]
        .map(Template::spec);
        assert!(!grid.terrain_enabled && !strategy.terrain_enabled && strategy.size > grid.size);
        assert!(alpine.terrain_enabled && camp.terrain_enabled);
        assert!(camp.time_of_day > 22. && alpine.time_of_day < 15.);
        assert!(alpine.mountain_height > camp.mountain_height);
    }

    #[test]
    fn recent_projects_survive_restart_deduplicate_and_forget_without_deletion() {
        let dir = Folder::new();
        let config = Some(dir.0.join("settings/recent.json"));
        let mut home = Projects::read(config.clone());
        for i in 0..LIMIT + 2 {
            home.remember(Project {
                root: dir.0.join(i.to_string()),
                name: i.to_string(),
                last_scene: None,
                template: Template::Camp,
            })
            .unwrap();
        }
        let p = home.recent[3].clone();
        fs::create_dir(&p.root).unwrap();
        home.remember(p.clone()).unwrap();
        let mut home = Projects::read(config.clone());
        assert_eq!(home.recent.len(), LIMIT);
        assert_eq!(home.recent[0], p);
        assert_eq!(home.recent.iter().filter(|r| r.root == p.root).count(), 1);
        home.forget(0);
        assert!(p.root.exists());
        assert_eq!(Projects::read(config.clone()).recent.len(), LIMIT - 1);
        fs::write(config.as_ref().unwrap(), "{").unwrap();
        assert!(Projects::read(config).recent.is_empty());
    }

    #[test]
    fn cancelled_creation_and_broken_open_preserve_active_project() {
        let dir = Folder::new();
        let mut studio = StudioState {
            scene_dirty: true,
            scene_path: "original.scn.json".into(),
            ..default()
        };
        studio.request_scene_action(Next::Project(Request::Create {
            parent: dir.0.clone(),
            name: "new".into(),
            template: Template::Alpine,
        }));
        assert_eq!(studio.file.dialog, crate::scene_file::Dialog::Unsaved);
        studio.cancel_file_action();
        assert!(studio.file.ready.is_none() && !dir.0.join("new").exists());
        let mut home = Projects::read(None);
        let original = Project {
            root: dir.0.join("old"),
            name: "old".into(),
            last_scene: None,
            template: Template::Grid,
        };
        let bad = Project {
            root: dir.0.clone(),
            name: "invalid".into(),
            last_scene: None,
            template: Template::Camp,
        };
        home.active = Some(original.clone());
        home.loading = Some(bad.clone());
        home.visible = true;
        let mut world = World::new();
        world.insert_resource(studio);
        world.insert_resource(home);
        loaded(
            &mut world,
            &bad.scene().unwrap(),
            &Err("missing heights".into()),
        );
        let home = world.resource::<Projects>();
        assert_eq!(home.active.as_ref(), Some(&original));
        assert!(home.recent.is_empty() && home.visible && home.loading.is_none());
        assert!(world.resource::<StudioState>().scene_dirty);
        assert_eq!(
            world.resource::<StudioState>().scene_path,
            "original.scn.json"
        );
        fs::write(
            dir.0.join(MANIFEST),
            r#"{"version":99,"name":"new","template":"Grid"}"#,
        )
        .unwrap();
        assert!(Project::open(&dir.0).is_err());
    }
}
