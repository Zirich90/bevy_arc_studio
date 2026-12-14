//! Right inspector (~360 px): live search + tabs for every `EditorRegistry` panel (Global Settings and Terrain Brushes come from
//! `WorldEnvironmentPlugin`); the core contributes the Objects & Spawner panel with the universal component inspector.

use std::ops::RangeInclusive;

use bevy::prelude::*;
use bevy_egui::egui;

use crate::arc_core::*;
use crate::gizmo_3d::ObjState;
use crate::lighting::NightLight;
use crate::mcp_commands::StudioCommand as Cmd;
use crate::props::{assets_dir, ObjectCategory, SceneObject, GRASS_BLADES, REED_BLADES};
use crate::editor_registry::PanelLocation;
use crate::studio::StudioState;
use crate::ui::*;
use crate::ui::i18n::{self, label, tr};
use crate::ui::icons::{self, Icon};

/// Pending (not yet released) edit of geometry-affecting WorldSpec fields — terrain regenerates once, on release.
#[derive(Resource, Default)]
pub struct InspectorDraft(pub Option<WorldSpec>);

pub struct Filter(pub String);

impl Filter {
    pub fn ok(&self, label: &str) -> bool {
        self.0.is_empty() || label.to_lowercase().contains(&self.0)
    }
}

pub fn section(ui: &mut egui::Ui, f: &Filter, title: &str, labels: &[&str], body: impl FnOnce(&mut egui::Ui)) {
    let shown = i18n::shown(title);
    if !(f.ok(title) || f.ok(shown) || labels.iter().any(|l| f.ok(l) || f.ok(i18n::shown(l)))) {
        return;
    }
    let mut h = egui::CollapsingHeader::new(egui::RichText::new(shown).color(TEAL)).default_open(true);
    if !f.0.is_empty() {
        h = h.open(Some(true));
    }
    collapsing(ui, h, body);
}

pub fn srow<N: egui::emath::Numeric>(ui: &mut egui::Ui, f: &Filter, ev: &mut Ev, label: &str, v: &mut N, range: RangeInclusive<N>) {
    let shown = i18n::shown(label);
    if f.ok(label) || f.ok(shown) {
        let decimals = if N::INTEGRAL { 0 } else { 2 };
        ev.note(&parameter(ui, shown, egui::Slider::new(v, range).max_decimals(decimals)));
    }
}

pub fn crow(ui: &mut egui::Ui, f: &Filter, ev: &mut Ev, label: &str, v: &mut bool) {
    let shown = i18n::shown(label);
    if f.ok(label) || f.ok(shown) {
        ev.note(&ui.checkbox(v, i18n::sentence_case(shown)));
    }
}

fn focus_geometry(screen: egui::Vec2) -> (f32, f32, f32) {
    if layout::spacious(screen) {
        (416., 30., 94.)
    } else {
        ((screen.x * 0.35).clamp(295., 380.), 58., if screen.y >= 680. { 106. } else { 50. })
    }
}

pub fn draw(ui: &mut egui::Ui, d: &mut UiData) {
    let frame = egui::Frame::new().fill(d.layout.panel_fill()).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::same(10));
    let screen = ui.ctx().viewport_rect();
    let roomy = layout::spacious(screen.size());
    if d.layout.active() == layout::Layout::Focus {
        let (width, inset, offset) = focus_geometry(screen.size());
        let id = egui::Id::new("focus_inspector");
        let previous = ui.ctx().data_mut(|data| {
            let key = id.with("screen");
            let old = data.get_temp::<egui::Rect>(key);
            data.insert_temp(key, screen);
            old
        });
        let x = (screen.right() - width - inset).max(12.);
        let y = ui.available_rect_before_wrap().top() + offset;
        let frame = frame.inner_margin(if roomy { 20 } else { 16 }).corner_radius(10);
        let mut window = egui::Window::new(tr("Inspector", "Инспектор")).id(id);
        // Preserve the user's right margin across resizes without locking the movable window.
        if let Some(old) = previous.filter(|old| *old != screen)
            && let Some(rect) = ui.ctx().memory(|m| m.area_rect(id)) {
            let margin = (old.right() - rect.right()).max(12.);
            window = window.current_pos(egui::pos2((screen.right() - margin - rect.width()).max(12.), rect.top().min(y)));
        }
        let mut bounds = screen.shrink(8.);
        bounds.min.y = ui.available_rect_before_wrap().top() + 4.;
        bounds.max.y = (bounds.max.y - 92.).max(bounds.min.y + 145.);
        window.constrain_to(bounds)
            .default_pos(egui::pos2(x, y))
            .title_bar(false)
            .min_width(278.)
            .default_width(width)
            .default_height((bounds.bottom() - y - 34.).clamp(180., 520.))
            .max_height((ui.available_height() * 0.75).max(100.0))
            .collapsible(false)
            .frame(frame)
            .show(ui.ctx(), |ui| inspector_content(ui, d));

    } else {
        let terrain = d.layout.context() == Some(layout::Workspace::Terrain);
        let width = d.layout.active().panel_widths(screen.size(), terrain).1;
        egui::Panel::right("inspector").exact_size(width).resizable(false).frame(frame)
            .show(ui, |ui| inspector_content(ui, d));
    }
}

fn inspector_search(ui: &mut egui::Ui, d: &mut UiData) {
    let mut q = d.studio.search.clone();
    panel_search(ui, &mut q, tr("Search parameters or objects…", "Поиск параметров или объектов…"), ui.available_width());
    if q != d.studio.search {
        d.studio.search = q;
    }
}

