//! Asset Browser thumbnails: a model is loaded on a private render layer, framed by its bounds and rendered by a
//! temporary camera into a small `Image` that egui shows on the card. One job at a time, only for cards that scroll
//! into view; the world cameras never see the preview (layer `PREVIEW_LAYER`).

use std::collections::{HashMap, VecDeque};

use bevy::asset::LoadState;
use bevy::tasks::{IoTaskPool, Task, block_on, poll_once};
use bevy::render::{ExtractSchedule, MainWorld, RenderApp, render_resource::PipelineCache};
use bevy::camera::RenderTarget;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::ClearColorConfig;
use bevy::light::DirectionalLight;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::app::{HierarchyPropagatePlugin, Propagate};
use bevy_egui::{EguiTextureHandle, EguiUserTextures, egui};

pub const PREVIEW_LAYER: usize = 7;
pub const THUMB_PX: u32 = 128;
// Allow extraction, pipeline specialization and presentation after the bounds become available.
const SETTLE_FRAMES: u32 = 8;

#[derive(Resource, Default)]
struct PreviewPipelines(bool);

fn pipeline_status(mut main: ResMut<MainWorld>, pipelines: Res<PipelineCache>) {
    if main.resource::<Thumbnails>().job.is_some() {
        main.resource_mut::<PreviewPipelines>().0 = pipelines.waiting_pipelines().next().is_none();
    }
}

enum Lookup {
    Checking(Task<Option<String>>),
    Loading(Handle<Image>),
    Render,
}

/// Give up on a model that never produces geometry.
const MAX_FRAMES: u32 = 900;

pub enum Thumb {
    Queued,
    Ready(egui::TextureId),
    Failed,
}

/// Marks the temporary preview camera so editor-wide camera systems leave it alone.
#[derive(Component)]
pub struct ThumbnailCamera;

struct Job {
    key: String,
    root: Entity,
    cam: Entity,
    light: Entity,
    image: Handle<Image>,
    scene: bevy::asset::UntypedAssetId,
    frames: u32,
    settle: Option<u32>,
}

#[derive(Resource, Default)]
pub struct Thumbnails {
    map: HashMap<String, Thumb>,
    queue: VecDeque<String>,
    job: Option<Job>,
    lookups: HashMap<String, Lookup>,
}

impl Thumbnails {
    /// Texture of a model's thumbnail (path under `assets/`); queues rendering the first time it is asked for.
    pub fn request(&mut self, key: &str) -> Option<egui::TextureId> {
        match self.map.get(key) {
            Some(Thumb::Ready(id)) => Some(*id),
            Some(_) => None,
            None => {
                self.map.insert(key.to_string(), Thumb::Queued);
                self.queue.push_back(key.to_string());
                None
            }
        }
    }

    /// Drop off-screen backlog on a filter change. An in-flight render and cached textures survive.
    pub(crate) fn clear_waiting(&mut self) {
        self.lookups.clear();
        for key in self.queue.drain(..) {
            self.map.remove(&key);
        }
    }

    // Check content on the IO pool. A missing or invalid bake always falls back to the live camera.
    fn resolve(&mut self, server: &AssetServer, images: &Assets<Image>, textures: &mut EguiUserTextures) {
        self.queue.retain(|key| {
            let lookup = self.lookups.entry(key.clone()).or_insert_with(|| {
                if !key.ends_with(".glb") || std::env::var_os("ARC_BAKE_THUMBNAILS").is_some() {
                    return Lookup::Render;
                }
                let path = key.clone();
                Lookup::Checking(IoTaskPool::get().spawn(async move {
                    baked_path(&crate::props::assets_dir(), &path)
                }))
            });
            match lookup {
                Lookup::Checking(task) => {
                    if let Some(path) = block_on(poll_once(task)) {
                        *lookup = path.map_or(Lookup::Render, |p| Lookup::Loading(server.load(p)));
                    }
                }
                Lookup::Loading(handle) => {
                    if let Some(image) = images.get(&*handle) {
                        if image.size() == UVec2::splat(THUMB_PX) {
                            let id = textures.add_image(EguiTextureHandle::Strong(handle.clone()));
                            self.map.insert(key.clone(), Thumb::Ready(id));
                            return false;
                        }
                        *lookup = Lookup::Render;
                    } else if matches!(server.load_state(handle.id()), LoadState::Failed(_)) {
                        *lookup = Lookup::Render;
                    }
                }
                Lookup::Render => {}
            }
            true
        });
        self.lookups.retain(|key, _| matches!(self.map.get(key), Some(Thumb::Queued)));
    }

