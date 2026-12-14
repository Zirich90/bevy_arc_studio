//! Shared styling for blocking dialogs and movable editor windows.
use super::{
    BORDER, ON_SELECTED, PANEL_BG, SELECTED, TEAL,
    icons::{self, Icon},
};
use bevy_egui::egui;

pub(crate) fn frame(ctx: &egui::Context) -> egui::Frame {
    egui::Frame::window(&ctx.global_style())
        .inner_margin(16)
        .corner_radius(10)
        .stroke((1., BORDER))
}

pub(crate) fn modal(ctx: &egui::Context, id: egui::Id) -> egui::Modal {
    // A blocking prompt must remain readable even at zero panel opacity.
    egui::Modal::new(id)
        .frame(frame(ctx).fill(PANEL_BG))
        .backdrop_color(egui::Color32::from_black_alpha(135))
}

pub(crate) fn width(ctx: &egui::Context, preferred: f32) -> f32 {
    (ctx.viewport_rect().width() - 64.).clamp(240., preferred)
}

pub(crate) fn title(text: &str) -> egui::RichText {
    egui::RichText::new(text.to_uppercase())
        .strong()
        .size(14.)
        .color(ON_SELECTED)
}

pub(crate) fn heading(ui: &mut egui::Ui, icon: Icon, text: &str) {
    ui.horizontal(|ui| {
        ui.set_min_height(28.);
        icons::paint(ui, icon, 17., TEAL);
        ui.label(title(text).color(TEAL));
    });
    ui.separator();
}

pub(crate) fn primary(label: &str) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(label).strong().color(ON_SELECTED))
        .fill(SELECTED)
        .min_size(egui::vec2(92., 32.))
}

pub(crate) fn row(ui: &mut egui::Ui, name: &str, selected: bool) -> egui::Response {
    ui.add(
        egui::Button::selectable(selected, name)
            .truncate()
            .right_text("")
            .min_size(egui::vec2(ui.available_width(), 30.)),
    )
    .on_hover_text(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocking_prompt_stays_opaque_with_transparent_editor_panels() {
        let ctx = egui::Context::default();
        super::super::apply_style(&ctx, 0);
        assert_eq!(frame(&ctx).fill.a(), 0);
        fn has_panel(shape: &egui::Shape) -> bool {
            match shape {
                egui::Shape::Vec(shapes) => shapes.iter().any(has_panel),
                egui::Shape::Rect(r) => r.fill == PANEL_BG && r.rect.width() >= 420.,
                _ => false,
            }
        }
        let mut visible = false;
        for time in [0., 0.5, 1.] {
            let output = ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |ui| {
                    modal(ui.ctx(), "test_prompt".into()).show(ui.ctx(), |ui| {
                        ui.set_width(420.);
                        heading(ui, Icon::Save, "Save As");
                    });
                },
            );
            visible = output.shapes.iter().any(|s| has_panel(&s.shape));
            output.drop_without_applying_deltas();
        }
        assert!(visible);
    }

    #[test]
    fn long_command_rows_fit_small_dialogs_and_keep_the_entire_row_clickable() {
        let ctx = egui::Context::default();
        super::super::apply_style(&ctx, 100);
        for screen in [360., 640., 1280.] {
            let mut clicked = false;
            for pressed in [None, Some(true), Some(false)] {
                let pos = egui::pos2((screen - 64_f32).min(470.) - 9., 15.);
                let mut events = vec![egui::Event::PointerMoved(pos)];
                if let Some(pressed) = pressed {
                    events.push(egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    });
                }
                let mut bounds = egui::Rect::NOTHING;
                ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(screen, 600.),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        ui.set_width(width(ui.ctx(), 470.));
                        let r = row(ui, &"Команда ".repeat(24), true);
                        bounds = r.rect;
                        clicked |= r.clicked();
                    },
                )
                .drop_without_applying_deltas();
                assert_eq!(bounds.width(), (screen - 64.).min(470.));
                assert_eq!(bounds.height(), 30.);
            }
            assert!(clicked);
        }
    }
}
