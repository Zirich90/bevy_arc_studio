//! Top toolbar: mode switch, tools, camera, history, scene presets, scene JSON.

use bevy::prelude::{ButtonInput, KeyCode};
use bevy_egui::egui;

use crate::arc_core::WorldPreset;
use crate::editor_registry::TOOL_SELECT;
use crate::gizmo_3d::GizmoMode;
use crate::mcp_commands::StudioCommand as Cmd;
use crate::studio::{CamStyle, StudioMode};
use crate::ui::i18n::{self, tr};
use crate::ui::icons::{self, Icon};
use crate::ui::*;

use crate::scene_file::{Dialog, Next};

fn scene_name(d: &UiData) -> String {
    std::path::Path::new(&d.studio.scene_path)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| tr("Untitled scene", "Безымянная сцена").into())
}

fn logo(ui: &mut egui::Ui) {
    heading(ui, egui::RichText::new("ARC").color(TEAL).size(20.0));
    heading(ui, egui::RichText::new("STUDIO").color(TEXT).size(16.0));
    ui.add_space(6.0);
}

fn transport(ui: &mut egui::Ui, d: &mut UiData) {
    let mode = d.studio.mode;
    egui::Frame::new().fill(PANEL_BG).corner_radius(6.0).inner_margin(egui::Margin::same(2)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if icons::button(ui, mode == StudioMode::Playing, Icon::Play, tr("Play (F5)", "Пуск (F5)"), 30.0).clicked() {
                d.studio.mode = StudioMode::Playing;
            }
            if icons::button(ui, mode == StudioMode::Paused, Icon::Pause, tr("Pause (F6)", "Пауза (F6)"), 30.0).clicked() && mode.in_session() {
                d.studio.mode = if mode == StudioMode::Paused { StudioMode::Playing } else { StudioMode::Paused };
            }
            if icons::button(ui, false, Icon::Stop, tr("Stop (Shift+F5)", "Стоп (Shift+F5)"), 30.0).clicked() {
                d.studio.mode = StudioMode::Edit;
            }
        });
    });
}

fn settings_menu(ui: &mut egui::Ui, d: &mut UiData) {
    icons::paint(ui, Icon::Gear, 14.0, ui.style().visuals.text_color());
    let focus = d.layout.active() == layout::Layout::Focus;
    ui.menu_button(if focus { tr("UI", "Интерфейс") } else { tr("Settings", "Настройки") }, |ui| {
        if focus {
            ui.menu_button(tr("Layout", "Раскладка"), |ui| layout::menu(ui, &mut d.layout));
            ui.menu_button(tr("Panels", "Панели"), |ui| {
                layout::panels(ui, &mut d.layout);
                ui.separator();
                for p in d.reg.panels(crate::editor_registry::PanelLocation::RightInspector) {
                    if ui.button(i18n::label(p.title)).clicked() {
                        d.layout.show_focus_panel(p.id);
                        ui.close();
                    }
                }
            });
            ui.horizontal(|ui| {
                icons::paint(ui, Icon::Stats, 16., TEAL);
                ui.checkbox(&mut d.studio.show_stats, tr("Status bar", "Строка состояния"));
            });
            ui.separator();
        }
        ui.menu_button(tr("Environment & Quality", "Окружение и качество"), |ui| crate::ui_hud::controls(ui, d));
        ui.menu_button(tr("Language", "Язык"), |ui| {
            if ui.selectable_label(d.layout.lang() == crate::ui::i18n::Lang::En, "English").clicked() {
                d.layout.set_lang(crate::ui::i18n::Lang::En);
                ui.close();
            }
            if ui.selectable_label(d.layout.lang() == crate::ui::i18n::Lang::Ru, "Русский").clicked() {
                d.layout.set_lang(crate::ui::i18n::Lang::Ru);
                ui.close();
            }
        });
        let mut opacity = d.layout.panel_opacity();
        ui.label(tr("Panel opacity", "Непрозрачность панелей"));
        if studio_slider(ui, egui::Slider::new(&mut opacity, 0..=100).suffix("%")).changed() {
            d.layout.set_panel_opacity(opacity);
        }
        ui.separator();
        if ui.button(tr("Separate Game", "Отдельная игра")).clicked() {
            crate::game_process::toggle_panel(ui.ctx());
            ui.close();
        }
    });
}