    pub fn ready_count(&self) -> usize {
        self.map.values().filter(|t| matches!(t, Thumb::Ready(_))).count()
    }
}

/// Camera position and clip range that fit a bounding box in view (vertical fov `fov`).
pub fn frame_bounds(min: Vec3, max: Vec3, fov: f32) -> (Vec3, f32) {
    let center = (min + max) * 0.5;
    let radius = ((max - min).length() * 0.5).max(0.01);
    let dist = radius / (fov * 0.5).sin() * 1.08;
    (center + Vec3::new(0.8, 0.55, 1.0).normalize() * dist, dist)
}

fn world_bounds(root: Entity, children: &Query<&Children>, boxes: &Query<(&Aabb, &GlobalTransform)>) -> Option<(Vec3, Vec3)> {
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    let mut any = false;
    for e in children.iter_descendants(root) {
        let Ok((aabb, gtf)) = boxes.get(e) else { continue };
        let (c, h) = (Vec3::from(aabb.center), Vec3::from(aabb.half_extents));
        for i in 0..8u8 {
            let s = Vec3::new(if i & 1 == 0 { -1.0 } else { 1.0 }, if i & 2 == 0 { -1.0 } else { 1.0 }, if i & 4 == 0 { -1.0 } else { 1.0 });
            let p = gtf.transform_point(c + h * s);
            lo = lo.min(p);
            hi = hi.max(p);
        }
        any = true;
    }
    any.then_some((lo, hi))
}

