//! In-editor picker shared by the launcher and scene dialogs.
use super::{AMBER, MUTED, TEAL, dialogs, i18n::tr, icons::{self, Icon}};
use crate::{
    projects::{Project, Projects},
    scene_file::save_path,
};
use bevy::prelude::*;
use bevy_egui::egui;
use std::path::{Component, Path, PathBuf};

#[derive(Resource, Default)]
pub(crate) struct Browser {
    dir: PathBuf,
    entries: Vec<(bool, String)>,
    error: String,
    project_picker: Option<bool>,
}

fn target(dir: &Path, text: &str, open: bool) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.ends_with(['/', '\\']) {
        return None;
    }
    let path = Path::new(text);
    if path.file_name().is_none() || path.components().any(|c| c == Component::ParentDir) {
        return None;
    }
    if !path.is_absolute()
        && path
            .components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return None;
    }
    let full = dir.join(path);
    let full = full.to_str()?;
    if open && (full.ends_with(".json") || path.extension().is_some() && Path::new(full).is_file())
    {
        Some(full.into())
    } else {
        save_path(full)
    }
}

impl Browser {
    fn scan(&mut self, dir: PathBuf) {
        self.dir = dir;
        self.entries.clear();
        self.error.clear();
        match std::fs::read_dir(&self.dir) {
            Err(e) => self.error = e.to_string(),
            Ok(items) => {
                for item in items.flatten() {
                    let Ok(name) = item.file_name().into_string() else {
                        continue;
                    };
                    let folder = item.path().is_dir();
                    if folder
                        || (self.project_picker.is_none() && name.ends_with(".scn.json"))
                        || (self.project_picker == Some(true) && name == "arc.project.json")
                    {
                        self.entries.push((!folder, name));
                    }
                }
                self.entries.sort();
            }
        }
    }