fn inspector_content(ui: &mut egui::Ui, d: &mut UiData) {
    if let Some(workspace) = d.layout.context() {
        smart_workspace(ui, d, workspace);
        return;
    }
    let panels = d.reg.panels(PanelLocation::RightInspector);
    use crate::ui::layout::Layout;
    let mode = d.layout.active();
    let focus = mode == Layout::Focus;
    let tabs = || panels.iter();
    let context = if focus {
        let tool_panel = d.reg.tool(&d.studio.tool).and_then(|tool| tool.panel);
        let water = d.water.picking || d.water.selected.is_some();
        d.layout.inspector_context(tool_panel.unwrap_or(if water { "global" } else { "objects" }))
    } else {
        d.layout.classic_context(&d.studio.tab)
    };
    let Some(current) = panels.iter().find(|p| p.id == context).or_else(|| tabs().next()).cloned() else {
        ui.weak(tr("No inspector panels registered.", "Панели инспектора не зарегистрированы."));
        return;
    };
    let object_view = mode == Layout::Classic && current.id == "objects" && d.sel.primary.is_some();
    if mode == Layout::Classic {
        let id = ui.id().with("classic_object_search");
        let mut search = ui.data(|data| data.get_temp::<bool>(id).unwrap_or(false)) || !d.studio.search.is_empty();
        ui.horizontal(|ui| {
            ui.set_min_height(30.);
            heading(ui, egui::RichText::new(tr("INSPECTOR", "ИНСПЕКТОР")).size(14.).color(TEAL));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                if object_view {
                    ui.menu_button("•••", |ui| {
                        for p in &panels {
                            if ui.selectable_label(current.id == p.id, label(p.title)).clicked() {
                                d.layout.show_classic_panel(p.id);
                                d.studio.tab = p.id.to_string();
                                ui.close();
                            }
                        }
                    }).response.on_hover_text(tr("Inspector panels", "Панели инспектора"));
                    if icons::button(ui, search, Icon::Search, tr("Search", "Поиск"), 22.).clicked() {
                        search = !search;
                        if !search { d.studio.search.clear(); }
                        ui.data_mut(|data| data.insert_temp(id, search));
                    }
                }
                let pinned = d.layout.pinned(layout::Panel::Inspector);
                if icons::button(ui, pinned, Icon::Pin, tr("Keep this tab when selecting objects", "Сохранять вкладку при выделении объектов"), 22.).clicked() {
                    d.layout.toggle_pin(layout::Panel::Inspector);
                }
            });
        });
        if !object_view || search { inspector_search(ui, d); }
    }
    let roomy_brush = focus && current.id == "brushes" && layout::spacious(ui.ctx().viewport_rect().size());
    if roomy_brush {
        ui.spacing_mut().item_spacing.y = 14.;
    }
    if focus {
        let id = ui.id().with("focus_search");
        let mut search = ui.data(|data| data.get_temp::<bool>(id).unwrap_or(false)) || !d.studio.search.is_empty();
        ui.horizontal(|ui| {
            let title = if current.id == "brushes" { tr("Terrain brush", "Кисть рельефа") } else { label(current.title) };
            heading_label(ui, egui::Label::new(egui::RichText::new(title.to_uppercase()).color(TEAL)).truncate(), Some(title));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Keep the full hit targets and the hover, keyboard and pinned states.
                ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                if icons::button(ui, false, Icon::Close, tr("Close inspector", "Закрыть инспектор"), 24.).clicked() {
                    d.layout.toggle(layout::Panel::Inspector);
                }
                if icons::button(ui, d.layout.pinned(layout::Panel::Inspector), Icon::Pin, tr("Pin this panel", "Закрепить панель"), 24.).clicked() {
                    d.layout.toggle_pin(layout::Panel::Inspector);
                }
                if icons::button(ui, search, Icon::Search, tr("Search", "Поиск"), 24.).clicked() {
                    search = !search;
                    if !search { d.studio.search.clear(); }
                    ui.data_mut(|data| data.insert_temp(id, search));
                }
            });
        });
        if roomy_brush {
            ui.weak(tr("Shape the terrain", "Изменить форму ландшафта"));
        }
        if search { inspector_search(ui, d); }
    } else if !object_view {
        ui.horizontal_wrapped(|ui| {
            if mode == Layout::Classic {
                ui.spacing_mut().item_spacing.x = 4.;
                ui.spacing_mut().button_padding.x = 6.;
            }
            let narrow = ui.available_width() < 320.;
            const PRIMARY: [&str; 3] = ["global", "terrain_settings", "objects"];
            for p in tabs().into_iter().filter(|p| PRIMARY.contains(&p.id)) {
                let text = match p.id {
                    "global" => tr("Global", "Общие"),
                    "terrain_settings" => tr("Terrain", "Ландшафт"),
                    _ => tr("Objects", "Объекты"),
                };
                let tab = if narrow {
                    chip(ui, current.id == p.id, text).on_hover_text(label(p.title))
                } else {
                    icon_chip(ui, current.id == p.id, icons::panel(p.id), text, label(p.title))
                };
                if tab.clicked() {
                    d.layout.show_classic_panel(p.id);
                    d.studio.tab = p.id.to_string();
                }
            }
            let more = if PRIMARY.contains(&current.id) { tr("More", "Ещё") } else { label(current.title) };
            ui.menu_button(more, |ui| {
                for p in tabs().into_iter().filter(|p| !PRIMARY.contains(&p.id)) {
                    if ui.selectable_label(current.id == p.id, label(p.title)).clicked() {
                        d.layout.show_classic_panel(p.id);
                        d.studio.tab = p.id.to_string();
                        ui.close();
                    }
                }
            });
        });
    }
    if !object_view { ui.separator(); }
    let footer = mode == Layout::Classic && current.id == "objects" && d.sel.primary.is_some()
        && d.rview.entity == d.sel.primary && ui.available_height() > 330.;
    let height = if focus { (ui.ctx().viewport_rect().height() - 320.).max(135.) } else { ui.available_height() } - if footer { 48. } else { 0. };
    egui::ScrollArea::vertical().max_height(height).id_salt(("inspector_scroll", current.id, d.sel.primary.filter(|_| current.id == "objects"))).auto_shrink([false, focus]).show(ui, |ui| {
        let f = Filter(d.studio.search.to_lowercase());
        if mode == Layout::Classic && current.id == "global" && f.0.is_empty()
            && !d.layout.pinned(layout::Panel::Inspector) && guide::empty_grid(d) {
            heading(ui, egui::RichText::new(tr("Empty grid", "Пустая сетка")));
            ui.weak(tr("Select an object to see its position, rotation and scale here.",
                "Выберите объект, чтобы увидеть здесь его положение, вращение и масштаб."));
            ui.add_space(6.);
            collapsing(ui, egui::CollapsingHeader::new(tr("World settings", "Параметры мира")), |ui| (current.render)(ui, d, &f));
        } else {
            (current.render)(ui, d, &f);
        }
    });
    if footer {
        ui.separator();
        ui.vertical_centered_justified(|ui| {
            ui.spacing_mut().interact_size.y = 36.;
            ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
            ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::new(1., BORDER);
            if let Some(crate::ui_reflect::CompAction::Add(component)) = crate::ui_reflect::add_menu(ui, &d.rview, &d.reg)
                && let Some(entity) = d.sel.primary {
                d.queue.push(Cmd::AddComponent { target: crate::operators::Target::Entity(entity), component, value: None });
            }
        });
    }
}

