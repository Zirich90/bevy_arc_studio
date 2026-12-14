use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use bevy::prelude::{ButtonInput, KeyCode, Resource};
use bevy_egui::egui;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Layout {
    #[default]
    Classic,
    Focus,
    Smart,
}

impl Layout {
    const ALL: [Self; 3] = [Self::Classic, Self::Focus, Self::Smart];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Classic => super::i18n::tr("Classic", "Классика"),
            Self::Focus => super::i18n::tr("Focus", "Фокус"),
            Self::Smart => super::i18n::tr("Smart", "Смарт"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) enum Workspace {
    #[default]
    Scene,
    Terrain,
    World,
    Build,
    Rts,
    Testing,
    Modules,
}

impl Workspace {
    const PRIMARY: [Self; 5] = [Self::Scene, Self::Terrain, Self::World, Self::Build, Self::Modules];
    const ALL: [Self; 7] = [Self::Scene, Self::Terrain, Self::Build, Self::Rts, Self::World, Self::Testing, Self::Modules];

    pub(crate) fn for_panel(id: &str) -> Self {
        match id {
            "objects" | "materials" | "prefab_variants" | "node_graph" | "quillshade" => Self::Scene,
            "terrain_settings" | "terrain_layers" | "brushes" => Self::Terrain,
            "global" => Self::World,
            "rts_map" => Self::Rts,
            "level_builder" => Self::Build,
            _ => Self::Modules,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Panel {
    Inspector,
    SceneTree,
    Assets,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct PanelState {
    open: bool,
    pinned: bool,
    context: Option<String>,
}

#[derive(Resource)]
pub(crate) struct LayoutState {
    active: Layout,
    pending: Option<Layout>,
    palette: Palette,
    workspace: Workspace,
    pending_workspace: Option<Workspace>,
    smart_assets_touched: bool,
    expanded_catalogs: std::collections::HashSet<Workspace>,
    // Temporary choice for narrow windows, independent of the saved dock profile.
    pub(crate) compact_tree: bool,
    last_selection: Option<bevy::prelude::Entity>,
    focus_override: Option<&'static str>,
    brush_active: bool,
    last_focus_context: Option<&'static str>,
    profiles: [[PanelState; 3]; 3],
    asset_heights: [u16; 3],
    lang: super::i18n::Lang,
    panel_opacity: u8,
    saved: Preferences,
    dirty_since: Option<Instant>,
    path: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Preferences {
    version: u8,
    active: Layout,
    workspace: Workspace,
    profiles: [[PanelState; 3]; 3],
    asset_heights: [u16; 3],
    #[serde(default)]
    lang: super::i18n::Lang,
    #[serde(default = "default_opacity")]
    panel_opacity: u8,
}

fn default_opacity() -> u8 {
    100
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            version: 1,
            active: Layout::Classic,
            workspace: Workspace::Scene,
            profiles: std::array::from_fn(|layout| std::array::from_fn(|_| PanelState {
                open: layout != Layout::Focus as usize,
                pinned: false,
                context: None,
            })),
            asset_heights: [212, 176, 212],
            lang: super::i18n::Lang::En,
            panel_opacity: 100,
        }
    }
}

impl Preferences {
    fn read(path: &Path) -> Self {
        std::fs::read(path).ok()
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok())
            .filter(|prefs| prefs.version == 1)
            .unwrap_or_default()
    }

    fn write(&self, path: &Path) -> std::io::Result<()> {
        use std::io::Write;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut file = std::fs::File::create(&temporary)?;
        serde_json::to_writer_pretty(&mut file, self)?;
        file.flush()?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(temporary, path)
    }
}

pub(crate) fn config_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .map(|dir| dir.join("ArcStudio"))
}

impl Default for LayoutState {
    fn default() -> Self {
        let path = config_dir().map(|dir| dir.join("interface.json"));
        let saved = path.as_deref().map_or_else(Preferences::default, Preferences::read);
        super::i18n::set(saved.lang);
        Self {
            active: saved.active,
            pending: None,
            palette: Palette::default(),
            workspace: saved.workspace,
            pending_workspace: None,
            smart_assets_touched: false,
            expanded_catalogs: Default::default(),
            compact_tree: false,
            last_selection: None,
            focus_override: None,
            brush_active: false,
            last_focus_context: None,
            profiles: saved.profiles.clone(),
            asset_heights: saved.asset_heights,
            lang: saved.lang,
            panel_opacity: saved.panel_opacity,
            saved,
            dirty_since: None,
            path,
        }
    }
}

impl LayoutState {
    pub(crate) fn asset_panel_id(&self) -> egui::Id {
        asset_panel_id(self.active)
    }

    pub(crate) fn asset_height(&self) -> f32 {
        f32::from(self.asset_heights[self.active as usize])
    }

    pub(crate) fn set_asset_height(&mut self, height: f32) {
        self.asset_heights[self.active as usize] = height.round() as u16;
    }

    pub(crate) fn lang(&self) -> super::i18n::Lang {
        self.lang
    }

    pub(crate) fn set_lang(&mut self, lang: super::i18n::Lang) {
        self.lang = lang;
        super::i18n::set(lang);
    }

    pub(crate) fn panel_opacity(&self) -> u8 {
        self.panel_opacity
    }

    pub(crate) fn set_panel_opacity(&mut self, opacity: u8) {
        self.panel_opacity = opacity;
    }

    pub(crate) fn panel_fill(&self) -> egui::Color32 {
        super::panel_fill(self.panel_opacity)
    }

    pub(crate) fn chrome_fill(&self) -> egui::Color32 {
        super::chrome_fill(self.panel_opacity)
    }

    pub(crate) fn save_if_dirty(&mut self, ctx: &egui::Context) {
        let Some(path) = self.path.as_deref() else { return };
        let current = Preferences {
            version: 1,
            active: self.active,
            workspace: self.workspace,
            profiles: self.profiles.clone(),
            asset_heights: self.asset_heights,
            lang: self.lang,
            panel_opacity: self.panel_opacity,
        };
        if current == self.saved {
            self.dirty_since = None;
            return;
        }
        let now = Instant::now();
        let delay = Duration::from_millis(500);
        let since = *self.dirty_since.get_or_insert(now);
        if ctx.input(|input| input.pointer.any_down()) {
            self.dirty_since = Some(now);
            return;
        }
        if let Some(remaining) = (since + delay).checked_duration_since(now) {
            ctx.request_repaint_after(remaining);
            return;
        }
        match current.write(path) {
            Ok(()) => {
                self.saved = current;
                self.dirty_since = None;
            }
            Err(error) => {
                bevy::log::warn!("Could not save interface preferences: {error}");
                let retry_delay = Duration::from_secs(5);
                self.dirty_since = Some(now + (retry_delay - delay));
                ctx.request_repaint_after(retry_delay);
            }
        }
    }

