# DESIGN-04 Smart Workspaces — 2026-12-05 12:02 UTC
Эталон ArcStudio_03_Smart_Workspaces.png, уточнение по ползункам в stage_design04_prompt.md.
src/ui/layout.rs и src/ui_toolbar.rs — пять основных вкладок, RTS и тестирование через «Ещё».
src/ui.rs, src/ui_hud.rs и src/ui_outliner.rs — инструменты сцены, коллекции, статус и высота.
src/ui_assets.rs — поиск в заголовке и пять карточек в «Ландшафте» при 1600×900.
src/ui_inspector.rs и src/world_environment.rs — генерация, кисти и дополнительные группы.
Бегунок радиусом 5 с обводкой 2, дорожка 5, сохранены область захвата и ввод числа.
Сохранены посадка, стирание объектов и жёсткость кисти сверх четырёх кнопок концепта.
cargo check --message-format=short -q --workspace --tests — PASS.
cargo test --message-format=short -q -j 8 -p bevy_arc_studio --lib — 218 PASS, 0 ошибок.
Регрессии — порядок вкладок, клик, ручное закрытие каталога, размер и перетаскивание бегунка.
Bevy BRP 15759 — выбор кисти мышью и B, радиус 12 → 32, переход в «Мир» вернул select, scene_dirty=false.
Проверены brp_extras/screenshot в docs/screenshots/ с префиксом stage_design04_.
1600×900 — ru_scene.png, ru.png, ru_brush.png, en_brush.png, modules.png. Деталь sliders.png.
1280×720 и 1920×1080 — ru_small.png, ru_wide.png, en_small.png, en_wide.png.
Wayland ограничивает перемещение системного курсора. Действия проверены по состоянию BRP и кадрам.
Граф устарел, новые узлы отсутствуют. Проверены исходники и target/design04/sources.sha256.
Вердикт PASS. Проверочный экземпляр остановлен. R2 без изменений.