/// Smart Workspaces: the right panel is a task-specific composition of registry panels (not one universal tab).
fn smart_workspace(ui: &mut egui::Ui, d: &mut UiData, workspace: crate::ui::layout::Workspace) {
    use crate::editor_registry::TOOL_SELECT;
    use crate::ui::layout::Workspace;
    let (title, kind) = match workspace {
        Workspace::Scene => (tr("Object Properties", "Свойства объекта"), Icon::Objects),
        Workspace::Terrain => (tr("Terrain Parameters", "Параметры ландшафта"), Icon::Mountain),
        Workspace::World => (tr("Lighting & effects", "Освещение и эффекты"), Icon::Sun),
        Workspace::Testing => (tr("Test scene", "Тестирование сцены"), Icon::Play),
        Workspace::Rts => (tr("RTS map", "Карта RTS"), Icon::GridPlus),
        Workspace::Build => (tr("Level Builder", "Конструктор уровней"), Icon::Cube),
        Workspace::Modules => (tr("Modules", "Модули"), Icon::Gear),
    };
    if workspace == Workspace::Terrain && layout::spacious(ui.ctx().viewport_rect().size()) {
        ui.spacing_mut().item_spacing.y = 12.;
    }
    let search_id = ui.id().with("smart_search");
    ui.horizontal(|ui| {
        icons::paint(ui, kind, 16.0, TEAL);
        heading(ui, egui::RichText::new(title.to_uppercase()).color(TEAL));
        let pinned = d.layout.pinned(layout::Panel::Inspector);
        if icons::button(ui, pinned, Icon::Pin, tr("Pin inspector", "Закрепить инспектор"), 22.).clicked() {
            d.layout.toggle_pin(layout::Panel::Inspector);
        }
        let id = search_id;
        let mut search = ui.data(|data| data.get_temp::<bool>(id).unwrap_or(false)) || !d.studio.search.is_empty();
        if icons::button(ui, search, Icon::Search, tr("Search parameters", "Поиск параметров"), 22.).clicked() {
            search = !search;
            if !search { d.studio.search.clear(); }
            ui.data_mut(|data| data.insert_temp(id, search));
        }
    });
    let mut panels: Vec<_> = d.reg.panels(PanelLocation::RightInspector).into_iter().filter(|p| Workspace::for_panel(p.id) == workspace).collect();
    if !d.studio.search.is_empty() || ui.data(|data| data.get_temp::<bool>(search_id).unwrap_or(false)) {
        inspector_search(ui, d);
    }
    // The built-in terrain panel places the brush controls between generation and erosion.
    if workspace == Workspace::Terrain && panels.iter().any(|p| p.id == "terrain_settings") {
        panels.retain(|p| p.id != "brushes");
    }
    let primary = d.layout.smart_context(panels.first().map(|p| p.id));
    if workspace == Workspace::Build {
        let tool = crate::level_builder::TOOL_LEVEL_BUILDER;
        let active = d.studio.tool == tool;
        let text = if active { tr("Finish building", "Завершить строительство") } else { tr("Start building (L)", "Начать строительство (L)") };
        if icon_chip(ui, active, Icon::Grid, text, text).clicked() {
            d.reg.activate_tool(&mut d.studio, if active { TOOL_SELECT } else { tool });
        }
    }
    ui.separator();
    let f = Filter(d.studio.search.to_lowercase());
    let selected = d.sel.primary.is_some() && d.studio.gizmo_active() && !d.layout.pinned(layout::Panel::Inspector);
    egui::ScrollArea::vertical().id_salt(("smart_workspace", workspace as u8, d.sel.primary.filter(|_| selected))).auto_shrink([false, false]).show(ui, |ui| {
        if selected && matches!(workspace, Workspace::Rts | Workspace::Build) {
            selection_details(ui, d, &f);
            ui.separator();
        }
        for p in &panels {
            if p.id == "terrain_settings" {
                (p.render)(ui, d, &f);
                continue;
            }
            if selected && p.id == "objects" {
                objects_tab(ui, d, &f);
                continue;
            }
            let open = Some(p.id) == primary.as_deref() || !matches!(p.id, "node_graph" | "quillshade" | "materials" | "terrain_layers");
            collapsing(ui, egui::CollapsingHeader::new(egui::RichText::new(if p.id == "objects" { tr("Objects", "Объекты") } else { label(p.title) }).color(TEAL)).id_salt(p.id).default_open(open), |ui| (p.render)(ui, d, &f));
        }
        if workspace == Workspace::Terrain && selected {
            collapsing(ui, egui::CollapsingHeader::new(tr("Selected object", "Выбранный объект")), |ui| selection_details(ui, d, &f));
        }
        if workspace == Workspace::World {
            quality_section(ui, d, &f);
        }
        if workspace == Workspace::Testing {
            testing_panel(ui, d);
        } else if workspace == Workspace::Rts {
            if !d.modules.is_active("rts") {
                ui.label(tr("Enable the RTS module to edit a strategy map.", "Для работы с картой включите модуль RTS."));
                if ui.button(tr("Open modules", "Открыть модули")).clicked() {
                    d.layout.choose(Workspace::Modules);
                }
            } else {
                ui.separator();
                ui.label(tr("Choose a faction in the catalog, then place units and buildings on the map.", "Выберите фракцию в каталоге и размещайте юнитов и здания на карте."));
                if ui.button(tr("Show RTS catalog", "Показать каталог RTS")).clicked() {
                    d.layout.open(crate::ui::layout::Panel::Assets);
                }
            }
        } else if panels.is_empty() && workspace != Workspace::World {
            ui.weak(tr("No panels available in this workspace.", "В этом рабочем пространстве нет панелей."));
        }
    });
}

