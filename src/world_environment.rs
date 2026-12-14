//! `WorldEnvironmentPlugin` (E3): the procedural world as an editor module. It owns terrain, water, atmosphere, prop scatter and the
//! terrain brush, and contributes its inspector panels, brush tool, spawner items and the `Empty Grid Scene` grid through `EditorRegistry`.

use std::f32::consts::FRAC_PI_2;

use bevy::gizmos::prelude::*;
use bevy::prelude::*;
use bevy_egui::egui;

use crate::arc_core::*;
use crate::camera::EditorCamera;
use crate::editor_registry::{EditorAppExt, PanelDef, PanelLocation, ToolDef, spawn_kind};
use crate::gizmo_3d::gizmo_system;
use crate::mcp_commands::StudioCommand as Cmd;
use crate::studio::{CamStyle, StudioState};
use crate::terrain_brush::{BrushKind, brush_system};
use crate::ui::*;
use crate::ui::i18n::{self, tr};
use crate::ui_inspector::{Filter, crow, section, srow};

pub const TOOL_TERRAIN_BRUSH: &str = "terrain_brush";

pub struct WorldEnvironmentPlugin;

impl Plugin for WorldEnvironmentPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((crate::terrain_render::TerrainRenderPlugin, crate::water::WaterPlugin, crate::props::PropsPlugin, crate::lighting::LightingPlugin, crate::terrain_brush::TerrainBrushPlugin));
        register_editor_items(app);
    }
}

/// Everything the world module contributes to the editor shell.
fn register_editor_items(app: &mut App) {
    {
        app.register_panel_def(PanelDef::new("global", "Global Settings", PanelLocation::RightInspector, global_tab).order(0))
            .register_panel_def(PanelDef::new("terrain_settings", "Terrain Generation", PanelLocation::RightInspector, terrain_tab).order(5))
            .register_panel_def(PanelDef::new("brushes", "Terrain Brushes", PanelLocation::RightInspector, brushes_tab).order(20))
            .register_tool(
                ToolDef::new(TOOL_TERRAIN_BRUSH, "Terrain Brush").hotkey(KeyCode::KeyB).panel("brushes").hint("Sculpt, paint pines, erase props"),
                brush_system.after(gizmo_system),
            )
            .register_spawner_item("Props", "Pine", spawn_kind("pine"))
            .register_spawner_item("Props", "Boulder", spawn_kind("boulder"))
            .register_spawner_item("Props", "Campfire", spawn_kind("campfire"))
            .register_spawner_item("Props", "Pier", spawn_kind("pier"))
            .register_spawner_item("Props", "Lantern", spawn_kind("lantern"))
            .register_model_spawner("Props", "Duck", "models/Duck.glb", spawn_kind("model:Duck.glb"))
            .add_systems(Update, draw_infinite_grid);
    }
}

/// `Empty Grid Scene`: major / minor grid on Y = 0 that follows the view, plus the world axes.
fn draw_infinite_grid(spec: Res<WorldSpec>, studio: Res<StudioState>, cam: Query<&EditorCamera>, mut gizmos: Gizmos) {
    if spec.terrain_enabled {
        return;
    }
    let Ok(c) = cam.single() else { return };
    let at = if studio.cam_style == CamStyle::Fly { c.eye() } else { c.pivot };
    let snap = |v: f32, step: f32| (v / step).round() * step;
    let flat = Quat::from_rotation_x(FRAC_PI_2);
    let minor = Color::srgba(0.55, 0.62, 0.68, 0.16);
    let major = Color::srgba(0.60, 0.72, 0.80, 0.34);
    gizmos.grid(Isometry3d::new(Vec3::new(snap(at.x, 1.0), 0.0, snap(at.z, 1.0)), flat), UVec2::splat(100), Vec2::ONE, minor);
    gizmos.grid(Isometry3d::new(Vec3::new(snap(at.x, 10.0), 0.0, snap(at.z, 10.0)), flat), UVec2::splat(80), Vec2::splat(10.0), major);
    let reach = 400.0;
    gizmos.line(Vec3::new(-reach, 0.01, 0.0) + Vec3::X * at.x.round(), Vec3::new(reach, 0.01, 0.0) + Vec3::X * at.x.round(), Color::srgb(0.85, 0.28, 0.28));
    gizmos.line(Vec3::new(0.0, 0.01, -reach) + Vec3::Z * at.z.round(), Vec3::new(0.0, 0.01, reach) + Vec3::Z * at.z.round(), Color::srgb(0.30, 0.45, 0.90));
}

