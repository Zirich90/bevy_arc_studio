//! Studio GUI shell: one egui pass in `EguiPrimaryContextPass` drawing toolbar, inspector and HUD, plus shared widgets.

use bevy::diagnostic::DiagnosticsStore;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};

use crate::arc_core::*;
use crate::camera::EditorCamera;
use crate::gizmo_3d::{GizmoState, SceneHistory};
use crate::lighting::NightLight;
use crate::mcp_commands::StudioCommandQueue;
use crate::props::{ModelLibrary, SceneObject, UserProp};
use crate::selection::{Deleted, EditorSelection};
use crate::studio::*;
use crate::terrain_brush::BrushState;
use crate::terrain_render::TerrainGrid;
use crate::{ui_assets, ui_hud, ui_inspector, ui_outliner, ui_toolbar};

pub const EMERALD: egui::Color32 = egui::Color32::from_rgb(52, 211, 120);
pub const AMBER: egui::Color32 = egui::Color32::from_rgb(245, 176, 40);
/// Sampled from the 1600×900 Classic reference. Bright teal is reserved for small accents.
pub const TEAL: egui::Color32 = egui::Color32::from_rgb(20, 199, 179);
pub const CHROME_BG: egui::Color32 = egui::Color32::from_rgb(23, 29, 33);
pub const PANEL_BG: egui::Color32 = egui::Color32::from_rgb(34, 42, 46);
pub const BORDER: egui::Color32 = egui::Color32::from_rgb(56, 70, 75);
const FIELD: egui::Color32 = egui::Color32::from_rgb(23, 31, 35);
const BUTTON: egui::Color32 = egui::Color32::from_rgb(48, 59, 64);
const SELECTED: egui::Color32 = egui::Color32::from_rgb(23, 110, 101);
pub(crate) const ON_SELECTED: egui::Color32 = egui::Color32::WHITE;
const RADIUS: u8 = 5;
pub const TEXT: egui::Color32 = egui::Color32::from_rgb(230, 236, 235);
pub const MUTED: egui::Color32 = egui::Color32::from_rgb(168, 179, 177);
pub const AXIS_X: egui::Color32 = egui::Color32::from_rgb(232, 106, 106);
pub const AXIS_Y: egui::Color32 = egui::Color32::from_rgb(126, 205, 126);
pub const AXIS_Z: egui::Color32 = egui::Color32::from_rgb(108, 158, 235);

pub(crate) mod layout;
mod launcher;
pub(crate) mod files;
pub(crate) mod dialogs;
pub(crate) mod guide;
pub(crate) mod i18n;
pub use i18n::tr as translate;
pub(crate) mod icons;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<files::Browser>()
            .init_resource::<guide::Guide>()
            .init_resource::<crate::recovery::Recovery>()
            .add_systems(Startup, crate::recovery::prompt)
            .add_systems(PostUpdate, crate::recovery::autosave.after(crate::scene_file::track_changes))
            .init_resource::<crate::projects::Projects>()
            .add_systems(PreUpdate, crate::projects::start)
            .init_resource::<layout::LayoutState>().init_resource::<ui_inspector::InspectorDraft>().add_systems(EguiPrimaryContextPass, studio_ui_system);
    }
}