fn testing_panel(ui: &mut egui::Ui, d: &mut UiData) {
    use crate::studio::{CamStyle, StudioMode};
    ui.label(tr("Camera", "Камера"));
    ui.horizontal_wrapped(|ui| {
        for (style, name) in [(CamStyle::Orbit, tr("Orbit", "Орбитальная")), (CamStyle::Fly, tr("Fly", "Свободная"))] {
            if chip(ui, d.studio.cam_style == style, name).clicked() {
                d.queue.push(Cmd::SetCameraStyle(style));
            }
        }
    });
    ui.separator();
    ui.label(tr("Diagnostics", "Диагностика"));
    crate::ui_hud::draw(ui, d);
    ui.label(format!("{} {}   ·   {} {}", d.objs.iter().count(), tr("objects", "объектов"), d.light_count.iter().count(), tr("lights", "источников света")));
    ui.separator();
    ui.label(tr("Stop restores the scene as it was before the test.", "После остановки сцена вернётся к состоянию до запуска."));
    let play = if d.studio.mode == StudioMode::Paused { tr("Resume (F5)", "Продолжить (F5)") } else { tr("Play scene (F5)", "Запустить сцену (F5)") };
    if icon_chip(ui, false, Icon::Play, play, play).clicked() {
        d.queue.push(Cmd::SetPlayMode { mode: StudioMode::Playing });
    }
    ui.weak(tr("F6 pause · Shift+F5 stop", "F6 пауза · Shift+F5 стоп"));
    if ui.button(tr("Separate Game", "Отдельная игра")).clicked() {
        crate::game_process::toggle_panel(ui.ctx());
    }
}

fn quality_section(ui: &mut egui::Ui, d: &mut UiData, f: &Filter) {
    section(ui, f, tr("Quality", "Качество"), &["quality", "качество", "low", "medium", "high", "ultra"], |ui| {
        ui.horizontal_wrapped(|ui| {
            for (name, q) in [(tr("Low", "Низкое"), QualityPreset::Low), (tr("Medium", "Среднее"), QualityPreset::Medium), (tr("High", "Высокое"), QualityPreset::High), (tr("Ultra", "Ультра"), QualityPreset::Ultra)] {
                if chip(ui, d.spec.quality_preset == q, name).clicked() {
                    d.queue.push(Cmd::SetQuality(q));
                }
            }
        });
    });
}

/// Registered panels of the left / bottom docks (nothing is drawn while a dock has no panels).
pub fn draw_docks(ui: &mut egui::Ui, d: &mut UiData) {
    let fill = d.layout.panel_fill();
    let frame = || egui::Frame::new().fill(fill).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::same(8));
    for (loc, name) in [(PanelLocation::Left, "registry_left"), (PanelLocation::Bottom, "registry_bottom")] {
        let panels = d.reg.panels(loc);
        if panels.is_empty() {
            continue;
        }
        let f = Filter(d.studio.search.to_lowercase());
        let body = |ui: &mut egui::Ui, d: &mut UiData| {
            for p in &panels {
                collapsing(ui, egui::CollapsingHeader::new(egui::RichText::new(if p.id == "objects" { tr("Objects", "Объекты") } else { label(p.title) }).color(TEAL)).id_salt(p.id).default_open(true), |ui| (p.render)(ui, d, &f));
            }
        };
        if loc == PanelLocation::Left {
            egui::Panel::left(name).frame(frame()).show(ui, |ui| body(ui, d));
        } else {
            egui::Panel::bottom(name).frame(frame()).show(ui, |ui| body(ui, d));
        }
    }
}

// ───────────────────────────── Objects & Spawner ─────────────────────────────

pub(crate) fn spawn_point(d: &UiData) -> (f32, f32) {
    let half = d.grid.0.size * 0.5 - 4.0;
    match d.cam.single() {
        Ok(c) => {
            let p = if d.studio.cam_style == crate::studio::CamStyle::Fly { c.eye() + c.forward() * 12.0 } else { c.pivot };
            (p.x.clamp(-half, half), p.z.clamp(-half, half))
        }
        Err(_) => (0.0, 0.0),
    }
}

