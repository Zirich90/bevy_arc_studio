//! C&C3 Kane's Wrath-style HUD for the RTS pilot: top resource bar, right production sidebar,
//! bottom command bar, minimap with live unit dots, unit health bars and the selection drag box.
//! Pure egui over the module resources; shown only while a Play session runs.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};

use bevy_arc_studio::camera::EditorCamera;
use bevy_arc_studio::mcp_commands::{StudioCommand as Cmd, StudioCommandQueue};
use bevy_arc_studio::modules::module_active;
use bevy_arc_studio::props::SceneObject;
use bevy_arc_studio::selection::Deleted;
use bevy_arc_studio::studio::{StudioMode, StudioState};
use bevy_arc_studio::terrain_render::TerrainGrid;
use bevy_arc_studio::ui::{chip, studio_ui_system};

use crate::control::{RtsDrag, RtsSelection};
use crate::data::{RtsFaction, UnitTemplate};
use crate::map::{RtsCredits, RtsSession};
use crate::units::RtsUnit;

const STEEL: egui::Color32 = egui::Color32::from_rgb(24, 30, 40);
const ACCENT: egui::Color32 = egui::Color32::from_rgb(168, 85, 247);
const TEXT: egui::Color32 = egui::Color32::from_rgb(205, 214, 224);
const DIM: egui::Color32 = egui::Color32::from_gray(130);
const GOLD: egui::Color32 = egui::Color32::from_rgb(255, 205, 80);
const GOOD: egui::Color32 = egui::Color32::from_rgb(90, 230, 130);
const BAD: egui::Color32 = egui::Color32::from_rgb(255, 110, 100);

fn frame() -> egui::Frame {
    egui::Frame::new().fill(egui::Color32::from_rgba_unmultiplied(10, 14, 20, 235)).stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(58, 68, 84))).corner_radius(4).inner_margin(egui::Margin::same(8))
}

fn hp_bar(ui: &mut egui::Ui, hp: f32, max: f32, width: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 7.0), egui::Sense::hover());
    let frac = if max > 0.0 { (hp / max).clamp(0.0, 1.0) } else { 0.0 };
    let col = if frac > 0.6 { GOOD } else if frac > 0.3 { GOLD } else { BAD };
    ui.painter().rect_filled(rect, 2.0, egui::Color32::from_gray(38));
    ui.painter().rect_filled(egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * frac, rect.height())), 2.0, col);
}

fn faction_color(f: RtsFaction) -> egui::Color32 {
    match f {
        RtsFaction::Epsilon => ACCENT,
        RtsFaction::Enemy => BAD,
    }
}

#[allow(clippy::too_many_arguments)]
fn top_bar(ctx: &egui::Context, studio: &StudioState, credits: &RtsCredits, elapsed: f32, queue: &mut StudioCommandQueue) {
    egui::Area::new(egui::Id::new("rts_top")).anchor(egui::Align2::LEFT_TOP, egui::vec2(0.0, studio.toolbar_h)).order(egui::Order::Foreground).show(ctx, |ui| {
        frame().show(ui, |ui| {
            ui.set_width(ctx.viewport_rect().width() - 16.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("EPSILON").strong().size(16.0).color(ACCENT));
                ui.separator();
                ui.label(egui::RichText::new(format!("Credits {}", credits.amount)).strong().size(14.0).color(GOLD));
                ui.separator();
                ui.label(egui::RichText::new("Power —").size(12.0).color(DIM)).on_hover_text("Power grid arrives in R2");
                ui.separator();
                let (m, s) = ((elapsed / 60.0) as u32, (elapsed % 60.0) as u32);
                ui.label(egui::RichText::new(format!("{m:02}:{s:02}")).monospace().size(13.0).color(TEXT));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if chip(ui, false, "Stop").on_hover_text("Leave the battle and restore the editor scene").clicked() {
                        queue.push(Cmd::SetPlayMode { mode: StudioMode::Edit });
                    }
                });
            });
        });
    });
    egui::Area::new(egui::Id::new("rts_objective")).anchor(egui::Align2::LEFT_TOP, egui::vec2(10.0, studio.toolbar_h + 46.0)).order(egui::Order::Foreground).show(ctx, |ui| {
        frame().show(ui, |ui| {
            ui.label(egui::RichText::new("Objective: destroy all enemy forces").size(12.0).color(TEXT)).on_hover_text("Win/lose check arrives in R3");
        });
    });
}