    fn listing(&mut self, ui: &mut egui::Ui, home: &Path) -> Option<String> {
        let mut next = None;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.dir.parent().is_some(),
                    egui::Button::new(tr("Up", "На уровень выше")),
                )
                .clicked()
            {
                next = self.dir.parent().map(Path::to_owned);
            }
            if ui
                .button(if self.project_picker.is_some() {
                    tr("Projects", "Проекты")
                } else {
                    tr("Scenes", "Сцены")
                })
                .clicked()
            {
                next = Some(home.to_owned());
            }
            if ui.button(tr("Refresh", "Обновить")).clicked() {
                next = Some(self.dir.clone());
            }
        });
        let folder = self.dir.display().to_string();
        ui.horizontal(|ui| {
            icons::paint(ui, Icon::Folder, 16., TEAL);
            ui.add(egui::Label::new(egui::RichText::new(&folder).color(MUTED)).truncate()).on_hover_text(folder);
        });
        let mut selected = None;
        egui::Frame::new().fill(super::FIELD).inner_margin(6).corner_radius(6.).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(&self.dir)
                .auto_shrink([false, false])
                .max_height((ui.ctx().viewport_rect().height() * 0.32).min(235.))
                .show(ui, |ui| {
                    if !self.error.is_empty() {
                        ui.colored_label(AMBER, &self.error);
                    } else if self.entries.is_empty() {
                        ui.weak(tr("Empty folder", "Папка пуста"));
                    }
                    for (file, name) in &self.entries {
                        let response = ui.horizontal(|ui| {
                            icons::paint(ui, if *file { Icon::Save } else { Icon::Folder }, 16., if *file { MUTED } else { TEAL });
                            dialogs::row(ui, name, false)
                        }).inner;
                        if response.clicked() {
                            if *file {
                                selected = Some(name.clone());
                            } else {
                                let child = self.dir.join(name);
                                next = Some(child.canonicalize().unwrap_or(child));
                            }
                        }
                    }
                });
        });
        if let Some(dir) = next {
            self.scan(dir);
        }
        selected
    }

    pub(super) fn pick_folder(&mut self, text: &str, project: bool) {
        self.project_picker = Some(project);
        let mut dir = PathBuf::from(text.trim());
        if dir.is_file() {
            dir.pop();
        }
        if !dir.is_dir() {
            dir = "projects".into();
        }
        self.scan(
            dir.canonicalize()
                .unwrap_or_else(|_| std::env::current_dir().unwrap_or_default()),
        );
    }

    pub(super) fn project_dialog(
        &mut self,
        ctx: &egui::Context,
        keys: &ButtonInput<KeyCode>,
        home: &mut Projects,
    ) -> bool {
        let Some(project) = self.project_picker else {
            return false;
        };
        let mut done = false;
        let id = egui::Id::new("project_folder");
        let response = dialogs::modal(ctx, id)
            .area(egui::Modal::default_area(id).order(egui::Order::Tooltip))
            .backdrop_color(super::CHROME_BG)
            .show(ctx, |ui| {
                ui.set_width(dialogs::width(ctx, 540.));
                dialogs::heading(ui, Icon::Folder, if project {
                    tr("Project folder", "Папка проекта")
                } else {
                    tr("Parent folder", "Родительская папка")
                });
                let root = std::env::current_dir().unwrap_or_default();
                let projects = root.join("projects");
                let manifest = self
                    .listing(ui, if projects.is_dir() { &projects } else { &root })
                    .is_some();
                ui.horizontal(|ui| {
                    let valid = if project {
                        self.dir.join("arc.project.json").is_file()
                    } else {
                        self.dir.is_dir()
                    };
                    let choose = ui.add_enabled(valid, dialogs::primary(tr("Choose folder", "Выбрать папку")));
                    if valid && (manifest || choose.clicked())
                    {
                        let field = if project {
                            &mut home.open_path
                        } else {
                            &mut home.parent
                        };
                        *field = self.dir.display().to_string();
                        home.error.clear();
                        done = true;
                    }
                    if ui.button(tr("Cancel", "Отмена")).clicked() {
                        done = true;
                    }
                });
                if project {
                    ui.weak(tr(
                        "Select a folder containing arc.project.json.",
                        "Выберите папку с arc.project.json.",
                    ));
                }
            });
        if done || response.should_close() || keys.just_pressed(KeyCode::Escape) {
            self.project_picker = None;
        }
        true
    }

    pub(crate) fn scene(
        &mut self,
        ui: &mut egui::Ui,
        text: &mut String,
        open: bool,
        focus: bool,
        project: Option<&Project>,
    ) -> (Option<String>, bool) {
        let home = project
            .map(Project::scenes)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default().join("scenes"));
        if focus {
            let path = Path::new(text);
            let dir = if !text.is_empty() && text != "scenes/" {
                std::path::absolute(path)
                    .ok()
                    .and_then(|p| p.parent().map(Path::to_owned))
                    .filter(|p| project.is_none() || p.starts_with(&home))
            } else {
                None
            };
            *text = if open || text.ends_with('/') {
                String::new()
            } else {
                path.file_name()
                    .and_then(|v| v.to_str())
                    .unwrap_or_default()
                    .trim_end_matches(".scn.json")
                    .to_owned()
            };
            self.scan(dir.unwrap_or_else(|| home.clone()));
        }
        ui.set_width(dialogs::width(ui.ctx(), 540.));
        if let Some(file) = self.listing(ui, &home) {
            *text = file;
        }
        ui.separator();
        ui.label(tr("Scene name or full path", "Имя сцены или полный путь"));
        let mut out = egui::TextEdit::singleline(text)
            .desired_width(f32::INFINITY)
            .show(ui);
        if focus {
            out.response.request_focus();
            use egui::text::{CCursor, CCursorRange};
            out.state.cursor.set_char_range(Some(CCursorRange::two(
                CCursor::new(0),
                CCursor::new(text.chars().count()),
            )));
            out.state.store(ui.ctx(), out.response.id);
        }
        let mut result = target(&self.dir, text, open);
        if let Some(path) = &result {
            if project.is_some() && !Path::new(path).starts_with(&home) {
                ui.colored_label(
                    AMBER,
                    tr(
                        "Outside the project. This scene won't appear in its catalog.",
                        "Вне проекта. Сцена не появится в его каталоге.",
                    ),
                );
            }
            if open && !Path::new(path).is_file() {
                ui.weak(tr(
                    "Select an existing scene.",
                    "Выберите существующую сцену.",
                ));
                result = None;
            }
        } else if !text.is_empty() {
            ui.colored_label(
                AMBER,
                tr(
                    "Enter a file name or absolute path.",
                    "Введите имя файла или абсолютный путь.",
                ),
            );
        }
        (
            result,
            out.response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_resolve_under_the_chosen_directory_and_preserve_explicit_paths() {
        let base = std::env::temp_dir().join("game/scenes");
        for name in [" Дом ", "Дом.json", "Дом.scn.json"] {
            assert_eq!(
                target(&base, name, false),
                Some(base.join("Дом.scn.json").display().to_string())
            );
        }
        let external = std::env::temp_dir().join("outside.scn.json");
        assert_eq!(
            target(&base, external.to_str().unwrap(), false).as_deref(),
            external.to_str()
        );
        assert_eq!(
            target(&base, "nested/map", true),
            Some(base.join("nested/map.scn.json").display().to_string())
        );
        for invalid in ["", ".", "../escape", "folder/"] {
            assert_eq!(target(&base, invalid, false), None);
        }
    }

    #[test]
    fn picker_filters_sidecars_and_switches_between_folders_projects_and_scenes() {
        let base = std::env::temp_dir().join(format!("ux08-picker-{}", rand::random::<u64>()));
        std::fs::create_dir_all(base.join("sub")).unwrap();
        for file in [
            "map.scn.json",
            "map.scn.json.heights",
            "arc.project.json",
            "other.txt",
        ] {
            std::fs::write(base.join(file), []).unwrap();
        }
        let mut browser = Browser::default();
        browser.pick_folder(base.to_str().unwrap(), false);
        assert_eq!(browser.entries, vec![(false, "sub".into())]);
        browser.pick_folder(base.to_str().unwrap(), true);
        assert_eq!(browser.entries[1], (true, "arc.project.json".into()));
        browser.project_picker = None;
        browser.scan(base.clone());
        assert_eq!(
            browser.entries,
            vec![(false, "sub".into()), (true, "map.scn.json".into())]
        );
        std::fs::remove_dir_all(base).unwrap();
    }
}