fn merge_geo(dst: &mut WorldSpec, s: &WorldSpec) {
    dst.terrain_enabled = s.terrain_enabled;
    dst.seed = s.seed;
    dst.size = s.size;
    dst.resolution = s.resolution;
    dst.base_height = s.base_height;
    dst.mountain_height = s.mountain_height;
    dst.max_height = s.max_height;
    dst.noise_frequency = s.noise_frequency;
    dst.warp_amount = s.warp_amount;
    dst.erosion_droplets = s.erosion_droplets;
    dst.thermal_iterations = s.thermal_iterations;
    dst.lake_center = s.lake_center;
    dst.lake_radius = s.lake_radius;
    dst.lake_depth = s.lake_depth;
    dst.water_level = s.water_level;
    dst.shore_foam = s.shore_foam;
    dst.camp_center = s.camp_center;
    dst.clearing_radius = s.clearing_radius;
    dst.forest_density = s.forest_density;
    dst.boulder_density = s.boulder_density;
    dst.grass_density = s.grass_density;
}

// ───────────────────────────── Global Settings ─────────────────────────────

fn global_tab(ui: &mut egui::Ui, d: &mut UiData, f: &Filter) {
    let world_only = d.layout.active() == crate::ui::layout::Layout::Smart;
    environment_tab(ui, d, f, !world_only, true);
}

fn terrain_tab(ui: &mut egui::Ui, d: &mut UiData, f: &Filter) {
    environment_tab(ui, d, f, true, false);
}

