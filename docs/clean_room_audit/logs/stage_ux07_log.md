2026-12-05 06:14 UTC | UX-07. Подсказки и обучение.
Запрос docs/clean_room_audit/prompts/stage_ux07_prompt.md.
Graphify устарел. Узла guide нет, ui_toolbar::draw проверен в исходнике на строке 83.
src/ui/guide.rs d8cdd5519bac142e0c4dbb02b138630ce83ff3a3b8917e19374567cef435c91c
src/ui_toolbar.rs 7f241bab5a2dd0cef05c47d57d737b5de2085a431688f794611559b6c73c46df
src/ui.rs, src/ui/layout.rs — EguiPrimaryContextPass, скрытие при диалогах, палитре и игре.
src/ui/launcher.rs, src/ui_hud.rs, src/studio.rs — вход F1, подсказки, убран преждевременный Ready.
RU/EN. Камера, размещение, выделение, сохранение и запуск. Прогресс хранится в памяти.
cargo check --workspace --tests PASS. Сборка arc_studio_app PASS.
cargo test -p bevy_arc_studio --lib PASS 168/168, включая 3 регрессии UX-07.
BRP 15747, Vulkan, 1600×900, RU. Старт → F1 → четыре шага. scene_dirty=false.
SpawnObject pine → 1706 объектов, dirty=true. Ctrl+Z → 1705, dirty=false.
«Сохранить как» → Esc, завершение, повторный F1, раскрытие клавиш, Focus и Smart.
Проверены визуально brp_extras/screenshot, файлы ниже.
docs/screenshots/stage_ux07_startup.png
docs/screenshots/stage_ux07_keys.png
docs/screenshots/stage_ux07_added.png
Winit сообщает об ошибке перемещения системного курсора. Клики BRP отработали.
BRP остановлен. R2 не затронут. Вердикт PASS.
