//! Opt-in editor tour. Progress is local to the UI and never part of a scene.
use super::{
    EMERALD, TEAL, UiData,
    i18n::tr,
    layout::{Panel, Workspace},
};
use super::{icon_chip, icons::Icon};
use crate::mcp_commands::StudioCommand as Cmd;
use crate::ui_assets::Placing;
use bevy::prelude::*;
use bevy_egui::egui;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Step {
    Camera,
    Place,
    Select,
    Save,
}

const STEPS: [Step; 4] = [Step::Camera, Step::Place, Step::Select, Step::Save];

#[derive(Default, Resource)]
pub(crate) struct Guide {
    page: Option<usize>,
    initial_count: Option<usize>,
    camera: Option<(Vec3, f32, f32, f32)>,
    selection: Option<(Entity, Transform)>,
    save_baseline: Option<u64>,
    document: u64,
    dismissed: bool,
    completed: [bool; STEPS.len()],
    tour_preview: Option<Placing>,
}

impl Guide {
    pub(crate) fn open(&self) -> bool {
        self.page.is_some()
    }
    pub(crate) fn start(&mut self) {
        self.completed.fill(false);
        self.go(Some(0));
    }
    pub(crate) fn toggle(&mut self) {
        if self.open() {
            self.go(None);
        } else {
            self.start();
        }
    }
    fn go(&mut self, page: Option<usize>) {
        self.page = page.filter(|&i| i < STEPS.len());
        self.initial_count = None;
        self.camera = None;
        self.selection = None;
        self.save_baseline = None;
        if let Some(i) = self.page {
            self.completed[i..].fill(false);
        }
    }
    fn sync_document(&mut self, loads: u64) {
        if self.document != loads {
            *self = Self {
                document: loads,
                ..default()
            };
        }
    }

    fn observe(
        &mut self,
        step: Step,
        camera: Option<(Vec3, f32, f32, f32)>,
        count: usize,
        selected: Option<(Entity, Transform)>,
        saves: u64,
        dirty: bool,
    ) {
        let Some(i) = self.page else { return };
        let done = match step {
            Step::Camera => camera.is_some_and(|pose| *self.camera.get_or_insert(pose) != pose),
            Step::Place => self.object_added(count),
            Step::Select => {
                if self.selection.map(|s| s.0) != selected.map(|s| s.0) {
                    self.selection = selected;
                }
                self.selection != selected
            }
            Step::Save => saves > *self.save_baseline.get_or_insert(saves) && !dirty,
        };
        self.completed[i] = done;
        if done && step != Step::Save {
            self.go(Some(i + 1));
            if step == Step::Select {
                self.save_baseline = Some(saves);
            }
            if step == Step::Place {
                self.selection = selected;
            }
            if step == Step::Camera {
                self.initial_count = Some(count);
            }
        }
    }

    fn release_preview(&mut self, placing: &mut Option<Placing>) {
        if self.tour_preview != *placing {
            self.tour_preview = None;
        } else if self.tour_preview.is_some()
            && !matches!(
                self.page.map(|i| STEPS[i]),
                Some(Step::Place | Step::Select)
            )
        {
            *placing = None;
            self.tour_preview = None;
        }
    }

    fn object_added(&mut self, count: usize) -> bool {
        count > *self.initial_count.get_or_insert(count)
    }
}

pub(crate) fn hint(placing: bool, selected: bool, dirty: bool) -> &'static str {
    if placing {
        tr(
            "Click to place · Esc to cancel",
            "ЛКМ поставить · Esc отменить",
        )
    } else if selected {
        tr(
            "F focus · W move · E rotate · R scale",
            "F фокус · W сдвиг · E вращение · R размер",
        )
    } else if dirty {
        tr(
            "Ctrl+S save · Ctrl+Z undo",
            "Ctrl+S сохранить · Ctrl+Z отменить",
        )
    } else {
        tr(
            "Wheel to zoom · Alt + drag to orbit",
            "Колесо — масштаб · Alt + ЛКМ — обзор",
        )
    }
}

pub(crate) fn empty_grid(d: &UiData) -> bool {
    !d.spec.terrain_enabled
        && d.objs.is_empty()
        && d.tiles.is_empty()
        && matches!(d.layout.context(), None | Some(Workspace::Scene))
        && !d
            .projects
            .active
            .as_ref()
            .is_some_and(|p| p.template == crate::projects::Template::Strategy)
}

