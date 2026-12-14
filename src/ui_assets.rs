//! Bottom `Asset Browser` (E5): `.glb` models, prefabs, scenes and the procedural / level kit as clickable cards.
//! Cards only push `StudioCommand`s (`SpawnObject`, `SpawnPrefab`, `SaveSelectionAsPrefab`, `LoadScene`, `BuildRoom`), so
//! everything here is undoable and scriptable like the rest. With "Click to place" a card arms a placement cursor instead.

use std::f32::consts::FRAC_PI_2;
use std::path::Path;
use std::time::{Duration, Instant};

use bevy::gizmos::prelude::*;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::{EguiContexts, egui};

use crate::arc_core::WorldPreset;
use crate::asset_meta::{self, AssetMeta};
use crate::level_builder::{GridSettings, WallStyle, demo_tavern_commands};
use crate::mcp_commands::{StudioCommand as Cmd, StudioCommandQueue};
use crate::props::assets_dir;
use crate::terrain_render::TerrainGrid;
mod builtin;
mod catalog;
mod captions;
mod preview;
mod placement;
pub use placement::ModelFit;

pub(crate) fn not_placing(browser: Option<Res<AssetBrowserState>>) -> bool {
    browser.is_none_or(|st| st.placing.is_none())
}
use crate::ui::*;
use crate::ui::i18n::{self, tr};
use crate::ui::icons::{self, Icon};
use crate::ui_inspector::spawn_point;

const RESCAN: Duration = Duration::from_millis(1500);
const CARD: egui::Vec2 = egui::vec2(186.0, 66.0);
fn card_height(expanded: bool, available: f32) -> f32 {
    if expanded { (available - 3.).clamp(CARD.y, 112.) } else { CARD.y }
}

// ───────────────────────────── Scanning ─────────────────────────────

#[derive(Clone, Debug, PartialEq)]
pub struct AssetEntry {
    /// Relative to the scanned base, or absolute for scenes in an opened project.
    pub rel: String,
    /// File name without extension.
    pub name: String,
    /// Containing folder (`castle`, `models`, ...).
    pub group: String,
}

#[derive(Default, Clone, Debug, PartialEq)]
pub struct AssetIndex {
    pub models: Vec<AssetEntry>,
    pub prefabs: Vec<AssetEntry>,
    pub scenes: Vec<AssetEntry>,
}

fn walk(dir: &Path, base: &Path, exts: &[&str], out: &mut Vec<AssetEntry>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        // Reuse directory-entry metadata during the periodic catalog scan.
        let Ok(kind) = e.file_type() else { continue };
        if base.as_os_str().is_empty() && kind.is_symlink() { continue; }
        if kind.is_dir() || (kind.is_symlink() && p.is_dir()) {
            walk(&p, base, exts, out);
            continue;
        }
        let file = e.file_name().to_string_lossy().to_string();
        let lower = file.to_ascii_lowercase();
        let Some(ext) = exts.iter().find(|x| lower.ends_with(**x)) else { continue };
        let rel = p.strip_prefix(base).unwrap_or(&p).to_string_lossy().replace('\\', "/");
        let group = p.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        out.push(AssetEntry { rel, name: file[..file.len() - ext.len()].to_string(), group });
    }
}

/// Scan `assets/models`, `assets/rts`, `assets/showcase` (.glb / .gltf), `assets/prefabs` (.prefab.json) and `scenes/`, `assets/scenes/` (.scn.json).
pub fn scan_assets(assets: &Path, project: &Path) -> AssetIndex {
    let mut ix = AssetIndex::default();
    for d in ["models", "showcase", "rts"] {
        walk(&assets.join(d), assets, &[".glb", ".gltf"], &mut ix.models);
    }
    walk(&assets.join("prefabs"), assets, &[crate::prefabs::PREFAB_EXT], &mut ix.prefabs);
    walk(&project.join("scenes"), project, &[".scn.json"], &mut ix.scenes);
    walk(&assets.join("scenes"), project, &[".scn.json"], &mut ix.scenes);
    for list in [&mut ix.models, &mut ix.prefabs, &mut ix.scenes] {
        list.sort_by(|a, b| (&a.group, &a.name).cmp(&(&b.group, &b.name)));
        list.dedup_by(|a, b| a.rel == b.rel);
    }
    ix
}

/// `SpawnObject` kind of a model found under `assets/`: `models/Duck.glb` → `model:Duck.glb`, anything else keeps its folder.
pub fn model_kind(rel: &str) -> String {
    match rel.strip_prefix("models/") {
        Some(f) if !f.contains('/') => format!("model:{f}"),
        _ => format!("model:{rel}"),
    }
}

// ───────────────────────────── State ─────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Tab {
    #[default]
    All,
    Models,
    Prefabs,
    Scenes,
    Kit,
}

/// What a click in the viewport places while "Click to place" is armed.
#[derive(Clone, Debug, PartialEq)]
pub enum Placing {
    Model(String),
    Prefab(String),
    Object { kind: String, label: String, model: Option<String> },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum CatalogScope {
    #[default]
    Full,
    Scene,
    Terrain,
    World,
    Build,
    Rts,
    Testing,
    Modules,
}

impl CatalogScope {
    fn for_workspace(workspace: Option<layout::Workspace>) -> Self {
        use layout::Workspace;
        match workspace {
            None => Self::Full,
            Some(Workspace::Scene) => Self::Scene,
            Some(Workspace::Terrain) => Self::Terrain,
            Some(Workspace::World) => Self::World,
            Some(Workspace::Build) => Self::Build,
            Some(Workspace::Rts) => Self::Rts,
            Some(Workspace::Testing) => Self::Testing,
            Some(Workspace::Modules) => Self::Modules,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Full => tr("All assets", "Все ассеты"),
            Self::Scene => tr("Scene props", "Объекты сцены"),
            Self::Terrain => tr("Nature", "Природа"),
            Self::World => tr("Environment", "Окружение"),
            Self::Build => tr("Rooms and prefabs", "Помещения и префабы"),
            Self::Rts => tr("Units and buildings", "Юниты и здания"),
            Self::Testing => tr("Test scenes", "Тестовые сцены"),
            Self::Modules => tr("Module assets", "Ассеты модулей"),
        }
    }

