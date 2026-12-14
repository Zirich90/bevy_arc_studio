//! Project home, drawn inside the editor's existing primary egui pass.
use super::{
    BORDER, CHROME_BG, MUTED, TEAL, TEXT, UiData, dialogs, icons::Icon,
    i18n::{Lang, tr},
};
use crate::{
    projects::{Request, Template, valid_name},
    scene_file::Next,
};
use bevy::prelude::{ButtonInput, KeyCode};
use bevy_egui::egui::{self, Color32, RichText, pos2, vec2};

fn title(t: Template) -> &'static str {
    match t {
        Template::Grid => tr("Empty grid", "Пустая сетка"),
        Template::Alpine => tr("Alpine lake", "Горное озеро"),
        Template::Strategy => tr("RTS map", "Карта RTS"),
        Template::Camp => tr("RPG camp", "Лагерь RPG"),
    }
}

fn card(ui: &mut egui::Ui, t: Template, selected: bool, width: f32) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(width, 100.), egui::Sense::click());
    let p = ui.painter();
    let bg = match t {
        Template::Grid => Color32::from_rgb(29, 58, 65),
        Template::Alpine => Color32::from_rgb(86, 147, 164),
        Template::Strategy => Color32::from_rgb(48, 79, 65),
        Template::Camp => Color32::from_rgb(62, 58, 89),
    };
    p.rect_filled(rect, 7., bg);
    let pt = |x: f32, y: f32| pos2(rect.left() + x * width, rect.top() + y);
    let art = p.with_clip_rect(rect.shrink(2.).intersect(ui.clip_rect()));
    if matches!(t, Template::Grid | Template::Strategy) {
        for i in -8..=8 {
            let x = i as f32 * 0.17;
            for slope in [-0.65, 0.65] {
                art.line_segment(
                    [pt(x, 0.), pt(x + slope, 72.)],
                    (1., Color32::from_white_alpha(40)),
                );
            }
        }
        if t == Template::Strategy {
            for (x, y, c) in [(0.23, 22., TEAL), (0.76, 45., egui::Color32::LIGHT_RED)] {
                art.circle_stroke(pt(x, y), 12., (1.5, c));
                art.circle_filled(pt(x, y), 4., c);
            }
            for i in 0..9 {
                let x = 0.32 + i as f32 * 0.04;
                art.line_segment(
                    [
                        pt(x, 26. + (x - 0.32) * 40.),
                        pt(x + 0.02, 27. + (x - 0.32) * 40.),
                    ],
                    (1.5, TEXT),
                );
            }
        }
    } else {
        let night = t == Template::Camp;
        art.circle_filled(
            pt(0.76, 19.),
            10.,
            if night {
                TEXT
            } else {
                Color32::from_rgb(255, 219, 154)
            },
        );
        for (x, y, r) in [
            (0.16, 25., 0.36),
            (0.40, 9., 0.29),
            (0.60, 32., 0.31),
            (0.95, 18., 0.29),
        ] {
            art.add(egui::Shape::convex_polygon(
                vec![pt(x - r, 62.), pt(x, y), pt(x + r, 62.)],
                Color32::from_rgb(34, 63, 80),
                egui::Stroke::NONE,
            ));
            if !night {
                art.add(egui::Shape::convex_polygon(
                    vec![
                        pt(x - r * 0.3, y + (62. - y) * 0.3),
                        pt(x, y),
                        pt(x + r * 0.3, y + (62. - y) * 0.3),
                    ],
                    TEXT,
                    egui::Stroke::NONE,
                ));
            }
        }
        if night {
            for i in 0..18 {
                let x = i as f32 / 17.;
                let y = 27. + ((i * 13) % 27) as f32;
                art.add(egui::Shape::convex_polygon(
                    vec![pt(x - 0.06, 72.), pt(x, y), pt(x + 0.06, 72.)],
                    CHROME_BG,
                    egui::Stroke::NONE,
                ));
            }
            art.add(egui::Shape::convex_polygon(
                vec![pt(0.38, 67.), pt(0.5, 39.), pt(0.62, 67.)],
                Color32::from_rgb(244, 165, 72),
                egui::Stroke::NONE,
            ));
        } else {
            art.rect_filled(egui::Rect::from_min_max(pt(0., 56.), pt(1., 72.)), 0., TEAL);
        }
    }
    p.rect_filled(
        egui::Rect::from_min_max(pt(0., 67.), rect.max),
        egui::CornerRadius {
            sw: 7,
            se: 7,
            ..Default::default()
        },
        CHROME_BG,
    );
    p.text(
        pt(0.06, 83.),
        egui::Align2::LEFT_CENTER,
        title(t),
        egui::FontId::proportional(15.),
        TEXT,
    );
    if selected {
        p.circle_filled(pt(0.92, 83.), 5., TEAL);
    }
    p.rect_stroke(
        rect,
        7.,
        (
            if selected { 2. } else { 1. },
            if selected {
                TEAL
            } else if response.hovered() {
                MUTED
            } else {
                BORDER
            },
        ),
        egui::StrokeKind::Inside,
    );
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