fn environment_tab(ui: &mut egui::Ui, d: &mut UiData, f: &Filter, terrain: bool, world: bool) {
    let mut geo = d.draft.0.clone().unwrap_or_else(|| (*d.spec).clone());
    let mut live = (*d.spec).clone();
    let (mut gev, mut lev) = (Ev::default(), Ev::default());

    if terrain {
        let smart = d.layout.context() == Some(layout::Workspace::Terrain);
        let erosion_controls = |ui: &mut egui::Ui, f: &Filter, ev: &mut Ev, geo: &mut WorldSpec| {
            srow(ui, f, ev, "erosion droplets", &mut geo.erosion_droplets, 0..=150_000);
            srow(ui, f, ev, "thermal iterations", &mut geo.thermal_iterations, 0..=80);
        };
        let generation = |ui: &mut egui::Ui, gev: &mut Ev, geo: &mut WorldSpec| {
            if f.ok("seed") || f.ok(i18n::shown("seed")) {
                ui.horizontal(|ui| {
                    let input = egui::DragValue::new(&mut geo.seed).speed(1.0);
                    parameter_label(ui, i18n::shown("seed"));
                    gev.note(&ui.add_sized([ui.available_width(), 30.], input));
                });
            }
            srow(ui, f, gev, "size", &mut geo.size, 64.0..=1024.0);
            srow(ui, f, gev, "resolution", &mut geo.resolution, 65..=513);
            srow(ui, f, gev, "base height", &mut geo.base_height, 0.0..=60.0);
        };
        if smart {
            let active = d.studio.tool == TOOL_TERRAIN_BRUSH;
            let compact = terrain_spacing(ui);
            let searching = !f.0.is_empty();
            generation_section(ui, active && compact, searching, |ui| generation(ui, &mut gev, &mut geo));
            if !compact { ui.separator(); }
            if brush_section(ui, active, searching, |ui| brush_controls(ui, d, f, compact)) {
                d.reg.activate_tool(&mut d.studio, crate::editor_registry::TOOL_SELECT);
            }
            if !compact { ui.separator(); }
        }
        let group = |ui: &mut egui::Ui, title: &str, labels: &[&str], body: &mut dyn FnMut(&mut egui::Ui)| {
            if smart {
                collapsing(ui, egui::CollapsingHeader::new(i18n::shown(title))
                    .id_salt(("smart_terrain", title, !f.0.is_empty()))
                    .open((!f.0.is_empty()).then_some(true)), body);
            } else {
                section(ui, f, title, labels, |ui| body(ui));
            }
        };
        let noise = if smart { tr("Noise and deformation", "Шум и деформации") } else { "Terrain & Erosion" };
        group(ui, noise, &["empty grid scene", "seed", "size", "resolution", "base height", "mountain height", "max height", "noise frequency", "domain warp", "erosion droplets", "thermal iterations"], &mut |ui| {
            let empty_label = tr("empty grid scene (no terrain, lake or props)", "пустая сетка (без рельефа, озера и объектов)");
            if f.ok("empty grid scene") || f.ok(empty_label) {
                let mut empty = !geo.terrain_enabled;
                gev.note(&ui.checkbox(&mut empty, empty_label));
                geo.terrain_enabled = !empty;
            }
            if !smart { generation(ui, &mut gev, &mut geo); }
            srow(ui, f, &mut gev, "mountain height", &mut geo.mountain_height, 0.0..=150.0);
            srow(ui, f, &mut gev, "max height", &mut geo.max_height, 20.0..=200.0);
            srow(ui, f, &mut gev, "noise frequency", &mut geo.noise_frequency, 0.5..=8.0);
            srow(ui, f, &mut gev, "domain warp", &mut geo.warp_amount, 0.0..=0.5);
            if !smart {
                erosion_controls(ui, f, &mut gev, &mut geo);
            }
        });
        if smart {
            group(ui, tr("Hydraulic and thermal erosion", "Гидравлическая и тепловая эрозия"), &[],
                &mut |ui| erosion_controls(ui, f, &mut gev, &mut geo));
        }
        group(ui, "Biome Foliage", &["forest density", "boulder density", "grass density"], &mut |ui| {
            srow(ui, f, &mut gev, "forest density", &mut geo.forest_density, 0.0..=1.0);
            srow(ui, f, &mut gev, "boulder density", &mut geo.boulder_density, 0.0..=1.0);
            srow(ui, f, &mut gev, "grass density", &mut geo.grass_density, 0.0..=1.0);
        });
        group(ui, "Lake & Water", &["lake x", "lake z", "lake radius", "lake depth", "water level", "shore foam", "camp x", "camp z", "clearing radius"], &mut |ui| {
            srow(ui, f, &mut gev, "lake x", &mut geo.lake_center[0], -120.0..=120.0);
            srow(ui, f, &mut gev, "lake z", &mut geo.lake_center[1], -120.0..=120.0);
            srow(ui, f, &mut gev, "lake radius", &mut geo.lake_radius, 5.0..=80.0);
            srow(ui, f, &mut gev, "lake depth", &mut geo.lake_depth, 0.0..=15.0);
            srow(ui, f, &mut gev, "water level", &mut geo.water_level, 0.0..=30.0);
            srow(ui, f, &mut gev, "shore foam", &mut geo.shore_foam, 0.0..=1.0);
            water_bodies_ui(ui, &mut d.water, &mut d.queue, geo.water_level);
            srow(ui, f, &mut gev, "camp x", &mut geo.camp_center[0], -120.0..=120.0);
            srow(ui, f, &mut gev, "camp z", &mut geo.camp_center[1], -120.0..=120.0);
            srow(ui, f, &mut gev, "clearing radius", &mut geo.clearing_radius, 3.0..=30.0);
        });
    }
    if world {
        section(ui, f, "Sun & Atmosphere", &["time of day", "auto sun", "sun speed", "sun intensity", "shadows", "bloom", "reflections"], |ui| {
            if f.ok("time of day") || f.ok(i18n::shown("time of day")) {
                let r = parameter(ui, i18n::shown("time of day"), egui::Slider::new(&mut live.time_of_day, 0.0..=24.0).custom_formatter(|v, _| hhmm(v as f32)));
                lev.note(&r);
            }
            crow(ui, f, &mut lev, "auto sun", &mut live.auto_sun);
            srow(ui, f, &mut lev, "sun speed", &mut live.sun_speed, 0.01..=2.0);
            srow(ui, f, &mut lev, "sun intensity", &mut live.sun_intensity, 0.0..=2.0);
            crow(ui, f, &mut lev, "shadows", &mut live.shadows);
            crow(ui, f, &mut lev, "bloom", &mut live.bloom);
            crow(ui, f, &mut lev, "reflections", &mut live.reflections);
        });
        section(ui, f, "Fog & God Rays", &["fog", "fog density", "fog color", "god rays"], |ui| {
            crow(ui, f, &mut lev, "fog", &mut live.fog_enabled);
            if f.ok("fog density") || f.ok(i18n::shown("fog density")) {
                lev.note(&parameter(ui, i18n::shown("fog density"), egui::Slider::new(&mut live.fog_density, 0.0..=0.03).fixed_decimals(4)));
            }
            if f.ok("fog color") || f.ok(i18n::shown("fog color")) {
                ui.horizontal(|ui| {
                    let mut c = live.fog_color;
                    let r = egui::color_picker::color_edit_button_rgb(ui, &mut c);
                    ui.label(i18n::shown("fog color"));
                    if r.changed() {
                        live.fog_color = c;
                    }
                    lev.note(&r);
                });
            }
            crow(ui, f, &mut lev, "god rays", &mut live.god_rays);
        });
    }


    // live (cheap) fields: transactional preview, one undo entry per drag
    if lev.changed || lev.finish {
        live.sanitize();
        let mut cur = (*d.spec).clone();
        track_ev(&lev, &mut d.wh, "World settings", &mut cur, live);
        if lev.changed {
            *d.spec = cur;
        }
    }
    // geometry fields: draft until release, then one regeneration + one undo entry
    if gev.changed {
        d.draft.0 = Some(geo);
    }
    if d.draft.0.is_some() {
        ui.colored_label(AMBER, tr("Terrain edit pending: release the slider to regenerate (sculpting is reset).", "Правка ландшафта ожидает: отпустите ползунок для регенерации (лепка сбрасывается)."));
    }
    if gev.finish {
        if let Some(g) = d.draft.0.take() {
            let before = (*d.spec).clone();
            let mut next = before.clone();
            merge_geo(&mut next, &g);
            next.sanitize();
            if d.wh.record("Terrain / world", before, next.clone()) {
                *d.spec = next;
            }
        }
    }
}