    fn accepts(self, action: &catalog::Action) -> bool {
        use catalog::Action::*;
        match self {
            Self::Full => true,
            Self::Scene => match action {
                Spawn(s) => s.owner.is_none(),
                Model(path) => !path.starts_with("rts/"),
                Prefab(_) => true,
                _ => false,
            },
            Self::Terrain => match action {
                Spawn(s) => s.owner.is_none() && matches!(s.label, "Pine" | "Boulder" | "Pier"),
                Model(path) | Prefab(path) => nature_asset(path),
                _ => false,
            },
            Self::World => matches!(action, Sky) || matches!(action, Spawn(s)
                if s.owner.is_none() && matches!(s.label, "Lantern" | "Campfire")),
            Self::Build => matches!(action, Room(_) | Tavern | Prefab(_)),
            Self::Rts => matches!(action, Spawn(s) if s.owner.as_deref() == Some("rts")),
            Self::Testing => matches!(action, Scene(_) | Prefab(_)),
            Self::Modules => matches!(action, Spawn(s) if s.owner.is_some()),
        }
    }

    fn priority(self, action: &catalog::Action) -> u8 {
        use catalog::Action::*;
        match (self, action) {
            (Self::Scene | Self::Terrain, Spawn(_)) | (Self::Testing, Scene(_)) | (Self::World, Sky) => 0,
            (Self::Scene, Prefab(_)) => 1,
            (Self::Terrain, Model(path)) if path.split('/').any(|part| part == "nature") => 1,
            _ => 2,
        }
    }
}

// Match complete path tokens, not translated captions or substrings such as "grasshopper".
fn nature_asset(path: &str) -> bool {
    !path.starts_with("rts/") && path.split(['/', '.', '-', '_']).any(|part| {
        ["nature", "terrain", "foliage", "tree", "trees", "pine", "grass", "plant", "rock", "rocks",
         "boulder", "ground", "water", "reeds", "stone"].iter().any(|tag| part.eq_ignore_ascii_case(tag))
    })
}

struct CatalogView {
    scope: CatalogScope,
    tab: Tab,
    search: String,
    category: Option<String>,
    click_place: bool,
}

#[derive(Resource)]
pub struct AssetBrowserState {
    pub click_place: bool,
    pub(crate) dragging: bool,
    pub placing: Option<Placing>,
    scope: CatalogScope,
    workspace_scope: CatalogScope,
    views: std::collections::HashMap<CatalogScope, CatalogView>,
    tab: Tab,
    search: String,
    category: Option<String>,
    previews: preview::Cache,
    imports: std::collections::HashMap<String, bool>,
    index: AssetIndex,
    catalog: Option<std::sync::Arc<Catalog>>,
    scanned: Option<Instant>,
    scene_root: Option<std::path::PathBuf>,
    prefab_name: String,
}

impl Default for AssetBrowserState {
    fn default() -> Self {
        Self {
            click_place: true,
            dragging: false,
            placing: None,
            scope: CatalogScope::Full,
            workspace_scope: CatalogScope::Full,
            views: default(),
            tab: Tab::All,
            search: String::new(),
            category: None,
            previews: default(),
            imports: default(),
            index: AssetIndex::default(),
            catalog: None,
            scanned: None,
            scene_root: None,
            prefab_name: "tavern_corner".into(),
        }
    }
}

struct Catalog {
    key: (Tab, CatalogScope, u32),
    items: Vec<catalog::Item>,
    groups: std::collections::BTreeSet<String>,
    search_keys: Vec<String>,
}

impl AssetBrowserState {
    fn catalog(&mut self, registry: &crate::editor_registry::EditorRegistry, tick: u32) -> std::sync::Arc<Catalog> {
        let key = (self.tab, self.scope, tick);
        if let Some(cached) = &self.catalog && cached.key == key {
            return cached.clone();
        }
        let mut items = catalog::items(&self.index, registry.spawner_items(), self.tab);
        items.retain(|item| self.scope.accepts(&item.action));
        // Stable ordering keeps the existing alphabetical order inside each priority.
        if self.scope != CatalogScope::Full {
            items.sort_by_key(|item| self.scope.priority(&item.action));
        }
        // Show a representative of each nature family before repeated variants.
        if self.scope == CatalogScope::Terrain {
            let mut next = 0;
            for family in ["plant", "tree", "rock", "log", "stump"] {
                if let Some(offset) = items[next..].iter().position(|item| {
                    matches!(item.action, catalog::Action::Model(_))
                        && item.name.split(['_', '-']).next().is_some_and(|p| p.eq_ignore_ascii_case(family))
                }) {
                    items[next..=next + offset].rotate_right(1);
                    next += 1;
                }
            }
        }
        let groups = items.iter().map(|item| item.group.clone()).collect();
        let search_keys = items.iter().map(catalog::Item::search_key).collect();
        let cached = std::sync::Arc::new(Catalog { key, items, groups, search_keys });
        self.catalog = Some(cached.clone());
        cached
    }

    fn update_index(&mut self, index: AssetIndex) {
        if self.index != index {
            self.index = index;
            self.catalog = None;
        }
    }

    pub(crate) fn open_collection(&mut self, prefabs: bool) {
        self.scope = CatalogScope::Full;
        self.tab = if prefabs { Tab::Prefabs } else { Tab::All };
        self.search.clear();
        self.category = None;
        self.placing = None;
        self.dragging = false;
    }

    pub(crate) fn show_models(&mut self) {
        self.scope = CatalogScope::Full;
        self.tab = Tab::Models;
        self.category = None;
        self.search.clear();
        self.click_place = true;
        self.placing = None;
        self.dragging = false;
    }

    pub(crate) fn invalidate_index(&mut self) {
        self.scanned = None;
    }