fn arm(d: &mut UiData, kind: &str, label: &str) {
    d.studio.tool = crate::editor_registry::TOOL_SELECT.into();
    d.water.picking = false;
    d.assets.dragging = false;
    d.assets.placing = Some(Placing::Object {
        kind: kind.into(),
        label: label.into(),
        model: None,
    });
    if d.guide.open() {
        d.guide.tour_preview = d.assets.placing.clone();
    }
}

fn first_actions(ctx: &egui::Context, viewport: egui::Rect, d: &mut UiData) {
    if d.guide.dismissed
        || d.assets.placing.is_some()
        || !d.studio.gizmo_active()
        || d.water.picking
        || !empty_grid(d)
        || viewport.width() < 285.
        || viewport.height() < 195.
    {
        return;
    }
    let width = (viewport.width() - 52.).min(408.);
    egui::Area::new("first_actions".into())
        .movable(false)
        .pivot(egui::Align2::CENTER_TOP)
        .fixed_pos(viewport.center_top() + egui::vec2(0., 20.))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(super::PANEL_BG)
                .corner_radius(10)
                .stroke((1., super::BORDER))
                .inner_margin(14)
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.horizontal(|ui| {
                        ui.heading(tr("Your first object", "Первый объект"));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if super::icons::button(
                                ui,
                                false,
                                Icon::Close,
                                tr("Hide for this scene", "Скрыть для этой сцены"),
                                20.,
                            )
                            .clicked()
                            {
                                d.guide.dismissed = true;
                            }
                        });
                    });
                    ui.weak(tr(
                        "Pick an object, then click on the grid. Esc cancels.",
                        "Выберите объект и щёлкните по сетке. Esc отменяет выбор.",
                    ));
                    ui.add_space(5.);
                    ui.horizontal_wrapped(|ui| {
                        if icon_chip(
                            ui,
                            true,
                            Icon::Objects,
                            tr("Pine", "Сосна"),
                            tr("Preview a pine", "Показать сосну на сетке"),
                        )
                        .clicked()
                        {
                            arm(d, "pine", "Pine");
                        }
                        if icon_chip(
                            ui,
                            false,
                            Icon::Cube,
                            tr("Boulder", "Валун"),
                            tr("Preview a boulder", "Показать валун на сетке"),
                        )
                        .clicked()
                        {
                            arm(d, "boulder", "Boulder");
                        }
                        if icon_chip(
                            ui,
                            false,
                            Icon::Folder,
                            tr("Models", "Модели"),
                            tr(
                                "Choose GLB or glTF from the catalog",
                                "Выбрать GLB или glTF в каталоге",
                            ),
                        )
                        .clicked()
                        {
                            d.assets.show_models();
                            d.layout.open(Panel::Assets);
                            d.guide.dismissed = true;
                        }
                    });
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .button(tr("Create landscape", "Создать ландшафт"))
                            .on_hover_text(tr(
                                "Generate terrain and vegetation. Ctrl+Z to undo.",
                                "Создать рельеф и растительность. Ctrl+Z для отмены.",
                            ))
                            .clicked()
                        {
                            d.queue.push(Cmd::SetSpec {
                                field: "terrain_enabled".into(),
                                value: 1.,
                            });
                        }
                        if ui.button(tr("Guided tour   F1", "Обучение   F1")).clicked() {
                            d.guide.start();
                        }
                    });
                });
        });
}

