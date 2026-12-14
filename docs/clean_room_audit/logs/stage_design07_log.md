# DESIGN-07 — 2026-12-05 13:13 UTC
Основа — оригинальные макеты Classic, Focus и Smart. Отдельных концептов диалогов нет.
src/ui/dialogs.rs и src/ui.rs — рамки, заголовки, основные кнопки, поиск и строки списков.
src/ui/launcher.rs и src/ui/files.rs — проекты, папки, открытие и сохранение сцены.
src/ui_toolbar.rs — замена файла, восстановление и защита несохранённых изменений.
src/ui/layout.rs, src/ui/guide.rs и src/game_process.rs — палитра, обучение и отдельная игра.
Регрессии — непрозрачность подтверждений, ширина и кликабельность строк, сброс выдачи поиска.
cargo check --message-format=short -q --workspace --tests — PASS.
cargo test --message-format=short -q -j 8 -p bevy_arc_studio --lib — 226 PASS.
Bevy через BRP 15762 — Ctrl+K, стрелка и Enter открыли Focus. Проверены F1 и Ctrl+Shift+S.
Отмена замены сохранила SHA-256 сцены и карты высот. Esc оставил тестовую сосну и scene_dirty=true.
Просмотрены brp_extras/screenshot в docs/screenshots/ с префиксом stage_design07_.
RU 1600×900 — ru_home.png, ru_folder.png, ru_open.png, ru_save.png, ru_replace.png, ru_recovery.png.
RU — ru_palette.png, ru_tour.png, ru_game.png, ru_unsaved.png, ru_cancelled.png. Игра не запускалась.
EN 1280×720 — en_home.png, en_palette.png, en_save.png, en_tour.png. Промежуточные кадры удалены.
Wayland ограничивает системный курсор. Клики и ввод подтверждены по кадрам и состоянию BRP.
Граф устарел, новых узлов нет. SHA-256 сверены по target/design07/sources.sha256.
Вердикт PASS. Проверочные экземпляры остановлены. R2 без изменений.