fn sidebar(ctx: &egui::Context, studio: &StudioState, tab: &mut usize) {
    egui::Area::new(egui::Id::new("rts_sidebar")).anchor(egui::Align2::RIGHT_TOP, egui::vec2(-8.0, studio.toolbar_h + 46.0)).order(egui::Order::Foreground).show(ctx, |ui| {
        frame().show(ui, |ui| {
            ui.set_width(196.0);
            ui.label(egui::RichText::new("PRODUCTION").strong().size(12.0).color(ACCENT));
            ui.horizontal(|ui| {
                if chip(ui, *tab == 0, "Barracks").clicked() {
                    *tab = 0;
                }
                if chip(ui, *tab == 1, "War Factory").clicked() {
                    *tab = 1;
                }
            });
            ui.separator();
            let items: &[&str] = if *tab == 0 { &["initiate", "archer"] } else { &["lasher"] };
            for stem in items {
                let Ok(t) = UnitTemplate::load(stem) else { continue };
                egui::Frame::new().fill(STEEL).corner_radius(3).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                    ui.set_width(176.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&t.name).strong().size(12.0).color(TEXT));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(format!("{}", t.cost)).size(11.0).color(GOLD));
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("{} s", t.build_time as u32)).size(10.0).color(DIM));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_enabled(false, egui::Button::new(egui::RichText::new("Build").size(11.0))).on_hover_text("Production queues arrive in R2");
                        });
                    });
                });
                ui.add_space(4.0);
            }
        });
    });
}

fn command_bar(ctx: &egui::Context, sel: &RtsSelection, units: &Query<(Entity, &RtsUnit, &Transform, &SceneObject), Without<Deleted>>) {
    egui::Area::new(egui::Id::new("rts_command")).anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(60.0, -40.0)).order(egui::Order::Foreground).show(ctx, |ui| {
        frame().show(ui, |ui| {
            ui.set_width(560.0);
            if sel.units.is_empty() {
                ui.label(egui::RichText::new("Left click / drag box: select.  Right click: move.  Ctrl+A: select army.  WASD / screen edges: camera.").size(11.5).color(DIM));
                return;
            }
            let first = sel.units.iter().find_map(|e| units.get(*e).ok());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("{} selected", sel.units.len())).strong().size(13.0).color(TEXT));
                if let Some((_, u, _, _)) = first {
                    ui.label(egui::RichText::new(&u.template).size(12.0).color(faction_color(u.faction)));
                    hp_bar(ui, u.hp, u.max_hp, 120.0);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for label in ["Guard", "Attack", "Move"] {
                        ui.add_enabled(false, egui::Button::new(egui::RichText::new(label).size(11.0))).on_hover_text("Stances arrive in R3");
                    }
                });
            });
            ui.horizontal_wrapped(|ui| {
                for e in sel.units.iter().take(12) {
                    let Ok((_, u, _, _)) = units.get(*e) else { continue };
                    egui::Frame::new().fill(STEEL).stroke(egui::Stroke::new(1.0, faction_color(u.faction))).corner_radius(3).inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
                        ui.label(egui::RichText::new(&u.template).size(10.5).color(TEXT));
                    });
                }
            });
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn minimap(
    ctx: &egui::Context,
    grid: &TerrainGrid,
    units: &Query<(Entity, &RtsUnit, &Transform, &SceneObject), Without<Deleted>>,
    cam: &mut EditorCamera,
) {
    egui::Area::new(egui::Id::new("rts_minimap")).anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(8.0, -40.0)).order(egui::Order::Foreground).show(ctx, |ui| {
        frame().show(ui, |ui| {
            let size = 176.0;
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click_and_drag());
            let p = ui.painter();
            p.rect_filled(rect, 3.0, egui::Color32::from_rgb(8, 12, 10));
            p.rect_stroke(rect, 3.0, egui::Stroke::new(1.0, ACCENT), egui::StrokeKind::Inside);
            let half = grid.0.size * 0.5;
            let to_map = |x: f32, z: f32| egui::pos2(rect.min.x + (x / grid.0.size + 0.5) * size, rect.min.y + (z / grid.0.size + 0.5) * size);
            for (_, u, tf, _) in units.iter() {
                let c = to_map(tf.translation.x, tf.translation.z);
                p.circle_filled(c, 2.4, faction_color(u.faction));
            }
            let cc = to_map(cam.pivot.x, cam.pivot.z);
            p.line_segment([cc - egui::vec2(5.0, 0.0), cc + egui::vec2(5.0, 0.0)], egui::Stroke::new(1.0, egui::Color32::WHITE));
            p.line_segment([cc - egui::vec2(0.0, 5.0), cc + egui::vec2(0.0, 5.0)], egui::Stroke::new(1.0, egui::Color32::WHITE));
            if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.clicked() || resp.dragged()) {
                let x = ((pos.x - rect.min.x) / size - 0.5) * grid.0.size;
                let z = ((pos.y - rect.min.y) / size - 0.5) * grid.0.size;
                cam.pivot.x = x.clamp(-half + 4.0, half - 4.0);
                cam.pivot.z = z.clamp(-half + 4.0, half - 4.0);
            }
        });
    });
}