    pub(crate) fn set_context(&mut self, workspace: Option<layout::Workspace>) {
        let scope = CatalogScope::for_workspace(workspace);
        if self.workspace_scope == scope { return; }
        self.views.insert(self.workspace_scope, CatalogView {
            scope: self.scope,
            tab: self.tab,
            search: std::mem::take(&mut self.search),
            category: self.category.take(),
            click_place: self.click_place,
        });
        self.workspace_scope = scope;
        self.placing = None;
        self.dragging = false;
        if let Some(view) = self.views.remove(&scope) {
            self.scope = view.scope;
            self.tab = view.tab;
            self.search = view.search;
            self.category = view.category;
            self.click_place = view.click_place;
        } else {
            self.scope = scope;
            self.tab = self.initial_tab();
            self.click_place = true;
        }
    }

    fn select_scope(&mut self, scope: CatalogScope) {
        if self.scope == scope { return; }
        self.scope = scope;
        self.tab = self.initial_tab();
        self.category = None;
        self.search.clear();
        self.placing = None;
        self.dragging = false;
    }

    fn initial_tab(&self) -> Tab {
        if self.scope == CatalogScope::Rts { Tab::Kit } else { Tab::All }
    }
}

pub struct AssetBrowserPlugin;

impl Plugin for AssetBrowserPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AssetBrowserState>()
            .init_resource::<AssetLoadStats>()
            .register_type::<AssetLoadStats>()
            .add_systems(Update, (placement::update.after(crate::selection::selection_input).after(crate::gizmo_3d::gizmo_system), count_asset_loads))
            .add_systems(PostUpdate, placement::tint);
    }
}

/// Loader-event counters; switching layouts must leave these unchanged (no asset reload).
#[derive(Resource, Reflect, Default)]
#[reflect(Resource)]
pub struct AssetLoadStats {
    pub added: u32,
    pub modified: u32,
    pub loaded: u32,
}

fn count_asset_loads(
    mut stats: ResMut<AssetLoadStats>,
    mut mesh: MessageReader<AssetEvent<bevy::render::mesh::Mesh>>,
    mut image: MessageReader<AssetEvent<bevy::image::Image>>,
    mut material: MessageReader<AssetEvent<bevy::pbr::StandardMaterial>>,
    mut gltf: MessageReader<AssetEvent<bevy::gltf::Gltf>>,
) {
    let stats = &mut *stats;
    tally(stats, mesh.read());
    tally(stats, image.read());
    tally(stats, material.read());
    tally(stats, gltf.read());
}

fn tally<'a, A: bevy::asset::Asset>(stats: &mut AssetLoadStats, events: impl Iterator<Item = &'a AssetEvent<A>>) {
    for ev in events {
        match ev {
            AssetEvent::Added { .. } => stats.added += 1,
            AssetEvent::Modified { .. } => stats.modified += 1,
            AssetEvent::LoadedWithDependencies { .. } => stats.loaded += 1,
            _ => {}
        }
    }
}

// ───────────────────────────── UI ─────────────────────────────

/// Group captions share the label case; short lowercase folder names stay acronyms.
fn card_group(group: &str) -> String {
    let shown = i18n::shown(group);
    if shown.len() <= 3 && shown.chars().all(|c| c.is_ascii_lowercase()) { shown.to_ascii_uppercase() } else { crate::ui::i18n::sentence_case(shown) }
}