fn scene_menu(ui: &mut egui::Ui, d: &mut UiData) {
    let name = scene_name(d);
    let title = if name.chars().count() > 24 {
        format!("{}…", name.chars().take(23).collect::<String>())
    } else {
        name.clone()
    };
    ui.menu_button(format!("{} {title}", tr("Scene:", "Сцена:")), |ui| {
        file_actions(ui, d);
    }).response.on_hover_text(name);
}

fn focus_header(ui: &mut egui::Ui, d: &mut UiData, width: f32) {
    ui.horizontal_wrapped(|ui| {
        if width >= 970. { logo(ui); ui.add_space(24.); }
        scene_menu(ui, d);
        if d.studio.scene_dirty {
            ui.colored_label(AMBER, "●").on_hover_text(tr("Unsaved changes", "Есть изменения"));
        }
        if width >= 1140. && let Some(project) = &d.projects.active {
            ui.add_sized([112., 24.], egui::Label::new(&project.name).truncate()).on_hover_text(project.root.display().to_string());
        }
        if width >= 970. { reserve_right(ui, width * 0.56); }
        transport(ui, d);
        if width >= 970. { reserve_right(ui, (width * 0.34).max(382.)); }
        let tip = tr("Command Palette (Ctrl+K)", "Палитра команд (Ctrl+K)");
        let search = if width >= 970. {
            icon_chip(ui, false, Icon::Search, tr("Search commands   Ctrl+K", "Поиск команд   Ctrl+K"), tip)
        } else { icons::button(ui, false, Icon::Search, tip, 30.) };
        if search.clicked() { layout::open_palette(&mut d.layout); }
        if width >= 970. { reserve_right(ui, 134.); }
        settings_menu(ui, d);
    });
}