#[derive(SystemParam)]
pub struct UiData<'w, 's> {
    pub(crate) browser: ResMut<'w, files::Browser>,
    pub(crate) guide: ResMut<'w, guide::Guide>,
    pub(crate) recovery: ResMut<'w, crate::recovery::Recovery>,
    pub(crate) projects: ResMut<'w, crate::projects::Projects>,
    pub(crate) layout: ResMut<'w, layout::LayoutState>,
    pub graph: Res<'w, crate::arc_core::StudioGraph>,
    pub spec: ResMut<'w, WorldSpec>,
    pub wh: ResMut<'w, UndoHistory<WorldSpec>>,
    pub sh: ResMut<'w, SceneHistory>,
    pub studio: ResMut<'w, StudioState>,
    pub brush: ResMut<'w, BrushState>,
    pub queue: ResMut<'w, StudioCommandQueue>,
    pub sel: ResMut<'w, EditorSelection>,
    pub gz: ResMut<'w, GizmoState>,
    pub draft: ResMut<'w, ui_inspector::InspectorDraft>,
    pub rview: ResMut<'w, crate::ui_reflect::ReflectView>,
    pub redits: ResMut<'w, crate::ui_reflect::ReflectEdits>,
    pub reg: Res<'w, crate::editor_registry::EditorRegistry>,
    pub modules: Res<'w, crate::modules::ModuleRegistry>,
    pub prefab_roots: Query<'w, 's, (&'static crate::prefabs::PrefabInstance, Option<&'static crate::prefab_variants::PrefabOverrides>)>,
    pub matlib: Res<'w, crate::materials::MaterialLibrary>,
    pub thumbs: ResMut<'w, crate::thumbnails::Thumbnails>,
    pub gset: ResMut<'w, crate::level_builder::GridSettings>,
    pub water: ResMut<'w, crate::water::WaterBodies>,
    pub terrain_surfaces: Res<'w, crate::terrain_surfaces::TerrainSurfaces>,
    pub lbs: ResMut<'w, crate::level_builder::LevelBuilderState>,
    pub order: Res<'w, UndoOrder>,
    pub th: Res<'w, TerrainHistory>,
    pub grid: Res<'w, TerrainGrid>,
    pub lib: Res<'w, ModelLibrary>,
    pub diag: Res<'w, DiagnosticsStore>,
    pub cam: Query<'w, 's, &'static EditorCamera>,
    pub doors: Query<'w, 's, &'static crate::level_builder::Door>,
    pub bounds: Query<'w, 's, &'static bevy::camera::primitives::Aabb>,
    pub objs: Query<'w, 's, (Entity, &'static mut Transform, &'static SceneObject, Option<&'static UserProp>), Without<Deleted>>,
    pub assets: ResMut<'w, crate::ui_assets::AssetBrowserState>,
    pub tiles: Query<'w, 's, &'static crate::level_builder::LevelTile>,
    pub children: Query<'w, 's, &'static Children>,
    pub parents: Query<'w, 's, &'static ChildOf>,
    pub lights: Query<'w, 's, (&'static mut PointLight, Option<&'static mut NightLight>)>,
    pub light_count: Query<'w, 's, (), Or<(With<PointLight>, With<DirectionalLight>)>>,
}

/// Panel/window background at the user's opacity percent (0 = transparent, 100 = opaque PANEL_BG).
pub(crate) fn panel_fill(opacity_pct: u8) -> egui::Color32 {
    tinted(PANEL_BG, opacity_pct)
}

/// Focus dock/rail background at the user's opacity percent (opaque base CHROME_BG).
pub(crate) fn chrome_fill(opacity_pct: u8) -> egui::Color32 {
    tinted(CHROME_BG, opacity_pct)
}

fn tinted(base: egui::Color32, opacity_pct: u8) -> egui::Color32 {
    let alpha = (f32::from(opacity_pct) * 2.55).round() as u8;
    let [r, g, b, _] = base.to_array();
    egui::Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

pub(crate) fn apply_style(ctx: &egui::Context, opacity: u8) {
    let fill = panel_fill(opacity);
    ctx.global_style_mut(|s| {
        s.visuals = egui::Visuals::dark();
        s.visuals.override_text_color = Some(TEXT);
        s.visuals.weak_text_color = Some(MUTED);
        for (style, size) in [(egui::TextStyle::Body, 14.), (egui::TextStyle::Button, 14.),
            (egui::TextStyle::Small, 12.5), (egui::TextStyle::Heading, 19.)] {
            s.text_styles.insert(style, egui::FontId::proportional(size));
        }
        s.visuals.extreme_bg_color = FIELD;
        s.visuals.faint_bg_color = fill;
        s.visuals.panel_fill = fill;
        s.visuals.window_fill = fill;
        s.visuals.selection.bg_fill = SELECTED;
        s.visuals.selection.stroke = egui::Stroke::new(1.0, ON_SELECTED);
        s.visuals.window_stroke = egui::Stroke::new(1.0, BORDER);
        let widgets = &mut s.visuals.widgets;
        widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, BORDER);
        for (state, fill, ink) in [
            (&mut widgets.inactive, BUTTON, TEXT),
            (&mut widgets.hovered, egui::Color32::from_rgb(62, 78, 84), ON_SELECTED),
            (&mut widgets.active, egui::Color32::from_rgb(32, 83, 80), ON_SELECTED),
            (&mut widgets.open, SELECTED, ON_SELECTED),
        ] {
            state.corner_radius = egui::CornerRadius::same(RADIUS);
            state.weak_bg_fill = fill;
            state.bg_fill = fill;
            state.fg_stroke.color = ink;
        }
        s.visuals.slider_trailing_fill = true;
        s.visuals.handle_shape = egui::style::HandleShape::Circle;
        s.spacing.item_spacing = egui::vec2(7.0, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 5.0);
        s.spacing.interact_size.y = 22.0;
        s.spacing.slider_width = 140.0;
        s.spacing.slider_rail_height = 5.0;
    });
}

/// egui 0.36 ships no bold face (`RichText::strong()` only brightens the colour), so headings draw a
/// second copy of their own glyphs shifted right by this many points.
pub(crate) const EMBOLDEN: f32 = 0.7;

fn shape_cursor(ui: &egui::Ui) -> egui::layers::ShapeIdx {
    let layer = ui.layer_id();
    ui.ctx().graphics_mut(|g| g.entry(layer).next_idx())
}

/// Repeat every text shape emitted since `start` (optionally only the ones inside `within`), shifted
/// right by `EMBOLDEN`. Layout, hit boxes and clipping stay exactly as the widget produced them.
fn embolden_since(ui: &egui::Ui, start: egui::layers::ShapeIdx, within: Option<egui::Rect>) {
    let layer = ui.layer_id();
    let copies: Vec<(egui::Rect, egui::Shape)> = ui.ctx().graphics_mut(|g| {
        let list = g.entry(layer);
        (start.0..list.next_idx().0)
            .filter_map(|i| {
                let mut copy = None;
                list.mutate_shape(egui::layers::ShapeIdx(i), |clipped| {
                    if let egui::Shape::Text(text) = &clipped.shape {
                        let bounds = egui::Rect::from_min_size(text.pos, text.galley.size());
                        if within.is_none_or(|rect| rect.contains(bounds.center())) {
                            copy = Some((clipped.clip_rect, clipped.shape.clone()));
                        }
                    }
                });
                copy
            })
            .collect()
    });
    if copies.is_empty() {
        return;
    }
    ui.ctx().graphics_mut(|g| {
        let list = g.entry(layer);
        for (clip_rect, mut shape) in copies {
            shape.translate(egui::vec2(EMBOLDEN, 0.0));
            list.add(clip_rect, shape);
        }
    });
}

/// Label with the heavier heading face; `hover` keeps the untruncated title reachable.
pub(crate) fn heading_label(ui: &mut egui::Ui, label: egui::Label, hover: Option<&str>) -> egui::Response {
    let start = shape_cursor(ui);
    let response = ui.add(label);
    embolden_since(ui, start, None);
    match hover {
        Some(text) => response.on_hover_text(text),
        None => response,
    }
}

pub(crate) fn heading(ui: &mut egui::Ui, text: impl Into<egui::RichText>) -> egui::Response {
    heading_label(ui, egui::Label::new(text.into()), None)
}

/// `CollapsingHeader` whose title gets the same heavier face; the body stays untouched.
pub(crate) fn collapsing<R>(ui: &mut egui::Ui, header: egui::CollapsingHeader, body: impl FnOnce(&mut egui::Ui) -> R) -> egui::CollapsingResponse<R> {
    let start = shape_cursor(ui);
    let response = header.show(ui, body);
    embolden_since(ui, start, Some(response.header_response.rect));
    response
}

/// The catalog places its search box in a right-to-left toolbar. Text always runs left to right.
pub(crate) fn panel_search(ui: &mut egui::Ui, query: &mut String, hint: &str, width: f32) -> egui::Response {
    let size = egui::vec2(width.max(90.), 34.);
    ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_size(size);
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 6., FIELD);
        ui.add_space(9.);
        icons::paint(ui, icons::Icon::Search, 14., MUTED);
        let mut edit = ui.add(egui::TextEdit::singleline(query).frame(egui::Frame::NONE).hint_text(hint)
            .desired_width((ui.available_width() - 32.).max(24.)));
        if edit.has_focus() {
            ui.painter().rect_stroke(rect, 6., egui::Stroke::new(1., TEAL), egui::StrokeKind::Inside);
        }
        if !query.is_empty() && icons::button(ui, false, icons::Icon::Close, i18n::tr("Clear search", "Очистить поиск"), 18.).clicked() {
            query.clear();
            edit.mark_changed();
            edit.request_focus();
        }
        edit
    }).inner
}