// ───────────────────────────── Terrain Brushes ─────────────────────────────

// The bottom catalog can reduce the visible inspector even on a wide monitor.
fn terrain_spacing(ui: &mut egui::Ui) -> bool {
    let height = ui.clip_rect().height();
    let compact = height < 590.;
    let spacing = ui.spacing_mut();
    spacing.item_spacing.y = if compact { 3. } else if height < 650. { 6. } else { 9. };
    if compact { spacing.button_padding.y = 3.; }
    compact
}

// Keep the short active layout independent of the user's normal generation fold.
fn generation_section(ui: &mut egui::Ui, folded: bool, searching: bool, body: impl FnOnce(&mut egui::Ui)) {
    collapsing(ui, egui::CollapsingHeader::new(tr("World generation", "Генерация мира"))
        .id_salt(("world_generation", folded, searching))
        .default_open(!folded || searching)
        .open(searching.then_some(true)), body);
}

fn brush_section(ui: &mut egui::Ui, active: bool, searching: bool, body: impl FnOnce(&mut egui::Ui)) -> bool {
    let id = ui.make_persistent_id(("terrain_brush_section", searching));
    let state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
    let (mut toggle, mut finish) = (false, false);
    let mut header = state.show_header(ui, |ui| {
        toggle = heading_label(ui, egui::Label::new(tr("Terrain brushes", "Кисти рельефа")).sense(egui::Sense::click()), None).clicked();
        if active {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                finish = ui.button(tr("Finish (Q)", "Завершить (Q)"))
                    .on_hover_text(tr("Finish brushing (Q)", "Завершить работу кистью (Q)")).clicked();
            });
        }
    });
    if toggle { header.toggle(); }
    if searching { header.set_open(true); }
    header.body(body);
    finish
}

fn brush_grid(ui: &mut egui::Ui, f: &Filter, selected: Option<BrushKind>, sculpt: bool) -> Option<BrushKind> {
    let width = (ui.available_width() - ui.spacing().item_spacing.x) / 2.;
    let height = if sculpt && layout::spacious(ui.ctx().viewport_rect().size()) { 38. } else { 34. };
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        for k in BrushKind::ALL {
            if k.mode().is_some() != sculpt { continue; }
            let name = i18n::label(k.label());
            if (f.ok(k.label()) || f.ok(name)) && ui.add_sized([width, height],
                egui::Button::new(name).selected(selected == Some(k))).clicked() {
                clicked = Some(k);
            }
        }
    });
    clicked
}

fn brush_parameters(ui: &mut egui::Ui, roomy_focus: bool, rows: impl FnOnce(&mut egui::Ui)) {
    if roomy_focus {
        // Inset only the parameter block. Keep the numeric fields aligned at the right edge.
        egui::Frame::NONE.inner_margin(egui::Margin { left: 8, ..default() }).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 16.;
            rows(ui);
        });
    } else {
        rows(ui);
    }
}