#[allow(clippy::too_many_arguments)]
fn card(ui: &mut egui::Ui, rect: egui::Rect, r: egui::Response, icon: Icon, tint: egui::Color32, item: &catalog::Item, title: &str, hint: &str, active: bool, tex: Option<egui::TextureId>) -> egui::Response {
    let fill = if active { egui::Color32::from_rgb(18, 62, 58) } else if r.hovered() { egui::Color32::from_rgb(42, 50, 54) } else { CHROME_BG };
    let p = ui.painter();
    p.rect_filled(rect, 5.0, fill);
    p.rect_stroke(rect, 5.0, egui::Stroke::new(1.0, if active { TEAL } else { BORDER }), egui::StrokeKind::Inside);
    let side = (rect.height() - 12.).min(74.);
    let well = egui::Rect::from_min_size(rect.min + egui::vec2(6., 6.), egui::vec2(side, rect.height() - 12.));
    // Extend the square preview's background without stretching the model.
    let bg = match item.action {
        catalog::Action::Model(_) | catalog::Action::Spawn(_) if tex.is_some() => egui::Color32::from_rgb(82, 92, 107),
        catalog::Action::Prefab(_) => egui::Color32::from_rgb(47, 42, 36),
        catalog::Action::Scene(_) => CHROME_BG,
        _ => egui::Color32::from_rgb(62, 76, 89),
    };
    p.rect_filled(well, 5., bg);
    let badge = egui::Rect::from_center_size(well.center(), egui::Vec2::splat(side));
    if let Some(id) = tex {
        p.image(id, badge, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
    } else if let Some(art) = builtin::Art::for_action(&item.action) {
        art.paint(p, badge);
    } else {
        p.rect_filled(badge, 4.0, tint.gamma_multiply(0.30));
        icons::draw(p, badge.shrink(12.), icon, tint);
    }
    let wrap = (rect.width() - side - 20.0).max(1.);
    let line = |text: &str, size: f32, color: egui::Color32, rows: usize| {
        let mut job = egui::text::LayoutJob::single_section(text.to_string(), egui::TextFormat { font_id: egui::FontId::proportional(size), color, ..Default::default() });
        job.wrap = egui::text::TextWrapping {
            max_width: wrap, max_rows: rows, break_anywhere: rows == 1, ..Default::default()
        };
        ui.painter().layout_job(job)
    };
    let (g1, g2) = (line(title, 13.5, TEXT, 2), line(hint, 12., MUTED, 1));
    let x = rect.min.x + side + 14.0;
    let gap = if rect.height() >= 90. { 8. } else { 3. };
    let top = ((rect.height() - g1.size().y - gap - g2.size().y) * 0.5).min(20.);
    let title_pos = egui::pos2(x, rect.top() + top);
    let hint_pos = title_pos + egui::vec2(0., g1.size().y + gap);
    ui.painter().galley(title_pos, g1, egui::Color32::WHITE);
    ui.painter().galley(hint_pos, g2, egui::Color32::WHITE);
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Right-click menu of a model card: import settings stored in `<model>.arcmeta.json` and applied on spawn.
fn import_menu(ui: &mut egui::Ui, rel: &str) {
    let id = egui::Id::new(("arcmeta", rel));
    let mut m: AssetMeta = ui.data_mut(|d| d.get_temp(id)).unwrap_or_else(|| asset_meta::load(rel));
    ui.label(egui::RichText::new(format!("{} - {rel}", tr("Import settings", "Настройки импорта"))).size(11.0).color(TEAL));
    ui.horizontal(|ui| {
        ui.label(tr("Scale", "Масштаб"));
        ui.add(egui::DragValue::new(&mut m.scale).speed(0.01).range(0.001..=1000.0));
        ui.label(tr("Yaw", "Поворот"));
        ui.add(egui::DragValue::new(&mut m.yaw_deg).speed(1.0).suffix(" deg"));
        ui.label(tr("Y offset", "Смещение Y"));
        ui.add(egui::DragValue::new(&mut m.y_offset).speed(0.01));
    });
    let saved = asset_meta::load(rel);
    ui.horizontal(|ui| {
        if ui.add_enabled(m != saved, egui::Button::new(tr("Save", "Сохранить"))).on_hover_text(tr("Writes the .arcmeta.json sidecar; new spawns of this model use it", "Записывает .arcmeta.json; новые спавны модели используют его")).clicked() {
            let _ = asset_meta::save(rel, &m);
        }
        if ui.button(tr("Reset", "Сбросить")).clicked() {
            m = AssetMeta::default();
            let _ = asset_meta::save(rel, &m);
        }
    });
    ui.data_mut(|d| d.insert_temp(id, m));
}

fn draw_item(ui: &mut egui::Ui, d: &mut UiData, item: &catalog::Item, size: egui::Vec2, x: f32, z: f32) {
    use catalog::Action;
    let (icon, tint) = match &item.action {
        Action::Model(_) => (Icon::Cube, AXIS_Z),
        Action::Prefab(_) => (Icon::Objects, AMBER),
        Action::Scene(_) => (Icon::Mountain, TEAL),
        Action::Spawn(_) => (Icon::Objects, EMERALD),
        Action::Room(_) | Action::Tavern => (Icon::GridPlus, AMBER),
        Action::Sky => (Icon::Sun, AXIS_Z),
    };
    let armed = matches!(&item.action, Action::Scene(path) if d.studio.scene_path == *path)
        || d.assets.placing.as_ref().is_some_and(|target| item.is_target(target));
    let placeable = matches!(item.action, Action::Model(_) | Action::Prefab(_) | Action::Spawn(_));
    let sense = if placeable { egui::Sense::click_and_drag() } else { egui::Sense::click() };
    let (rect, r) = ui.allocate_exact_size(size, sense);
    if !ui.is_rect_visible(rect) {
        return;
    }
    let mut sub = card_group(&item.group);
    if matches!(item.action, Action::Model(_)) {
        sub.push_str(if item.path().to_ascii_lowercase().ends_with(".gltf") {
            " · glTF"
        } else {
            " · GLB"
        });
    }
    let custom = matches!(item.action, Action::Model(_))
        && !*d
            .assets
            .imports
            .entry(item.path().into())
            .or_insert_with(|| asset_meta::load(item.path()).is_default());
    if custom {
        sub.push_str(tr(" · custom import", " · свой импорт"));
    }
    let tex = preview::thumbnail(d, item, ui.ctx());
    let title = captions::title(item, i18n::get());
    let hint = match item.action {
        Action::Model(_) if custom => tr("Custom import", "Свой импорт"),
        Action::Model(_) | Action::Prefab(_) | Action::Spawn(_) => tr("Drag to scene", "Перетащить"),
        Action::Scene(_) => tr("Open scene", "Открыть сцену"),
        Action::Room(_) => tr("Build room", "Создать комнату"),
        Action::Tavern => tr("Build tavern", "Создать таверну"),
        Action::Sky => tr("Apply preset", "Применить"),
    };
    let r = card(ui, rect, r, icon, tint, item, &title, hint, armed, tex)
        .on_hover_text(format!("{} · {}\n{}\n{}", title, item.tab().title(), sub, item.path()).trim_end());
    if let Action::Model(path) = &item.action {
        r.context_menu(|ui| import_menu(ui, path));
    }
    if placeable {
        let r = r.on_hover_text(if d.assets.click_place {
            tr("Click to preview · Double-click to insert · Drag into the scene", "Клик — предпросмотр · Двойной клик — вставка · Можно перетащить на сцену")
        } else {
            tr("Click to insert or drag into the scene", "Нажмите для вставки или перетащите на сцену")
        });
        if let Some(gesture) = catalog::gesture(d.assets.click_place, r.clicked(), r.double_clicked(), r.drag_started_by(egui::PointerButton::Primary)) {
            item.activate(d, x, z, gesture);
        }
    } else if r.clicked() {
        item.activate(d, x, z, catalog::Gesture::Insert);
    }
}

fn search_field(ui: &mut egui::Ui, search: &mut String, width: f32) {
    panel_search(ui, search, tr("Search assets…", "Поиск ассетов…"), width);
}

const LIBRARY_TABS: [(Tab, Icon); 5] = [
    (Tab::All, Icon::Objects), (Tab::Prefabs, Icon::Folder), (Tab::Models, Icon::Cube),
    (Tab::Scenes, Icon::Save), (Tab::Kit, Icon::Grid),
];

fn catalog_view(ui: &mut egui::Ui, d: &mut UiData, sx: f32, sz: f32) {
    let context = d.assets.workspace_scope;
    let compact = ui.available_width() < 850.;
    let smart = d.layout.active() == layout::Layout::Smart;
    let header_search = !compact && (!smart || d.assets.scope != CatalogScope::Full || ui.available_width() >= 965.);
    let previous = (d.assets.tab, d.assets.category.clone(), d.assets.search.clone(), d.assets.scope);
    ui.horizontal_wrapped(|ui| {
        if smart {
            let active = d.assets.scope == context;
            let name = if active || !compact { context.title() } else { tr("Suggested", "Подборка") };
            if ui.add(egui::Button::selectable(active, name).min_size(egui::vec2(0., 31.))).clicked() {
                d.assets.select_scope(context);
            }
            if active && ui.button(CatalogScope::Full.title()).clicked() {
                d.assets.select_scope(CatalogScope::Full);
            }
        }
        if d.assets.scope == CatalogScope::Full {
            for (tab, icon) in LIBRARY_TABS {
                let name = if tab == Tab::All { tr("Assets", "Ассеты") } else { tab.title() };
                let response = if ui.ctx().viewport_rect().width() < 680. || (smart && compact) {
                    icons::button(ui, d.assets.tab == tab, icon, name, 28.)
                } else {
                    ui.add(egui::Button::selectable(d.assets.tab == tab, name).min_size(egui::vec2(64., 31.)))
                };
                if response.clicked() {
                    d.assets.tab = tab;
                    d.assets.category = None;
                }
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icons::button(ui, false, Icon::Chevron, tr("Collapse assets", "Свернуть каталог"), 20.).clicked() {
                d.layout.toggle(crate::ui::layout::Panel::Assets);
            }
            if header_search {
                search_field(ui, &mut d.assets.search, 196.);
            }
            if icon_chip(
                ui,
                d.assets.click_place,
                Icon::Select,
                tr("Preview", "Предпросмотр"),
                tr(
                    "Click for preview, double-click for instant insertion. Disable for immediate insertion on a single click.",
                    "Двойной клик сразу вставляет объект. Отключите предпросмотр для вставки одним кликом.",
                ),
            )
            .clicked()
            {
                d.assets.click_place = !d.assets.click_place;
                d.assets.placing = None;
            }
        });
    });
    let catalog = d.assets.catalog(&d.reg, d.reg.last_changed().get());
    let groups = &catalog.groups;
    let mut items = Vec::new();
    if d.assets.category.as_ref().is_some_and(|c| !groups.contains(c.as_str())) {
        d.assets.category = None;
    }
    ui.horizontal(|ui| {
        if !header_search {
            search_field(ui, &mut d.assets.search, (ui.available_width() * 0.38).min(330.));
        }
        if header_search && d.assets.placing.is_none() {
            let section = if smart && d.assets.scope != CatalogScope::Full { layout::workspace_label(d.layout.workspace()) } else { d.assets.tab.title() };
            let title = format!("{} / {}", tr("ASSET LIBRARY", "БИБЛИОТЕКА АССЕТОВ"), section.to_uppercase());
            heading(ui, egui::RichText::new(title).size(12.).color(MUTED));
        }
        let all = if d.assets.scope == CatalogScope::Rts { tr("All factions", "Все фракции") } else { tr("All categories", "Все категории") };
        egui::ComboBox::from_id_salt("asset_categories")
            .width(155.)
            .selected_text(d.assets.category.as_deref().map(card_group).unwrap_or_else(|| all.into()))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut d.assets.category, None, all);
                for g in groups {
                    ui.selectable_value(&mut d.assets.category, Some(g.clone()), card_group(g));
                }
            });
        let query = d.assets.search.to_lowercase();
        let terms: Vec<_> = query.split_whitespace().collect();
        items.extend(catalog.items.iter().zip(&catalog.search_keys).filter_map(|(item, key)| {
            (d.assets.category.as_ref().is_none_or(|g| g == &item.group)
                && catalog::matches(key, &terms)).then_some(item)
        }));
        ui.weak(format!("{} {}", tr("Found", "Найдено"), items.len()));
        if let Some(target) = &d.assets.placing {
            let (Placing::Model(k) | Placing::Prefab(k) | Placing::Object { label: k, .. }) = target;
            let title = catalog.items.iter().find(|item| item.is_target(target))
                .map(|item| captions::title(item, i18n::get())).unwrap_or_else(|| k.clone());
            let tip = if d.assets.dragging { tr("Release to drop · Esc to cancel", "Отпустите для установки · Esc отменить") }
                else { tr("LMB place · Shift repeat · Esc cancel", "ЛКМ поставить · Shift повторять · Esc отменить") };
            ui.label(if compact { tr("Esc cancel", "Esc отменить") } else { tip }).on_hover_text(tip);
            ui.add(egui::Label::new(egui::RichText::new(title).color(TEAL)).truncate()).on_hover_text(k);
        }
    });
    let changed = previous.0 != d.assets.tab || previous.1 != d.assets.category || previous.2 != d.assets.search || previous.3 != d.assets.scope;
    if changed {
        d.thumbs.clear_waiting();
    }
    ui.separator();
    match d.assets.tab {
        Tab::Prefabs => {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut d.assets.prefab_name)
                        .hint_text(tr("prefab name", "имя префаба"))
                        .desired_width(150.0),
                );
                let n = d.sel.selected.len();
                ui.add_enabled_ui(n > 0 && !d.assets.prefab_name.trim().is_empty(), |ui| {
                    if icon_chip(
                        ui,
                        false,
                        Icon::Save,
                        tr("Save as prefab", "Сохранить как префаб"),
                        tr(
                            "Saves the selection to assets/prefabs/<name>.prefab.json",
                            "Сохраняет выделение в assets/prefabs/<имя>.prefab.json",
                        ),
                    )
                    .clicked()
                    {
                        d.queue.push(Cmd::SaveSelectionAsPrefab {
                            path: d.assets.prefab_name.trim().to_string(),
                        });
                        d.assets.scanned = None;
                    }
                });
                ui.weak(format!("{}: {n}", tr("Selected", "Выделено")));
            });
        }
        Tab::Scenes => {
            ui.horizontal(|ui| {
                if ui.button(tr("Save Current", "Сохранить текущую")).clicked() {
                    crate::ui_toolbar::save_current(d);
                }
                if ui.button(tr("Save As…", "Сохранить как…")).clicked() {
                    d.studio.save_as();
                }
                ui.add(egui::Label::new(egui::RichText::new(&d.studio.scene_path).color(MUTED)).truncate()).on_hover_text(&d.studio.scene_path);
            });
        }
        _ => {}
    }
    if items.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.weak(tr("No matches", "Ничего не найдено"));
            if d.assets.scope != CatalogScope::Full && ui.button(tr("Search all assets", "Искать во всех ассетах")).clicked() {
                let search = std::mem::take(&mut d.assets.search);
                d.assets.select_scope(CatalogScope::Full);
                d.assets.search = search;
                d.thumbs.clear_waiting();
            }
            if ui.button(tr("Reset filters", "Сбросить фильтры")).clicked() {
                d.assets.search.clear();
                d.assets.category = None;
                d.assets.tab = d.assets.initial_tab();
            }
        });
        return;
    }
    let spacing = ui.spacing().item_spacing.x;
    let min_width = if header_search { 180. } else { CARD.x };
    let cols = (((ui.available_width() - 10. + spacing) / (min_width + spacing)) as usize).max(1);
    let width = ((ui.available_width() - 10. + spacing) / cols as f32 - spacing).min(250.);
    let mut scroll = egui::ScrollArea::vertical().id_salt(("catalog_rows", context, d.assets.scope, d.assets.tab as u8)).auto_shrink([false, false]);
    if changed {
        scroll = scroll.vertical_scroll_offset(0.);
    }
    let height = card_height(d.layout.active() != layout::Layout::Focus, ui.available_height());
    scroll.show_rows(ui, height, items.len().div_ceil(cols), |ui, range| {
        for row in range {
            ui.horizontal(|ui| {
                for item in &items[row * cols..((row + 1) * cols).min(items.len())] {
                    draw_item(ui, d, item, egui::vec2(width, height), sx, sz);
                }
            });
        }
    });
}