pub(crate) fn parameter_label(ui: &mut egui::Ui, name: &str) {
    let width = (ui.available_width() - 174.).clamp(86., 110.);
    let shown = i18n::sentence_case(name);
    ui.allocate_ui_with_layout(egui::vec2(width, 26.), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(width);
        ui.add(egui::Label::new(egui::RichText::new(&shown).size(13.)).truncate()).on_hover_text(&shown);
    });
    ui.visuals_mut().widgets.inactive.weak_bg_fill = FIELD;
}

/// Preserve egui's native value mapping (including logarithmic scales), hit box and editor.
/// Restyle only the circular handle emitted by this widget, never neighbouring controls.
pub(crate) fn studio_slider(ui: &mut egui::Ui, slider: egui::Slider<'_>) -> egui::Response {
    let layer = ui.layer_id();
    let start = ui.ctx().graphics_mut(|g| g.entry(layer).next_idx());
    let response = ui.add(slider.handle_shape(egui::style::HandleShape::Circle));
    let active = response.hovered() || response.has_focus() || response.dragged();
    let opacity = ui.opacity();
    ui.ctx().graphics_mut(|g| {
        let list = g.entry(layer);
        for i in start.0..list.next_idx().0 {
            list.mutate_shape(egui::layers::ShapeIdx(i), |shape| {
                if let egui::Shape::Circle(knob) = &mut shape.shape {
                    knob.radius = if active { 6. } else { 5. };
                    knob.fill = TEXT.gamma_multiply(opacity);
                    knob.stroke = egui::Stroke::new(2., TEAL.gamma_multiply(opacity));
                }
            });
        }
    });
    response
}

