2026-12-05 06:32 UTC | UX-08. Сохранение и повторное открытие сцен проекта.
Запрос docs/clean_room_audit/prompts/stage_ux08_prompt.md. Graphify устарел, нет узлов projects и ui/files.
src/projects.rs f20a911fa032bcc5993e2e9900e6719eaac45f1c8d4a44ee5ab5186bcd75befd
src/ui/files.rs 8c373b6b37fcded970ceccf77dee4cc84cf788b39c2c4ec09ed1650738d77b3f
src/world_io.rs:230,444 — учёт успешной записи и загрузки сцены редактора. src/ui_assets.rs — обновление каталога.
src/ui.rs, src/ui/launcher.rs, src/ui_toolbar.rs — встроенный выбор папок и файлов RU/EN.
Короткое имя в выбранной папке, по умолчанию scenes проекта. Внешний путь отмечен предупреждением.
Последняя сцена хранится относительно корня проекта в локальном списке недавних. Старый формат совместим.
cargo check --workspace --tests PASS. Сборка arc_studio_app PASS. rustfmt files и projects PASS.
cargo test -p bevy_arc_studio --lib PASS 173/173, включая пять новых тестов.
BRP 15749, Vulkan, 1600×900, RU. Создан tour08, добавлена сосна, Ctrl+Shift+S → forest.
docs/screenshots/stage_ux08_saveas.png — имя без папки. docs/screenshots/stage_ux08_catalog.png — две сцены.
docs/screenshots/stage_ux08_recent.png — полный перезапуск. docs/screenshots/stage_ux08_restored.png — forest, один объект.
docs/screenshots/stage_ux08_chosen.png — открытие main мышью. docs/screenshots/stage_ux08_project.png — выбор проекта.
Смена сцены в обе стороны, отмена перезаписи Esc и повторное открытие через arc.project.json PASS.
При временном отсутствии forest.scn.json.heights успешно загружена main, причина записана в журнал.
Кадры brp_extras/screenshot проверены визуально. Предупреждения Winit о позиции курсора не помешали кликам.
BRP остановлен. R2 не затронут. Вердикт PASS.