/// Draws the panel; returns its bottom edge (screen y) so the HUD can sit underneath.
pub fn draw(ui: &mut egui::Ui, d: &mut UiData) -> f32 {
    let mode = d.studio.mode;
    let (accent, banner) = match mode {
        StudioMode::Playing => (EMERALD, Some(tr("PLAY MODE ACTIVE (Changes will revert on Stop)", "Игра · Изменения отменятся после остановки"))),
        StudioMode::Paused => (AMBER, Some(tr("PAUSED - PLAY MODE ACTIVE (Changes will revert on Stop)", "Пауза · Изменения отменятся после остановки"))),
        StudioMode::Edit => (BORDER, None),
    };
    let frame = egui::Frame::new().fill(CHROME_BG).stroke(egui::Stroke::new(if banner.is_some() { 2.5 } else { 1.0 }, accent)).inner_margin(egui::Margin::symmetric(10, 6));
    let width = ui.ctx().viewport_rect().width();
    let compact = width < 1450. || (d.layout.active() == layout::Layout::Classic && i18n::get() == i18n::Lang::Ru && width < 1570.);
    let focus = d.layout.active() == layout::Layout::Focus && !mode.in_session();
    let smart = d.layout.active() == layout::Layout::Smart && !mode.in_session();
    let frame = if mode.in_session() { frame } else {
        frame.inner_margin(d.layout.active().toolbar_padding(ui.ctx().viewport_rect().size()))
    };
    let out = egui::Panel::top("toolbar").frame(frame).show(ui, |ui| {
        if focus {
            focus_header(ui, d, width);
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if width >= 970. { logo(ui); }
            if smart { scene_menu(ui, d); }
            if width >= 1140. && let Some(project) = &d.projects.active {
                ui.add_sized([130., 24.], egui::Label::new(egui::RichText::new(&project.name).color(TEAL)).truncate()).on_hover_text(project.root.display().to_string());
            }
            if !mode.in_session() {
                if smart {
                    ui.menu_button(tr("Menu", "Меню"), |ui| menus(ui, d));
                    if width >= 1080. {
                        reserve_right(ui, if i18n::get() == i18n::Lang::Ru { 532. } else { 454. });
                    }
                } else { ui.scope(|ui| {
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                    menus(ui, d);
                }); }
                if d.layout.active() == layout::Layout::Classic && width >= 1100. {
                    // Leave room for the layout selector, playback, save and settings in both languages.
                    reserve_right(ui, if i18n::get() == i18n::Lang::Ru { 490. } else { 420. });
                }
                let layout = d.layout.active().label();
                ui.menu_button(layout, |ui| crate::ui::layout::menu(ui, &mut d.layout));
            }
            vsep(ui);
            transport(ui, d);
            if mode == StudioMode::Playing && ui.button(tr("Stop (Tab)", "Стоп (Tab)")).clicked() {
                d.studio.mode = StudioMode::Edit;
            }
            if !mode.in_session() {
                let tip = tr("Save scene (Ctrl+S)", "Сохранить сцену (Ctrl+S)");
                let save = if width < 970. { icons::button(ui, d.studio.scene_dirty, Icon::Save, tip, 28.) }
                        else { icon_chip(ui, d.studio.scene_dirty, Icon::Save, tr("Save Scene", "Сохранить сцену"), tip) };
                if save.clicked() { save_current(d); }
                if d.studio.scene_dirty && d.layout.active() != crate::ui::layout::Layout::Classic {
                    ui.colored_label(AMBER, "●").on_hover_text(format!("{} · {}",scene_name(d),tr("Unsaved changes","Есть изменения")));
                }
                settings_menu(ui, d);
            }
            if let Some(b) = banner {
                ui.add_space(12.0);
                ui.label(egui::RichText::new(b).strong().color(accent).size(12.5));
            }
        });
        if mode.in_session() {
            ui.horizontal(|ui| {
                ui.label(tr("Behavior signal", "Сигнал поведения"));
                let id = ui.id().with("behavior_signal");
                let mut signal = ui.data_mut(|data| data.get_temp::<String>(id)).unwrap_or_else(|| "demo.hide".into());
                ui.add(egui::TextEdit::singleline(&mut signal).desired_width(180.0));
                if ui.add_enabled(mode == StudioMode::Playing && !signal.trim().is_empty(), egui::Button::new(tr("Emit", "Отправить"))).clicked() {
                    d.queue.push(Cmd::Custom { name: "behavior.emit".into(), args: serde_json::json!({"signal": signal}).to_string() });
                }
                ui.data_mut(|data| data.insert_temp(id, signal));
            });
            return;
        }
        match d.layout.active() {
            crate::ui::layout::Layout::Smart => {
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    crate::ui::layout::workspaces(ui, &mut d.layout);
                    if width >= 1200. {
                        let label = layout::workspace_label(d.layout.workspace());
                        reserve_right(ui, if i18n::get() == i18n::Lang::Ru { 444. } else { 340. });
                        ui.weak(format!("{} {label}", tr("Workspace:", "Рабочее пространство:")));
                    }
                    ui.menu_button(tr("Tools", "Инструменты"), |ui| tools(ui, d, true));
                    side_switch(ui, &mut d.layout, width);
                });
            }
            crate::ui::layout::Layout::Classic => {
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    tools(ui, d, compact);
                    if !compact { reserve_right(ui, if i18n::get() == i18n::Lang::Ru { 310. } else { 260. }); }
                    vsep(ui);
                    camera_menu(ui, d, compact);
                    ui.menu_button(tr("Lighting", "Освещение"), |ui| crate::ui_hud::controls(ui, d));
                    side_switch(ui, &mut d.layout, width);
                });
            }
            crate::ui::layout::Layout::Focus => {}
        }
    });
    out.response.rect.bottom()
}

fn side_switch(ui: &mut egui::Ui, layout: &mut layout::LayoutState, width: f32) {
    if layout.shared_side(width) {
        vsep(ui);
        ui.selectable_value(&mut layout.compact_tree, true, tr("Tree", "Дерево"));
        ui.selectable_value(&mut layout.compact_tree, false, tr("Inspector", "Инспектор"));
    }
}

