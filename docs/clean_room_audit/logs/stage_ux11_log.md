# UX-11 — 2026-12-05 07:09 UTC
Запрос записан в docs/clean_room_audit/prompts/stage_ux11_prompt.md.
Graphify устарел, отсутствуют узлы i18n и HUD. Сверены исходники и SHA-256 (префиксы ниже).
src/ui.rs eff172454d44, src/ui/layout.rs f50396dae1f7 — типографика, порядок панелей и компактный режим.
src/ui_toolbar.rs 223a8e7f4000, src/ui_assets.rs 1ed4f2d83a38 — компактные инструменты и каталог.
src/ui_inspector.rs 47014d070d68, src/ui_outliner.rs 2ea483c4a9e6 — подписи и поиск RU/EN.
src/ui/i18n.rs 67f3e16d64ec, src/ui_hud.rs 4157a4438666, src/studio.rs 88b29b09cbfb — статусы и история.
cargo check --message-format=short -q --workspace --tests — PASS.
cargo test --message-format=short -q -p bevy_arc_studio --lib — PASS, 190/190, добавлено 5.
Сборка arc_studio_app после повторного запуска PASS. Vulkan, BRP 15752, изолированные настройки.
brp_extras/screenshot, просмотрены кадры 1×. До изменений — docs/screenshots/stage_ux11_tiny_before.png.
800×600 — docs/screenshots/stage_ux11_small.png и docs/screenshots/stage_ux11_tree.png.
800×600 EN — docs/screenshots/stage_ux11_english.png. Переключение EN → RU без перезапуска.
960×640 — docs/screenshots/stage_ux11_object.png. Добавление сосны, Ctrl+Z, Ctrl+Y, Ctrl+Z, сцена чистая.
1280×720 — docs/screenshots/stage_ux11_medium.png. 1600×900 — docs/screenshots/stage_ux11_wide.png.
Classic, Focus и Smart проверены. Перекрытия каталога и инспектора в проверенных состояниях устранены.
BRP world.get_resources при 800×600, 12 запросов, медиана 72 мс. Это время запроса, не задержка ввода.
Wayland отклонял перемещение системного курсора, события BRP доходили до интерфейса.
BRP остановлен. Временные настройки и дубли удалены. R2 без изменений. Вердикт PASS.