pub fn objects_tab(ui: &mut egui::Ui, d: &mut UiData, f: &Filter) {
    if d.sel.primary.is_some() {
        selection_details(ui, d, f);
        ui.separator();
    } else {
        ui.weak(tr("Select an object in the scene or list.", "Выберите объект на сцене или в списке."));
    }
    if d.layout.active() != layout::Layout::Smart {
        collapsing(ui, egui::CollapsingHeader::new(tr("Quick insert", "Быстрая вставка")), |ui| spawn_controls(ui, d));
    }

    if d.sel.primary.is_some() && f.0.is_empty() {
        collapsing(ui, egui::CollapsingHeader::new(tr("Scene objects", "Объекты сцены")), |ui| object_list(ui, d, f));
    } else {
        object_list(ui, d, f);
    }
}

fn object_list(ui: &mut egui::Ui, d: &mut UiData, f: &Filter) {
    let hide = d.studio.hide_scatter;
    let mut hs = hide;
    ui.horizontal_wrapped(|ui| {
        heading(ui, egui::RichText::new(tr("Scene objects", "Объекты сцены")).color(TEAL));
        ui.checkbox(&mut hs, tr("Hide grass/reeds", "Скрыть траву и камыш"));
    });
    if hs != hide {
        d.studio.hide_scatter = hs;
    }
    let mut rows: Vec<(Entity, u32, String, bool)> = d
        .objs
        .iter()
        .filter(|(_, _, so, u)| !(hide && u.is_none() && matches!(so.name.as_str(), "GrassClump" | "Reeds")) && (f.0.is_empty() || i18n::matches_name(&so.name, &f.0) || so.id.to_string().contains(&f.0)))
        .map(|(e, _, so, u)| (e, so.id, so.name.clone(), u.is_some()))
        .collect();
    rows.sort_by(|a, b| b.3.cmp(&a.3).then_with(|| if a.3 { b.1.cmp(&a.1) } else { a.2.cmp(&b.2).then(a.1.cmp(&b.1)) }));
    ui.weak(format!("{}: {}", tr("Shown", "Показано"), rows.len()));
    let row_h = ui.spacing().interact_size.y + ui.spacing().item_spacing.y;
    egui::ScrollArea::vertical().id_salt("object_list").max_height(row_h * 7.0).auto_shrink([false, true]).show_rows(ui, row_h, rows.len(), |ui, range| {
        for i in range {
            let (e, id, name, user) = &rows[i];
            let label = format!("{}  #{id}", i18n::shown(name));
            let origin = if *user { tr("Placed", "Добавлен вручную") } else { tr("Generated", "Создан автоматически") };
            if ui.add(egui::Button::selectable(d.sel.selected.contains(e), label).truncate())
                .on_hover_text(format!("{name} · {origin}")).clicked() {
                d.sel.set_one(*e);
            }
        }
    });
    ui.separator();

}

fn transform_row(ui: &mut egui::Ui, ev: &mut Ev, title: &str, values: &mut [f32; 3], speed: f64, suffix: &str, min: f32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        ui.spacing_mut().button_padding.x = 1.;
        let title_width = (ui.available_width() - 196.).clamp(55., 92.);
        let cell = ((ui.available_width() - title_width - 12.) / 3.).floor();
        ui.allocate_ui_with_layout(egui::vec2(title_width, 32.), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(title_width);
            ui.add(egui::Label::new(egui::RichText::new(title).size(13.).color(MUTED)).truncate()).on_hover_text(title);
        });
        for (x, (axis, color)) in values.iter_mut().zip([("X", AXIS_X), ("Y", AXIS_Y), ("Z", AXIS_Z)]) {
            egui::Frame::new().fill(CHROME_BG).stroke(egui::Stroke::new(1., BORDER))
                .corner_radius(5.).inner_margin(egui::Margin::symmetric(3, 2)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 1.;
                    ui.spacing_mut().interact_size.x = 1.;
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                    ui.label(egui::RichText::new(axis).monospace().size(11.5).color(color));
                    let edit = egui::DragValue::new(x).speed(speed).suffix(suffix).range(min..=f32::MAX).max_decimals(2);
                    ev.note(&ui.add_sized([(cell - 17.).max(30.), 26.], edit));
                });
        }
    });
}

/// Local mesh dimensions, before rotation. Density changes the area of this clump only.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Measure {
    Axis(usize),
    Spread,
    Density(u32),
    Uniform,
}

impl Measure {
    fn value(self, size: Vec3, scale: Vec3) -> f32 {
        let dims = size * scale.abs();
        match self {
            Self::Axis(i) => dims[i],
            Self::Spread => dims.x.max(dims.z),
            Self::Density(n) => n as f32 / (dims.x * dims.z),
            Self::Uniform => scale.abs().max_element(),
        }
    }

    fn set(self, size: Vec3, scale: &mut Vec3, value: f32) {
        let old = self.value(size, *scale);
        if !old.is_finite() || old <= 0. || !value.is_finite() || value <= 0. { return; }
        let ratio = value / old;
        let mut next = *scale;
        match self {
            Self::Axis(i) => next[i] *= ratio,
            Self::Spread | Self::Density(_) => {
                let factor = if self == Self::Spread { ratio } else { ratio.sqrt().recip() };
                next.x *= factor;
                next.z *= factor;
            }
            Self::Uniform => next *= ratio,
        }
        if next.is_finite() { *scale = next; }
    }
}

fn vegetation_measure(name: &str) -> Measure {
    match name {
        "Reeds" => Measure::Density(REED_BLADES),
        "GrassClump" => Measure::Density(GRASS_BLADES),
        _ => Measure::Spread,
    }
}