    fn reset(&mut self, all: bool) {
        let defaults = Preferences::default();
        let index = self.active as usize;
        if all {
            self.profiles = defaults.profiles;
            self.asset_heights = defaults.asset_heights;
            self.lang = defaults.lang;
            super::i18n::set(defaults.lang);
            self.pending = Some(defaults.active);
            self.pending_workspace = Some(defaults.workspace);
        } else {
            self.profiles[index] = defaults.profiles[index].clone();
            self.asset_heights[index] = defaults.asset_heights[index];
            if self.active == Layout::Smart {
                self.pending_workspace = Some(defaults.workspace);
            }
        }
        self.focus_override = None;
        self.smart_assets_touched = false;
        self.expanded_catalogs.clear();
    }

    pub(crate) fn active(&self) -> Layout {
        self.active
    }

    pub(crate) fn toggle(&mut self, panel: Panel) {
        if self.active == Layout::Smart && matches!(panel, Panel::Assets) {
            if !self.visible(Panel::Assets) {
                self.open(Panel::Assets);
                return;
            }
            self.expanded_catalogs.remove(&self.workspace);
            self.smart_assets_touched = true;
        }
        let panel = &mut self.profiles[self.active as usize][panel as usize];
        panel.open = !panel.open;
    }

    pub(crate) fn pinned(&self, panel: Panel) -> bool {
        self.profiles[self.active as usize][panel as usize].pinned
    }

    pub(crate) fn toggle_pin(&mut self, panel: Panel) {
        let panel = &mut self.profiles[self.active as usize][panel as usize];
        panel.pinned = !panel.pinned;
    }

    // Follow only a new selection. Manual tab changes and closed docks stay under user control.
    pub(crate) fn follow_selection(&mut self, selected: Option<bevy::prelude::Entity>, editing: bool) -> bool {
        let previous = std::mem::replace(&mut self.last_selection, selected);
        if !editing || selected.is_none() || previous == selected || self.pinned(Panel::Inspector) {
            return false;
        }
        match self.active {
            Layout::Focus => self.focus_override = Some("objects"),
            Layout::Smart if self.workspace != Workspace::Scene => return false,
            _ => {}
        }
        self.compact_tree = false;
        self.profiles[self.active as usize][Panel::Inspector as usize].context = Some("objects".into());
        true
    }

    pub(crate) fn classic_context(&mut self, current: &str) -> String {
        let panel = &mut self.profiles[Layout::Classic as usize][Panel::Inspector as usize];
        if !panel.pinned || panel.context.is_none() {
            panel.context = Some(current.to_owned());
        }
        panel.context.clone().unwrap_or_else(|| current.to_owned())
    }

    pub(crate) fn show_classic_panel(&mut self, id: &'static str) {
        self.profiles[Layout::Classic as usize][Panel::Inspector as usize].context = Some(id.into());
        self.open(Panel::Inspector);
    }

    pub(crate) fn inspector_context(&mut self, current: &'static str) -> String {
        if self.last_focus_context.replace(current).is_some_and(|previous| previous != current) {
            self.focus_override = None;
        }
        let current = self.focus_override.unwrap_or(current);
        let panel = &mut self.profiles[self.active as usize][Panel::Inspector as usize];
        if !panel.pinned || panel.context.is_none() {
            panel.context = Some(current.into());
        }
        panel.context.clone().unwrap_or_else(|| current.into())
    }

    pub(crate) fn follow_brush(&mut self, active: bool) {
        let active = active && self.active == Layout::Focus;
        if active && !self.brush_active && !self.pinned(Panel::Inspector) {
            self.show_focus_panel("brushes");
        }
        self.brush_active = active;
    }

    pub(crate) fn show_focus_panel(&mut self, id: &'static str) {
        self.focus_override = Some(id);
        self.profiles[self.active as usize][Panel::Inspector as usize].context = Some(id.into());
        self.open(Panel::Inspector);
    }

    pub(crate) fn choose(&mut self, workspace: Workspace) {
        self.pending = Some(Layout::Smart);
        self.pending_workspace = Some(workspace);
        self.profiles[Layout::Smart as usize][Panel::Inspector as usize].open = true;
    }

    pub(crate) fn project_context(&mut self, template: crate::projects::Template) {
        use crate::projects::Template;
        if template == Template::Strategy {
            self.choose(Workspace::Rts);
        } else if self.active == Layout::Smart {
            self.choose(match template {
                Template::Alpine => Workspace::Terrain,
                Template::Camp => Workspace::World,
                _ => Workspace::Scene,
            });
        }
    }

    pub(crate) fn context(&self) -> Option<Workspace> {
        (self.active == Layout::Smart).then_some(self.workspace)
    }

    pub(crate) fn workspace(&self) -> Workspace {
        self.workspace
    }

    pub(crate) fn smart_context(&mut self, fallback: Option<&'static str>) -> Option<String> {
        let panel = &mut self.profiles[Layout::Smart as usize][Panel::Inspector as usize];
        let keep = panel.context.as_deref().is_some_and(|id| {
            panel.pinned || Workspace::for_panel(id) == self.workspace
        });
        if !keep {
            panel.context = fallback.map(str::to_owned);
        }
        panel.context.clone()
    }

    pub(crate) fn show_smart_panel(&mut self, id: &'static str) {
        self.pending_workspace = Some(Workspace::for_panel(id));
        self.profiles[Layout::Smart as usize][Panel::Inspector as usize].context = Some(id.into());
        self.open(Panel::Inspector);
    }

    pub(crate) fn apply_pending(&mut self) {
        if let Some(layout) = self.pending.take() {
            self.active = layout;
        }
        if let Some(workspace) = self.pending_workspace.take() {
            if self.active == Layout::Smart && workspace != self.workspace && !self.smart_assets_touched {
                let assets = &mut self.profiles[Layout::Smart as usize][Panel::Assets as usize];
                match workspace {
                    Workspace::Scene | Workspace::Build | Workspace::Rts | Workspace::Terrain if !assets.pinned => assets.open = true,
                    _ => {}
                }
            }
            self.workspace = workspace;
        }
    }