pub(crate) fn parameter(ui: &mut egui::Ui, name: &str, slider: egui::Slider<'_>) -> egui::Response {
    ui.horizontal(|ui| {
        parameter_label(ui, name);
        let spacing = ui.spacing_mut();
        spacing.interact_size.x = 60.;
        spacing.button_padding.x = 5.;
        ui.spacing_mut().slider_width = (ui.available_width() - 60. - ui.spacing().item_spacing.x).max(44.);
        studio_slider(ui, slider)
    }).inner
}

/// Keep icon-only and labelled controls in sync, including keyboard focus.
fn button_surface(ui: &egui::Ui, rect: egui::Rect, response: &egui::Response, on: bool) -> egui::Color32 {
    let visuals = ui.style().interact(response);
    let (fill, ink) = if on { (SELECTED, ON_SELECTED) } else { (visuals.weak_bg_fill, visuals.fg_stroke.color) };
    ui.painter().rect_filled(rect, RADIUS, fill);
    if response.has_focus() || response.hovered() {
        let edge = if response.has_focus() { TEAL } else { MUTED };
        ui.painter().rect_stroke(rect, RADIUS, egui::Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    }
    ink
}

pub(crate) fn icon_chip(ui: &mut egui::Ui, on: bool, kind: icons::Icon, label: &str, tooltip: &str) -> egui::Response {
    let compact = ui.ctx().viewport_rect().width() < 1450. || ui.max_rect().width() < 480.;
    let (pad, side, height) = if compact { (7., 15., 28.) } else { (10., 16., 32.) };
    let font = if compact { egui::FontId::proportional(13.) } else { egui::TextStyle::Button.resolve(ui.style()) };
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, egui::Color32::PLACEHOLDER);
    let offset = pad + side + 6.;
    let size = egui::vec2(offset + galley.size().x + pad, height);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let color = button_surface(ui, rect, &response, on);
    let center = egui::pos2(rect.left() + pad + side / 2., rect.center().y);
    icons::draw(ui.painter(), egui::Rect::from_center_size(center, egui::Vec2::splat(side)), kind, color);
    let pos = egui::pos2(rect.left() + offset, rect.center().y - galley.size().y / 2.);
    ui.painter().galley(pos, galley, color);
    response.on_hover_text(tooltip)
}

fn asset_dock(ui: &mut egui::Ui, d: &mut UiData) {
    if d.layout.visible(layout::Panel::Assets) {
        ui_assets::draw(ui, d);
    } else if d.layout.active() != layout::Layout::Focus {
        ui_assets::collapsed_strip(ui, d);
    }
}