fn object_properties(
    ui: &mut egui::Ui, so: &SceneObject, size: Option<Vec3>, tile: Option<&crate::level_builder::LevelTile>,
    scale: &mut [f32; 3], ev: &mut Ev, f: &Filter,
) {
    use ObjectCategory::*;
    let title = match so.category {
        Vegetation => tr("Vegetation", "Растительность"),
        Rock => tr("Rock dimensions", "Размеры камня"),
        Model => tr("Model", "Модель"),
        Structure => tr("Structure", "Сооружение"),
        Camp => tr("Camp", "Лагерь"),
        Actor => tr("Character", "Персонаж"),
        Trigger => tr("Trigger volume", "Область триггера"),
        Level => tr("Level tile", "Элемент уровня"),
    };
    collapsing(ui, egui::CollapsingHeader::new(egui::RichText::new(title).strong())
        .id_salt(("classic_properties", so.category as u8))
        .default_open(true).open((!f.0.is_empty()).then_some(true)), |ui| {
            ui.spacing_mut().item_spacing.y = 10.;
            if let Some(t) = tile {
                ui.label(i18n::shown(t.style.label()));
                ui.label(format!("{}   {} · {} · {}", tr("Cell", "Ячейка"), t.grid_pos.x, t.grid_pos.y, t.grid_pos.z));
                return;
            }
            let dimensions = size.unwrap_or(Vec3::ONE);
            let mut row = |measure: Measure, en: &'static str, ru: &'static str, range: RangeInclusive<f32>| {
                if !(f.ok(en) || f.ok(ru) || f.ok(title)) { return; }
                let mut current = Vec3::from(*scale);
                let mut value = measure.value(dimensions, current);
                if !value.is_finite() || value <= 0. { return; }
                let density = matches!(measure, Measure::Density(_));
                let response = parameter(ui, tr(en, ru), egui::Slider::new(&mut value, range)
                    .logarithmic(density).clamping(egui::SliderClamping::Edits).fixed_decimals(2));
                ev.note(&response);
                if response.changed() {
                    measure.set(dimensions, &mut current, value);
                    *scale = current.to_array();
                }
                if density {
                    response.on_hover_text(tr("Stems per square metre of this clump’s footprint. Changes spacing, not the stem count.",
                        "Стеблей на м² площади пучка. Меняется расстояние между стеблями, их число сохраняется."));
                }
            };
            if size.is_none() {
                row(Measure::Uniform, "Size ×", "Размер ×", 0.05..=10.);
            } else if so.category == Vegetation {
                let spread = vegetation_measure(&so.name);
                match spread {
                    m @ Measure::Density(_) => row(m, "Density", "Плотность", 0.5..=100.),
                    _ => row(Measure::Spread, "Crown (m)", "Крона (м)", 0.2..=16.),
                }
                row(Measure::Axis(1), "Height (m)", "Высота (м)", 0.05..=if spread == Measure::Spread { 30. } else { 4. });
            } else {
                row(Measure::Axis(0), "Width (m)", "Ширина (м)", 0.1..=12.);
                row(Measure::Axis(1), "Height (m)", "Высота (м)", 0.1..=12.);
                row(Measure::Axis(2), "Depth (m)", "Глубина (м)", 0.1..=12.);
            }
        });
}

fn navigation_details(ui: &mut egui::Ui, footprint: Option<crate::navigation::Footprint>) {
    use crate::navigation::Footprint;
    collapsing(ui, egui::CollapsingHeader::new(tr("Physics", "Физика")), |ui| {
        ui.label(tr("Ground navigation", "Наземная навигация"));
        match footprint {
            Some(Footprint::Circle { r, .. }) => ui.label(format!("{}  {:.2} m", tr("Obstacle radius", "Радиус препятствия"), r)),
            Some(Footprint::Box { half, .. }) => ui.label(format!("{}  {:.2} × {:.2} m", tr("Obstacle", "Препятствие"), 2.*half.x, 2.*half.y)),
            None => ui.label(tr("Does not block the path", "Не перекрывает путь")),
        };
    });
}