    pub(super) fn palette_open(&self) -> bool {
        self.palette.open
    }

    pub(crate) fn open(&mut self, panel: Panel) {
        match panel {
            Panel::Inspector => self.compact_tree = false,
            Panel::SceneTree => self.compact_tree = true,
            Panel::Assets => {}
        }
        if self.active == Layout::Smart && matches!(panel, Panel::Assets) {
            self.smart_assets_touched = true;
            self.expanded_catalogs.insert(self.workspace);
        }
        self.profiles[self.active as usize][panel as usize].open = true;
    }

    pub(crate) fn supports_assets(&self) -> bool {
        self.active != Layout::Smart || self.pinned(Panel::Assets) || self.expanded_catalogs.contains(&self.workspace)
            || matches!(self.workspace, Workspace::Scene | Workspace::Terrain | Workspace::Build | Workspace::Rts)
    }

    pub(crate) fn shared_side(&self, width: f32) -> bool {
        width < 1080. && self.active != Layout::Focus
            && self.visible(Panel::Inspector) && self.visible(Panel::SceneTree)
    }

    pub(crate) fn side_panels(&self, width: f32) -> (bool, bool) {
        if self.shared_side(width) {
            (!self.compact_tree, self.compact_tree)
        } else {
            (self.visible(Panel::Inspector), self.visible(Panel::SceneTree))
        }
    }

    pub(crate) fn visible(&self, panel: Panel) -> bool {
        let state = &self.profiles[self.active as usize][panel as usize];
        let in_workspace = match panel {
            Panel::Inspector => true,
            Panel::SceneTree => matches!(self.workspace, Workspace::Scene | Workspace::Terrain),
            Panel::Assets => self.supports_assets(),
        };
        state.open && (self.active != Layout::Smart || in_workspace || state.pinned)
    }
}

fn asset_panel_id(layout: Layout) -> egui::Id {
    egui::Id::new(("asset_browser", layout as usize))
}

pub(crate) fn menu(ui: &mut egui::Ui, state: &mut LayoutState) {
    for layout in Layout::ALL {
        if ui.selectable_label(state.active == layout, layout.label()).clicked() {
            state.pending = Some(layout);
            ui.close();
        }
    }
    ui.separator();
    for workspace in Workspace::ALL {
        if ui.selectable_label(state.context() == Some(workspace), workspace_label(workspace)).clicked() {
            state.choose(workspace);
            ui.close();
        }
    }
    ui.separator();
    if ui.button(super::i18n::tr("Reset Current Layout", "Сбросить текущую раскладку")).clicked() {
        state.reset(false);
        ui.ctx().data_mut(|data| data.remove::<egui::PanelState>(state.asset_panel_id()));
        ui.close();
    }
    if ui.button(super::i18n::tr("Reset All Layouts", "Сбросить все раскладки")).clicked() {
        state.reset(true);
        ui.ctx().data_mut(|data| {
            for layout in Layout::ALL {
                data.remove::<egui::PanelState>(asset_panel_id(layout));
            }
        });
        ui.close();
    }
}

pub(crate) fn panels(ui: &mut egui::Ui, state: &mut LayoutState) {
    for (panel, label, ru, _) in PANELS {
        ui.horizontal(|ui| {
            let saved = &state.profiles[state.active as usize][panel as usize];
            let mut open = if matches!(panel, Panel::Assets) { state.visible(panel) } else { saved.open };
            let mut pinned = saved.pinned;
            if ui.checkbox(&mut open, super::i18n::tr(label, ru)).changed() {
                if open { state.open(panel); } else { state.toggle(panel); }
            }
            if ui.checkbox(&mut pinned, super::i18n::tr("Pin", "Закрепить")).changed() {
                state.toggle_pin(panel);
            }
        });
    }
}

const PANELS: [(Panel, &str, &str, super::icons::Icon); 3] = [
    (Panel::Assets, "Assets", "Ассеты", super::icons::Icon::Folder),
    (Panel::SceneTree, "Scene Tree", "Объекты", super::icons::Icon::Objects),
    (Panel::Inspector, "Inspector", "Инспектор", super::icons::Icon::Gear),
];

/// Logical points at the 1600 × 900 reference size. Short windows keep dense controls.
pub(crate) fn spacious(screen: egui::Vec2) -> bool {
    screen.x >= 1450. && screen.y >= 840.
}

impl Layout {
    pub(crate) fn panel_widths(self, screen: egui::Vec2, terrain: bool) -> (f32, f32) {
        let (left, right) = match self {
            Self::Classic if spacious(screen) => (264_f32, 312.),
            Self::Smart if spacious(screen) => (252., 348.),
            Self::Classic | Self::Smart if screen.x >= 1450. && (self == Self::Classic || terrain) => (crate::ui_outliner::OUTLINER_W, 348.),
            _ => (crate::ui_outliner::OUTLINER_W, 368.),
        };
        (left.min((screen.x * 0.22).max(200.)), (screen.x * 0.45).clamp(285., right))
    }

