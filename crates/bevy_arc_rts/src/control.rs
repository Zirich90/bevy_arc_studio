//! RTS control: selection (click + drag box), right-click formation move orders through the shared
//! `MoveActor` command, and a top-down camera that owns Play-mode input while the module is active.

use bevy::gizmos::prelude::*;
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_arc_studio::camera::EditorCamera;
use bevy_arc_studio::mcp_commands::{StudioCommand as Cmd, StudioCommandQueue};
use bevy_arc_studio::modules::module_active;
use bevy_arc_studio::movement::{Mover, ray_point_distance};
use bevy_arc_studio::props::SceneObject;
use bevy_arc_studio::selection::Deleted;
use bevy_arc_studio::studio::{StudioMode, StudioState};
use bevy_arc_studio::terrain_render::TerrainGrid;
use bevy_egui::EguiContexts;

use crate::data::{RtsFaction, formation_offsets};
use crate::units::RtsUnit;

#[derive(Resource, Default)]
pub struct RtsSelection {
    pub units: Vec<Entity>,
}

/// Screen-space drag box state (window coordinates).
#[derive(Resource, Default)]
pub struct RtsDrag {
    pub start: Option<Vec2>,
    pub cur: Vec2,
}

/// Formation move order for mobile units; shares the editor's `MoveActor` command backend (AI/human parity).
pub fn issue_move(queue: &mut StudioCommandQueue, units: &[Entity], to: Vec3) {
    let offsets = formation_offsets(units.len(), 2.6);
    for (e, off) in units.iter().zip(offsets) {
        queue.push(Cmd::MoveActor { entity: *e, to: Vec3::new(to.x + off.x, 0.0, to.z + off.y) });
    }
}

pub struct ControlPlugin;

impl Plugin for ControlPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RtsSelection>()
            .init_resource::<RtsDrag>()
            .add_systems(Update, (rts_camera, rts_input, draw_selection).chain().run_if(module_active(crate::MODULE_ID)).run_if(crate::map::running));
    }
}

#[allow(clippy::too_many_arguments)]
fn rts_camera(
    studio: Res<StudioState>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    scroll: Res<AccumulatedMouseScroll>,
    window: Single<&Window, With<PrimaryWindow>>,
    grid: Res<TerrainGrid>,
    mut egui: EguiContexts,
    mut cam: Single<&mut EditorCamera>,
) {
    if !studio.mode.in_session() { return; }
    let ctrl = &mut *cam;
    ctrl.mode = None;
    ctrl.focus = None;
    let dt = time.delta_secs().min(0.1);
    let blocked = egui.ctx_mut().map(|c| c.egui_wants_pointer_input() || c.is_pointer_over_egui()).unwrap_or(false);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let ax = |p: KeyCode, n: KeyCode| keys.pressed(p) as i32 as f32 - keys.pressed(n) as i32 as f32;
    let keyboard_blocked = egui.ctx_mut().map(|c| c.egui_wants_keyboard_input()).unwrap_or(false)
        || keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let mut wish = if keyboard_blocked { Vec2::ZERO } else { Vec2::new(ax(KeyCode::KeyD, KeyCode::KeyA) + ax(KeyCode::ArrowRight, KeyCode::ArrowLeft), ax(KeyCode::KeyW, KeyCode::KeyS) + ax(KeyCode::ArrowUp, KeyCode::ArrowDown)) };
    if !blocked && let Some(c) = window.cursor_position() {
        let edge = 12.0;
        if c.x < edge { wish.x -= 1.0; }
        if c.x > window.width() - edge { wish.x += 1.0; }
        if c.y < edge { wish.y += 1.0; }
        if c.y > window.height() - edge { wish.y -= 1.0; }
    }
    let fwd = ctrl.forward();
    let flat_fwd = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or_zero();
    let right = fwd.cross(Vec3::Y).normalize_or_zero();
    let dist = ctrl.distance;
    if wish != Vec2::ZERO {
        let dir = (right * wish.x + flat_fwd * wish.y).normalize_or_zero();
        ctrl.pivot += dir * dist * 1.1 * if shift { 2.0 } else { 1.0 } * dt;
    }
    if !blocked && scroll.delta.y != 0.0 {
        let notches = match scroll.unit {
            MouseScrollUnit::Line => scroll.delta.y,
            MouseScrollUnit::Pixel => scroll.delta.y / 40.0,
        };
        ctrl.distance = (ctrl.distance * (-notches * 0.12).exp()).clamp(18.0, 140.0);
    }
    let half = grid.0.size * 0.5 - 4.0;
    ctrl.pivot.x = ctrl.pivot.x.clamp(-half, half);
    ctrl.pivot.z = ctrl.pivot.z.clamp(-half, half);
    ctrl.pivot.y = grid.0.sample_height(ctrl.pivot.x, ctrl.pivot.z);
}

