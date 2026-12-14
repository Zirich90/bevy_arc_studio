//! Top-left telemetry + quick toggles (visible in Editor and Play mode).

use bevy::diagnostic::{EntityCountDiagnosticsPlugin, FrameTimeDiagnosticsPlugin};
use bevy_egui::egui;

use crate::arc_core::*;
use crate::mcp_commands::StudioCommand as Cmd;
use crate::ui::*;

fn focus_dot(ui: &mut egui::Ui, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(9.), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 4., color);
}

pub fn draw(ui: &mut egui::Ui, d: &UiData) {
    let fps = d.diag.get(&FrameTimeDiagnosticsPlugin::FPS).and_then(|x| x.smoothed()).unwrap_or(0.0);
    let ms = d.diag.get(&FrameTimeDiagnosticsPlugin::FRAME_TIME).and_then(|x| x.smoothed()).unwrap_or(0.0);
    let ents = d.diag.get(&EntityCountDiagnosticsPlugin::ENTITY_COUNT).and_then(|x| x.value()).unwrap_or(0.0);
    let props = d.objs.iter().count();
    let lights = d.light_count.iter().count();
    ui.weak(egui::RichText::new(format!("{fps:.0} FPS · {ms:.1} {}", i18n::tr("ms", "мс"))).monospace().size(12.5))
        .on_hover_text(format!("{ents:.0} {} · {props} {} · {lights} {}", i18n::tr("entities", "сущностей"), i18n::tr("props", "объектов"), i18n::tr("lights", "источников света")));
}

/// Slim full-width status bar pinned to the window bottom, concept style: context left, telemetry right.
pub fn status_bar(ui: &mut egui::Ui, d: &UiData) {
    use crate::ui::i18n::tr;
    let frame = egui::Frame::new().fill(CHROME_BG).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::symmetric(10, 3));
    egui::Panel::bottom("status_bar").frame(frame).show(ui, |ui| {
        ui.horizontal(|ui| {
            if d.layout.active() == layout::Layout::Focus && ui.available_width() > 880. {
                focus_dot(ui, TEAL);
                ui.weak(tr("FOCUS MODE", "РЕЖИМ ФОКУСА"));
                ui.separator();
                if let Some(tool) = d.reg.tool(&d.studio.tool) { ui.label(i18n::label(tool.label)); }
                ui.weak("Ctrl+Shift+2");
            }
            if let Some(workspace) = d.layout.context().filter(|_| ui.available_width() > 980.) {
                focus_dot(ui, TEAL);
                ui.weak("SMART WORKSPACES");
                ui.separator();
                ui.label(layout::workspace_label(workspace));
                ui.weak("Ctrl+Shift+3");
            }
            let dirty = d.studio.scene_dirty;
            let scene = std::path::Path::new(&d.studio.scene_path).file_name().and_then(|s|s.to_str())
                .unwrap_or(tr("Untitled scene", "Безымянная сцена"));
            let name = format!("{}{}", scene, if dirty { " *" } else { "" });
            let w = ui.available_width();
            let color = if dirty { AMBER } else { TEXT };
            ui.add_sized([(w * 0.24).min(270.), 20.], egui::Label::new(egui::RichText::new(name).color(color).strong()).truncate())
                .on_hover_text(&d.studio.scene_path);
            if w >= 700. {
                ui.colored_label(MUTED,format!("{}: {}",tr("Objects","Объекты"), d.objs.iter().count()));
            }
            let raw = d.studio.status.as_str();
            let (message, detail, color) = if !d.recovery.error.is_empty() {
                (tr("Recovery error","Ошибка восстановления"), d.recovery.error.as_str(), AMBER)
            } else if raw.starts_with("ERR ") {
                (i18n::feedback(raw, i18n::get()), raw, AMBER)
            } else if dirty && d.recovery.up_to_date(&d.studio) {
                (tr("Autosaved","Автокопия создана"),tr("Ctrl+S saves the original","Ctrl+S сохранит исходный файл"),TEAL)
            } else if dirty && (raw.starts_with("saved ") || raw.starts_with("loaded ") || raw.is_empty()) {
                (tr("Unsaved changes","Есть изменения"),tr("Save scene (Ctrl+S)","Сохранить сцену (Ctrl+S)"),AMBER)
            } else {
                (i18n::feedback(raw, i18n::get()),raw,MUTED)
            };
            let space = (ui.available_width() - 165.).max(30.);
            ui.add_sized([space,20.], egui::Label::new(egui::RichText::new(message).color(color)).truncate()).on_hover_text(detail);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| draw(ui,d));
        });
    });
}