pub fn studio_ui_system(mut contexts: EguiContexts, mut d: UiData, mut outliner: Local<ui_outliner::OutlinerState>, mut tree_cache: Local<ui_outliner::Tree>, tree_objects: ui_outliner::TreeQuery, mut styled: Local<Option<u8>>, keys: Res<ButtonInput<KeyCode>>) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let opacity = d.layout.panel_opacity();
    if *styled != Some(opacity) {
        apply_style(ctx, opacity);
        *styled = Some(opacity);
    }
    if !ctx.input(|input| input.pointer.any_down() || input.pointer.any_released()) {
        let old = d.layout.context();
        d.layout.apply_pending();
        if old != d.layout.context() {
            d.assets.placing = None;
            d.water.picking = false;
            d.studio.search.clear();
            d.reg.activate_tool(&mut d.studio, crate::editor_registry::TOOL_SELECT);
            d.thumbs.clear_waiting();
        } else if old.is_some() && !d.studio.mode.in_session() {
            // A tool hotkey (B/L) should expose its settings, without arming tools on tab clicks.
            let panel = match d.studio.tool.as_str() {
                crate::world_environment::TOOL_TERRAIN_BRUSH => Some("brushes"),
                crate::level_builder::TOOL_LEVEL_BUILDER => Some("level_builder"),
                _ => None,
            };
            if let Some(id) = panel.filter(|id| Some(layout::Workspace::for_panel(id)) != old) {
                d.layout.show_smart_panel(id);
                d.layout.apply_pending();
                d.assets.placing = None;
                d.water.picking = false;
                d.studio.search.clear();
            }
        }
        d.assets.set_context(d.layout.context());
    }
    if d.projects.visible && !d.studio.mode.in_session() {
        ctx.data_mut(|data| data.insert_temp(egui::Id::new("studio_viewport"), egui::Rect::NOTHING));
        if d.studio.file.dialog == crate::scene_file::Dialog::None {
            launcher::draw(ctx, &mut d, &keys);
        } else {
            ui_toolbar::file_dialog(ctx, &mut d, &keys);
        }
        d.layout.save_if_dirty(ctx);
        return;
    }
    if d.layout.follow_selection(d.sel.primary, d.studio.gizmo_active() && !d.water.picking) {
        if d.layout.active() == layout::Layout::Classic {
            d.studio.tab = "objects".into();
        }
        d.studio.search.clear();
    }
    let play = d.studio.mode == StudioMode::Playing;
    let mut ui = egui::Ui::new(ctx.clone(), "viewport".into(), egui::UiBuilder::new().layer_id(egui::LayerId::background()).max_rect(ctx.viewport_rect()));
    let top = ui_toolbar::draw(&mut ui, &mut d);
    if d.layout.active() != layout::Layout::Focus || d.studio.show_stats {
        ui_hud::status_bar(&mut ui, &d);
    }
    if !play {
        d.layout.follow_brush(!d.studio.mode.in_session() && d.studio.tool == crate::world_environment::TOOL_TERRAIN_BRUSH);
        let width = ctx.viewport_rect().width();
        let full_dock = width < 1390.;
        if full_dock { asset_dock(&mut ui, &mut d); }
        let (inspector, tree) = d.layout.side_panels(width);
        if inspector { ui_inspector::draw(&mut ui, &mut d); }
        if tree { ui_outliner::draw(&mut ui, &mut d, &mut outliner, &mut tree_cache, &tree_objects); }
        if !full_dock { asset_dock(&mut ui, &mut d); }
        ui_inspector::draw_docks(&mut ui, &mut d);
        if d.layout.active() != layout::Layout::Focus && !d.studio.mode.in_session() {
            ui_toolbar::viewport_tools(&mut ui, &mut d);
        }
        if d.layout.active() == layout::Layout::Focus && !d.studio.mode.in_session() {
            layout::focus_dock(&mut ui, &mut d);
        }
        ui_hud::viewport_chips(&mut ui, &mut d);
    }
    // Panels use a manually constructed root Ui; egui's run_ui viewport bookkeeping does not see them.
    ctx.data_mut(|data| data.insert_temp(egui::Id::new("studio_viewport"), ui.available_rect_before_wrap()));
    if (d.studio.toolbar_h - top).abs() > 0.5 {
        d.studio.toolbar_h = top;
    }
    if d.studio.file.dialog == crate::scene_file::Dialog::None {
        layout::palette(ctx, &mut d, &keys);
        if !d.studio.mode.in_session() && !d.layout.palette_open() {
            guide::draw(ctx, ui.available_rect_before_wrap(), &mut d, &keys);
        }
    }
    ui_toolbar::file_dialog(ctx, &mut d, &keys);
    d.layout.save_if_dirty(ctx);
}