fn brush_controls(ui: &mut egui::Ui, d: &mut UiData, f: &Filter, compact: bool) {
    let mut kind = d.brush.kind;
    let smart = d.layout.context() == Some(layout::Workspace::Terrain);
    let active = d.studio.tool == TOOL_TERRAIN_BRUSH;
    let roomy_focus = !smart && layout::spacious(ui.ctx().viewport_rect().size());
    if !smart && !roomy_focus {
        ui.weak(tr("Shape the terrain", "Изменить форму ландшафта"));
        ui.add_space(6.);
    }
    let selected = (!smart || active).then_some(kind);
    let mut clicked = if roomy_focus {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 8.;
            brush_grid(ui, f, selected, true)
        }).inner
    } else {
        brush_grid(ui, f, selected, true)
    };
    if !smart { ui.separator(); }
    let (mut radius, mut strength) = (d.brush.radius, d.brush.strength);
    let row = |ui: &mut egui::Ui, label: &str, value: &mut f32, range| {
        parameter(ui, label, egui::Slider::new(value, range).max_decimals(2).clamping(egui::SliderClamping::Edits));
    };
    let hardness = kind.mode().is_some() && (f.ok("hardness") || f.ok("жёсткость"));
    brush_parameters(ui, roomy_focus, |ui| {
        if f.ok("brush radius") || f.ok(i18n::shown("Brush Radius (m)")) {
            row(ui, tr("Radius (m)", "Радиус (м)"), &mut radius, 2.0..=45.0);
        }
        if kind.mode().is_some() && (f.ok("strength") || f.ok(i18n::shown("Strength"))) {
            row(ui, i18n::shown("Strength"), &mut strength, 0.5..=20.0);
        }
        if hardness && !compact {
            row(ui, tr("Hardness", "Жёсткость"), &mut d.brush.hardness, 0.0..=1.0);
        }
    });
    if !smart { ui.separator(); }
    let title = tr("Advanced settings", "Дополнительные параметры");
    let mut advanced = egui::CollapsingHeader::new(title).id_salt("brush_advanced");
    if !f.0.is_empty() || selected.is_some_and(|k| k.mode().is_none()) {
        advanced = advanced.open(Some(true));
    }
    collapsing(ui, advanced, |ui| {
        if hardness && compact {
            row(ui, tr("Hardness", "Жёсткость"), &mut d.brush.hardness, 0.0..=1.0);
        }
        clicked = clicked.or_else(|| brush_grid(ui, f, selected, false));
        brush_help(ui, d);
    });
    if let Some(next) = clicked {
        kind = next;
        if smart && !active { d.reg.activate_tool(&mut d.studio, TOOL_TERRAIN_BRUSH); }
    }
    if (kind, radius, strength) != (d.brush.kind, d.brush.radius, d.brush.strength) {
        d.queue.push(Cmd::SetBrush { kind, radius, strength });
    }
}

fn brushes_tab(ui: &mut egui::Ui, d: &mut UiData, f: &Filter) {
    if d.layout.active() == layout::Layout::Focus {
        brush_controls(ui, d, f, false);
        return;
    }
    heading(ui, egui::RichText::new(i18n::shown("Brush")).color(TEAL));
    ui.horizontal_wrapped(|ui| {
        for k in BrushKind::ALL {
            let name = i18n::label(k.label());
            if (f.ok(k.label()) || f.ok(name)) && chip(ui, d.brush.kind == k, name).clicked() {
                d.queue.push(Cmd::SetBrush { kind: k, radius: d.brush.radius, strength: d.brush.strength });
            }
        }
    });
    let (mut r, mut s) = (d.brush.radius, d.brush.strength);
    if f.ok("brush radius") && parameter(ui, i18n::shown("Brush Radius (m)"), egui::Slider::new(&mut r, 2.0..=45.0)).changed() {
        d.queue.push(Cmd::SetBrush { kind: d.brush.kind, radius: r, strength: d.brush.strength });
    }
    if f.ok("strength") && parameter(ui, i18n::shown("Strength"), egui::Slider::new(&mut s, 0.5..=20.0)).changed() {
        d.queue.push(Cmd::SetBrush { kind: d.brush.kind, radius: d.brush.radius, strength: s });
    }
    if d.brush.kind.mode().is_some() && (f.ok("hardness") || f.ok("жёсткость")) {
        parameter(ui, tr("Hardness", "Жёсткость"), egui::Slider::new(&mut d.brush.hardness, 0.0..=1.0));
    }
    ui.separator();
    brush_help(ui, d);
}