pub(crate) fn tools(ui: &mut egui::Ui, d: &mut UiData, compact: bool) {
    transform_tools(ui, d, compact);
    for t in d.reg.tools().into_iter().filter(|t| t.id != TOOL_SELECT).cloned().collect::<Vec<_>>() {
        let name = i18n::label(t.label);
        let shown = t.hotkey.map_or_else(|| name.to_string(), |k| format!("{name} ({})", key_label(k)));
        let kind = match t.id {
            "terrain_brush" => Icon::Brush,
            "level_builder" => Icon::Cube,
            _ => Icon::Objects,
        };
        let tip = format!("{shown} · {}", i18n::label(t.hint));
        let response = if compact { icons::button(ui, d.studio.tool == t.id, kind, &tip, 30.0) } else { icon_chip(ui, d.studio.tool == t.id, kind, &shown, &tip) };
        if response.clicked() {
            d.queue.push(Cmd::SetTool { id: t.id.to_string() });
        }
    }
    if compact {
        if icons::button(ui, d.gz.snap_ground, Icon::Grid, tr("Snap to Ground", "Привязка к земле"), 30.0).clicked() {
            d.queue.push(Cmd::SetGizmo { mode: None, snap_ground: Some(!d.gz.snap_ground), align_normal: None });
        }
        if icons::button(ui, d.gz.align_normal, Icon::GridPlus, tr("Align to Normal", "Выровнять по нормали"), 30.0).clicked() {
            d.queue.push(Cmd::SetGizmo { mode: None, snap_ground: None, align_normal: Some(!d.gz.align_normal) });
        }
    } else {
        ui.menu_button(tr("Snapping", "Привязка"), |ui| {
            if chip(ui, d.gz.snap_ground, tr("Snap to Ground", "Привязка к земле")).on_hover_text(tr("Snap to Ground", "Привязка к земле")).clicked() {
                d.queue.push(Cmd::SetGizmo { mode: None, snap_ground: Some(!d.gz.snap_ground), align_normal: None });
            }
            if chip(ui, d.gz.align_normal, tr("Align to Normal", "Выровнять по нормали")).on_hover_text(tr("Align to Normal", "Выровнять по нормали")).clicked() {
                d.queue.push(Cmd::SetGizmo { mode: None, snap_ground: None, align_normal: Some(!d.gz.align_normal) });
            }
        });
    }
}

/// Focus mode: one uniform square button per tool in a vertical column (icon + tooltip + active highlight).
pub(crate) fn tools_vertical(ui: &mut egui::Ui, d: &mut UiData, side: f32) {
    ui.vertical(|ui| {
        ui.set_max_width(side);
        ui.spacing_mut().item_spacing.y = 4.0;
        for (label, ru, kind, m) in [
            ("Select (Q)", "Выбрать (Q)", Icon::Select, GizmoMode::Select),
            ("Move (W)", "Перемещение (W)", Icon::Move, GizmoMode::Move),
            ("Rotate (E)", "Вращение (E)", Icon::Rotate, GizmoMode::Rotate),
            ("Scale (R)", "Масштаб (R)", Icon::Scale, GizmoMode::Scale),
        ] {
            if icons::button(ui, d.studio.tool == TOOL_SELECT && d.gz.mode == m, kind, tr(label, ru), side).clicked() {
                d.queue.push(Cmd::SetGizmo { mode: Some(m), snap_ground: None, align_normal: None });
                d.queue.push(Cmd::SetTool { id: TOOL_SELECT.into() });
            }
        }
        for t in d.reg.tools().into_iter().filter(|t| t.id != TOOL_SELECT).cloned().collect::<Vec<_>>() {
            let name = i18n::label(t.label);
            let shown = t.hotkey.map_or_else(|| name.to_string(), |k| format!("{name} ({})", key_label(k)));
            let kind = match t.id {
                "terrain_brush" => Icon::Brush,
                "level_builder" => Icon::Cube,
                _ => Icon::Objects,
            };
            if icons::button(ui, d.studio.tool == t.id, kind, &format!("{shown} · {}", i18n::label(t.hint)), side).clicked() {
                d.queue.push(Cmd::SetTool { id: t.id.to_string() });
            }
        }
        ui.separator();
        if icons::button(ui, d.gz.snap_ground, Icon::Grid, tr("Snap to Ground", "Привязка к земле"), side).clicked() {
            d.queue.push(Cmd::SetGizmo { mode: None, snap_ground: Some(!d.gz.snap_ground), align_normal: None });
        }
        if icons::button(ui, d.gz.align_normal, Icon::GridPlus, tr("Align to Normal", "Выровнять по нормали"), side).clicked() {
            d.queue.push(Cmd::SetGizmo { mode: None, snap_ground: None, align_normal: Some(!d.gz.align_normal) });
        }
    });
}