fn selection_details(ui: &mut egui::Ui, d: &mut UiData, f: &Filter) {
    let Some(e) = d.sel.primary else { return };
    let Ok((_, mut tf, so, _)) = d.objs.get_mut(e) else { return };
    egui::Frame::new().fill(CHROME_BG).corner_radius(6.).inner_margin(egui::Margin::symmetric(10, 7)).show(ui, |ui| {
        ui.horizontal(|ui| {
            icons::paint(ui, Icon::Diamond, 12., TEXT);
            let title = format!("{} #{}", i18n::shown(&so.name), so.id);
            let width = (ui.available_width() - 42.).max(48.);
            ui.allocate_ui_with_layout(egui::vec2(width, 28.), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                heading_label(ui, egui::Label::new(egui::RichText::new(&title).strong().size(15.)).truncate(), Some(&title));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                let actions = ui.menu_button("   ", |ui| {
                    if ui.button(tr("Duplicate", "Дублировать")).clicked() {
                        d.queue.push(Cmd::Duplicate { offset: [2., 0.] });
                        ui.close();
                    }
                    if ui.button(tr("Delete", "Удалить")).clicked() {
                        d.queue.push(Cmd::DeleteSelected);
                        ui.close();
                    }
                }).response.on_hover_text(tr("Selection actions", "Действия с выделением"));
                let rect = egui::Rect::from_center_size(actions.rect.center(), egui::Vec2::splat(18.));
                icons::draw(ui.painter(), rect, Icon::Chevron, MUTED);
            });
        });
    });
    if d.sel.selected.len() > 1 {
        ui.weak(format!("{} {}", tr("Selected", "Выбрано"), d.sel.selected.len()));
    }
    let so_id = so.id;
    let before_tf = *tf;
    let mut pos = tf.translation.to_array();
    let (ry, rx, rz) = tf.rotation.to_euler(EulerRot::YXZ);
    let original_rot = [rx.to_degrees(), ry.to_degrees(), rz.to_degrees()];
    let mut rot = original_rot;
    let mut scl = tf.scale.to_array();
    let mut ev = Ev::default();
    ui.separator();
    collapsing(ui, egui::CollapsingHeader::new(egui::RichText::new(tr("Transform", "Трансформация")).strong())
        .id_salt("selection_transform").default_open(true), |ui| {
            transform_row(ui, &mut ev, tr("Position", "Позиция"), &mut pos, 0.1, "", f32::MIN);
            transform_row(ui, &mut ev, tr("Rotation", "Вращение"), &mut rot, 1., "°", f32::MIN);
            transform_row(ui, &mut ev, tr("Scale", "Масштаб"), &mut scl, 0.02, "", 0.05);
        });
    ui.separator();
    let classic = d.layout.active() == layout::Layout::Classic;
    let tile = d.tiles.get(e).ok();
    if classic {
        let size = d.bounds.get(e).ok().map(|b| Vec3::from(b.half_extents) * 2.)
            .filter(|v| v.is_finite() && v.min_element() > 0.);
        ui.push_id(e, |ui| object_properties(ui, so, size, tile, &mut scl, &mut ev, f));
        ui.separator();
    }
    let ground_y = d.grid.0.sample_height(pos[0], pos[2]);
    let drop = icon_chip(ui, false, Icon::Mountain, tr("Drop to Ground", "Опустить на землю"), tr("Snap the object to the terrain height", "Поставить объект на высоту рельефа")).clicked();
    if drop {
        pos[1] = ground_y;
        ev.changed = true;
        ev.finish = true;
    }
    if ev.changed {
        let rotation = if rot == original_rot { before_tf.rotation } else {
            Quat::from_euler(EulerRot::YXZ, rot[1].to_radians(), rot[0].to_radians(), rot[2].to_radians())
        };
        let next_tf = Transform { translation: Vec3::from(pos), rotation, scale: Vec3::from(scl) };
        let mut cur = vec![ObjState { entity: e, tf: before_tf, alive: true }];
        track_ev(&ev, &mut d.sh, if drop { "Drop to ground" } else { "Inspector edit" }, &mut cur, vec![ObjState { entity: e, tf: next_tf, alive: true }]);
        *tf = cur[0].tf;
    } else if ev.finish {
        let mut cur = vec![ObjState { entity: e, tf: before_tf, alive: true }];
        let same = cur.clone();
        track_ev(&ev, &mut d.sh, "Inspector edit", &mut cur, same);
    }

    let obstacle = classic.then(|| match tile {
        Some(t) => crate::level_builder::tile_footprint(t, d.doors.get(e).ok(), &tf, d.gset.cell_size),
        None => crate::movement::footprint_of(&tf, so),
    });
    if d.layout.active() != layout::Layout::Smart {
        collapsing(ui, egui::CollapsingHeader::new(tr("Materials", "Материалы")), |ui| crate::materials::material_controls(ui, d));
    }
    if let Some(footprint) = obstacle { navigation_details(ui, footprint); }
    let action = collapsing(ui, egui::CollapsingHeader::new(tr("Advanced", "Дополнительно"))
        .id_salt("object_components")
        .open((!f.0.is_empty()).then_some(true)),
        |ui| crate::ui_reflect::draw(ui, &mut d.rview, &mut d.redits, &d.reg, &f.0))
        .body_returned.flatten();
    match action {
        Some(crate::ui_reflect::CompAction::Add(name)) => d.queue.push(Cmd::AddComponent { target: crate::operators::Target::Id(so_id), component: name, value: None }),
        Some(crate::ui_reflect::CompAction::Remove(name)) => d.queue.push(Cmd::RemoveComponent { target: crate::operators::Target::Id(so_id), component: name }),
        None => {}
    }

    // PointLight child
    let mut stack = vec![e];
    let mut light = None;
    while let Some(n) = stack.pop() {
        if d.lights.contains(n) {
            light = Some(n);
            break;
        }
        if let Ok(ch) = d.children.get(n) {
            stack.extend(ch.iter());
        }
    }
    if let Some(le) = light {
        if let Ok((pl, nl)) = d.lights.get(le) {
            ui.separator();
            heading(ui, egui::RichText::new(tr("Point light", "Точечный источник света")).color(TEAL));
            let mut new_pl = pl.clone();
            let mut pl_changed = false;
            let c = pl.color.to_srgba();
            let mut rgb = [c.red, c.green, c.blue];
            ui.horizontal(|ui| {
                if egui::color_picker::color_edit_button_rgb(ui, &mut rgb).changed() {
                    new_pl.color = Color::srgb(rgb[0], rgb[1], rgb[2]);
                    pl_changed = true;
                }
                ui.label(tr("Color", "Цвет"));
            });
            let mut range = pl.range;
            if parameter(ui, tr("radius (range)", "радиус (дальность)"), egui::Slider::new(&mut range, 1.0..=120.0)).changed() {
                new_pl.range = range;
                pl_changed = true;
            }
            let mut src = pl.radius;
            if parameter(ui, tr("source radius", "радиус источника"), egui::Slider::new(&mut src, 0.0..=2.0)).changed() {
                new_pl.radius = src;
                pl_changed = true;
            }
            match nl {
                Some(nl) => {
                    let mut base = nl.base;
                    if parameter(ui, tr("intensity (night)", "яркость (ночь)"), egui::Slider::new(&mut base, 0.0..=400_000.0).logarithmic(true)).changed() {
                        let mut new_nl = nl.clone();
                        new_nl.base = base;
                        d.redits.0.push((le, std::any::TypeId::of::<NightLight>(), Box::new(new_nl)));
                    }
                }
                None => {
                    let mut i = pl.intensity;
                    if parameter(ui, tr("intensity", "яркость"), egui::Slider::new(&mut i, 0.0..=400_000.0).logarithmic(true)).changed() {
                        new_pl.intensity = i;
                        pl_changed = true;
                    }
                }
            }
            if pl_changed {
                d.redits.0.push((le, std::any::TypeId::of::<PointLight>(), Box::new(new_pl)));
            }
        }
    }
}