#[allow(clippy::too_many_arguments)]
fn rts_input(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    studio: Res<StudioState>,
    window: Single<&Window, With<PrimaryWindow>>,
    cam: Single<(&Camera, &GlobalTransform), With<EditorCamera>>,
    grid: Res<TerrainGrid>,
    units: Query<(Entity, &RtsUnit, &Transform, &SceneObject), Without<Deleted>>,
    movers: Query<Entity, (With<RtsUnit>, With<Mover>)>,
    mut egui: EguiContexts,
    selection: Res<RtsSelection>,
    mut drag: ResMut<RtsDrag>,
    mut queue: ResMut<StudioCommandQueue>,
) {
    if studio.mode != StudioMode::Playing {
        drag.start = None;
        return;
    }
    let mut sel = RtsSelection { units: selection.units.iter().copied().filter(|e| units.get(*e).is_ok()).collect() };
    let Some(cursor) = window.cursor_position() else { return };
    let mut destination = None;
    let blocked = egui.ctx_mut().map(|c| c.egui_wants_pointer_input() || c.is_pointer_over_egui()).unwrap_or(false);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    let keyboard_blocked = egui.ctx_mut().map(|c| c.egui_wants_keyboard_input()).unwrap_or(false);
    if !keyboard_blocked && keys.just_pressed(KeyCode::Escape) {
        sel.units.clear();
    }
    if !keyboard_blocked && keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]) && keys.just_pressed(KeyCode::KeyA) {
        sel.units = movers.iter().filter(|e| units.get(*e).is_ok_and(|(_, u, ..)| u.faction == RtsFaction::Epsilon)).collect();
    }
    let (camera, gtf) = *cam;

    if !blocked && !alt {
        if mouse.just_pressed(MouseButton::Left) {
            drag.start = Some(cursor);
            drag.cur = cursor;
        }
        if mouse.pressed(MouseButton::Left) && drag.start.is_some() {
            drag.cur = cursor;
        }
        if mouse.just_released(MouseButton::Left) && let Some(start) = drag.start.take() {
            let rect = Rect::from_corners(start, drag.cur);
            if rect.width().max(rect.height()) > 8.0 {
                let picked: Vec<Entity> = units
                    .iter()
                    .filter_map(|(e, _, tf, _)| camera.world_to_viewport(gtf, tf.translation + Vec3::Y).ok().map(|p| (e, p)))
                    .filter(|(_, p)| rect.contains(*p))
                    .map(|(e, _)| e)
                    .collect();
                if shift {
                    for e in picked {
                        if !sel.units.contains(&e) {
                            sel.units.push(e);
                        }
                    }
                } else {
                    sel.units = picked;
                }
            } else if let Ok(ray) = camera.viewport_to_world(gtf, cursor) {
                let pick = units
                    .iter()
                    .map(|(e, _, tf, so)| (e, ray_point_distance(&ray, tf.translation + Vec3::Y * 0.8), so.aabb_half_extents.max_element() * 0.7 + 0.6))
                    .filter(|(_, d, r)| d < r)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(e, ..)| e);
                match pick {
                    Some(e) if shift => {
                        if let Some(i) = sel.units.iter().position(|x| *x == e) {
                            sel.units.remove(i);
                        } else {
                            sel.units.push(e);
                        }
                    }
                    Some(e) => sel.units = vec![e],
                    None if !shift => sel.units.clear(),
                    None => {}
                }
            }
        }
        if mouse.just_pressed(MouseButton::Right) && !sel.units.is_empty() {
            let mobile: Vec<Entity> = sel.units.iter().copied().filter(|e| movers.get(*e).is_ok()).collect();
            if !mobile.is_empty()
                && let Ok(ray) = camera.viewport_to_world(gtf, cursor)
                && let Some(hit) = grid.0.raycast(ray.origin, *ray.direction)
            {
                destination = Some(hit);
            }
        }
    }
    if mouse.just_released(MouseButton::Left) { drag.start = None; }
    if sel.units != selection.units {
        queue.push(Cmd::Custom { name: "rts.select".into(), args: serde_json::json!({"entities": sel.units.iter().map(|e| e.to_bits()).collect::<Vec<_>>()} ).to_string() });
    }
    if let Some(hit) = destination {
        queue.push(Cmd::Custom { name: "rts.move_selected".into(), args: serde_json::json!({"to": [hit.x, hit.z]}).to_string() });
    }
}

fn draw_selection(
    studio: Res<StudioState>,
    grid: Res<TerrainGrid>,
    sel: Res<RtsSelection>,
    units: Query<(&Transform, &RtsUnit, &SceneObject), Without<Deleted>>,
    mut g: Gizmos<DefaultGizmoConfigGroup>,
) {
    if !studio.mode.in_session() {
        return;
    }
    for e in &sel.units {
        let Ok((tf, u, so)) = units.get(*e) else { continue };
        let r = so.aabb_half_extents.x.max(so.aabb_half_extents.z) + 0.3;
        let col = if u.faction == RtsFaction::Epsilon { Color::srgb(0.3, 1.0, 0.45) } else { Color::srgb(1.0, 0.3, 0.25) };
        let c = Vec2::new(tf.translation.x, tf.translation.z);
        let at = |a: f32| {
            let p = c + Vec2::from_angle(a) * r;
            Vec3::new(p.x, grid.0.sample_height(p.x, p.y) + 0.12, p.y)
        };
        const N: usize = 28;
        for i in 0..N {
            g.line(at(i as f32 / N as f32 * std::f32::consts::TAU), at((i + 1) as f32 / N as f32 * std::f32::consts::TAU), col);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_rect_needs_real_drag() {
        let click = Rect::from_corners(Vec2::new(100.0, 100.0), Vec2::new(103.0, 104.0));
        assert!(click.width().max(click.height()) <= 8.0, "small jitter is a click");
        let drag = Rect::from_corners(Vec2::new(100.0, 100.0), Vec2::new(180.0, 160.0));
        assert!(drag.width().max(drag.height()) > 8.0);
        assert!(drag.contains(Vec2::new(150.0, 130.0)));
        assert!(!drag.contains(Vec2::new(99.0, 130.0)));
    }
}