fn menus(ui: &mut egui::Ui, d: &mut UiData) {
    ui.menu_button(tr("File", "Файл"), |ui| {
        file_actions(ui, d);
        ui.separator();
        for (label, ru, preset) in [
            ("Misty Dusk", "Туманный закат", WorldPreset::MistyDuskLake),
            ("Sunny Noon", "Солнечный полдень", WorldPreset::SunnyAlpineNoon),
            ("Midnight Camp", "Ночной лагерь", WorldPreset::MidnightCampfire),
            ("Golden Dawn", "Золотой рассвет", WorldPreset::GoldenAutumnDawn),
        ] {
            action(ui, d, tr(label, ru), Cmd::ApplyPreset(preset));
        }
    });
    ui.menu_button(tr("Edit", "Правка"), |ui| {
        ui.add_enabled_ui(!d.order.stack.is_empty(), |ui| action(ui, d, tr("Undo (Ctrl+Z)", "Отменить (Ctrl+Z)"), Cmd::Undo));
        ui.add_enabled_ui(!d.order.redo.is_empty(), |ui| action(ui, d, tr("Redo (Ctrl+Y)", "Вернуть (Ctrl+Y)"), Cmd::Redo));
    });
    ui.menu_button(tr("View", "Вид"), |ui| {
        if ui.button(tr("Command Palette (Ctrl+K)", "Палитра команд (Ctrl+K)")).clicked() {
            crate::ui::layout::open_palette(&mut d.layout);
            ui.close();
        }
        ui.menu_button(tr("Interface Layout", "Раскладка интерфейса"), |ui| crate::ui::layout::menu(ui, &mut d.layout));
        ui.menu_button(tr("Environment & Quality", "Окружение и качество"), |ui| crate::ui_hud::controls(ui, d));
        action(ui, d, tr("Orbit Camera", "Орбитальная камера"), Cmd::SetCameraStyle(CamStyle::Orbit));
        action(ui, d, tr("Fly Camera", "Свободная камера"), Cmd::SetCameraStyle(CamStyle::Fly));
        action(ui, d, tr("Focus Selected (F)", "Фокус на выбранном (F)"), Cmd::FocusSelected);
    });
    ui.menu_button(tr("Window", "Окно"), |ui| {
        crate::ui::layout::panels(ui, &mut d.layout);
        ui.separator();
        for panel in d.reg.panels(crate::editor_registry::PanelLocation::RightInspector) {
            if ui.button(i18n::label(panel.title)).clicked() {
                crate::ui::layout::show_registered_panel(d, panel.id);
                ui.close();
            }
        }
    });
    ui.menu_button(tr("Help", "Справка"), |ui| {
        if ui.add_enabled(!d.studio.mode.in_session(), egui::Button::new(tr("Quick tour   F1", "Обучение   F1"))).clicked() {
            d.guide.start();
            ui.close();
        }
        ui.separator();
        ui.label(tr("Q / W / E / R — Select / Move / Rotate / Scale", "Q / W / E / R — Выбор / Перемещение / Вращение / Масштаб"));
        ui.label(tr("F — Focus Selected", "F — Фокус на выбранном"));
        ui.label(tr("F5 / F6 / Shift+F5 — Play / Pause / Stop", "F5 / F6 / Shift+F5 — Пуск / Пауза / Стоп"));
    });
}

fn action(ui: &mut egui::Ui, d: &mut UiData, label: &str, command: Cmd) {
    if ui.button(label).clicked() {
        run_action(d, command);
        ui.close();
    }
}

fn key_label(k: bevy::input::keyboard::KeyCode) -> String {
    format!("{k:?}").trim_start_matches("Key").to_string()
}
pub(crate) fn save_current(d: &mut UiData) {
    let path = d.studio.scene_path.clone();
    d.studio.save_to(path, &mut d.queue);
}

pub(crate) fn run_action(d: &mut UiData, cmd: Cmd) {
    match cmd {
        Cmd::SaveScene { .. } => save_current(d),
        Cmd::LoadScene { ref path } if path.is_empty() => d.studio.open_scene_dialog(),
        Cmd::LoadScene { .. } | Cmd::ApplyPreset(_) => d.studio.request_scene_action(Next::Command(cmd)),
        _ => d.queue.push(cmd),
    }
}