pub fn draw(ui: &mut egui::Ui, d: &mut UiData) {
    let root = d.projects.active.as_ref().map(|p| p.root.as_path());
    if d.assets.scene_root.as_deref() != root || d.assets.scanned.is_none_or(|t| t.elapsed() > RESCAN) {
        let assets = assets_dir();
        let project = assets.parent().map(Path::to_path_buf).unwrap_or_default();
        let mut index = scan_assets(&assets, &project);
        if let Some(root) = root {
            index.scenes.clear();
            walk(&root.join("scenes"), Path::new(""), &[".scn.json"], &mut index.scenes);
            index.scenes.sort_by(|a, b| a.rel.cmp(&b.rel));
        }
        d.assets.scene_root = root.map(Path::to_path_buf);
        d.assets.imports.clear();
        d.assets.previews.refresh(&index, &assets);
        d.assets.update_index(index);
        d.assets.scanned = Some(Instant::now());
    }
    let frame = egui::Frame::new().fill(d.layout.panel_fill()).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::same(8));
    let (sx, sz) = spawn_point(d);
    let max_height = (ui.available_height() * 0.48).max(76.0);
    let min_height = if matches!(d.assets.tab,Tab::Scenes|Tab::Prefabs) {205.0} else {170.0};
    let min_height = max_height.min(min_height);
    let panel_id = d.layout.asset_panel_id();
    let panel = egui::Panel::bottom(panel_id).default_size(d.layout.asset_height().clamp(min_height, max_height)).size_range(min_height..=max_height).resizable(true).frame(frame).show(ui, |ui| {
        catalog_view(ui, d, sx, sz);
    });
    if ui.ctx().read_response(panel_id.with("__resize")).is_some_and(|handle| handle.drag_stopped() || handle.double_clicked()) {
        d.layout.set_asset_height(panel.response.rect.height());
    }
}

