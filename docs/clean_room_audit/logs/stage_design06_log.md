# DESIGN-06 — 2026-12-05 12:58 UTC
Эталоны ArcStudio_01_Classic_Studio.png, ArcStudio_02_Focus_Mode.png и ArcStudio_03_Smart_Workspaces.png.
src/ui.rs и src/ui/icons.rs — общий поиск, очистка, векторные значки.
src/ui_outliner.rs — сворачиваемый корень, поиск в закрытом дереве, строки с ромбами и коллекции.
src/ui_assets.rs — порядок вкладок, поиск, заголовок библиотеки, пять карточек при 1600×900.
src/ui_inspector.rs — меню панелей и действий, сворачиваемая трансформация, поля XYZ, высота Focus.
Три новых теста проверяют вкладки, поиск в двух направлениях раскладки и ширину полей XYZ.
cargo check --message-format=short -q --workspace --tests — PASS.
cargo test --message-format=short -q -j 8 -p bevy_arc_studio --lib — 224 PASS, 0 ошибок.
Bevy BRP 15761 — выбор Камыш #1695, поиск и очистка, префабы, меню, сворачивание. scene_dirty=false.
Кадры brp_extras/screenshot просмотрены в docs/screenshots/ с префиксом stage_design06_.
Classic RU 1600×900 — ru_classic.png, ru_selected.png, actions.png, panels.png, search.png, prefabs.png.
Focus и Smart EN 1600×900 — focus.png, brush.png и smart.png.
Classic EN 1280×720 — small.png. Smart EN 1920×1080 — wide.png.
Проверены и убраны дубли en_classic, en_selected, collapsed, restored.
Wayland ограничивает системный курсор. Клики и ввод проверены по кадрам и состоянию BRP.
Граф устарел, узлы новых функций отсутствуют. SHA-256 проверены по target/design06/sources.sha256.
Вердикт PASS. Проверочные экземпляры остановлены. R2 без изменений.