pub(super) fn draw(
    ctx: &egui::Context,
    viewport: egui::Rect,
    d: &mut UiData,
    keys: &ButtonInput<KeyCode>,
) {
    d.guide.sync_document(d.studio.file.loads);
    if keys.just_pressed(KeyCode::F1) && !ctx.egui_wants_keyboard_input() {
        d.guide.toggle();
    }
    d.guide.release_preview(&mut d.assets.placing);
    let Some(i) = d.guide.page else {
        first_actions(ctx, viewport, d);
        return;
    };
    let camera = d
        .cam
        .single()
        .ok()
        .map(|c| (c.pivot, c.yaw, c.pitch, c.distance));
    let selected = d
        .sel
        .primary
        .and_then(|e| d.objs.get(e).ok())
        .map(|(e, tf, ..)| (e, *tf));
    let count = if STEPS[i] == Step::Place || STEPS[i] == Step::Camera {
        d.objs.iter().filter(|(.., user)| user.is_some()).count()
    } else {
        0
    };
    d.guide.observe(
        STEPS[i],
        camera,
        count,
        selected,
        d.studio.file.saves,
        d.studio.scene_dirty,
    );
    let Some(i) = d.guide.page else { return };
    let step = STEPS[i];
    let mut open = true;
    egui::Window::new(super::dialogs::title(tr("Quick tour", "Обучение")))
        .frame(super::dialogs::frame(ctx))
        .id(egui::Id::new("studio_tour"))
        .default_pos(viewport.left_top() + egui::vec2(14., 14.))
        .resizable(false)
        .collapsible(false)
        .open(&mut open)
        .show(ctx, |ui| {
            page(ui, d, step, i);
        });
    if !open {
        d.guide.go(None);
    }
    d.guide.release_preview(&mut d.assets.placing);
}