#[allow(clippy::too_many_arguments)]
fn thumbnail_system(
    mut commands: Commands,
    mut th: ResMut<Thumbnails>,
    mut images: ResMut<Assets<Image>>,
    mut egui_tex: ResMut<EguiUserTextures>,
    server: Res<AssetServer>,
    children: Query<&Children>,
    boxes: Query<(&Aabb, &GlobalTransform)>,
    mut cams: Query<&mut Transform>,
    pipelines: Res<PreviewPipelines>,
) {
    if !th.queue.is_empty() {
        th.resolve(&server, &images, &mut egui_tex);
    }
    if th.job.is_none() {
        let Some(key) = th.queue.front() else { return };
        if !matches!(th.lookups.get(key), Some(Lookup::Render)) { return; }
        let key = th.queue.pop_front().unwrap();
        th.lookups.remove(&key);
        let mut img = Image::new_target_texture(THUMB_PX, THUMB_PX, TextureFormat::Rgba8UnormSrgb, None);
        img.texture_descriptor.usage |= bevy::render::render_resource::TextureUsages::COPY_SRC;
        let image = images.add(img);
        let layer = RenderLayers::layer(PREVIEW_LAYER);
        let root = WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(key.clone())));
        let scene = root.0.id().untyped();
        let origin = Vec3::new(0.0, -4000.0, 0.0);
        let root = commands.spawn((root, Transform::from_translation(origin), Visibility::default(), Propagate(layer.clone()))).id();
        let cam = commands
            .spawn((
                ThumbnailCamera,
                Camera3d::default(),
                Camera { order: -20, clear_color: ClearColorConfig::Custom(Color::srgb(0.32, 0.36, 0.42)), ..default() },
                RenderTarget::from(image.clone()),
                Transform::from_translation(origin + Vec3::new(0.0, 2.0, 6.0)).looking_at(origin, Vec3::Y),
                layer.clone(),
            ))
            .id();
        let light = commands
            .spawn((DirectionalLight { illuminance: 14_000.0, shadow_maps_enabled: false, ..default() }, Transform::from_translation(origin + Vec3::new(3.0, 6.0, 4.0)).looking_at(origin, Vec3::Y), layer))
            .id();
        th.job = Some(Job { key, root, cam, light, image, scene, frames: 0, settle: None });
        return;
    }
    let th = &mut *th;
    let Some(job) = th.job.as_mut() else { return };
    job.frames += 1;
    let failed = matches!(server.get_load_state(job.scene), Some(LoadState::Failed(_)))
        || server.recursive_dependency_load_state(job.scene).is_failed()
        || job.frames > MAX_FRAMES;
    if job.settle.is_none() && !failed && server.is_loaded_with_dependencies(job.scene) {
        if let Some((lo, hi)) = world_bounds(job.root, &children, &boxes) {
            let (pos, dist) = frame_bounds(lo, hi, std::f32::consts::FRAC_PI_4);
            if let Ok(mut tf) = cams.get_mut(job.cam) {
                *tf = Transform::from_translation(pos).looking_at((lo + hi) * 0.5, Vec3::Y);
            }
            if let Ok(mut lt) = cams.get_mut(job.light) {
                *lt = Transform::from_translation((lo + hi) * 0.5 + Vec3::new(3.0, 6.0, 4.0).normalize() * dist).looking_at((lo + hi) * 0.5, Vec3::Y);
            }
            job.settle = Some(SETTLE_FRAMES);
        }
    }
    // Unrelated pipelines must not starve a preview indefinitely.
    if !failed && job.settle.is_some() && !pipelines.0 && job.frames < 150 {
        return;
    }
    // Optional offline bake. Capture while the private camera still renders the texture.
    if !failed && job.settle == Some(4) && let Some(dir) = std::env::var_os("ARC_BAKE_THUMBNAILS") {
        use bevy::render::view::screenshot::{Screenshot, save_to_disk};
        if let Some(name) = preview_name(&crate::props::assets_dir(), &job.key) {
            let folder = std::path::PathBuf::from(dir).join(&job.key);
            if let Err(err) = std::fs::create_dir_all(&folder) {
                warn!("Cannot create thumbnail folder: {err}");
            }
            let path = folder.join(name);
            eprintln!("ARC_BAKE {} {}", job.key, path.display());
            commands.spawn(Screenshot::image(job.image.clone())).observe(save_to_disk(path));
        }
    }
    let done = failed || job.settle.is_some_and(|n| n == 0);
    if let Some(n) = job.settle.as_mut() {
        *n = n.saturating_sub(1);
    }
    if !done {
        return;
    }
    let job = th.job.take().expect("job checked above");
    for e in [job.root, job.cam, job.light] {
        commands.entity(e).despawn();
    }
    if failed {
        images.remove(&job.image);
        th.map.insert(job.key, Thumb::Failed);
    } else {
        let id = egui_tex.add_image(EguiTextureHandle::Strong(job.image));
        th.map.insert(job.key, Thumb::Ready(id));
    }
}

// Self-contained GLBs only. External glTF buffers and textures may change independently.
fn baked_path(root: &std::path::Path, key: &str) -> Option<String> {
    let folder = format!("thumbnails/{key}");
    if !root.join(&folder).is_dir() { return None; }
    let path = format!("{folder}/{}", preview_name(root, key)?);
    root.join(&path).is_file().then_some(path)
}

fn preview_name(root: &std::path::Path, key: &str) -> Option<String> {
    use std::io::Read;
    if !key.ends_with(".glb") || !std::path::Path::new(key).components()
        .all(|part| matches!(part, std::path::Component::Normal(_))) { return None; }
    let mut file = std::fs::File::open(root.join(key)).ok()?;
    let mut hash = 0xcbf29ce484222325_u64;
    let mut buffer = [0; 16384];
    loop {
        let n = file.read(&mut buffer).ok()?;
        if n == 0 { break; }
        for byte in &buffer[..n] {
            hash = (hash ^ *byte as u64).wrapping_mul(0x100000001b3);
        }
    }
    Some(format!("v1-{hash:016x}.png"))
}