    pub(crate) fn toolbar_padding(self, screen: egui::Vec2) -> egui::Margin {
        let (x, y) = match self {
            Self::Classic => (10, 6),
            Self::Focus => (16, 11),
            Self::Smart => (16, 10),
        };
        let extra = if !spacious(screen) { 0 } else if self == Self::Classic { 7 } else { 2 };
        egui::Margin::symmetric(if spacious(screen) { 16 } else { x }, y + extra)
    }
}

fn dock_width(view_width: f32) -> f32 {
    if view_width < 1080. { 36. } else { ((view_width - 510.) / 5.).clamp(118., 184.) }
}

pub(crate) fn focus_dock(ui: &mut egui::Ui, d: &mut super::UiData) {
    use super::{icons::{self, Icon}, i18n::tr};
    let view = ui.available_rect_before_wrap();
    let fill = d.layout.chrome_fill();
    let frame = || egui::Frame::new().fill(fill)
        .stroke(egui::Stroke::new(1.0, super::BORDER)).corner_radius(9).inner_margin(8);
    let roomy = spacious(ui.ctx().viewport_rect().size()) && view.height() >= 760.;
    let tall = view.height() >= 585.;
    let side = if roomy { 43. } else if tall { 40. } else { 30. };
    let top = view.top() + if tall { 70. } else { 8. };
    if tall {
        for dx in [0.0, super::EMBOLDEN] {
            ui.painter().text(egui::pos2(view.left()+46.+dx, top-18.), egui::Align2::CENTER_CENTER,
                tr("TOOLS", "ИНСТРУМЕНТЫ"), egui::FontId::proportional(11.), super::TEXT);
        }
    }
    egui::Area::new(egui::Id::new("focus_tools")).movable(false)
        .fixed_pos(egui::pos2(view.left()+16., top)).show(ui.ctx(), |ui| {
            frame().show(ui, |ui| {
                egui::ScrollArea::vertical().max_height((view.bottom()-top-100.).max(80.))
                    .auto_shrink([true,true]).show(ui, |ui| crate::ui_toolbar::tools_vertical(ui, d, side));
            });
        });
    if view.width() >= 580. && view.height() > 320. {
        crate::ui_toolbar::orientation(ui, d, view);
    }
    let width = dock_width(view.width());
    let compact = width < 100.;
    let size = egui::vec2(width, if compact { 36. } else { 42. });
    let origin = egui::pos2(view.center().x, view.bottom() - if roomy { 16. } else { 12. });
    egui::Area::new(egui::Id::new("focus_dock")).movable(false)
        .pivot(egui::Align2::CENTER_BOTTOM).fixed_pos(origin).show(ui.ctx(), |ui| {
            frame().inner_margin(if roomy { 12 } else { 8 }).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.;
                    let modules = crate::modules::MODULES_PANEL;
                    let inspector = d.layout.visible(Panel::Inspector);
                    let showing_modules = inspector && d.layout.profiles[Layout::Focus as usize][Panel::Inspector as usize].context.as_deref() == Some(modules);
                    let button = |ui: &mut egui::Ui, on, kind, text: &str| {
                        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                        let ink = super::button_surface(ui, rect, &response, on);
                        let center = if compact { rect.center() } else { egui::pos2(rect.left()+21., rect.center().y) };
                        icons::draw(ui.painter(), egui::Rect::from_center_size(center, egui::Vec2::splat(18.)), kind, ink);
                        if !compact {
                            ui.painter().text(egui::pos2(rect.left()+39., rect.center().y), egui::Align2::LEFT_CENTER,
                                text, egui::FontId::proportional(14.), ink);
                        }
                        response.on_hover_text(text).clicked()
                    };
                    for (panel, label, ru, kind) in PANELS {
                        let on = d.layout.visible(panel) && !(panel == Panel::Inspector && showing_modules);
                        if button(ui, on, kind, tr(label, ru)) {
                            if panel == Panel::Inspector && showing_modules {
                                let id = d.reg.tool(&d.studio.tool).and_then(|t| t.panel).unwrap_or("objects");
                                d.layout.show_focus_panel(id);
                            } else { d.layout.toggle(panel); }
                        }
                    }
                    if button(ui, showing_modules, Icon::Hash, tr("Modules", "Модули")) {
                        if showing_modules { d.layout.toggle(Panel::Inspector); }
                        else { d.layout.show_focus_panel(modules); }
                    }
                    if button(ui, d.layout.palette_open(), Icon::Search, tr("Commands", "Команды")) {
                        open_palette(&mut d.layout);
                    }
                });
            });
        });
}

pub(crate) fn workspace_label(workspace: Workspace) -> &'static str {
    match workspace {
        Workspace::Scene => super::i18n::tr("Scene", "Сцена"),
        Workspace::Terrain => super::i18n::tr("Terrain", "Ландшафт"),
        Workspace::World => super::i18n::tr("World", "Мир"),
        Workspace::Rts => "RTS",
        Workspace::Testing => super::i18n::tr("Testing", "Тестирование"),
        Workspace::Build => super::i18n::tr("Build", "Строительство"),
        Workspace::Modules => super::i18n::tr("Modules", "Модули"),
    }
}

pub(crate) fn workspaces(ui: &mut egui::Ui, state: &mut LayoutState) {
    if ui.ctx().viewport_rect().width() < 1200. {
        ui.menu_button(workspace_label(state.workspace), |ui| {
            for workspace in Workspace::ALL {
                if ui.selectable_label(state.workspace == workspace, workspace_label(workspace)).clicked() {
                    state.choose(workspace);
                    ui.close();
                }
            }
        });
        return;
    }
    let width = ui.ctx().viewport_rect().width();
    let button_width = (width * 0.096).clamp(116., 160.);
    for workspace in Workspace::PRIMARY {
        let kind = match workspace {
            Workspace::Scene => super::icons::Icon::Objects,
            Workspace::Terrain => super::icons::Icon::Brush,
            Workspace::World => super::icons::Icon::Sun,
            Workspace::Build => super::icons::Icon::Grid,
            Workspace::Modules => super::icons::Icon::Gear,
            Workspace::Testing | Workspace::Rts => unreachable!(),
        };
        let text = workspace_label(workspace);
        let font = egui::FontId::proportional(14.);
        let galley = ui.painter().layout_no_wrap(text.to_owned(), font, egui::Color32::PLACEHOLDER);
        let size = egui::vec2(button_width.max(galley.size().x + 54.), 38.);
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        let ink = super::button_surface(ui, rect, &response, state.workspace == workspace);
        let center = egui::pos2(rect.left()+21., rect.center().y);
        super::icons::draw(ui.painter(), egui::Rect::from_center_size(center, egui::Vec2::splat(17.)), kind, ink);
        let pos = egui::pos2(rect.left()+39., rect.center().y - galley.size().y/2.);
        ui.painter().galley(pos, galley, ink);
        if response.clicked() { state.choose(workspace); }
    }
    let more = if Workspace::PRIMARY.contains(&state.workspace) { super::i18n::tr("More", "Ещё") }
        else { workspace_label(state.workspace) };
    ui.menu_button(more, |ui| {
        for workspace in Workspace::ALL.into_iter().filter(|w| !Workspace::PRIMARY.contains(w)) {
            if ui.selectable_label(state.workspace == workspace, workspace_label(workspace)).clicked() {
                state.choose(workspace);
                ui.close();
            }
        }
    });
}

#[derive(Default)]
struct Palette {
    open: bool,
    query: String,
    selected: usize,
    focus: bool,
}

pub(crate) fn open_palette(state: &mut LayoutState) {
    state.palette = Palette { open: true, focus: true, ..Default::default() };
}