fn brush_help(ui: &mut egui::Ui, d: &UiData) {
    let help = match d.brush.kind {
        BrushKind::Raise => tr("Hold LMB on the terrain: raises ground (m/s = Strength).", "Удерживайте ЛКМ на рельефе: подъём грунта (м/с = Сила)."),
        BrushKind::Lower => tr("Hold LMB: digs the ground.", "Удерживайте ЛКМ: копает грунт."),
        BrushKind::Smooth => tr("Hold LMB: relaxes bumps inside the ring.", "Удерживайте ЛКМ: сглаживает неровности внутри кольца."),
        BrushKind::Flatten => tr("Hold LMB: levels to the height where the stroke began.", "Удерживайте ЛКМ: выравнивает по высоте начала штриха."),
        BrushKind::PaintPines => tr("Hold LMB: scatters pines (one undo step per stroke).", "Удерживайте ЛКМ: рассаживает сосны (один шаг отмены на штрих)."),
        BrushKind::EraseProps => tr("Hold LMB: removes every prop inside the ring.", "Удерживайте ЛКМ: удаляет все объекты внутри кольца."),
    };
    ui.label(help);
    ui.weak(tr("RMB+WASD fly · MMB / Alt+LMB orbit · wheel zoom", "ПКМ+WASD полёт · СКМ / Alt+ЛКМ орбита · колесо зум"));
    match d.brush.hover {
        Some(h) => ui.weak(format!("{}: x {:.1}  y {:.1}  z {:.1}", tr("cursor", "курсор"), h.x, h.y, h.z)),
        None => ui.weak(format!("{}: -", tr("cursor", "курсор"))),
    };
    ui.weak(format!("{}: {} {} / {} {}", tr("sculpt steps", "шаги лепки"), d.th.undo_len(), tr("undo", "отмена"), d.th.redo_len(), tr("redo", "повтор")));
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor_registry::EditorRegistry;

    #[test]
    fn focus_brush_rows_follow_the_reference_without_changing_compact_controls() {
        let ctx = egui::Context::default();
        apply_style(&ctx, 100);
        for (roomy, offset, stride) in [(true, 8., 44.), (false, 0., 34.)] {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.set_width(374.);
                let left = ui.cursor().left();
                let mut rows = Vec::new();
                brush_parameters(ui, roomy, |ui| {
                    assert_eq!(ui.cursor().left(), left + offset);
                    for label in ["Radius", "Strength", "Hardness"] {
                        let mut v = 0.5;
                        rows.push(parameter(ui, label, egui::Slider::new(&mut v, 0.0..=1.0)).rect);
                    }
                });
                for pair in rows.windows(2) {
                    assert_eq!(pair[1].center().y - pair[0].center().y, stride);
                    assert_eq!(pair[1].x_range(), pair[0].x_range());
                }
                assert_eq!(ui.spacing().item_spacing.y, 6.);
                assert!(ui.min_rect().width() <= 375.);
            }).drop_without_applying_deltas();
        }
    }

    #[test]
    fn compact_active_brush_leaves_the_foliage_header_above_the_catalog() {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280., 720.))),
            ..default()
        };
        ctx.run_ui(input, |ui| {
            ui.set_width(346.);
            let viewport = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(346., 300.));
            ui.set_clip_rect(viewport);
            ui.spacing_mut().interact_size.y = 22.;
            ui.spacing_mut().button_padding.y = 5.;
            assert!(terrain_spacing(ui));
            generation_section(ui, true, false, |_| panic!("generation should start folded"));
            brush_section(ui, true, false, |ui| {
                brush_grid(ui, &Filter(String::new()), Some(BrushKind::Raise), true);
                let mut value = 1.;
                for label in ["Радиус (м)", "Сила"] {
                    parameter(ui, label, egui::Slider::new(&mut value, 0.0..=10.0));
                }
                ui.collapsing("Дополнительные параметры", |_| {});
            });
            for title in ["Шум и деформации", "Гидравлическая и тепловая эрозия", "Растительность биома"] {
                let header = ui.collapsing(title, |_| {}).header_response.rect;
                assert!(header.bottom() <= viewport.bottom(), "{title}: {header:?} outside {viewport:?}");
            }
        }).drop_without_applying_deltas();
    }

    #[test]
    fn smart_titles_have_one_extra_ink_pass_but_controls_and_content_do_not() {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            generation_section(ui, false, false, |ui| { ui.label("Seed"); });
            brush_section(ui, true, false, |ui| { ui.label("Radius"); });
        });
        out.textures_delta.clear();
        let count = |label: &str| out.shapes.iter().filter(|s| {
            matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == label)
        }).count();
        for title in [tr("World generation", "Генерация мира"), tr("Terrain brushes", "Кисти рельефа")] {
            assert_eq!(count(title), 2, "{title}");
        }
        for label in ["Seed", "Radius", tr("Finish (Q)", "Завершить (Q)")] {
            assert_eq!(count(label), 1, "{label}");
        }
        out.drop_without_applying_deltas();
    }

    #[test]
    fn compact_generation_reopens_for_search_and_restores_independent_folds() {
        let ctx = egui::Context::default();
        for (short, search, expected) in [(false,false,true), (true,false,false), (true,true,true),
                                         (true,false,false), (false,false,true)] {
            let mut visible = false;
            ctx.run_ui(egui::RawInput::default(), |ui| {
                generation_section(ui, short, search, |_| visible = true);
            }).drop_without_applying_deltas();
            assert_eq!(visible, expected);
        }
    }

    #[test]
    fn brush_exit_stays_in_header_and_does_not_activate_on_draw() {
        for width in [263., 310., 346.] {
            let ctx = egui::Context::default();
            let mut heights = Vec::new();
            for active in [false, true] {
                ctx.run_ui(egui::RawInput::default(), |ui| {
                    ui.set_width(width);
                    let mut drew_body = false;
                    assert!(!brush_section(ui, active, false, |ui| {
                        drew_body = true;
                        ui.allocate_space(egui::vec2(60., 34.));
                    }));
                    assert!(drew_body);
                    assert!(ui.min_rect().width() <= width + 1.);
                    heights.push(ui.min_rect().height());
                }).drop_without_applying_deltas();
            }
            assert!((heights[1] - heights[0]).abs() <= 8.);
        }
    }

    #[test]
    fn concept_brush_grid_keeps_object_tools_in_advanced_settings() {
        let ctx = egui::Context::default();
        for (screen, sculpt, gap, expected) in [
            (egui::vec2(1280., 720.), true, 6., 74.),
            (egui::vec2(1600., 900.), true, 12., 88.),
            (egui::vec2(1600., 900.), false, 12., 34.),
        ] {
            let mut height = 0.;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, screen)),
                ..default()
            };
            ctx.run_ui(input, |ui| {
                ui.set_width(310.);
                ui.spacing_mut().item_spacing.y = gap;
                brush_grid(ui, &Filter(String::new()), None, sculpt);
                height = ui.min_rect().height();
            }).drop_without_applying_deltas();
            assert_eq!(height, expected, "{screen:?}, sculpt={sculpt}");
        }
    }

    #[test]
    fn inspector_slider_has_a_small_teal_knob_and_a_full_height_drag_target() {
        let ctx = egui::Context::default();
        let mut resolution = 257_u32;
        let mut pointer = egui::pos2(0., 0.);
        for step in 0..4 {
            let mut events = vec![egui::Event::PointerMoved(pointer)];
            if step == 1 || step == 3 {
                events.push(egui::Event::PointerButton {
                    pos: pointer, button: egui::PointerButton::Primary, pressed: step == 1, modifiers: egui::Modifiers::NONE,
                });
            }
            let mut ev = Ev::default();
            let mut output = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| {
                ui.set_width(310.);
                ui.spacing_mut().interact_size.y = 22.;
                srow(ui, &Filter(String::new()), &mut ev, "resolution", &mut resolution, 65..=513);
            });
            output.textures_delta.clear();
            if step == 0 {
                let knob = output.shapes.iter().find_map(|s| match &s.shape {
                    egui::Shape::Circle(c) if c.stroke.color == TEAL => Some(c),
                    _ => None,
                }).expect("terrain slider knob");
                assert_eq!((knob.radius, knob.fill, knob.stroke.width), (5., TEXT, 2.));
                assert_eq!(resolution, 257);
                pointer = knob.center + egui::vec2(0., 8.);
            } else if step == 1 {
                pointer.x += 32.;
            } else if step == 2 {
                assert!(ev.changed && !ev.finish && resolution > 257);
            } else {
                assert!(ev.finish);
            }
            output.drop_without_applying_deltas();
        }
    }

    #[test]
    fn idle_water_panel_preserves_the_scene_revision() {
        use crate::{water::WaterBodies, mcp_commands::StudioCommandQueue};
        let mut world = World::new();
        world.init_resource::<WaterBodies>();
        let mut state = bevy::ecs::system::SystemState::<ResMut<WaterBodies>>::new(&mut world);
        world.clear_trackers();
        let mut water = state.get_mut(&mut world).unwrap();
        let mut queue = StudioCommandQueue::default();
        let tick = water.last_changed();
        egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
            water_bodies_ui(ui, &mut water, &mut queue, 1.);
        }).drop_without_applying_deltas();
        assert!(queue.commands.is_empty());
        assert_eq!(tick, water.last_changed());
        water.picking = true;
        assert_ne!(tick, water.last_changed());
    }

    #[test]
    fn world_module_registers_panels_tool_and_spawners() {
        let mut app = App::new();
        app.init_resource::<crate::studio::StudioState>();
        register_editor_items(&mut app);
        let r = app.world().resource::<EditorRegistry>();
        let ids: Vec<_> = r.panels(PanelLocation::RightInspector).iter().map(|p| p.id).collect();
        assert_eq!(ids, ["global", "terrain_settings", "brushes"]);
        assert_eq!(r.tool_for_panel("brushes").unwrap().id, TOOL_TERRAIN_BRUSH);
        let labels: Vec<_> = r.spawner_items().iter().map(|i| i.label).collect();
        for want in ["Pine", "Boulder", "Campfire", "Pier", "Duck"] {
            assert!(labels.contains(&want), "missing spawner {want}");
        }
    }

    #[test]
    fn empty_grid_scene_is_flat_without_scatter() {
        let spec = WorldSpec { resolution: 65, erosion_droplets: 0, thermal_iterations: 0, terrain_enabled: false, ..WorldSpec::default() };
        let g = crate::terrain_render::generate_world(&spec);
        assert!(g.heights.iter().all(|h| *h == 0.0));
        assert!(generate_scatter_plan(&spec, &g).is_empty());
        let on = WorldSpec { terrain_enabled: true, ..spec };
        assert!(!generate_scatter_plan(&on, &crate::terrain_render::generate_world(&on)).is_empty());
    }
}