/// Floating viewport chips per concept: perspective left, time/camera right, active brush top-left in Focus.
pub(crate) fn viewport_chips(ui: &mut egui::Ui, d: &mut UiData) {
    use crate::ui::i18n::tr;
    use crate::ui::icons::{self, Icon};
    let focus = d.layout.active() == crate::ui::layout::Layout::Focus;
    let terrain = d.layout.context() == Some(layout::Workspace::Terrain);
    let brushing = terrain && d.studio.tool == crate::world_environment::TOOL_TERRAIN_BRUSH;
    let screen = ui.ctx().viewport_rect();
    let viewport = ui.available_rect_before_wrap();
    let bottom = screen.bottom() - viewport.bottom() + if focus { if viewport.width() < 740. { 76. } else { 20. } } else { 10. };
    let left = viewport.left() - screen.left() + if focus && viewport.width() >= 1450. { 80. } else { 10. };
    let right = screen.right() - viewport.right() + 10.0;
    let frame = || egui::Frame::new().fill(CHROME_BG).stroke(egui::Stroke::new(1.0, BORDER)).corner_radius(6).inner_margin(egui::Margin::symmetric(8, 4));
    egui::Area::new(egui::Id::new("chip_perspective")).anchor(egui::Align2::LEFT_BOTTOM, [left, -bottom]).show(ui.ctx(), |ui| {
        frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                icons::paint(ui, if brushing { Icon::Brush } else { Icon::Cube }, 14., TEXT);
                if brushing && viewport.width() > 450. {
                    ui.label(format!("{} / {}", tr("Terrain brush", "Кисть рельефа"), i18n::label(d.brush.kind.label())));
                } else if viewport.width() > 410. {
                    ui.colored_label(TEXT,egui::RichText::new(tr("Perspective", "Перспектива")).size(12.5));
                }
                if !d.studio.mode.in_session() {
                    ui.separator();
                    let hint = if d.assets.placing.is_some() && d.assets.dragging {
                        tr("Release to drop · Esc to cancel", "Отпустите для установки · Esc отменить")
                    } else {
                        guide::hint(d.assets.placing.is_some(), d.sel.primary.is_some(), d.studio.scene_dirty)
                    };
                    if ui.selectable_label(d.guide.open(), egui::RichText::new("F1").color(TEAL))
                        .on_hover_text(tr("Quick tour and shortcuts", "Обучение и горячие клавиши")).clicked() {
                        d.guide.toggle();
                    }
                    if !focus && (!terrain || d.assets.placing.is_some()) && viewport.width() > 680. {
                        ui.weak(egui::RichText::new(hint).size(12.5));
                    }
                }
            });
        });
    });
    egui::Area::new(egui::Id::new("chip_viewport_right")).anchor(egui::Align2::RIGHT_BOTTOM, [-right, -bottom]).show(ui.ctx(), |ui| {
        frame().show(ui, |ui| {
            if terrain {
                ui.horizontal(|ui| {
                    icons::paint(ui, Icon::Mountain, 15., TEXT);
                    let height = d.brush.hover.filter(|_| brushing).map_or(d.spec.base_height, |h| h.y);
                    ui.label(format!("{} {height:.1}", tr("Height", "Высота")));
                });
            } else if focus {
                let cam = match d.studio.cam_style {
                    crate::studio::CamStyle::Orbit => tr("Orbit Cam", "Орбитальная"),
                    crate::studio::CamStyle::Fly => tr("Fly Cam", "Свободная"),
                };
                ui.horizontal(|ui| {
                    icons::paint(ui, Icon::Camera, 13.0, TEXT);
                    ui.menu_button(cam, |ui| {
                        if ui.button(tr("Orbit Camera", "Орбитальная камера")).clicked() {
                            d.queue.push(Cmd::SetCameraStyle(crate::studio::CamStyle::Orbit));
                            ui.close();
                        }
                        if ui.button(tr("Fly Camera", "Свободная камера")).clicked() {
                            d.queue.push(Cmd::SetCameraStyle(crate::studio::CamStyle::Fly));
                            ui.close();
                        }
                    });
                });
            } else {
                ui.horizontal(|ui| {
                    icons::paint(ui, Icon::Sun, 13.0, TEXT);
                    ui.weak(egui::RichText::new(hhmm(d.spec.time_of_day)).monospace().size(12.5));
                });
            }
        });
    });
    if focus && d.studio.tool == "terrain_brush" {
        egui::Area::new(egui::Id::new("chip_brush_active")).anchor(egui::Align2::LEFT_TOP, [viewport.left() - screen.left() + 100., viewport.top() - screen.top() + 24.]).show(ui.ctx(), |ui| {
            frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    icons::paint(ui, Icon::Brush, 13.0, TEXT);
                    ui.weak(egui::RichText::new(tr("Terrain brush", "Кисть рельефа")).size(14.));
                    focus_dot(ui, TEAL);
                    ui.weak(egui::RichText::new(tr("Active", "Активна")).size(14.));
                });
            });
        });
    }
}