pub struct ThumbnailsPlugin;

impl Plugin for ThumbnailsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PreviewPipelines>();
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(ExtractSchedule, pipeline_status);
        }
        app.init_resource::<Thumbnails>().add_plugins(HierarchyPropagatePlugin::<RenderLayers>::new(PostUpdate)).add_systems(Update, thumbnail_system);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_is_linked_to_model_bytes() {
        let root = std::env::temp_dir().join(format!("arc_preview_{}", std::process::id()));
        let key = "model.glb";
        let folder = root.join("thumbnails").join(key);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(root.join(key), b"first").unwrap();
        assert!(baked_path(&root, key).is_none());
        let name = preview_name(&root, key).unwrap();
        std::fs::write(folder.join(&name), b"preview").unwrap();
        assert_eq!(baked_path(&root, key), Some(format!("thumbnails/model.glb/{name}")));
        std::fs::write(root.join(key), b"other").unwrap();
        assert!(baked_path(&root, key).is_none());
        assert!(preview_name(&root, "../model.glb").is_none());
        assert!(preview_name(&root, "model.gltf").is_none());
        std::fs::remove_dir_all(root).unwrap();

    }

    #[test]
    fn bundled_first_row_has_matching_previews() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        for name in ["archer", "barracks", "bioreactor", "conyard"] {
            let key = format!("rts/{name}.glb");
            let path = baked_path(&root, &key).expect("regenerate baked thumbnail for changed GLB");
            let bytes = std::fs::read(root.join(path)).unwrap();
            assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
            for start in [16, 20] {
                assert_eq!(&bytes[start..start+4], &THUMB_PX.to_be_bytes());
            }
        }
    }

    #[test]
    fn changing_filter_releases_pending_images() {
        let key = "model.glb";
        let mut th = Thumbnails::default();
        th.request(key);
        th.lookups.insert(key.into(), Lookup::Loading(Handle::default()));
        th.clear_waiting();
        assert!(th.lookups.is_empty());
        assert!(th.map.is_empty());
    }

    #[test]
    fn framing_keeps_the_box_inside_the_view() {
        let (min, max) = (Vec3::new(-1.0, 0.0, -1.0), Vec3::new(1.0, 2.0, 1.0));
        let fov = std::f32::consts::FRAC_PI_4;
        let (pos, dist) = frame_bounds(min, max, fov);
        let center = (min + max) * 0.5;
        assert!((pos.distance(center) - dist).abs() < 1e-4);
        let radius = (max - min).length() * 0.5;
        assert!(dist * (fov * 0.5).sin() > radius, "bounding sphere must fit the frustum");
        let (_, far) = frame_bounds(min * 10.0, max * 10.0, fov);
        assert!(far > dist * 9.0);
    }

    #[test]
    fn changing_filter_keeps_cached_preview_and_requeues_hidden_model() {
        let mut t = Thumbnails::default();
        let ready = egui::TextureId::User(7);
        t.map.insert("cached".into(), Thumb::Ready(ready));
        t.request("stale");
        t.clear_waiting();
        assert_eq!(t.request("cached"), Some(ready));
        t.request("visible");
        t.request("stale");
        assert_eq!(t.queue.into_iter().collect::<Vec<_>>(), ["visible", "stale"]);
    }

    #[test]
    fn requests_queue_once_per_key() {
        let mut t = Thumbnails::default();
        assert!(t.request("models/a.glb").is_none());
        assert!(t.request("models/a.glb").is_none());
        assert!(t.request("models/b.glb").is_none());
        assert_eq!(t.queue.len(), 2);
        t.map.insert("models/a.glb".into(), Thumb::Ready(egui::TextureId::User(3)));
        assert_eq!(t.request("models/a.glb"), Some(egui::TextureId::User(3)));
        assert_eq!(t.ready_count(), 1);
    }
}
