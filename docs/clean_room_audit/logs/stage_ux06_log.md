2026-12-05 06:02 UTC | UX-06, автосохранение и восстановление.
Запрос docs/clean_room_audit/prompts/stage_ux06_prompt.md. Graphify устарел, узлы scene_file и recovery отсутствуют.
src/recovery.rs 4d628e16d563c5554f9cfb77537ff833ba35877812206f07e65639380f9e9e1c
src/world_io.rs 80bf8f998dcc6894817346fa403da28192aeda5758edf605ec26eb86601a024d
src/lib.rs, src/scene_file.rs — отпечаток правок, признак восстановления, очистка при закрытии с отказом от сохранения.
src/projects.rs — общий сброс истории при замене сцены. src/ui.rs, src/ui_toolbar.rs, src/ui_hud.rs — диалог и статус EN/RU.
30 с от правки, без повторной записи одинакового состояния. Play и Pause пропускаются.
ArcStudio/recovery/*.arcbackup — заголовок, JSON сцены, рельеф, контрольная сумма. Синхронизация, переименование, блокировка.
Проверка формата, шаблонов и рельефа до замены мира. При ошибке сохраняются копия и текущая сцена.
cargo check --message-format=short -q --workspace --tests PASS. Нативная сборка arc_studio_app PASS.
cargo test --message-format=short -q -p bevy_arc_studio --lib PASS 165/165, семь новых тестов.
Bevy Linux Vulkan, BRP 15746, отдельный XDG_CONFIG_HOME, 1600×900.
Ручное сохранение → добавление сосны → автокопия 269384 байта. Исходные JSON и .heights совпали побайтно.
Два перезапуска через BRP без сохранения. Оба раза восстановлены путь, сосна и scene_dirty=true.
Ctrl+S → один объект в файле, .heights идентичен, scene_dirty=false, каталог копий пуст.
Просмотрены docs/screenshots/stage_ux06_autosaved.png и docs/screenshots/stage_ux06_dialog.png.
Просмотрен docs/screenshots/stage_ux06_restored.png. Предупреждение Winit о курсоре не помешало клику.
Сбой питания не моделировался. Bevy остановлен. R2 без изменений. Вердикт PASS.