pub(crate) fn controls(ui: &mut egui::Ui, d: &mut UiData) {
    use crate::ui::i18n::tr;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(tr("Quality", "Качество")).size(11.5).color(egui::Color32::from_gray(150)));
        for (label, ru, q) in [("Low", "Низкое", QualityPreset::Low), ("Med", "Среднее", QualityPreset::Medium), ("High", "Высокое", QualityPreset::High), ("Ultra", "Ультра", QualityPreset::Ultra)] {
            if chip(ui, d.spec.quality_preset == q, tr(label, ru)).clicked() {
                d.queue.push(Cmd::SetQuality(q));
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(format!("{} {}", tr("Time:", "Время:"), hhmm(d.spec.time_of_day))).monospace().size(12.5));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if chip(ui, d.spec.auto_sun, tr("Auto Sun", "Авто-солнце")).clicked() {
                d.queue.push(Cmd::SetSpec { field: "auto_sun".into(), value: (!d.spec.auto_sun) as u8 as f64 });
            }
            if chip(ui, false, "+").clicked() {
                d.queue.push(Cmd::SetSpec { field: "sun_speed".into(), value: (d.spec.sun_speed * 1.5).min(6.0) as f64 });
            }
            ui.label(egui::RichText::new(format!("x{:.1}", d.spec.sun_speed / 0.15)).monospace().size(11.5));
            if chip(ui, false, "-").clicked() {
                d.queue.push(Cmd::SetSpec { field: "sun_speed".into(), value: (d.spec.sun_speed / 1.5).max(0.01) as f64 });
            }
        });
    });
    let mut t = d.spec.time_of_day;
    ui.spacing_mut().slider_width = 292.0;
    let r = studio_slider(ui, egui::Slider::new(&mut t, 0.0..=24.0).show_value(false));
    let mut ev = Ev::default();
    ev.note(&r);
    let mut next = (*d.spec).clone();
    next.time_of_day = t;
    let mut cur = (*d.spec).clone();
    if ev.changed || ev.finish {
        track_ev(&ev, &mut d.wh, "Time of day", &mut cur, next);
        if ev.changed {
            *d.spec = cur;
        }
    }
    let s = d.spec.clone();
    let items = [
        ("Water", "Вода", d.studio.show_water),
        ("Reflections", "Отражения", s.reflections),
        ("Fog", "Туман", s.fog_enabled),
        ("God Rays", "Лучи", s.god_rays),
        ("Grass", "Трава", d.studio.show_grass),
        ("Shadows", "Тени", s.shadows),
    ];
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        for (k, (label, ru, on)) in items.iter().enumerate() {
            if chip(ui, *on, tr(label, ru)).clicked() {
                clicked = Some(k);
            }
        }
    });
    if let Some(k) = clicked {
        match k {
            0 => d.queue.push(Cmd::SetView { show_water: Some(!d.studio.show_water), show_grass: None }),
            4 => d.queue.push(Cmd::SetView { show_water: None, show_grass: Some(!d.studio.show_grass) }),
            _ => {
                let (field, on) = match k {
                    1 => ("reflections", s.reflections),
                    2 => ("fog_enabled", s.fog_enabled),
                    3 => ("god_rays", s.god_rays),
                    _ => ("shadows", s.shadows),
                };
                d.queue.push(Cmd::SetSpec { field: field.into(), value: (!on) as u8 as f64 });
            }
        }
    }
}