/// Per-body water levels: pick a basin on the terrain and set its level without touching the global one.
// Keep Bevy change detection lazy: drawing the panel must not trigger a scene digest.
fn water_bodies_ui(ui: &mut egui::Ui, w: &mut ResMut<crate::water::WaterBodies>, queue: &mut crate::mcp_commands::StudioCommandQueue, global_level: f32) {
    ui.separator();
    heading(ui, egui::RichText::new(tr("Water bodies (own level, global level untouched)", "Водоёмы (свой уровень, общий не меняется)")).color(TEAL));
    ui.horizontal(|ui| {
        if chip(ui, w.picking, if w.picking { tr("Click terrain... (Esc cancels)", "Кликните рельеф... (Esc — отмена)") } else { tr("Pick water body", "Выбрать водоём") }).clicked() {
            w.picking = !w.picking;
        }
        if ui.add_enabled(w.selected.is_some(), egui::Button::new(tr("Reset to global", "Сбросить к общему"))).clicked() {
            if let Some(b) = w.selected.and_then(|i| w.items.get(i)) {
                queue.push(crate::mcp_commands::StudioCommand::SetWaterBody { x: b.seed[0], z: b.seed[1], level: None });
            }
        }
    });
    let mut pick = None;
    for (i, b) in w.items.iter().enumerate() {
        if ui.selectable_label(w.selected == Some(i), format!("{} {}  ({:.0}, {:.0})  {} {:.1}", tr("Body", "Водоём"), i + 1, b.seed[0], b.seed[1], tr("level", "уровень"), b.level)).clicked() {
            pick = Some(i);
        }
    }
    if pick.is_some() {
        w.selected = pick;
    }
    if let Some(i) = w.selected.filter(|&i| i < w.items.len()) {
        let (seed, mut lvl) = (w.items[i].seed, w.items[i].level);
        if parameter(ui, tr("body level", "уровень водоёма"), egui::Slider::new(&mut lvl, 0.0..=40.0)).changed() {
            queue.push(crate::mcp_commands::StudioCommand::SetWaterBody { x: seed[0], z: seed[1], level: Some(lvl) });
        }
        ui.weak(format!("{} {global_level:.1} {}", tr("global level", "общий уровень"), tr("stays as is", "не меняется")));
    }
}