fn file_actions(ui: &mut egui::Ui, d: &mut UiData) {
    if ui.button(tr("Projects…", "Проекты…")).clicked() {
        d.projects.visible = true;
        d.projects.error.clear();
        ui.close();
    }
    if ui.button(tr("Recovery copies…", "Восстановление…")).clicked() {
        d.recovery.refresh();
        d.studio.file.dialog = Dialog::Recovery;
        ui.close();
    }
    ui.separator();
    if ui.button(tr("Open Scene…", "Открыть сцену…")).clicked() {
        d.studio.open_scene_dialog();
        ui.close();
    }
    if ui.button(tr("Save Scene    Ctrl+S", "Сохранить сцену    Ctrl+S")).clicked() {
        save_current(d);
        ui.close();
    }
    if ui.button(tr("Save As…    Ctrl+Shift+S", "Сохранить как…    Ctrl+Shift+S")).clicked() {
        d.studio.save_as();
        ui.close();
    }
}

pub(crate) fn file_dialog(ctx: &egui::Context, d: &mut UiData, keys: &ButtonInput<KeyCode>) {
    if d.studio.file.dialog == Dialog::None {
        if !d.studio.mode.in_session() && keys.just_pressed(KeyCode::KeyS)
            && keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
            && !keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]) {
            if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
                d.studio.save_as();
            } else {
                save_current(d);
            }
        }
        return;
    }
    let mut dialog = std::mem::take(&mut d.studio.file.dialog);
    let mut cancel = false;
    let mut handled = false;
    let saving = matches!(dialog, Dialog::Saving(_));
    let response = dialogs::modal(ctx, "scene_document".into()).show(ctx, |ui| {
        let width = match dialog {
            Dialog::Open(_) | Dialog::SaveAs(_) => 540.,
            Dialog::Recovery => 520.,
            _ => 420.,
        };
        ui.set_width(dialogs::width(ctx, width));
        let open = matches!(dialog, Dialog::Open(_));
        match &mut dialog {
            Dialog::SaveAs(path) | Dialog::Open(path) => {
                dialogs::heading(ui, if open { Icon::Folder } else { Icon::Save }, if open { tr("Open Scene", "Открыть сцену") } else { tr("Save As", "Сохранить как") });
                let focus = std::mem::take(&mut d.studio.file.focus_path);
                let (target, enter) = d.browser.scene(ui, path, open, focus, d.projects.active.as_ref());
                if !open {
                    ui.weak(tr("The .scn.json extension is added automatically.", "Расширение .scn.json добавляется автоматически."));
                    if d.studio.file.save_failed && d.studio.status.starts_with("ERR") { ui.colored_label(egui::Color32::LIGHT_RED, &d.studio.status); }
                }
                ui.horizontal_wrapped(|ui| {
                    let label = if open { tr("Open", "Открыть") } else { tr("Save", "Сохранить") };
                    let submit = ui.add_enabled(target.is_some(), dialogs::primary(label)).clicked()
                        || enter;
                    if let Some(path) = target.filter(|_| submit) {
                        handled = true;
                        if open {
                            run_action(d, Cmd::LoadScene { path });
                        } else if std::path::Path::new(&path).exists() || std::path::Path::new(&format!("{path}.heights")).exists() {
                            d.studio.file.dialog = Dialog::Replace(path);
                        } else {
                            d.studio.save_to(path, &mut d.queue);
                        }
                    }
                    cancel = ui.button(tr("Cancel", "Отмена")).clicked();
                });
            }
            Dialog::Replace(path) => {
                dialogs::heading(ui, Icon::Save, tr("Replace existing scene?", "Заменить существующую сцену?"));
                ui.label(path.as_str());
                ui.horizontal_wrapped(|ui| {
                    if ui.button(egui::RichText::new(tr("Replace", "Заменить")).color(AMBER)).clicked() {
                        handled = true;
                        d.studio.save_to(path.clone(), &mut d.queue);
                    }
                    cancel = ui.button(tr("Cancel", "Отмена")).clicked();
                });
            }
            Dialog::Recovery => {
                dialogs::heading(ui, Icon::Rotate, tr("Scene recovery", "Восстановление сцены"));
                ui.label(tr("Recovery copies are saved every 30 seconds after changes. Restoring leaves the original file untouched.",
                            "При изменениях копия создаётся каждые 30 секунд. Восстановление не изменит исходный файл."));
                if !d.recovery.error.is_empty() {
                    ui.colored_label(AMBER, &d.recovery.error);
                }
                if d.recovery.entries.is_empty() {
                    ui.weak(tr("No copies from previous sessions.", "Копий из прошлых сеансов нет."));
                }
                let mut confirm = d.recovery.confirm_delete.clone();
                let mut remove = false;
                egui::ScrollArea::vertical().max_height(275.).show(ui, |ui| {
                    for entry in &d.recovery.entries {
                        ui.separator();
                        ui.label(&entry.label);
                        ui.horizontal_wrapped(|ui| {
                            let minutes = entry.modified.elapsed().unwrap_or_default().as_secs() / 60;
                            if ui.add(dialogs::primary(tr("Restore", "Восстановить"))).clicked() {
                                handled = true;
                                d.studio.request_scene_action(Next::Recover(entry.path.clone()));
                            }
                            if confirm.as_ref() == Some(&entry.path) {
                                remove = ui.button(egui::RichText::new(tr("Confirm deletion", "Подтвердить удаление")).color(AMBER)).clicked();
                                if ui.button(tr("Cancel", "Отмена")).clicked() { confirm = None; }
                            } else if ui.button(tr("Delete copy", "Удалить копию")).clicked() {
                                confirm = Some(entry.path.clone());
                            }
                            if minutes == 0 { ui.weak(tr("Just now", "Только что")); }
                            else { ui.weak(format!("{minutes} {}", tr("min ago", "мин назад"))); }
                        });
                    }
                });
                ui.separator();
                d.recovery.confirm_delete = confirm;
                if remove { d.recovery.remove_confirmed(); }
                cancel = ui.button(tr("Later", "Позже")).clicked();
            }
            Dialog::Unsaved => {
                dialogs::heading(ui, Icon::Save, tr("Unsaved changes", "Несохранённые изменения"));
                ui.label(format!("{} «{}»?", tr("Save changes to", "Сохранить изменения в сцене"), scene_name(d)));
                ui.horizontal_wrapped(|ui| {
                    if ui.add(dialogs::primary(tr("Save", "Сохранить"))).clicked() {
                        handled = true;
                        // A window-close request can arrive during Play. Restore the editor snapshot first.
                        d.studio.mode = StudioMode::Edit;
                        save_current(d);
                    }
                    if ui.button(egui::RichText::new(tr("Don't save", "Не сохранять")).color(AMBER)).clicked() {
                        handled = true;
                        d.studio.discard_changes();
                    }
                    cancel = ui.button(tr("Cancel", "Отмена")).clicked();
                });
            }
            Dialog::Saving(_) => { ui.label(tr("Saving…", "Сохранение…")); }
            Dialog::None => {}
        }
    });
    if !handled {
        if !saving && (cancel || response.should_close() || keys.just_pressed(KeyCode::Escape)) {
            d.studio.cancel_file_action();
        } else {
            d.studio.file.dialog = dialog;
        }
    }
}

