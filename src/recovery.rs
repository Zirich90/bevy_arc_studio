//! A crash snapshot is independent of the document path and of explicit save/undo.
use crate::{
    projects::{Project, Projects},
    scene_file::Dialog,
    studio::StudioState,
    ui::i18n::tr,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

const INTERVAL: Duration = Duration::from_secs(30);

#[derive(Serialize, Deserialize)]
pub(crate) struct Header {
    version: u8,
    source: String,
    project: Option<Project>,
    json_bytes: usize,
    objects: usize,
}

// A single rename publishes both parts. FNV-1a detects accidental damage to the header or payload.
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ *b as u64).wrapping_mul(0x100000001b3)
    })
}

fn publish(path: &Path, meta: &Header, json: &str, heights: &[u8]) -> io::Result<File> {
    let mut bytes = serde_json::to_vec(meta)?;
    bytes.push(b'\n');
    bytes.extend_from_slice(json.as_bytes());
    bytes.extend_from_slice(heights);
    bytes.extend_from_slice(&checksum(&bytes).to_le_bytes());
    let tmp = path.with_extension("tmp");
    let result = (|| {
        let mut file = File::create(&tmp)?;
        file.try_lock()?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, path)?;
        Ok(file)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

pub(crate) fn read(path: &Path) -> Result<(Header, String, Vec<u8>, File), String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    file.try_lock().map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    let bad = tr(
        "Damaged recovery copy",
        "Копия для восстановления повреждена",
    );
    let (data, hash) = bytes
        .split_at_checked(bytes.len().saturating_sub(8))
        .ok_or(bad)?;
    if checksum(data).to_le_bytes() != hash {
        return Err(bad.into());
    }
    let end = data.iter().position(|&b| b == b'\n').ok_or(bad)?;
    let meta: Header = serde_json::from_slice(&data[..end]).map_err(|_| bad)?;
    if meta.version != 1 {
        return Err(bad.into());
    }
    let (json, grid) = data[end + 1..]
        .split_at_checked(meta.json_bytes)
        .ok_or(bad)?;
    Ok((
        meta,
        std::str::from_utf8(json).map_err(|_| bad)?.into(),
        grid.to_vec(),
        file,
    ))
}

pub(crate) struct Entry {
    pub path: PathBuf,
    pub label: String,
    pub modified: SystemTime,
}

#[derive(Resource)]
pub(crate) struct Recovery {
    dir: Option<PathBuf>,
    // Keep the published file locked while this editor owns it. A crash releases the lock.
    current: Option<(PathBuf, File)>,
    written: Option<u64>,
    due: Option<Duration>,
    pub entries: Vec<Entry>,
    pub error: String,
    pub confirm_delete: Option<PathBuf>,
}

impl Default for Recovery {
    fn default() -> Self {
        let dir = crate::ui::layout::config_dir().map(|dir| dir.join("recovery"));
        Self::new(dir)
    }
}

impl Recovery {
    fn new(dir: Option<PathBuf>) -> Self {
        Self {
            dir,
            current: None,
            written: None,
            due: None,
            entries: vec![],
            error: String::new(),
            confirm_delete: None,
        }
    }

    pub fn refresh(&mut self) {
        self.entries.clear();
        self.confirm_delete = None;
        let Some(dir) = &self.dir else { return };
        let Ok(files) = fs::read_dir(dir) else { return };
        for item in files.flatten() {
            let path = item.path();
            if path.extension().is_none_or(|ext| ext != "arcbackup")
                || self.current.as_ref().is_some_and(|(p, _)| *p == path)
            {
                continue;
            }
            let Ok(file) = File::open(&path) else {
                continue;
            };
            if file.try_lock().is_err() {
                continue;
            }
            let modified = file
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            let mut line = String::new();
            let _ = BufReader::new(file).take(65536).read_line(&mut line);
            let label = match serde_json::from_str::<Header>(&line) {
                Ok(h) => {
                    let name = if h.source.is_empty() {
                        tr("Untitled scene", "Безымянная сцена")
                    } else {
                        &h.source
                    };
                    format!("{} · {} {}", name, tr("Objects", "Объектов"), h.objects)
                }
                Err(_) => tr("Unreadable copy", "Не удалось прочитать копию").into(),
            };
            self.entries.push(Entry {
                path,
                label,
                modified,
            });
        }
        self.entries.sort_by_key(|e| std::cmp::Reverse(e.modified));
    }

    pub fn remove_confirmed(&mut self) {
        let Some(path) = self.confirm_delete.take() else {
            return;
        };
        if !self.entries.iter().any(|e| e.path == path) {
            return;
        }
        let result = File::open(&path).and_then(|file| {
            file.try_lock()?;
            fs::remove_file(&path)
        });
        match result {
            Ok(()) => {
                self.entries.retain(|entry| entry.path != path);
                self.error.clear();
            }
            Err(err) => self.error = err.to_string(),
        }
    }

    pub(crate) fn clear_current(&mut self) {
        if let Some((path, _file)) = self.current.take() {
            if let Err(err) = fs::remove_file(path) {
                warn!("Recovery cleanup: {err}");
            }
        }
        self.due = None;
        self.written = None;
    }

    pub fn up_to_date(&self, studio: &StudioState) -> bool {
        self.written.is_some() && self.written == studio.file.digest
    }

    fn tick(&mut self, studio: &StudioState, now: Duration) -> bool {
        if studio.mode.in_session() {
            return false;
        }
        if !studio.scene_dirty {
            if self.due.is_some() || self.current.is_some() {
                self.error.clear();
            }
            self.clear_current();
            return false;
        }
        if self.up_to_date(studio) {
            self.due = None;
            return false;
        }
        if now < *self.due.get_or_insert(now + INTERVAL) {
            return false;
        }
        self.due = Some(now + INTERVAL);
        true
    }

    fn write(&mut self, world: &mut World) -> Result<(), String> {
        let dir = self.dir.as_ref().ok_or("No configuration folder")?;
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let path = self
            .current
            .as_ref()
            .map(|(p, _)| p.clone())
            .unwrap_or_else(|| dir.join(format!("{:016x}.arcbackup", rand::random::<u64>())));
        let (json, bytes, objects) = crate::world_io::snapshot(world)?;
        let n = world.resource::<crate::arc_core::WorldSpec>().resolution as usize;
        if !(33..=1025).contains(&n)
            || bytes.len() != n * n * 4
            || bytes
                .chunks_exact(4)
                .any(|v| !f32::from_le_bytes(v.try_into().unwrap()).is_finite())
        {
            return Err("Invalid terrain data".into());
        }
        let studio = world.resource::<StudioState>();
        let meta = Header {
            version: 1,
            source: studio.scene_path.clone(),
            project: world
                .get_resource::<Projects>()
                .and_then(|p| p.active.clone()),
            json_bytes: json.len(),
            objects,
        };
        let file = publish(&path, &meta, &json, &bytes).map_err(|e| e.to_string())?;
        self.current = Some((path, file));
        self.written = studio.file.digest;
        self.due = None;
        self.error.clear();
        Ok(())
    }
}

pub(crate) fn prompt(mut recovery: ResMut<Recovery>, mut studio: ResMut<StudioState>) {
    if std::env::args().any(|a| a == "--game-scene") {
        return;
    }
    recovery.refresh();
    if !recovery.entries.is_empty() {
        studio.file.dialog = Dialog::Recovery;
    }
}

pub(crate) fn autosave(world: &mut World) {
    let now = world.resource::<Time<Real>>().elapsed();
    world.resource_scope(|world, mut recovery: Mut<Recovery>| {
        if recovery.tick(world.resource::<StudioState>(), now) {
            if let Err(e) = recovery.write(world) {
                recovery.error =
                    format!("{} — {e}", tr("Autosave failed", "Ошибка автосохранения"));
                warn!("{}", recovery.error);
            }
        }
    });
}

pub(crate) fn finish(world: &mut World, path: PathBuf, result: Result<(Header, File), String>) {
    let (meta, file) = match result {
        Err(err) => {
            world.resource_mut::<Recovery>().error = err;
            world.resource_mut::<StudioState>().file.dialog = Dialog::Recovery;
            return;
        }
        Ok(value) => value,
    };
    let mut recovery = world.resource_mut::<Recovery>();
    recovery.clear_current();
    recovery.current = Some((path, file));
    recovery.entries.clear();
    recovery.error.clear();
    if let Some(mut home) = world.get_resource_mut::<Projects>() {
        home.visible = false;
        home.active = meta.project;
    }
    crate::projects::reset_history(world);
    let mut studio = world.resource_mut::<StudioState>();
    studio.scene_path = meta.source;
    studio.scene_dirty = true;
    studio.file.loads += 1;
    studio.file.recovered = true;
    studio.file.reset_baseline = true;
    studio.status = tr(
        "Recovered · Save to keep changes",
        "Восстановлено · Сохраните изменения",
    )
    .into();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc_core::{HeightfieldGrid, WorldSpec},
        props::{NextObjectId, SpawnKinds, UserProp},
        scene_file::Next,
        studio::StudioMode,
        terrain_render::{PendingHeights, TerrainGrid},
    };

    struct Folder(PathBuf);
    impl Folder {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!("arc-ux06-{:016x}", rand::random::<u64>()));
            fs::create_dir(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn fixture(dir: &Folder) -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            crate::world_io::WorldIoPlugin,
        ))
        .register_type::<WorldSpec>()
        .register_type::<Transform>()
        .register_type::<UserProp>()
        .register_type::<crate::water::WaterBodies>()
        .insert_resource(WorldSpec {
            resolution: 33,
            ..default()
        })
        .insert_resource(TerrainGrid(HeightfieldGrid::new(33, 128.)))
        .init_resource::<StudioState>()
        .init_resource::<PendingHeights>()
        .init_resource::<crate::mcp_commands::StudioCommandQueue>()
        .init_resource::<crate::selection::EditorSelection>()
        .init_resource::<crate::water::WaterBodies>()
        .init_resource::<NextObjectId>()
        .init_resource::<SpawnKinds>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .insert_resource(Recovery::new(Some(dir.0.clone())))
        .add_systems(Startup, crate::props::build_assets);
        app.update();
        app
    }

    #[test]
    fn timer_ignores_clean_play_paused_and_unchanged_snapshots() {
        let mut r = Recovery::new(None);
        let mut s = StudioState::default();
        assert!(!r.tick(&s, Duration::ZERO));
        s.scene_dirty = true;
        s.file.digest = Some(10);
        assert!(!r.tick(&s, Duration::ZERO));
        assert!(!r.tick(&s, INTERVAL - Duration::from_millis(1)));
        for mode in [StudioMode::Playing, StudioMode::Paused] {
            s.mode = mode;
            assert!(!r.tick(&s, INTERVAL));
        }
        s.mode = StudioMode::Edit;
        assert!(r.tick(&s, INTERVAL));
        r.written = s.file.digest;
        assert!(!r.tick(&s, INTERVAL * 3));
        s.file.digest = Some(11);
        assert!(!r.tick(&s, INTERVAL * 4));
        s.file.digest = Some(12);
        assert!(r.tick(&s, INTERVAL * 5));
    }

    fn backup(dir: &Folder, source: &str) -> PathBuf {
        let mut app = fixture(dir);
        app.world_mut().resource_mut::<StudioState>().scene_path = source.into();
        app.world_mut().resource_mut::<TerrainGrid>().0.heights[22] = 7.25;
        app.world_mut().spawn((
            UserProp {
                kind: "pine".into(),
            },
            Transform::from_xyz(4., 5., 6.),
        ));
        app.update();
        let w = app.world_mut();
        let mut r = w.remove_resource::<Recovery>().unwrap();
        r.write(w).unwrap();
        let mut other = Recovery::new(Some(dir.0.clone()));
        other.refresh();
        assert!(
            other
                .entries
                .iter()
                .all(|e| e.path != r.current.as_ref().unwrap().0)
        );
        let state = w.resource::<StudioState>();
        assert!(state.scene_dirty);
        assert_eq!(state.scene_path, source);
        r.current.unwrap().0
    }

    #[test]
    fn restart_restores_transform_and_grid_without_overwriting_original() {
        let dir = Folder::new();
        let path = dir.0.join("original.scn.json");
        fs::write(&path, b"original").unwrap();
        let source = path.to_str().unwrap();
        let copy = backup(&dir, source);
        let mut app = fixture(&dir);
        app.world_mut().resource_mut::<Recovery>().refresh();
        assert_eq!(app.world().resource::<Recovery>().entries[0].path, copy);
        app.world_mut()
            .resource_mut::<StudioState>()
            .request_scene_action(Next::Recover(copy.clone()));
        app.update();
        let w = app.world_mut();
        let s = w.resource::<StudioState>();
        assert!(
            s.scene_dirty && s.file.recovered,
            "{:?} {}",
            s.file,
            w.resource::<Recovery>().error
        );
        assert_eq!(s.scene_path, source);
        assert_eq!(w.resource::<PendingHeights>().0.as_ref().unwrap()[22], 7.25);
        let tf = w
            .query_filtered::<&Transform, With<UserProp>>()
            .single(w)
            .unwrap();
        assert_eq!(tf.translation, Vec3::new(4., 5., 6.));
        assert_eq!(fs::read(&path).unwrap(), b"original");
        w.resource_mut::<StudioState>()
            .finish_io(source, true, false);
        autosave(w);
        assert!(copy.exists());
        w.resource_mut::<StudioState>()
            .finish_io(source, true, true);
        autosave(w);
        assert!(!copy.exists());
    }

    #[test]
    fn corrupted_recovery_keeps_live_world_and_copy() {
        let dir = Folder::new();
        let copy = backup(&dir, "");
        let mut bytes = fs::read(&copy).unwrap();
        let i = bytes.len() - 10;
        bytes[i] ^= 1;
        fs::write(&copy, bytes).unwrap();
        let mut app = fixture(&dir);
        let old = app
            .world_mut()
            .spawn((
                UserProp {
                    kind: "boulder".into(),
                },
                Transform::IDENTITY,
            ))
            .id();
        app.update();
        let mut s = app.world_mut().resource_mut::<StudioState>();
        s.request_scene_action(Next::Recover(copy.clone()));
        assert_eq!(s.file.dialog, Dialog::Unsaved);
        s.discard_changes();
        app.update();
        let w = app.world();
        assert!(w.get::<UserProp>(old).is_some());
        assert_eq!(w.resource::<StudioState>().file.dialog, Dialog::Recovery);
        assert!(w.resource::<StudioState>().scene_dirty);
        assert!(copy.exists());
    }

    #[test]
    fn untitled_recovery_stays_dirty_and_save_prompts_for_destination() {
        let dir = Folder::new();
        let copy = backup(&dir, "");
        let mut app = fixture(&dir);
        app.world_mut()
            .resource_mut::<StudioState>()
            .request_scene_action(Next::Recover(copy.clone()));
        app.update();
        app.update();
        let mut s = app.world_mut().resource_mut::<StudioState>();
        assert!(s.scene_path.is_empty() && s.scene_dirty);
        let mut q = crate::mcp_commands::StudioCommandQueue::default();
        s.save_to(String::new(), &mut q);
        assert!(matches!(s.file.dialog, Dialog::SaveAs(_)));
        assert!(copy.exists() && q.commands.is_empty());
    }

    #[test]
    fn invalid_height_payload_with_valid_checksum_fails_before_commit() {
        let dir = Folder::new();
        let copy = backup(&dir, "");
        let (meta, json, _, file) = read(&copy).unwrap();
        drop(file);
        drop(publish(&copy, &meta, &json, &[0; 4]).unwrap());
        let mut app = fixture(&dir);
        app.world_mut()
            .resource_mut::<StudioState>()
            .request_scene_action(Next::Recover(copy.clone()));
        app.update();
        let w = app.world_mut();
        assert!(w.resource::<Recovery>().error.contains("height"));
        assert_eq!(w.query::<&UserProp>().iter(w).count(), 0);
        assert!(w.resource::<PendingHeights>().0.is_none() && copy.exists());
    }

    #[test]
    fn failed_publication_preserves_previous_snapshot() {
        let dir = Folder::new();
        let copy = backup(&dir, "");
        fs::create_dir(copy.with_extension("tmp")).unwrap();
        let (meta, json, bytes, file) = read(&copy).unwrap();
        drop(file);
        assert!(publish(&copy, &meta, &json, &[1, 2, 3]).is_err());
        assert_eq!(read(&copy).unwrap().2, bytes);
    }

    #[test]
    fn skipping_and_deleting_one_copy_does_not_touch_another() {
        let dir = Folder::new();
        let a = backup(&dir, "a.scn.json");
        let b = backup(&dir, "b.scn.json");
        let mut r = Recovery::new(Some(dir.0.clone()));
        r.refresh();
        assert_eq!(r.entries.len(), 2);
        r.clear_current();
        assert!(a.exists() && b.exists());
        r.confirm_delete = Some(a.clone());
        r.remove_confirmed();
        assert!(!a.exists() && b.exists());
    }
}