/// Health bars over units and the selection drag box, drawn under the HUD panels.
fn overlay(ctx: &egui::Context, cam: (&Camera, &GlobalTransform), units: &Query<(Entity, &RtsUnit, &Transform, &SceneObject), Without<Deleted>>, drag: &RtsDrag, window: &Window) {
    egui::Area::new(egui::Id::new("rts_overlay")).fixed_pos(egui::pos2(0.0, 0.0)).order(egui::Order::Background).interactable(false).show(ctx, |ui| {
        let (camera, gtf) = cam;
        let p = ui.painter();
        for (_, u, tf, so) in units.iter() {
            let top = tf.translation + Vec3::Y * (so.aabb_half_extents.y * 2.0 + 0.4);
            let Ok(pos) = camera.world_to_viewport(gtf, top) else { continue };
            if pos.x < 0.0 || pos.y < 0.0 || pos.x > window.width() || pos.y > window.height() {
                continue;
            }
            let frac = if u.max_hp > 0.0 { (u.hp / u.max_hp).clamp(0.0, 1.0) } else { 0.0 };
            let col = if frac > 0.6 { GOOD } else if frac > 0.3 { GOLD } else { BAD };
            let r = egui::Rect::from_min_size(egui::pos2(pos.x - 14.0, pos.y - 6.0), egui::vec2(28.0, 4.0));
            p.rect_filled(r, 1.0, egui::Color32::from_rgba_unmultiplied(0, 0, 0, 160));
            p.rect_filled(egui::Rect::from_min_size(r.min, egui::vec2(r.width() * frac, r.height())), 1.0, col);
        }
        if let Some(start) = drag.start {
            let rect = egui::Rect::from_two_pos(egui::pos2(start.x, start.y), egui::pos2(drag.cur.x, drag.cur.y));
            p.rect_filled(rect, 0.0, egui::Color32::from_rgba_unmultiplied(168, 85, 247, 22));
            p.rect_stroke(rect, 0.0, egui::Stroke::new(1.5, ACCENT), egui::StrokeKind::Inside);
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn hud_ui(
    mut contexts: EguiContexts,
    studio: Res<StudioState>,
    time: Res<Time>,
    credits: Res<RtsCredits>,
    sel: Res<RtsSelection>,
    drag: Res<RtsDrag>,
    grid: Res<TerrainGrid>,
    window: Single<&Window, With<PrimaryWindow>>,
    cam3d: Single<(&Camera, &GlobalTransform), With<EditorCamera>>,
    mut cam: Single<&mut EditorCamera>,
    units: Query<(Entity, &RtsUnit, &Transform, &SceneObject), Without<Deleted>>,
    mut queue: ResMut<StudioCommandQueue>,
    mut session: ResMut<RtsSession>,
    mut tab: Local<usize>,
) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    if !session.active || studio.mode != StudioMode::Playing { return; }
    session.elapsed += time.delta_secs();
    let (camera, gtf) = *cam3d;
    overlay(ctx, (camera, gtf), &units, &drag, &window);
    top_bar(ctx, &studio, &credits, session.elapsed, &mut queue);
    sidebar(ctx, &studio, &mut tab);
    command_bar(ctx, &sel, &units);
    minimap(ctx, &grid, &units, &mut cam);
}

fn map_panel(ui: &mut egui::Ui, d: &mut bevy_arc_studio::ui::UiData, _: &bevy_arc_studio::ui_inspector::Filter) {
    use bevy_arc_studio::ui::translate as tr;
    ui.label(format!("{} · {:.0} × {:.0}", tr("Map", "Карта"), d.spec.size, d.spec.size));
    ui.weak(tr("The demo runs on a temporary map. Stop restores your scene.",
               "Демо запускается на временной карте. Стоп вернёт вашу сцену."));
    if d.modules.is_active("pf2e") {
        ui.label(tr("Disable PF2e to run the demo.", "Для запуска демо отключите PF2e."));
        if ui.button(tr("Disable PF2e", "Отключить PF2e")).clicked() {
            d.queue.push(Cmd::SetModule { id: "pf2e".into(), enabled: false });
        }
    } else if ui.add_enabled(d.studio.mode == StudioMode::Edit, egui::Button::new(tr("Start RTS demo", "Запустить демо RTS"))).clicked() {
        d.queue.push(Cmd::Custom { name: "rts.start_map".into(), args: "{}".into() });
    }
}

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        use bevy_arc_studio::editor_registry::{EditorAppExt, PanelLocation};
        app.register_panel("rts_map", "RTS · Epsilon", PanelLocation::RightInspector, map_panel)
            .add_systems(EguiPrimaryContextPass, hud_ui.after(studio_ui_system).run_if(module_active(crate::MODULE_ID)));
    }
}