fn transform_tools(ui: &mut egui::Ui, d: &mut UiData, compact: bool) {
    for (label, ru, kind, m) in [
        ("Select (Q)", "Выбрать (Q)", Icon::Select, GizmoMode::Select),
        ("Move (W)", "Перемещение (W)", Icon::Move, GizmoMode::Move),
        ("Rotate (E)", "Вращение (E)", Icon::Rotate, GizmoMode::Rotate),
        ("Scale (R)", "Масштаб (R)", Icon::Scale, GizmoMode::Scale),
    ] {
        let on = d.studio.tool == TOOL_SELECT && d.gz.mode == m;
        let response = if compact { icons::button(ui, on, kind, tr(label, ru), 30.0) } else { icon_chip(ui, on, kind, tr(label, ru), tr(label, ru)) };
        if response.clicked() {
            d.queue.push(Cmd::SetGizmo { mode: Some(m), snap_ground: None, align_normal: None });
            d.queue.push(Cmd::SetTool { id: TOOL_SELECT.into() });
        }
    }
}

fn reserve_right(ui: &mut egui::Ui, width: f32) {
    // Wrapped rows report the full row width via available_width(), even after the menus.
    ui.add_space((ui.available_size_before_wrap().x - width).max(0.));
}

fn camera_menu(ui: &mut egui::Ui, d: &mut UiData, compact: bool) {
    let cam = match d.studio.cam_style {
        CamStyle::Orbit => tr("Orbit Camera", "Орбитальная камера"),
        CamStyle::Fly => tr("Fly Camera", "Свободная камера"),
    };
    ui.menu_button(if compact { tr("Camera", "Камера") } else { cam }, |ui| {
        action(
            ui,
            d,
            tr("Orbit Camera", "Орбитальная камера"),
            Cmd::SetCameraStyle(CamStyle::Orbit),
        );
        action(
            ui,
            d,
            tr("Fly Camera", "Свободная камера"),
            Cmd::SetCameraStyle(CamStyle::Fly),
        );
        action(
            ui,
            d,
            tr("Focus Selected (F)", "Фокус на выбранном (F)"),
            Cmd::FocusSelected,
        );
    });
}