pub(crate) fn pointer_over_ui(ctx: &egui::Context) -> bool {
    ctx.egui_is_using_pointer() || ctx.is_pointer_over_egui() || ctx.data(|data| data.get_temp::<egui::Rect>(egui::Id::new("studio_viewport")))
        .is_some_and(|rect| ctx.pointer_latest_pos().is_some_and(|pos| !rect.contains(pos)))
}

#[cfg(test)]
mod design_tests {
    use super::*;

    #[test]
    fn panel_search_keeps_clear_on_the_right_and_preserves_width_in_both_layouts() {
        for rtl in [false, true] {
            let ctx = egui::Context::default();
            apply_style(&ctx, 100);
            let mut query = "reed".to_owned();
            let mut changed = false;
            let pos = egui::pos2(if rtl { 285. } else { 181. }, 17.);
            for event in [None, Some(true), Some(false)] {
                let mut events = vec![egui::Event::PointerMoved(pos)];
                if let Some(pressed) = event {
                    events.push(egui::Event::PointerButton {
                        pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE,
                    });
                }
                let mut width = 0.;
                ctx.run_ui(egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300., 40.))),
                    events, ..Default::default()
                }, |ui| {
                    let layout = if rtl { egui::Layout::right_to_left(egui::Align::Min) }
                        else { egui::Layout::left_to_right(egui::Align::Min) };
                    ui.with_layout(layout, |ui| {
                        changed |= panel_search(ui, &mut query, "Search", 196.).changed();
                        width = ui.min_rect().width();
                    });
                }).drop_without_applying_deltas();
                assert!((width - 196.).abs() < 1., "{width}");
            }
            assert_eq!(query, "", "rtl={rtl}");
            assert!(changed, "clearing must also reset the palette selection");
        }
    }

    #[test]
    fn parameter_rows_align_with_long_labels_and_keep_native_formatters() {
        let ctx = egui::Context::default();
        apply_style(&ctx, 100);
        for width in [236., 310., 360.] {
            let (mut time, mut fog, mut resolution) = (12.5_f32, 0.015_f32, 289_u32);
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.set_width(width);
                parameter(ui, "Time", egui::Slider::new(&mut time, 0.0..=24.0).custom_formatter(|v, _| hhmm(v as f32)));
                parameter(ui, "Очень длинная подпись плотности тумана", egui::Slider::new(&mut fog, 0.0..=0.03).fixed_decimals(4));
                parameter(ui, "Resolution", egui::Slider::new(&mut resolution, 65..=513));
                assert!(ui.min_rect().width() <= width + 1.);
            });
            out.textures_delta.clear();
            let mut labels = Vec::new();
            let mut fields = Vec::new();
            for shape in &out.shapes {
                if let egui::Shape::Text(t) = &shape.shape {
                    labels.push(t.galley.text());
                }
                if let egui::Shape::Rect(r) = &shape.shape {
                    if r.fill == FIELD && r.rect.width() >= 59. { fields.push(r.rect.left()); }
                }
            }
            for expected in ["12:30", "0.0150", "289"] {
                assert!(labels.contains(&expected), "{labels:?}");
            }
            assert_eq!(fields.len(), 3);
            assert!(fields.iter().all(|x| (*x - fields[0]).abs() < 1.));
            out.drop_without_applying_deltas();
        }
    }

    #[test]
    fn logarithmic_light_slider_keeps_native_mapping_and_does_not_restyle_icons() {
        let ctx = egui::Context::default();
        apply_style(&ctx, 100);
        let mut intensity = 100_f32;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.painter().circle_filled(egui::pos2(10., 10.), 9., AMBER);
            for log in [false, true] {
                studio_slider(ui, egui::Slider::new(&mut intensity, 0.0..=400_000.0).logarithmic(log).show_value(false));
            }
        });
        out.textures_delta.clear();
        let circles: Vec<_> = out.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Circle(c) => Some(c),
            _ => None,
        }).collect();
        assert_eq!(circles.len(), 3);
        assert_eq!((circles[0].radius, circles[0].fill), (9., AMBER));
        assert!(circles[2].center.x > circles[1].center.x + 30.);
        assert!(circles[1..].iter().all(|c| c.radius == 5. && c.stroke.color == TEAL));
        assert_eq!(intensity, 100.);
        out.drop_without_applying_deltas();
    }

    #[test]
    fn headings_repeat_their_glyphs_without_changing_layout() {
        let ctx = egui::Context::default();
        apply_style(&ctx, 100);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let plain = ui.add(egui::Label::new(egui::RichText::new("INSPECTOR").color(TEAL)));
            let bold = heading(ui, egui::RichText::new("INSPECTOR").color(TEAL));
            assert_eq!(plain.rect.size(), bold.rect.size());
            let header = collapsing(ui, egui::CollapsingHeader::new(egui::RichText::new("Transform").color(TEAL)).default_open(true), |ui| {
                ui.label("body");
            });
            assert!(header.header_response.rect.height() > 0.);
        });
        out.textures_delta.clear();
        let texts: Vec<_> = out.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t),
            _ => None,
        }).collect();
        // plain label, heading, heading copy, collapsing title, body label, title copy
        assert_eq!(texts.len(), 6, "{:?}", texts.iter().map(|t| t.galley.text()).collect::<Vec<_>>());
        assert_eq!(texts[1].galley.text(), "INSPECTOR");
        assert!((texts[2].pos.x - texts[1].pos.x - EMBOLDEN).abs() < 0.01);
        assert_eq!(texts[2].pos.y, texts[1].pos.y);
        assert!(texts.iter().any(|t| t.galley.text() == "body"));
        let titles: Vec<_> = texts.iter().filter(|t| t.galley.text() == "Transform").collect();
        assert_eq!(titles.len(), 2);
        assert!((titles[1].pos.x - titles[0].pos.x - EMBOLDEN).abs() < 0.01);
        assert_eq!(titles[1].pos.y, titles[0].pos.y);
        out.drop_without_applying_deltas();
    }

    #[test]
    fn parameter_labels_share_one_case_and_keep_their_search_keys() {
        let ctx = egui::Context::default();
        apply_style(&ctx, 100);
        let mut value = 1.0_f32;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            parameter(ui, "seed", egui::Slider::new(&mut value, 0.0..=2.0));
            parameter(ui, "Brush Radius (m)", egui::Slider::new(&mut value, 0.0..=2.0));
        });
        out.textures_delta.clear();
        let labels: Vec<_> = out.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
            _ => None,
        }).collect();
        assert!(labels.iter().any(|l| l == "Seed"), "{labels:?}");
        assert!(labels.iter().any(|l| l == "Brush Radius (m)"), "{labels:?}");
        out.drop_without_applying_deltas();
    }

    #[test]
    fn concept_palette_preserves_panel_opacity_and_type_hierarchy() {
        let ctx = egui::Context::default();
        for opacity in [100, 60, 100] {
            apply_style(&ctx, opacity);
            let s = ctx.global_style();
            assert_eq!(s.visuals.panel_fill, panel_fill(opacity));
            assert_eq!(s.visuals.window_fill, panel_fill(opacity));
            assert_eq!(s.visuals.selection.bg_fill, egui::Color32::from_rgb(23, 110, 101));
            assert_eq!(s.visuals.widgets.inactive.weak_bg_fill, BUTTON);
            assert_eq!(s.visuals.extreme_bg_color, FIELD);
            assert!(s.text_styles[&egui::TextStyle::Small].size < s.text_styles[&egui::TextStyle::Body].size);
            assert!(s.text_styles[&egui::TextStyle::Body].size < s.text_styles[&egui::TextStyle::Heading].size);
        }
        assert_eq!(panel_fill(100).to_array(), [34, 42, 46, 255]);
        assert_eq!(chrome_fill(100).to_array(), [23, 29, 33, 255]);
        assert_eq!(panel_fill(60).a(), 153);
    }

    #[test]
    fn text_and_controls_have_readable_contrast() {
        fn luminance(c: egui::Color32) -> f32 {
            let [r, g, b, _] = egui::Rgba::from(c).to_array();
            0.2126 * r + 0.7152 * g + 0.0722 * b
        }
        for (ink, bg) in [(TEXT, BUTTON), (MUTED, PANEL_BG), (TEAL, PANEL_BG),
            (ON_SELECTED, SELECTED), (TEXT, SELECTED), (TEXT, FIELD)] {
            assert!((luminance(ink) + 0.05) / (luminance(bg) + 0.05) >= 4.5, "{ink:?} on {bg:?}");
        }
    }

    #[test]
    fn toolbar_buttons_keep_their_hit_areas_and_clicks() {
        for (width, height) in [(1280., 28.), (1600., 32.)] {
            let ctx = egui::Context::default();
            apply_style(&ctx, 100);
            let mut centers = [egui::Pos2::ZERO; 2];
            let mut clicks = [0; 2];
            let mut frame = |events, centers: &mut [egui::Pos2; 2]| {
                ctx.run_ui(egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 720.))),
                    events, ..Default::default()
                }, |ui| {
                    ui.horizontal(|ui| {
                        let tool = icon_chip(ui, true, icons::Icon::Move, "Перемещение", "W");
                        let play = icons::button(ui, false, icons::Icon::Play, "F5", 30.);
                        assert_eq!(tool.rect.height(), height);
                        assert_eq!(play.rect.size(), egui::Vec2::splat(30.));
                        assert!(tool.rect.right() < play.rect.left());
                        *centers = [tool.rect.center(), play.rect.center()];
                        clicks[0] += usize::from(tool.clicked());
                        clicks[1] += usize::from(play.clicked());
                    });
                }).drop_without_applying_deltas();
            };
            frame(vec![], &mut centers);
            for pos in centers {
                for pressed in [true, false] {
                    frame(vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                        pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE,
                    }], &mut centers);
                }
            }
            assert_eq!(clicks, [1, 1]);
        }
    }
}

