# DESIGN-05 — 2026-12-05 12:31 UTC
Основа — ArcStudio_01_Classic_Studio.png, ArcStudio_02_Focus_Mode.png, ArcStudio_03_Smart_Workspaces.png.
src/ui.rs — единый вид ползунков, светлый бегунок радиусом 5, контур 2, дорожка 5.
src/ui_inspector.rs и src/world_environment.rs — общие колонки, формат целых чисел, время и туман.
src/materials.rs, src/level_builder.rs, src/ui_hud.rs, src/ui_toolbar.rs — единое оформление.
Focus и Smart — четыре кисти рельефа, посадка и стирание в дополнительных параметрах.
Проверены ширины, форматы, логарифмическая шкала, соседние значки, захват и отпускание, сетка кистей.
cargo check --message-format=short -q --workspace --tests — PASS.
cargo test --message-format=short -q -j 8 -p bevy_arc_studio --lib — 221 PASS.
Bevy через BRP 15760 — жёсткость 0 → 0.80, PaintPines → EraseProps → Raise, scene_dirty=false.
Кадры brp_extras/screenshot просмотрены в docs/screenshots/ с префиксом stage_design05_.
1600×900 — ru_classic.png, ru_focus.png, ru_smart.png, ru_world.png, build.png, advanced.png.
Крупный план detail.png, 1280×720 ru_small.png, 1920×1080 wide.png.
Дополнительно проверены en_classic, en_focus, en_smart, en_world, en_small. Дубли удалены.
Wayland ограничивает системный курсор, синтетические клики подтверждены по ресурсам BRP.
Граф устарел, новые функции отсутствуют. SHA-256 сверены по target/design05/sources.sha256.
Проверка пробелов с учётом CRLF пройдена. Проверочные экземпляры закрыты.
Вердикт PASS. R2 без изменений.
