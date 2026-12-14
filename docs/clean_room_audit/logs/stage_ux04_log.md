2026-12-05 05:37 UTC | UX-04
Запрос docs/clean_room_audit/prompts/stage_ux04_prompt.md.
Graphify устарел, отсутствует placement.rs. Проверены строки и SHA-256.
src/ui_assets.rs 1ff65195fc447cafac614ca7b714f941442885e0ea18569110f3e59641846619
src/ui_assets/placement.rs e9e5474397e165a6d9550fa5d4f139e57a2be70f550bb44a182f5f35c6c43626
src/ui_assets/catalog.rs — режим клика для моделей, префабов и зарегистрированных объектов.
src/selection.rs, src/gizmo_3d.rs — блокировка выделения и манипуляторов.
src/props.rs — общая геометрия декораций. Предпросмотр без UserProp, скриптов и света.
src/arc_core.rs, crates/bevy_arc_rts/src/units.rs — общий расчёт высоты платформы и габаритов.
Для объектов без модели — условный объём. Плитки — контуры, детали лагеря и причала на локальной плоскости.
cargo check --message-format=short -q --workspace --tests PASS. Сборка arc_studio_app PASS.
cargo test --message-format=short -q, библиотеки bevy_arc_studio и bevy_arc_rts PASS 153 + 11. Новых тестов 6.
Bevy Linux Vulkan, BRP 15744, отдельные настройки. Winit сообщал об ошибке переноса курсора, ввод BRP сработал.
Наведение без изменений. ЛКМ 2048 → 2049 объектов, rts:orerefinery x=39.22 z=-18.77.
Esc удалил предпросмотр. Ctrl+Z вернул 2048 объектов и scene_dirty=false.
Вариант boulder_pair_blue показал два объекта. ПКМ отменил размещение без записи.
Просмотрены docs/screenshots/stage_ux04_model.png и docs/screenshots/stage_ux04_placed.png.
Просмотрен docs/screenshots/stage_ux04_pair.png. Bevy остановлен, R2 не менялся.
Вердикт PASS.