enum PaletteAction {
    Layout(Layout),
    Workspace(Workspace),
    Tool(&'static str),
    Transform(crate::gizmo_3d::GizmoMode),
    Panel(&'static str),
    SaveAs,
    Command(crate::mcp_commands::StudioCommand),
}

fn layout_shortcut(keys: &ButtonInput<KeyCode>) -> Option<Layout> {
    if !keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
        || !keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
        || keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight])
    {
        return None;
    }
    [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3].into_iter().zip(Layout::ALL)
        .find_map(|(key, layout)| keys.just_pressed(key).then_some(layout))
}

pub(crate) fn palette(ctx: &egui::Context, d: &mut super::UiData, keys: &ButtonInput<KeyCode>) {
    use crate::mcp_commands::StudioCommand as Cmd;
    use egui::{Key, Modifiers};
    if d.studio.mode.in_session() {
        d.layout.palette.open = false;
        return;
    }
    if !ctx.egui_wants_keyboard_input() {
        let ctrl_k = keys.just_pressed(KeyCode::KeyK)
            && keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
            && !keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight, KeyCode::ShiftLeft, KeyCode::ShiftRight]);
        if ctx.input_mut(|input| input.consume_key(Modifiers::CTRL, Key::K)) || ctrl_k {
            open_palette(&mut d.layout);
        }
        if let Some(layout) = layout_shortcut(keys) {
            d.layout.pending = Some(layout);
        }
    }
    let palette = &mut d.layout.palette;
    if !palette.open {
        return;
    }
    let mut items: Vec<_> = Layout::ALL.into_iter()
        .map(|layout| (format!("{}: {}", super::i18n::tr("Layout", "Раскладка"), layout.label()), PaletteAction::Layout(layout)))
        .collect();
    use crate::editor_registry::TOOL_SELECT;
    use crate::gizmo_3d::GizmoMode;
    items.extend(Workspace::ALL.into_iter().map(|w| (
        format!("{} {}", super::i18n::tr("Workspace:", "Рабочее пространство:"), workspace_label(w)),
        PaletteAction::Workspace(w),
    )));
    let tool = super::i18n::tr("Tool", "Инструмент");
    items.extend([
        (format!("{tool}: {}", super::i18n::tr("Select", "Выбор")), PaletteAction::Transform(GizmoMode::Select)),
        (format!("{tool}: {}", super::i18n::tr("Move", "Перемещение")), PaletteAction::Transform(GizmoMode::Move)),
        (format!("{tool}: {}", super::i18n::tr("Rotate", "Вращение")), PaletteAction::Transform(GizmoMode::Rotate)),
        (format!("{tool}: {}", super::i18n::tr("Scale", "Масштаб")), PaletteAction::Transform(GizmoMode::Scale)),
    ]);
    items.extend(d.reg.tools().into_iter().filter(|tool| tool.id != TOOL_SELECT)
        .map(|t| (format!("{tool}: {}", super::i18n::label(t.label)), PaletteAction::Tool(t.id))));
    items.extend(d.reg.panels(crate::editor_registry::PanelLocation::RightInspector).into_iter()
        .map(|panel| (format!("{}: {}", super::i18n::tr("Panel", "Панель"), super::i18n::label(panel.title)), PaletteAction::Panel(panel.id))));
    items.extend([
        (super::i18n::tr("Focus Selected", "Фокус на выделенном").into(), PaletteAction::Command(Cmd::FocusSelected)),
        (super::i18n::tr("Save Scene", "Сохранить сцену").into(), PaletteAction::Command(Cmd::SaveScene { path: d.studio.scene_path.clone() })),
        (super::i18n::tr("Save As…", "Сохранить как…").into(), PaletteAction::SaveAs),
        (super::i18n::tr("Load Scene", "Загрузить сцену").into(), PaletteAction::Command(Cmd::LoadScene { path: d.studio.scene_path.clone() })),
    ]);

    if !d.order.stack.is_empty() {
        items.push((super::i18n::tr("Undo", "Отменить").into(), PaletteAction::Command(Cmd::Undo)));
    }
    if !d.order.redo.is_empty() {
        items.push((super::i18n::tr("Redo", "Повторить").into(), PaletteAction::Command(Cmd::Redo)));
    }

    let (up, down, accept, cancel) = ctx.input_mut(|input| (
        input.consume_key(Modifiers::NONE, Key::ArrowUp),
        input.consume_key(Modifiers::NONE, Key::ArrowDown),
        input.consume_key(Modifiers::NONE, Key::Enter),
        input.consume_key(Modifiers::NONE, Key::Escape),
    ));
    let mut chosen = None;
    let mut open = !cancel;
    use super::{dialogs, i18n::tr};
    egui::Window::new(dialogs::title(tr("Command Palette", "Палитра команд")))
        .id(egui::Id::new("studio_command_palette")).frame(dialogs::frame(ctx))
        .anchor(egui::Align2::CENTER_TOP, [0.0, 64.0])
        .collapsible(false).resizable(false).open(&mut open)
        .show(ctx, |ui| {
            let width = dialogs::width(ctx, 470.);
            ui.set_width(width);
            let search = super::panel_search(ui, &mut palette.query, tr("Search commands…", "Поиск команд…"), width);
            if std::mem::take(&mut palette.focus) {
                search.request_focus();
            }
            let query = palette.query.to_lowercase();
            items.retain(|(label, _)| label.to_lowercase().contains(&query));
            if search.changed() {
                palette.selected = 0;
            }
            if up {
                palette.selected = palette.selected.saturating_sub(1);
            }
            if down {
                palette.selected += 1;
            }
            palette.selected = palette.selected.min(items.len().saturating_sub(1));
            if items.is_empty() {
                ui.weak(tr("No matching commands", "Команды не найдены"));
            }
            let rows = ((ctx.viewport_rect().height() - 250.) / 36.).floor().clamp(2., 8.);
            egui::ScrollArea::vertical().max_height(rows * 36. - 6.).show(ui, |ui| {
                for (index, (label, _)) in items.iter().enumerate() {
                    let row = dialogs::row(ui, label, index == palette.selected);
                    if row.clicked() || (accept && index == palette.selected) {
                        chosen = Some(index);
                    }
                    if index == palette.selected && (up || down) {
                        row.scroll_to_me(None);
                    }
                }
            });
            ui.separator();
            ui.weak(tr("Up / Down  Navigate     Enter  Run     Esc  Close", "Стрелки  Выбор     Enter  Выполнить     Esc  Закрыть"));
        });
    palette.open = open && chosen.is_none();
    if let Some(index) = chosen {
        match items.swap_remove(index).1 {
            PaletteAction::Workspace(w) => d.layout.choose(w),
            PaletteAction::Layout(layout) => d.layout.pending = Some(layout),
            PaletteAction::Tool(tool) => { d.reg.activate_tool(&mut d.studio, tool); }
            PaletteAction::Transform(mode) => {
                d.gz.mode = mode;
                d.reg.activate_tool(&mut d.studio, TOOL_SELECT);
            }
            PaletteAction::Panel(panel) => show_registered_panel(d, panel),
            PaletteAction::SaveAs => d.studio.save_as(),
            PaletteAction::Command(command) => crate::ui_toolbar::run_action(d, command),
        }
    }
}