pub(crate) fn viewport_tools(ui: &mut egui::Ui, d: &mut UiData) {
    let view = ui.available_rect_before_wrap();
    if view.width() < 540. || view.height() < 260. {
        return;
    }
    egui::Area::new(egui::Id::new("viewport_tools"))
        .fixed_pos(view.min + egui::vec2(12., 12.))
        .movable(false)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(CHROME_BG)
                .corner_radius(5)
                .inner_margin(5)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.;
                        transform_tools(ui, d, true);
                        if icons::button(
                            ui,
                            d.gz.snap_ground,
                            Icon::Grid,
                            tr("Snap to Ground", "Привязка к земле"),
                            30.,
                        )
                        .clicked()
                        {
                            d.queue.push(Cmd::SetGizmo {
                                mode: None,
                                snap_ground: Some(!d.gz.snap_ground),
                                align_normal: None,
                            });
                        }
                        ui.menu_button(tr("Snap", "Привязка"), |ui| {
                            let (mut ground, mut normal) = (d.gz.snap_ground, d.gz.align_normal);
                            let a = ui.checkbox(&mut ground, tr("Snap to Ground", "Привязка к земле"));
                            let b = ui.checkbox(&mut normal, tr("Align to Normal", "Выровнять по нормали"));
                            if a.changed() || b.changed() {
                                d.queue.push(Cmd::SetGizmo {
                                    mode: None,
                                    snap_ground: Some(ground),
                                    align_normal: Some(normal),
                                });
                            }
                        });
                        camera_menu(ui, d, true);
                    });
                });
        });
    orientation(ui, d, view);
}

pub(crate) fn orientation(ui: &egui::Ui, d: &UiData, view: egui::Rect) {
    if let Ok(cam) = d.cam.single() {
        let center = view.right_top() + egui::vec2(-58., 58.);
        let painter = ui.painter().with_clip_rect(view);
        let axes = view_axes(cam.forward());
        for (v, label, color) in [(axes[0], "X", AXIS_X), (axes[1], "Y", AXIS_Y), (axes[2], "Z", AXIS_Z)] {
            let end = center + v * 35.;
            painter.line_segment([center, end], egui::Stroke::new(2., color));
            painter.circle_filled(end, 10., color);
            painter.text(
                end,
                egui::Align2::CENTER_CENTER,
                label,
                egui::FontId::proportional(13.),
                CHROME_BG,
            );
        }
    }
}

fn view_axes(forward: bevy::prelude::Vec3) -> [egui::Vec2; 3] {
    use bevy::prelude::Vec3;
    let right = forward.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
    let up = right.cross(forward);
    [Vec3::X, Vec3::Y, Vec3::Z].map(|v| egui::vec2(v.dot(right), -v.dot(up)))
}

#[cfg(test)]
mod classic_tests {
    use super::*;
    use bevy::prelude::Vec3;

    #[test]
    fn wrapped_header_accounts_for_menus_before_right_group() {
        for width in [1280., 1600., 1920.] {
            let ctx = egui::Context::default();
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 720.))),
                    ..Default::default()
                },
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let menus = ui.allocate_space(egui::vec2(575., 30.)).1;
                        reserve_right(ui, 490.);
                        let actions = ui.allocate_space(egui::vec2(480., 30.)).1;
                        assert_eq!(menus.top(), actions.top());
                        assert!(actions.right() <= ui.max_rect().right());
                        assert!(actions.left() > menus.right());
                    });
                },
            )
            .drop_without_applying_deltas();
        }
    }

    #[test]
    fn orientation_tracks_camera_and_inverts_screen_y() {
        assert_eq!(view_axes(-Vec3::Z), [egui::Vec2::X, -egui::Vec2::Y, egui::Vec2::ZERO]);
        assert_eq!(view_axes(Vec3::X), [egui::Vec2::ZERO, -egui::Vec2::Y, egui::Vec2::X]);
        for v in view_axes(Vec3::Y) {
            assert!(v.is_finite() && v.length() <= 1.);
        }
    }
}