fn page(ui: &mut egui::Ui, d: &mut UiData, step: Step, i: usize) {
    ui.set_width(super::dialogs::width(ui.ctx(), 342.));
    let title = match step {
        Step::Camera => tr("Explore the scene", "Осмотр сцены"),
        Step::Place => tr("Place an object", "Размещение объекта"),
        Step::Select => tr("Edit the selection", "Работа с выделением"),
        Step::Save => tr("Save and play", "Сохранение и запуск"),
    };
    ui.horizontal(|ui| {
        ui.colored_label(TEAL, format!("{} / {}", i + 1, STEPS.len()));
        ui.strong(title);
    });
    ui.add(
        egui::ProgressBar::new(
            d.guide.completed.iter().filter(|&&v| v).count() as f32 / STEPS.len() as f32,
        )
        .desired_height(4.)
        .fill(TEAL),
    );
    match step {
        Step::Camera => {
            ui.label(tr(
                "Move the camera with an arrow key or zoom with the wheel over the scene.",
                "Нажмите стрелку на клавиатуре или прокрутите колесо мыши над сценой.",
            ));
            ui.weak(tr(
                "Alt + drag to orbit. Right mouse + WASD to fly. The tour follows your actions.",
                "Alt + ЛКМ вращает камеру, ПКМ + WASD включает полёт. Шаги меняются автоматически.",
            ));
        }
        Step::Place => {
            if d.assets.placing.is_some() {
                ui.label(tr(
                    "Click on the ground to place your object. Esc cancels the preview.",
                    "Щёлкните по земле, чтобы поставить объект. Esc отменит предпросмотр.",
                ));
            } else {
                ui.label(tr("Add an object to this scene. Click below for a preview or drag a model from the catalog.","Добавьте объект в текущую сцену. Выберите сосну или перетащите модель из каталога."));
                if ui.button(tr("Preview pine", "Выбрать сосну")).clicked() {
                    arm(d, "pine", "Pine");
                }
            }
            ui.weak(tr(
                "Ctrl+Z undoes placement. Hold Shift to repeat.",
                "Ctrl+Z отменяет установку. Shift позволяет поставить несколько объектов.",
            ));
            if d.layout.supports_assets() {
                if !d.layout.visible(Panel::Assets)
                    && ui.button(tr("Open assets", "Открыть каталог")).clicked()
                {
                    d.layout.open(Panel::Assets);
                }
            } else if ui
                .button(tr("Switch to Scene", "Перейти в «Сцену»"))
                .clicked()
            {
                d.layout.choose(Workspace::Scene);
            }
        }
        Step::Select => {
            if let Some((e, tf)) = d.guide.selection {
                ui.label(tr("Drag a colored axis, edit the transform in the inspector, or try a small move.","Потяните за цветную ось, измените свойства в инспекторе или попробуйте сдвиг."));
                if ui
                    .button(tr("Move 2 m along X", "Сдвинуть на 2 м по X"))
                    .clicked()
                    && let Ok((_, _, obj, _)) = d.objs.get(e)
                {
                    d.queue.push(Cmd::SetTransform {
                        id: Some(obj.id),
                        pos: Some(tf.translation + Vec3::X * 2.),
                        rot_deg: None,
                        scale: None,
                        drop_to_ground: false,
                    });
                }
                ui.weak(tr(
                    "W move · E rotate · R scale · Ctrl+Z undo",
                    "W сдвиг · E вращение · R масштаб · Ctrl+Z отмена",
                ));
            } else {
                ui.label(tr(
                    "Select an object in the scene or hierarchy to edit it.",
                    "Выберите объект на сцене или в дереве, чтобы изменить его.",
                ));
                if ui.button(tr("Preview pine", "Выбрать сосну")).clicked() {
                    arm(d, "pine", "Pine");
                }
            }
        }
        Step::Save => {
            if d.guide.completed[i] {
                ui.colored_label(EMERALD, tr("Scene saved", "Сцена сохранена"));
                let name = std::path::Path::new(&d.studio.scene_path)
                    .file_name()
                    .and_then(|v| v.to_str())
                    .unwrap_or(&d.studio.scene_path);
                ui.add(egui::Label::new(name).truncate())
                    .on_hover_text(&d.studio.scene_path);
                if d.guide.completed.iter().all(|&v| v) {
                    ui.strong(tr(
                        "All four tasks complete!",
                        "Все четыре задания выполнены!",
                    ));
                }
                ui.label(tr(
                    "F5 starts play. F6 pauses or resumes. Shift+F5 returns to the editor.",
                    "F5 — запуск, F6 — пауза, Shift+F5 — обратно в редактор.",
                ));
            } else {
                ui.label(tr(
                    "Save this scene with Ctrl+S or choose a new name for a copy.",
                    "Сохраните сцену по Ctrl+S или задайте новое имя для копии.",
                ));
                ui.horizontal(|ui| {
                    if ui.button(tr("Save", "Сохранить")).clicked() {
                        crate::ui_toolbar::save_current(d);
                    }
                    if ui.button(tr("Save as…", "Сохранить как…")).clicked() {
                        d.studio.save_as();
                    }
                });
                ui.weak(tr(
                    "Recovery copies leave your original file unchanged.",
                    "Автокопия оставляет исходный файл без изменений.",
                ));
            }
        }
    }
    ui.separator();
    ui.collapsing(tr("Shortcuts", "Горячие клавиши"), |ui| {
        egui::Grid::new("tour_keys").show(ui, |ui| {
            for (key, text) in [
                ("Ctrl+K", tr("Search commands", "Поиск команд")),
                ("Ctrl+Z / Ctrl+Y", tr("Undo / redo", "Отменить / повторить")),
                ("Ctrl+S", tr("Save scene", "Сохранить сцену")),
                (
                    "Ctrl+Shift+1/2/3",
                    tr("Switch layouts", "Сменить интерфейс"),
                ),
                ("F1", tr("Toggle tour", "Открыть / закрыть обучение")),
            ] {
                ui.monospace(key);
                ui.label(text);
                ui.end_row();
            }
        });
    });
    ui.horizontal(|ui| {
        if ui
            .add_enabled(i > 0, egui::Button::new(tr("Back", "Назад")))
            .clicked()
        {
            d.guide.go(i.checked_sub(1));
        }
        let last = i + 1 == STEPS.len();
        if ui
            .add(super::dialogs::primary(if last {
                if d.guide.completed[i] {
                    tr("Finish", "Готово")
                } else {
                    tr("Close", "Закрыть")
                }
            } else {
                tr("Skip step", "Пропустить шаг")
            }))
            .clicked()
        {
            d.guide.go(Some(i + 1));
        }
        if !last && ui.button(tr("Close", "Закрыть")).clicked() {
            d.guide.go(None);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_the_tour_cancels_only_its_own_preview() {
        let mut guide = Guide::default();
        let mut placing = Some(Placing::Model("model:sample.glb".into()));
        guide.go(Some(1));
        guide.tour_preview = placing.clone();
        guide.release_preview(&mut placing);
        assert!(placing.is_some());
        guide.go(None);
        guide.release_preview(&mut placing);
        assert!(placing.is_none());
        guide.tour_preview = Some(Placing::Model("model:sample.glb".into()));
        placing = Some(Placing::Prefab("pair".into()));
        guide.release_preview(&mut placing);
        assert!(matches!(placing, Some(Placing::Prefab(_))));
    }

    #[test]
    fn only_real_changes_advance_the_tour() {
        let mut g = Guide::default();
        g.start();
        let pose = (Vec3::ZERO, 0., 0., 30.);
        for _ in 0..2 {
            g.observe(Step::Camera, Some(pose), 3, None, 1, false);
        }
        assert_eq!(g.page, Some(0));
        g.observe(
            Step::Camera,
            Some((Vec3::X, 0., 0., 30.)),
            3,
            None,
            1,
            false,
        );
        assert_eq!(g.page, Some(1));
        g.observe(Step::Place, None, 3, None, 1, false);
        assert_eq!(g.page, Some(1));
        let e = Entity::PLACEHOLDER;
        let selected = Some((e, Transform::IDENTITY));
        g.observe(Step::Place, None, 4, selected, 1, true);
        assert_eq!(g.page, Some(2));
        g.observe(Step::Select, None, 4, None, 1, true);
        g.observe(Step::Select, None, 4, selected, 1, true);
        assert_eq!(g.page, Some(2));
        g.observe(
            Step::Select,
            None,
            4,
            Some((e, Transform::from_translation(Vec3::X))),
            1,
            true,
        );
        assert_eq!(g.page, Some(3));
        g.observe(Step::Save, None, 4, None, 1, false);
        assert!(!g.completed[3]);
        g.observe(Step::Save, None, 4, None, 2, false);
        assert!(g.completed.iter().all(|v| *v));
        g.observe(Step::Save, None, 4, None, 2, true);
        assert!(!g.completed[3]);
    }

    #[test]
    fn skipped_tasks_do_not_count_and_back_resets_progress() {
        let mut g = Guide::default();
        g.start();
        g.go(Some(3));
        g.observe(Step::Save, None, 0, None, 1, false);
        g.observe(Step::Save, None, 0, None, 2, false);
        assert_eq!(g.completed, [false, false, false, true]);
        g.go(Some(2));
        assert_eq!(g.completed, [false; 4]);
    }

    #[test]
    fn dismiss_is_local_to_document_and_reopening_the_same_file_resets_it() {
        let mut g = Guide::default();
        g.sync_document(2);
        g.dismissed = true;
        g.start();
        g.sync_document(2);
        assert!(g.dismissed && g.open());
        g.sync_document(3);
        assert!(!g.dismissed && !g.open());
    }

    #[test]
    fn cancelled_and_failed_saves_do_not_complete_a_task() {
        let mut s = crate::studio::StudioState::default();
        s.save_as();
        s.cancel_file_action();
        s.finish_io("failed.scn.json", true, false);
        s.finish_io("missing.scn.json", false, false);
        assert_eq!((s.file.loads, s.file.saves), (0, 0));
        s.finish_io("ok.scn.json", true, true);
        assert_eq!((s.file.loads, s.file.saves), (0, 1));
        s.finish_io("ok.scn.json", false, true);
        assert_eq!((s.file.loads, s.file.saves), (1, 1));
    }

    #[test]
    fn tour_is_opt_in_and_restarts_after_close_or_finish() {
        let mut guide = Guide::default();
        assert!(!guide.open());
        guide.toggle();
        assert_eq!(guide.page, Some(0));
        guide.go(Some(2));
        guide.toggle();
        assert!(!guide.open());
        guide.start();
        assert_eq!(guide.page, Some(0));
        guide.go(Some(STEPS.len()));
        assert!(!guide.open());
    }

    #[test]
    fn placement_feedback_tracks_undo_and_resets_on_reentry() {
        let mut guide = Guide::default();
        guide.go(Some(1));
        assert!(!guide.object_added(12));
        assert!(guide.object_added(13));
        assert!(!guide.object_added(12));
        guide.go(Some(2));
        guide.go(Some(1));
        assert!(!guide.object_added(15));
    }

    #[test]
    fn placement_cancel_hint_takes_priority_over_selection_and_save() {
        assert!(hint(true, true, true).contains("Esc"));
        assert!(hint(false, true, true).contains("W"));
        assert!(hint(false, false, true).contains("Ctrl+S"));
        assert!(hint(false, false, false).contains("Alt"));
    }
}