pub(crate) fn show_registered_panel(d: &mut super::UiData, panel: &'static str) {
    match d.layout.active() {
        Layout::Focus => d.layout.show_focus_panel(panel),
        Layout::Smart => d.layout.show_smart_panel(panel),
        Layout::Classic => {
            d.layout.show_classic_panel(panel);
            d.studio.tab = panel.into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_roundtrip_and_invalid_file_fallback() {
        let dir = std::env::temp_dir().join(format!("arcstudio-layout-{}", std::process::id()));
        let path = dir.join("interface.json");
        assert_eq!(Preferences::read(&path), Preferences::default());
        let mut prefs = Preferences { active: Layout::Focus, workspace: Workspace::World, ..Preferences::default() };
        let inspector = &mut prefs.profiles[Layout::Focus as usize][Panel::Inspector as usize];
        inspector.pinned = true;
        inspector.context = Some("global".into());
        prefs.asset_heights[Layout::Focus as usize] = 240;
        prefs.panel_opacity = 60;
        prefs.write(&path).unwrap();
        assert_eq!(Preferences::read(&path), prefs);
        prefs.active = Layout::Smart;
        prefs.write(&path).unwrap();
        assert_eq!(Preferences::read(&path), prefs);
        std::fs::write(&path, b"{").unwrap();
        assert_eq!(Preferences::read(&path), Preferences::default());
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn classic_dock_height_is_independent_of_the_other_layouts() {
        let mut saved = Preferences::default();
        assert_eq!(saved.asset_heights, [212, 176, 212]);
        saved.asset_heights[0] = 184;
        let restored: Preferences = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        assert_eq!(restored.asset_heights, [184, 176, 212]);
    }

    #[test]
    fn language_defaults_to_english_and_persists() {
        let dir = std::env::temp_dir().join(format!("arcstudio-lang-{}", std::process::id()));
        let path = dir.join("interface.json");
        let mut value = serde_json::to_value(Preferences::default()).unwrap();
        value.as_object_mut().unwrap().remove("lang");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, value.to_string()).unwrap();
        assert_eq!(Preferences::read(&path).lang, crate::ui::i18n::Lang::En);
        let prefs = Preferences { lang: crate::ui::i18n::Lang::Ru, ..Preferences::default() };
        prefs.write(&path).unwrap();
        assert_eq!(Preferences::read(&path).lang, crate::ui::i18n::Lang::Ru);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn panel_opacity_defaults_opaque_and_maps_to_alpha() {
        assert_eq!(Preferences::default().panel_opacity, 100);
        assert_eq!(crate::ui::panel_fill(100), crate::ui::PANEL_BG);
        assert_eq!(crate::ui::panel_fill(0).a(), 0);
        assert_eq!(crate::ui::panel_fill(50).a(), 128);
        let dir = std::env::temp_dir().join(format!("arcstudio-opacity-{}", std::process::id()));
        let path = dir.join("interface.json");
        let mut value = serde_json::to_value(Preferences::default()).unwrap();
        value.as_object_mut().unwrap().remove("panel_opacity");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, value.to_string()).unwrap();
        assert_eq!(Preferences::read(&path).panel_opacity, 100);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn compact_side_switch_preserves_wide_layout_and_hidden_panels() {
        let mut state = LayoutState::default();
        state.profiles = Preferences::default().profiles;
        state.active = Layout::Classic;
        for width in [800., 960., 1079.] {
            assert_eq!(state.side_panels(width), (true, false));
        }
        state.open(Panel::SceneTree);
        assert_eq!(state.side_panels(800.), (false, true));
        assert_eq!(state.side_panels(1080.), (true, true));
        state.toggle(Panel::SceneTree);
        assert_eq!(state.side_panels(800.), (true, false));
        state.toggle(Panel::Inspector);
        assert_eq!(state.side_panels(800.), (false, false));
    }

    #[test]
    fn focus_brush_opens_once_and_respects_close_and_pin() {
        let mut state = LayoutState::default();
        state.profiles = Preferences::default().profiles;
        state.active = Layout::Focus;
        state.follow_brush(true);
        assert!(state.visible(Panel::Inspector));
        assert_eq!(state.inspector_context("brushes"), "brushes");
        state.toggle(Panel::Inspector);
        state.follow_brush(true);
        assert!(!state.visible(Panel::Inspector));
        state.follow_brush(false);
        state.show_focus_panel("modules");
        state.toggle_pin(Panel::Inspector);
        state.follow_brush(true);
        assert_eq!(state.inspector_context("brushes"), "modules");
    }

    #[test]
    fn brush_does_not_reopen_closed_classic_or_smart_inspector() {
        for layout in [Layout::Classic, Layout::Smart] {
            let mut state = LayoutState::default();
            state.active = layout;
            state.profiles[layout as usize][Panel::Inspector as usize].open = false;
            state.follow_brush(true);
            assert!(!state.visible(Panel::Inspector));
        }
    }

    #[test]
    fn reference_panels_leave_the_concept_viewport_widths() {
        let screen = egui::vec2(1600., 900.);
        for (mode, left, center, right) in [(Layout::Classic, 264., 1024., 312.), (Layout::Smart, 252., 1000., 348.)] {
            let widths = mode.panel_widths(screen, true);
            assert_eq!(widths, (left, right));
            assert_eq!(screen.x - widths.0 - widths.1, center);
        }
    }

    #[test]
    fn short_windows_keep_compact_toolbar_and_docks() {
        for screen in [egui::vec2(1280., 720.), egui::vec2(1600., 720.), egui::vec2(1366., 900.)] {
            assert!(!spacious(screen));
            assert_eq!(Layout::Classic.toolbar_padding(screen).top, 6);
            let (left, right) = Layout::Classic.panel_widths(screen, false);
            assert!(screen.x - left - right >= 650.);
        }
        let screen = egui::vec2(1600., 900.);
        assert_eq!(Layout::Classic.toolbar_padding(screen).top, 13);
        assert_eq!(Layout::Smart.toolbar_padding(screen).top, 12);
        assert_eq!(Layout::Focus.toolbar_padding(screen).top, 13);
    }

    #[test]
    fn dock_keeps_five_targets_inside_the_viewport() {
        for width in [320., 540., 800., 960., 1080., 1280., 1600., 1920.] {
            let button = dock_width(width);
            assert!(button >= 36.);
            let margin = (width - (5. * button + 4. * 8. + 18.)) / 2.;
            assert!(margin >= 0.);
            if width >= 1080. { assert!(margin >= 210.); }
        }
        assert_eq!(dock_width(1600.), 184.);
    }

    #[test]
    fn compact_selection_shows_inspector_and_focus_keeps_its_own_docks() {
        let mut state = LayoutState::default();
        state.profiles = Preferences::default().profiles;
        state.active = Layout::Classic;
        state.open(Panel::SceneTree);
        assert!(state.follow_selection(Some(bevy::prelude::Entity::PLACEHOLDER), true));
        assert_eq!(state.side_panels(960.), (true, false));
        state.active = Layout::Focus;
        state.open(Panel::Inspector);
        state.open(Panel::SceneTree);
        assert_eq!(state.side_panels(800.), state.side_panels(1600.));
        assert!(!state.shared_side(800.));
    }

    #[test]
    fn selection_follows_once_and_does_not_reopen_or_override_pinned_tabs() {
        let mut state = LayoutState::default();
        state.profiles = Preferences::default().profiles;
        state.active = Layout::Classic;
        let object = Some(bevy::prelude::Entity::PLACEHOLDER);
        state.toggle(Panel::Inspector);
        assert!(state.follow_selection(object, true));
        assert!(!state.visible(Panel::Inspector));
        state.show_classic_panel("global");
        assert!(!state.follow_selection(object, true));
        assert!(!state.follow_selection(None, true));
        state.toggle_pin(Panel::Inspector);
        assert!(!state.follow_selection(object, true));
        assert_eq!(state.classic_context("objects"), "global");
        state.toggle_pin(Panel::Inspector);
        state.follow_selection(None, true);
        assert!(state.follow_selection(object, true));
    }

    #[test]
    fn selection_preserves_smart_workspace_and_active_brush() {
        let mut state = LayoutState::default();
        state.profiles = Preferences::default().profiles;
        state.active = Layout::Smart;
        state.workspace = Workspace::Terrain;
        let object = Some(bevy::prelude::Entity::PLACEHOLDER);
        assert!(!state.follow_selection(object, true));
        state.apply_pending();
        assert_eq!(state.workspace(), Workspace::Terrain);
        state.active = Layout::Focus;
        state.show_focus_panel("brushes");
        state.follow_selection(None, false);
        assert!(!state.follow_selection(object, false));
        assert_eq!(state.inspector_context("brushes"), "brushes");
    }

    #[test]
    fn focus_open_and_pinned_are_independent_and_reset_is_local() {
        let prefs = Preferences::default();
        let mut state = LayoutState::default();
        state.profiles = prefs.profiles;
        state.active = Layout::Focus;
        let inspector = Panel::Inspector;
        assert!(!state.visible(inspector));
        state.profiles[Layout::Focus as usize][inspector as usize].pinned = true;
        assert!(!state.visible(inspector));
        state.toggle(inspector);
        assert!(state.visible(inspector));
        assert_eq!(state.inspector_context("brushes"), "brushes");
        assert_eq!(state.inspector_context("objects"), "brushes");
        state.toggle(inspector);
        assert!(!state.visible(inspector));
        state.toggle(inspector);
        state.profiles[Layout::Focus as usize][inspector as usize].pinned = false;
        assert_eq!(state.inspector_context("objects"), "objects");
        state.reset(false);
        assert!(!state.visible(inspector));
        state.pending = Some(Layout::Classic);
        state.apply_pending();
        assert!(state.visible(inspector));
    }

    #[test]
    fn smart_context_tracks_workspace_and_preserves_pinned_panel() {
        let mut state = LayoutState::default();
        state.active = Layout::Smart;
        state.workspace = Workspace::Scene;
        state.show_smart_panel("materials");
        state.apply_pending();
        assert_eq!(state.smart_context(Some("objects")).as_deref(), Some("materials"));

        state.profiles[Layout::Smart as usize][Panel::Inspector as usize].pinned = true;
        state.pending_workspace = Some(Workspace::Terrain);
        state.apply_pending();
        assert_eq!(state.smart_context(Some("terrain_settings")).as_deref(), Some("materials"));
        state.profiles[Layout::Smart as usize][Panel::Inspector as usize].pinned = false;
        assert_eq!(state.smart_context(Some("terrain_settings")).as_deref(), Some("terrain_settings"));
    }


    #[test]
    fn smart_remembers_pinned_panel_while_its_module_is_disabled() {
        use crate::editor_registry::{EditorRegistry, PanelDef, PanelLocation};

        let mut registry = EditorRegistry::default();
        registry.scope = Some("test_module".into());
        registry.register_panel(PanelDef::new(
            "module_panel",
            "Module panel",
            PanelLocation::RightInspector,
            |_, _, _| {},
        ));

        let mut state = LayoutState::default();
        state.active = Layout::Smart;
        state.show_smart_panel("module_panel");
        state.apply_pending();
        state.profiles[Layout::Smart as usize][Panel::Inspector as usize].pinned = true;

        registry.inactive.insert("test_module".into());
        assert!(registry.panel("module_panel").is_none());
        assert_eq!(state.smart_context(Some("modules")).as_deref(), Some("module_panel"));

        registry.inactive.remove("test_module");
        let context = state.smart_context(Some("modules")).unwrap();
        assert_eq!(registry.panel(&context).unwrap().id, "module_panel");
    }

    #[test]
    fn smart_navigation_keeps_primary_order_and_extra_workspaces() {
        use Workspace::*;
        assert_eq!(Workspace::PRIMARY, [Scene, Terrain, World, Build, Modules]);
        let extra: Vec<_> = Workspace::ALL.into_iter().filter(|w| !Workspace::PRIMARY.contains(w)).collect();
        assert_eq!(extra, [Rts, Testing]);
    }

    #[test]
    fn terrain_opens_the_library_and_respects_a_manual_collapse() {
        let mut state = LayoutState::default();
        state.profiles = Preferences::default().profiles;
        state.active = Layout::Smart;
        state.workspace = Workspace::Scene;
        state.profiles[Layout::Smart as usize][Panel::Assets as usize].open = false;
        state.choose(Workspace::Terrain);
        state.apply_pending();
        assert!(state.visible(Panel::Assets) && state.visible(Panel::SceneTree));
        state.toggle(Panel::Assets);
        for w in [Workspace::World, Workspace::Scene, Workspace::Terrain] {
            state.choose(w);
            state.apply_pending();
            assert!(!state.visible(Panel::Assets));
        }
    }

    #[test]
    fn smart_tab_click_switches_after_release_at_desktop_widths() {
        for width in [1280., 1600., 1920.] {
            let ctx = egui::Context::default();
            super::super::apply_style(&ctx, 100);
            let mut state = LayoutState::default();
            state.active = Layout::Smart;
            state.workspace = Workspace::Scene;
            let pos = egui::pos2(209., 18.);
            for pressed in [None, Some(true), Some(false)] {
                let mut events = vec![egui::Event::PointerMoved(pos)];
                if let Some(pressed) = pressed {
                    events.push(egui::Event::PointerButton {
                        pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE,
                    });
                }
                ctx.run_ui(egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 720.))),
                    events, ..Default::default()
                }, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        workspaces(ui, &mut state);
                        assert!(ui.available_size_before_wrap().x > 420.);
                    });
                }).drop_without_applying_deltas();
                assert_eq!(state.workspace, Workspace::Scene);
            }
            state.apply_pending();
            assert_eq!(state.workspace, Workspace::Terrain);
        }
    }

    #[test]
    fn optional_catalogs_can_be_opened_without_pinning_or_opening_the_others() {
        let mut state = LayoutState::default();
        state.profiles = Preferences::default().profiles;
        state.active = Layout::Smart;
        for w in [Workspace::World, Workspace::Modules, Workspace::Testing] {
            state.choose(w);
            state.apply_pending();
            assert!(!state.visible(Panel::Assets));
            state.toggle(Panel::Assets);
            assert!(state.visible(Panel::Assets) && !state.pinned(Panel::Assets));
        }
        state.choose(Workspace::World);
        state.apply_pending();
        assert!(state.visible(Panel::Assets));
        state.toggle(Panel::Assets);
        assert!(!state.visible(Panel::Assets));
    }

    #[test]
    fn smart_docks_follow_workspace_and_open_precedes_pin() {
        let mut state = LayoutState::default();
        state.profiles = Preferences::default().profiles;
        state.active = Layout::Smart;
        state.workspace = Workspace::Terrain;
        assert!(state.visible(Panel::SceneTree));
        assert!(state.visible(Panel::Assets));

        state.pending_workspace = Some(Workspace::World);
        state.apply_pending();
        assert!(!state.visible(Panel::Assets));
        state.profiles[Layout::Smart as usize][Panel::Assets as usize].pinned = true;
        assert!(state.visible(Panel::Assets));
        state.toggle(Panel::Assets);
        assert!(!state.visible(Panel::Assets));

        state.set_asset_height(250.0);
        state.reset(true);
        state.apply_pending();
        assert_eq!(state.active(), Layout::Classic);
        assert_eq!(state.workspace(), Workspace::Scene);
        assert_eq!(state.asset_heights, [212, 176, 212]);
        assert!(state.visible(Panel::Assets));
    }


    #[test]
    fn workspace_switches_restore_inspector_and_keep_pinned_docks() {
        let mut state = LayoutState::default();
        state.profiles = Preferences::default().profiles;
        state.active = Layout::Classic;
        state.profiles[Layout::Smart as usize][Panel::Inspector as usize].open = false;
        state.choose(Workspace::Rts);
        assert_eq!(state.context(), None);
        state.apply_pending();
        assert_eq!(state.context(), Some(Workspace::Rts));
        assert!(state.visible(Panel::Inspector) && state.visible(Panel::Assets));
        assert!(!state.visible(Panel::SceneTree));
        state.toggle_pin(Panel::SceneTree);
        state.choose(Workspace::Testing);
        state.apply_pending();
        assert!(state.visible(Panel::SceneTree));
        assert!(!state.visible(Panel::Assets));
        state.choose(Workspace::Scene);
        state.apply_pending();
        assert!(state.visible(Panel::Assets));
    }

    #[test]
    fn project_context_follows_template_without_overriding_regular_layouts() {
        use crate::projects::Template;
        let mut state = LayoutState::default();
        state.active = Layout::Focus;
        state.project_context(Template::Grid);
        state.apply_pending();
        assert_eq!(state.active(), Layout::Focus);
        for (template, workspace) in [(Template::Strategy, Workspace::Rts), (Template::Alpine, Workspace::Terrain),
                                      (Template::Camp, Workspace::World), (Template::Grid, Workspace::Scene)] {
            state.project_context(template);
            state.apply_pending();
            assert_eq!(state.context(), Some(workspace));
        }
    }

    #[test]
    fn workspace_panels_and_saved_world_preferences_stay_compatible() {
        for (id, expected) in [("rts_map", Workspace::Rts), ("global", Workspace::World),
                               ("objects", Workspace::Scene), ("brushes", Workspace::Terrain),
                               ("level_builder", Workspace::Build), ("third_party", Workspace::Modules)] {
            assert_eq!(Workspace::for_panel(id), expected);
        }
        assert_eq!(serde_json::from_str::<Workspace>(r#""World""#).unwrap(), Workspace::World);
        for w in Workspace::ALL {
            assert_eq!(serde_json::from_str::<Workspace>(&serde_json::to_string(&w).unwrap()).unwrap(), w);
        }
    }

    #[test]
    fn layout_shortcuts_match_physical_digits_and_ignore_alt_gr() {
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::Digit2);
        assert_eq!(layout_shortcut(&keys), None);
        keys.press(KeyCode::ControlLeft);
        keys.press(KeyCode::ShiftRight);
        assert_eq!(layout_shortcut(&keys), Some(Layout::Focus));
        keys.press(KeyCode::AltRight);
        assert_eq!(layout_shortcut(&keys), None);
        keys.release(KeyCode::AltRight);
        keys.clear_just_pressed(KeyCode::Digit2);
        assert_eq!(layout_shortcut(&keys), None);
    }

}