/// Compact reopen strip shown in Classic when the Asset Browser dock is hidden (keeps a predictable bottom anchor).
pub fn collapsed_strip(ui: &mut egui::Ui, d: &mut UiData) {
    let frame = egui::Frame::new().fill(d.layout.panel_fill()).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::symmetric(8, 4));
    egui::Panel::bottom("asset_browser_strip").frame(frame).show(ui, |ui| {
        ui.horizontal(|ui| {
            icons::paint(ui, Icon::Folder, 14.0, TEAL);
            heading(ui, egui::RichText::new(tr("ASSET BROWSER", "БРАУЗЕР АССЕТОВ")).size(11.5).color(TEAL));
            if d.layout.active() == layout::Layout::Smart {
                if ui.button(d.assets.workspace_scope.title()).clicked() { d.layout.open(layout::Panel::Assets); }
            } else {
                ui.weak(egui::RichText::new(tr("collapsed", "свёрнуто")).size(11.0));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icons::button(ui, false, Icon::Chevron, tr("Reopen the Asset Browser dock", "Развернуть браузер ассетов"), 20.0).clicked() {
                    d.layout.toggle(crate::ui::layout::Panel::Assets);
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_card_titles_wrap_without_covering_the_action_or_leaving_the_card() {
        let ctx = egui::Context::default();
        let item = catalog::Item {
            name: "Long".into(), group: "nature".into(),
            action: catalog::Action::Model("models/Long.glb".into()),
        };
        for height in [66., 112.] {
            let mut bounds = egui::Rect::NOTHING;
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let (rect, response) = ui.allocate_exact_size(egui::vec2(180., height), egui::Sense::click_and_drag());
                bounds = rect;
                card(ui, rect, response, Icon::Cube, TEAL, &item, "Высокая сосна HD A", "Перетащить", false, None);
            });
            let text: Vec<_> = out.shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t),
                _ => None,
            }).collect();
            let title = text[0];
            let hint = text.last().unwrap();
            assert_eq!(title.galley.rows.len(), 2);
            assert!(!title.galley.elided && !hint.galley.elided);
            assert!(title.pos.y + title.galley.size().y < hint.pos.y);
            for t in text {
                assert!(bounds.contains_rect(egui::Rect::from_min_size(t.pos, t.galley.size())));
            }
            out.textures_delta.clear();
            out.drop_without_applying_deltas();
        }
    }

    #[test]
    fn workspace_collections_follow_registry_ownership_and_file_sources() {
        use crate::editor_registry::{EditorRegistry, spawn_kind};
        use layout::Workspace::*;
        let mut reg = EditorRegistry::default();
        for name in ["Pine", "Lantern", "Campfire"] {
            reg.register_spawner_item("Props", name, spawn_kind("pine"));
        }
        reg.scope = Some("rts".into());
        reg.register_spawner_item("RTS", "Archer", spawn_kind("pine"));
        reg.scope = Some("third_party".into());
        reg.register_spawner_item("Other", "Lamp", spawn_kind("pine"));
        let file = |name: &str, path: &str| AssetEntry { name: name.into(), rel: path.into(), group: "demo".into() };
        let mut state = AssetBrowserState::default();
        state.update_index(AssetIndex {
            models: vec![file("Oak", "showcase/nature/oak.glb"), file("Shrub", "models/Terrain/bush.glb"),
                file("Gate", "showcase/castle/gate.glb"), file("Outpost", "rts/tree/outpost.glb")],
            prefabs: vec![file("Pair", "prefabs/boulder_pair.prefab.json")],
            scenes: vec![file("Test", "scenes/test.scn.json")],
        });
        for (workspace, expected, excluded) in [
            (Scene, "Gate", "Archer"), (Terrain, "Oak", "Gate"), (World, "Lantern", "Pine"),
            (Build, "Pair", "Archer"), (Rts, "Archer", "Lamp"), (Modules, "Lamp", "Pine"),
            (Testing, "Test", "Oak"),
        ] {
            state.set_context(Some(workspace));
            let catalog = state.catalog(&reg, 1);
            assert!(catalog.items.iter().any(|i| i.name == expected), "{workspace:?}");
            assert!(!catalog.items.iter().any(|i| i.name == excluded || i.name == "Outpost"));
            if workspace == Terrain {
                assert!(catalog.items.iter().any(|i| i.name == "Shrub"));
                assert!(catalog.items.iter().any(|i| i.name == "Pair"));
            }
            state.select_scope(CatalogScope::Full);
            assert!(state.catalog(&reg, 1).items.iter().any(|i| i.name == excluded));
        }
        assert!(!nature_asset("models/grasshopper.glb"));
    }

    #[test]
    fn smart_preserves_each_view_and_never_restores_a_drag() {
        use layout::Workspace::*;
        let mut state = AssetBrowserState::default();
        state.set_context(Some(Terrain));
        state.click_place = false;
        state.search = "rock".into();
        state.category = Some("nature".into());
        state.dragging = true;
        state.placing = Some(Placing::Model("rock".into()));
        state.set_context(Some(World));
        assert!(!state.dragging && state.placing.is_none() && state.click_place);
        state.show_models();
        state.search = "duck".into();
        state.set_context(Some(Terrain));
        assert_eq!(state.scope, CatalogScope::Terrain);
        assert_eq!(state.search, "rock");
        assert_eq!(state.category.as_deref(), Some("nature"));
        assert!(!state.click_place && !state.dragging && state.placing.is_none());
        state.set_context(Some(World));
        assert_eq!((state.scope, state.tab, state.search.as_str()), (CatalogScope::Full, Tab::Models, "duck"));
        state.set_context(Some(Build));
        state.open_collection(true);
        assert_eq!((state.scope, state.tab), (CatalogScope::Full, Tab::Prefabs));
        state.select_scope(CatalogScope::Build);
        assert_eq!((state.scope, state.tab), (CatalogScope::Build, Tab::All));
    }

    #[test]
    fn library_tabs_keep_prefabs_before_models_and_all_catalog_filters() {
        assert_eq!(LIBRARY_TABS.map(|(tab, _)| tab),
            [Tab::All, Tab::Prefabs, Tab::Models, Tab::Scenes, Tab::Kit]);
    }

    #[test]
    fn terrain_features_distinct_model_families_without_losing_variants() {
        let mut state = AssetBrowserState::default();
        let names = ["rock_a", "rock_b", "tree_a", "plant_a", "log_a", "stump_a"];
        state.update_index(AssetIndex {
            models: names.iter().map(|name| AssetEntry {
                name: (*name).into(), rel: format!("showcase/nature/{name}.glb"), group: "nature".into(),
            }).collect(),
            ..default()
        });
        state.set_context(Some(layout::Workspace::Terrain));
        let reg = crate::editor_registry::EditorRegistry::default();
        let catalog = state.catalog(&reg, 1);
        assert_eq!(catalog.items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(),
            ["plant_a", "tree_a", "rock_a", "log_a", "stump_a", "rock_b"]);
        assert!(std::sync::Arc::ptr_eq(&catalog, &state.catalog(&reg, 1)));
    }

    #[test]
    fn catalog_reuses_unchanged_index_and_refreshes_for_files_registry_scope_and_tab() {
        use std::sync::Arc;
        let reg = crate::editor_registry::EditorRegistry::default();
        let mut state = AssetBrowserState::default();
        let original = state.catalog(&reg, 1);
        state.update_index(AssetIndex::default());
        assert!(Arc::ptr_eq(&original, &state.catalog(&reg, 1)));
        let mut index = AssetIndex::default();
        index.models.push(AssetEntry { rel: "oak.glb".into(), name: "Oak".into(), group: "Trees".into() });
        state.update_index(index);
        let files = state.catalog(&reg, 1);
        assert!(files.groups.contains("Trees"));
        assert!(!Arc::ptr_eq(&files, &state.catalog(&reg, 2)));
        state.tab = Tab::Models;
        assert_eq!(state.catalog(&reg, 2).items.len(), 1);
        state.scope = CatalogScope::Rts;
        assert!(state.catalog(&reg, 2).items.is_empty());
    }

    #[test]
    fn classic_collections_clear_stale_placement_but_keep_preview_preference() {
        let mut state = AssetBrowserState {
            tab: Tab::Scenes, search: "missing".into(), category: Some("old".into()),
            click_place: false, dragging: true, placing: Some(Placing::Model("old".into())), ..default()
        };
        state.open_collection(true);
        assert_eq!(state.tab, Tab::Prefabs);
        assert!(!state.click_place && !state.dragging && state.placing.is_none());
        assert!(state.search.is_empty() && state.category.is_none());
        state.open_collection(false);
        assert_eq!(state.tab, Tab::All);
    }

    #[test]
    fn classic_card_height_handles_short_and_resized_docks() {
        assert_eq!(card_height(true, 48.), CARD.y);
        assert_eq!(card_height(true, 108.), 105.);
        assert_eq!(card_height(true, 490.), 112.);
        assert_eq!(card_height(false, 490.), CARD.y);
    }

    #[test]
    fn empty_scene_models_action_clears_filters_and_arms_no_object() {
        let mut state = AssetBrowserState {
            tab: Tab::Prefabs, search: "missing".into(), category: Some("old".into()),
            click_place: false, dragging: true, placing: Some(Placing::Prefab("old".into())), ..default()
        };
        state.show_models();
        assert_eq!(state.tab, Tab::Models);
        assert!(state.click_place && state.search.is_empty() && state.category.is_none());
        assert!(state.placing.is_none() && !state.dragging);
    }

    #[test]
    fn first_click_previews_double_click_inserts_once_and_drag_always_previews() {
        use catalog::{gesture, Gesture::*};
        assert!(AssetBrowserState::default().click_place);
        assert_eq!(gesture(true, true, false, false), Some(Preview));
        assert_eq!(gesture(true, true, true, false), Some(Insert));
        assert_eq!(gesture(false, true, false, false), Some(Insert));
        assert_eq!(gesture(false, true, true, false), None);
        for preview in [true, false] {
            assert_eq!(gesture(preview, false, false, true), Some(Drag));
            assert_eq!(gesture(preview, false, false, false), None);
        }
    }

    #[test]
    fn rts_catalog_preserves_filters_and_disarms_placement_both_ways() {
        let mut state = AssetBrowserState {
            click_place: false,
            tab: Tab::Prefabs,
            search: "pair".into(),
            category: Some("prefabs".into()),
            placing: Some(Placing::Prefab("boulder_pair".into())),
            ..default()
        };
        state.set_context(Some(layout::Workspace::Rts));
        assert!(state.click_place && state.placing.is_none());
        assert!(state.category.is_none() && state.search.is_empty());
        assert_eq!(state.tab, Tab::Kit);
        state.search = "ore".into();
        state.placing = Some(Placing::Model("model:rts/ore.glb".into()));
        state.set_context(Some(layout::Workspace::Rts));
        assert_eq!(state.search, "ore");
        assert!(state.placing.is_some());
        state.set_context(Some(layout::Workspace::Build));
        assert_eq!(state.tab, Tab::All);
        assert!(state.placing.is_none() && state.search.is_empty());
        state.set_context(None);
        assert!(!state.click_place && state.placing.is_none());
        assert_eq!(state.tab, Tab::Prefabs);
        assert_eq!(state.category.as_deref(), Some("prefabs"));
        assert_eq!(state.search, "pair");
    }

    #[test]
    fn building_catalog_has_only_rooms_and_prefabs() {
        use catalog::Action;
        assert!(CatalogScope::Build.accepts(&Action::Room(WallStyle::WoodTavern)));
        assert!(CatalogScope::Build.accepts(&Action::Prefab("prefabs/yard.prefab.json".into())));
        assert!(!CatalogScope::Build.accepts(&Action::Model("rts/archer.glb".into())));
        assert!(!CatalogScope::Rts.accepts(&Action::Tavern));
        assert!(!CatalogScope::Rts.accepts(&Action::Scene("level".into())));
    }

    #[test]
    fn scans_models_prefabs_and_scenes() {
        let root = std::env::temp_dir().join(format!("arc_assets_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let a = root.join("assets");
        for f in ["rts/ore.glb", "models/Duck.glb", "showcase/castle/gate.glb", "showcase/nature/tree.GLTF", "showcase/readme.txt", "prefabs/tavern_corner.prefab.json", "prefabs/x.json", "assets_scenes/none.scn.json", "scenes/a.scn.json", "assets/scenes/b.scn.json"] {
            let p = if f.starts_with("assets/") { root.join(f) } else if f.starts_with("scenes") || f.starts_with("assets_") { root.join(f) } else { a.join(f) };
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"x").unwrap();
        }
        let ix = scan_assets(&a, &root);
        let models: Vec<_> = ix.models.iter().map(|e| e.rel.as_str()).collect();
        assert_eq!(models, ["showcase/castle/gate.glb", "models/Duck.glb", "showcase/nature/tree.GLTF", "rts/ore.glb"]);
        assert_eq!(ix.models[0].group, "castle");
        assert_eq!(ix.models[0].name, "gate");
        assert_eq!(ix.prefabs.len(), 1);
        assert_eq!(ix.prefabs[0].name, "tavern_corner");
        let scenes: Vec<_> = ix.scenes.iter().map(|e| e.rel.as_str()).collect();
        assert_eq!(scenes, ["scenes/a.scn.json", "assets/scenes/b.scn.json"]);
        assert_eq!(model_kind("models/Duck.glb"), "model:Duck.glb");
        assert_eq!(model_kind("showcase/castle/gate.glb"), "model:showcase/castle/gate.glb");
        let _ = std::fs::remove_dir_all(&root);
    }
}