pub(super) fn draw(ctx: &egui::Context, d: &mut UiData, keys: &ButtonInput<KeyCode>) {
    let home = &mut *d.projects;
    if d.browser.project_dialog(ctx, keys, home) {
        return;
    }
    let mut request = None;
    // Plugin overlays also use Foreground. Keep the launcher above them without touching game modules.
    let id = egui::Id::new("projects");
    dialogs::modal(ctx, id)
        .area(egui::Modal::default_area(id).order(egui::Order::Tooltip))
        .backdrop_color(CHROME_BG)
        .show(ctx, |ui| {
            let width = (ctx.viewport_rect().width() - 100.).clamp(320., 900.);
            ui.set_width(width);
            ui.set_height((ctx.viewport_rect().height() - 100.).clamp(240., 520.));
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("ARC").size(23.).strong().color(TEAL));
                ui.label(RichText::new("STUDIO").size(23.).color(TEXT));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(tr("Go to editor", "В редактор")).clicked() {
                        home.visible = false;
                    }
                    if ui.button(tr("Quick tour   F1", "Обучение   F1")).clicked() || keys.just_pressed(KeyCode::F1) {
                        home.visible = false;
                        d.guide.start();
                    }
                    ui.add_space(10.);
                    for (lang, text) in [(Lang::Ru, "RU"), (Lang::En, "EN")] {
                        if ui.selectable_label(d.layout.lang() == lang, text).clicked() {
                            d.layout.set_lang(lang);
                        }
                    }
                });
            });
            ui.add_space(13.);
            ui.separator();
            ui.add_space(12.);
            egui::ScrollArea::vertical()
                .max_height(ui.available_height())
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let narrow = width < 700.;
                    let col = if narrow {
                        width - 12.
                    } else {
                        (width - 40.) * 0.55
                    };
                    let mut body = |ui: &mut egui::Ui| {
                        ui.vertical(|ui| {
                            ui.set_width(col);
                            dialogs::heading(ui, Icon::GridPlus, tr("New project", "Новый проект"));
                            ui.add_space(7.);
                            for row in [
                                [Template::Grid, Template::Alpine],
                                [Template::Strategy, Template::Camp],
                            ] {
                                ui.horizontal(|ui| {
                                    for t in row {
                                        if card(ui, t, home.template == t, (col - 8.) * 0.5) {
                                            home.template = t;
                                            home.error.clear();
                                        }
                                    }
                                });
                            }
                            ui.weak(match home.template {
                                Template::Grid => tr(
                                    "128 m · Flat grid without scenery",
                                    "128 м · Плоская сетка без окружения",
                                ),
                                Template::Alpine => tr(
                                    "256 m · Mountains, forest and water",
                                    "256 м · Горы, лес и вода",
                                ),
                                Template::Strategy => tr(
                                    "512 m · Flat grid with an overhead view",
                                    "512 м · Ровная сетка с видом сверху",
                                ),
                                Template::Camp => tr(
                                    "256 m · Night forest and campfire",
                                    "256 м · Ночной лес и костёр",
                                ),
                            });
                            ui.add_space(6.);
                            ui.label(tr("Project name", "Название проекта"));
                            ui.add_sized(
                                [col, 27.],
                                egui::TextEdit::singleline(&mut home.name)
                                    .hint_text(tr("My world", "Мой мир")),
                            );
                            ui.label(tr("Parent folder", "Родительская папка"));
                            ui.horizontal(|ui| {
                                ui.add_sized([col - 90., 27.], egui::TextEdit::singleline(&mut home.parent));
                                if ui.button(tr("Browse…", "Обзор…")).clicked() {
                                    d.browser.pick_folder(&home.parent, false);
                                }
                            });
                            ui.add_space(7.);
                            let valid =
                                valid_name(home.name.trim()) && !home.parent.trim().is_empty();
                            if ui
                                .add_enabled(
                                    valid,
                                    dialogs::primary(tr("Create project", "Создать проект"))
                                        .min_size(vec2(col, 35.)),
                                )
                                .clicked()
                            {
                                request = Some(Request::Create {
                                    parent: home.parent.trim().into(),
                                    name: home.name.trim().into(),
                                    template: home.template,
                                });
                            }
                            if !valid && !home.name.is_empty() {
                                ui.weak(tr(
                                    "Enter a folder and a valid file name.",
                                    "Укажите папку и допустимое имя файла.",
                                ));
                            }
                        });
                        ui.add_space(20.);
                        ui.vertical(|ui| {
                            let right = if narrow { col } else { width - col - 40. };
                            ui.set_width(right);
                            dialogs::heading(ui, Icon::Rotate, tr("Recent projects", "Недавние проекты"));
                            ui.add_space(7.);
                            if home.recent.is_empty() {
                                ui.weak(tr(
                                    "Projects you create or open will appear here.",
                                    "Здесь появятся созданные и открытые проекты.",
                                ));
                            }
                            let mut forget = None;
                            for (i, p) in home.recent.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    let scene = p.last_scene.as_deref().and_then(|s| s.file_name()).and_then(|n| n.to_str()).unwrap_or("main.scn.json");
                                    let label = format!("{}   ·   {}   ·   {}", p.name, title(p.template), scene);
                                    if ui
                                        .add_sized(
                                            [right - 38., 29.],
                                            egui::Button::new(label).truncate(),
                                        )
                                        .on_hover_text(p.root.display().to_string())
                                        .clicked()
                                    {
                                        request = Some(Request::Open(p.root.clone()));
                                    }
                                    if ui
                                        .button("×")
                                        .on_hover_text(tr("Remove from list", "Убрать из списка"))
                                        .clicked()
                                    {
                                        forget = Some(i);
                                    }
                                });
                            }
                            if let Some(i) = forget {
                                home.forget(i);
                            }
                            ui.add_space(17.);
                            ui.separator();
                            ui.add_space(12.);
                            dialogs::heading(ui, Icon::Folder, tr("Open project", "Открыть проект"));
                            ui.weak(tr(
                                "Project folder or arc.project.json",
                                "Папка проекта или arc.project.json",
                            ));
                            ui.horizontal(|ui| {
                                ui.add_sized([right - 90., 27.], egui::TextEdit::singleline(&mut home.open_path)
                                    .hint_text("projects/…"));
                                if ui.button(tr("Browse…", "Обзор…")).clicked() {
                                    d.browser.pick_folder(&home.open_path, true);
                                }
                            });
                            if ui
                                .add_enabled(
                                    !home.open_path.trim().is_empty(),
                                    dialogs::primary(tr("Open", "Открыть"))
                                        .min_size(vec2(right, 32.)),
                                )
                                .clicked()
                            {
                                request = Some(Request::Open(home.open_path.trim().into()));
                            }
                        });
                    };
                    if narrow {
                        body(ui);
                    } else {
                        ui.horizontal_top(&mut body);
                    }
                    if !home.error.is_empty() {
                        ui.colored_label(egui::Color32::LIGHT_RED, &home.error);
                    }
                });
        });
    if keys.just_pressed(KeyCode::Escape) {
        home.visible = false;
    }
    if let Some(action) = request {
        home.error.clear();
        d.studio.request_scene_action(Next::Project(action));
    }
}