#[allow(dead_code)]
fn _keep(_: &StudioState) {}

fn spawn_controls(ui: &mut egui::Ui, d: &mut UiData) {
    heading(ui, egui::RichText::new(tr("Insert at camera target", "Вставить в точку обзора")).color(TEAL));
    let (sx, sz) = spawn_point(d);
    for cat in d.reg.spawner_categories() {
        if cat != d.reg.spawner_items()[0].category {
            heading(ui, egui::RichText::new(label(cat)).color(TEAL));
        }
        let items: Vec<_> = d.reg.spawner_items().into_iter().filter(|i| i.category == cat).cloned().collect();
        ui.horizontal_wrapped(|ui| {
            for it in items {
                if chip(ui, false, &format!("+ {}", label(it.label))).clicked() {
                    (it.spawn)(&mut d.queue, sx, sz);
                }
            }
        });
    }
    ui.horizontal(|ui| {
        let mut name = d.studio.glb_name.clone();
        ui.add(egui::TextEdit::singleline(&mut name).hint_text(tr("model.glb in assets/models/", "model.glb в assets/models/")).desired_width(190.0));
        if name != d.studio.glb_name {
            d.studio.glb_name = name.clone();
        }
        if chip(ui, false, tr("Import .glb", "Импорт .glb")).clicked() && !name.trim().is_empty() {
            let mut file = name.trim().to_string();
            if !file.to_lowercase().ends_with(".glb") && !file.to_lowercase().ends_with(".gltf") {
                file.push_str(".glb");
            }
            d.queue.push(Cmd::SpawnObject { kind: format!("model:{file}"), x: sx, z: sz, yaw: 0.0 });
        }
    });
    let avail: Vec<String> = std::fs::read_dir(assets_dir().join("models")).map(|rd| rd.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| n.to_lowercase().ends_with(".glb") || n.to_lowercase().ends_with(".gltf")).collect()).unwrap_or_default();
    if avail.is_empty() {
        ui.weak(tr("assets/models/ is empty - drop .glb files there", "assets/models/ пуста - положите туда .glb файлы"));
    } else {
        ui.horizontal_wrapped(|ui| {
            for a in &avail {
                if ui.small_button(a).clicked() {
                    d.queue.push(Cmd::SpawnObject { kind: format!("model:{a}"), x: sx, z: sz, yaw: 0.0 });
                }
            }
        });
    }
    ui.separator();
}

#[cfg(test)]
mod panel_tests {
    use super::*;

    #[test]
    fn local_density_preserves_height_signs_and_aspect_ratio() {
        let size = Vec3::new(2., 1.8, 0.5);
        for (name, count) in [("Reeds", 10.), ("GrassClump", 16.)] {
            let metric = vegetation_measure(name);
            let mut scale = Vec3::new(-2., 1., 0.5);
            assert_eq!(metric.value(size, scale), count);
            metric.set(size, &mut scale, count * 4.);
            assert_eq!(scale, Vec3::new(-1., 1., 0.25));
            Measure::Axis(1).set(size, &mut scale, 3.6);
            assert_eq!(scale.y, 2.);
            assert_eq!(metric.value(size, scale), count * 4.);
        }
    }

    #[test]
    fn tree_crown_and_rock_width_change_only_requested_axes() {
        let mut scale = Vec3::ONE;
        let size = Vec3::new(2., 7., 3.);
        let crown = vegetation_measure("PineTree");
        assert_eq!(crown, Measure::Spread);
        crown.set(size, &mut scale, 6.);
        assert_eq!(scale, Vec3::new(2., 1., 2.));
        Measure::Axis(0).set(size, &mut scale, 8.);
        assert_eq!(scale, Vec3::new(4., 1., 2.));
        Measure::Density(10).set(Vec3::ZERO, &mut scale, 1.);
        Measure::Uniform.set(size, &mut scale, f32::NAN);
        assert_eq!(scale, Vec3::new(4., 1., 2.));
    }

    #[test]
    fn focus_inspector_tracks_reference_insets_and_keeps_compact_fallback() {
        let (width, inset, offset) = focus_geometry(egui::vec2(1600., 900.));
        assert_eq!((1600. - width - inset, 62. + offset, width), (1154., 156., 416.));
        assert_eq!(focus_geometry(egui::vec2(1280., 720.)), (380., 58., 106.));
        assert_eq!(focus_geometry(egui::vec2(800., 600.)), (295., 58., 50.));
    }

    #[test]
    fn transform_cells_fit_selected_objects_without_editing_on_draw() {
        let ctx = egui::Context::default();
        for width in [248., 288., 290., 310., 340.] {
            let mut values = [-33.1, 6.15, -29.44];
            let before = values;
            let mut ev = Ev::default();
            let mut used = 0.;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.set_width(width);
                transform_row(ui, &mut ev, "Положение", &mut values, 0.1, "", f32::MIN);
                used = ui.min_rect().width();
            });
            output.textures_delta.clear();
            assert!(used <= width + 1., "{used} > {width}");
            let axes: Vec<_> = output.shapes.iter().filter_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if matches!(t.galley.text(), "X" | "Y" | "Z") => Some(t.galley.text()),
                _ => None,
            }).collect();
            assert_eq!(axes, ["X", "Y", "Z"]);
            assert_eq!(values, before);
            assert!(!ev.changed && !ev.finish);
            output.drop_without_applying_deltas();
        }
    }
}
