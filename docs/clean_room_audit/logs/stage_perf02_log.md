# PERF-02 — 2026-12-05 10:03 UTC
Запрос и уточнение о 60 Гц в docs/clean_room_audit/prompts/stage_perf02_prompt.md. R2 без изменений.
Graphify содержит lighting и studio_ui_system, пропущен track_changes. Сверены исходники и SHA-256.
Linux, Vulkan, Ryzen 7 5700X, AMD Navi 44. Перед тестом 98,3% CPU свободно, GPU 9%. Оба экрана 60 Гц.
BRP 15754, Classic, 1600×900, Fifo, High, 1705 объектов, seed 1337. Камера, тени, отражения, лучи и bloom сохранены.
Ошибка предыдущей проверки — принудительный opt-level=0 зависимостей. Удалён из команды запуска. Cargo.toml уже задаёт 3.
BRP frame_count / монотонное время. После прогрева, четыре интервала 6 с. GPU по drm-engine-gfx, CPU потоки по /proc.
Прежняя сборка 579 кадров за 24,076 с, 24,05 FPS, 41,58 мс. Главный поток 13,87 мс, GPU 7,27 мс.
Штатная сборка до оптимизаций 1443 за 24,051 с, 60,00 FPS. Главный поток 2,606 мс, GPU 6,80 мс.
Итог 1444 за 24,066 с, 60,00 FPS. Главный поток 1,994 мс (−23,5%), рендер-поток 3,22 мс, GPU 6,79 мс.
ARC_FRAME_TIMES после первых 1200 кадров — 6 окон по 600, p99 ≤17,32 мс, максимум 17,74 мс. В первых 1200 семь кадров >25 мс.
gperftools, 7422 выборки при прогреве. Загрузка изображений GLTF 2826, track_changes 212, reconcile 127. Стеки могут пересекаться.
ARC_PROFILE_RENDER отдельно, Vulkan timestamp queries. Объёмный свет 1,68 мс GPU. CPU auxiliary_views ~5,74 → 0,60 мс.
crates/arc_studio_app/src/main.rs af4049c7e482 — диагностика по запросу. src/world_environment.rs 6c6178dc4bbd — чтение без ложной записи.
src/quillshade_bridge.rs 4880cc26a5dc — пропуск обычных мешей. src/ui_assets.rs 88ac16b67a96 — тип из записи каталога.
cargo check --message-format=short -q --workspace --tests PASS. cargo test --message-format=short -q -p bevy_arc_studio --lib PASS, 197/197 (+3).
brp_extras/screenshot — просмотрены docs/screenshots/stage_perf02_steady_before.png и docs/screenshots/stage_perf02_after.png.
Добавление сосны и Ctrl+Z вернули чистую сцену. Wayland ограничил системный курсор, ввод BRP прошёл. Редактор закрыт.
Итог PASS. Изолированные настройки, временные копии и дубли удалены. Штатная сборка сохранена в target/linux/debug.