#[cfg(test)]
mod pointer_tests {
    use super::*;

    #[test]
    fn manual_panels_block_pointer_outside_viewport() {
        let ctx = egui::Context::default();
        ctx.data_mut(|data| data.insert_temp(egui::Id::new("studio_viewport"), egui::Rect::from_min_max(egui::pos2(260.0, 100.0), egui::pos2(1240.0, 720.0))));
        for (pos, blocked) in [(egui::pos2(1400.0, 600.0), true), (egui::pos2(800.0, 400.0), false), (egui::pos2(800.0, 50.0), true)] {
            ctx.run_ui(egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0))),
                events: vec![egui::Event::PointerMoved(pos)], ..Default::default()
            }, |_| {}).drop_without_applying_deltas();
            assert_eq!(pointer_over_ui(&ctx), blocked);
        }
    }
}

// ───────────────────────────── shared widgets ─────────────────────────────

/// Toggle-style button: teal when `on`.
pub fn chip(ui: &mut egui::Ui, on: bool, text: &str) -> egui::Response {
    let text = egui::RichText::new(text).size(13.5);
    ui.add(egui::Button::selectable(on, text))
}

pub fn vsep(ui: &mut egui::Ui) {
    ui.add(egui::Separator::default().vertical().spacing(8.0));
}

/// Collected widget events of one edit group (sliders, drags, checkboxes).
#[derive(Default)]
pub struct Ev {
    pub changed: bool,
    pub finish: bool,
}

impl Ev {
    pub fn note(&mut self, r: &egui::Response) {
        self.changed |= r.changed();
        self.finish |= r.drag_stopped() || (r.changed() && !r.dragged());
    }
}

/// Begin → UpdatePreview* → Commit: one undo entry per slider drag / click / typed value.
pub fn track_ev<S: Clone + PartialEq + Send + Sync + 'static>(ev: &Ev, hist: &mut UndoHistory<S>, label: &str, cur: &mut S, next: S) {
    if ev.changed {
        if !hist.is_open() {
            hist.begin(label, cur.clone());
        }
        hist.update_preview(next.clone());
        *cur = next;
    }
    if ev.finish && hist.is_open() {
        hist.commit(cur.clone());
    }
}

pub fn hhmm(t: f32) -> String {
    let m = (t.rem_euclid(24.0) * 60.0).round() as u32 % 1440;
    format!("{:02}:{:02}", m / 60, m % 60)
}
