2026-12-05 06:46 UTC | UX-09. Контекстный инспектор и размещение.
Запрос docs/clean_room_audit/prompts/stage_ux09_prompt.md. Кэш Graphify устарел, placement_system заменён модулем placement.
src/ui_inspector.rs:372 907e0583ff227ae0d4c6587423bb2d82ad11e01db0edb596a30ef899a2bdb14e
src/ui_assets.rs:308 6a5bd6a1230ce1803667da1bccace50a41995c0f526c2a1ba7247924fc06355c
src/ui_assets/placement.rs:275 cdfa3721f9f16f030971ec42745e1860c64814bc9f24ad737c95390d73ae1d10
src/ui.rs, src/ui/layout.rs — реакция на новое выделение с сохранением закрепления и рабочего пространства.
src/materials.rs, src/ui_inspector.rs — свойства, материалы, свёрнутые компоненты с поиском, копирование и удаление.
src/ui_assets/catalog.rs, src/ui/guide.rs, src/ui_hud.rs — жесты и подсказки RU/EN.
cargo check --workspace --tests PASS, сборка arc_studio_app PASS, git diff --check PASS.
cargo test -p bevy_arc_studio --lib PASS 179/179. Шесть новых регрессионных тестов.
BRP 15750, Vulkan, 1600×900, RU. Клик, Esc, установка, Ctrl+Z, сброс над панелью, Shift для серии.
Двойной клик дал один объект, закреплённая вкладка сохранилась. Дублирование и удаление по одному объекту.
Проверены Smart и Classic, поиск mesh раскрывает компоненты. Исправлена отмена жеста в уже фоновом окне.
Финальный BRP focused=false, перетаскивание 2 → 3 объекта, Ctrl+Z → 2, scene_dirty=false.
Визуально проверены кадры brp_extras/screenshot в docs/screenshots/.
stage_ux09_ghost.png — предпросмотр. stage_ux09_inspector.png — выделение и свойства.
stage_ux09_materials.png — параметры материалов. Предупреждение Winit о курсоре не мешало кликам.
BRP остановлен, R2 не изменялся. Вердикт PASS.
