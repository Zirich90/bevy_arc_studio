# PERF-01 — 2026-12-05 07:26 UTC
Запрос в docs/clean_room_audit/prompts/stage_perf01_prompt.md. R2 без изменений.
Graphify содержит src_ui_outliner_draw и src_ui_studio_ui_system, новых узлов кэша нет. Сверены исходники и SHA-256.
src/ui_outliner.rs 1b700997985c, src/ui.rs 14c0f9eb95de — повторное использование дерева, групп и поиска. Сверка метаданных O(N).
Плоские списки создают видимые строки с запасом. Вложенные ветви переменной высоты сохраняют обычную раскладку.
src/ui_assets.rs 109263146a23 — кэш по индексу, регистрации, области и вкладке. src/camera.rs 9b6a75e843db — запись при изменении.
scripts/benchmark_editor_brp.py b30d12624255 — разность счётчиков кадров / монотонное время. Проверены расчёт и остановка счётчика.
cargo check --message-format=short -q --workspace --tests PASS. cargo test --message-format=short -q -p bevy_arc_studio --lib PASS, 194/194 (+4).
Bevy 0.20, Vulkan, Linux dev, зависимости opt-level=0 в обеих сборках. Classic, 1600×900, High, 1705 объектов, стандартная камера.
BRP 15753, прогрев до замера, порядок A/B/B/A, по 3 интервала 8 с на сценарий за прогон. Общий FPS взвешен по времени.
Свёрнуто — до 17,24 / 13,98, после 13,54 / 13,52. Итог 15,65 → 13,53 FPS (−13,5%). Улучшения нет.
GrassClump ×1168 — до 16,09 / 13,16, после 16,11 / 15,78. Итог 14,63 → 15,94 FPS (+9,0%).
Поиск grass — до 12,70 / 12,61, после 14,17 / 15,82. Итог 12,65 → 15,00 FPS (+18,5%).
Параллельная игра и сторонняя компиляция меняли нагрузку. Разведочный замер 12,82 FPS до изменений исключён из парного сравнения.
BRP brp_extras/screenshot, просмотрены docs/screenshots/stage_perf01_search_base2.png и docs/screenshots/stage_perf01_search_after2.png.
Раскрытая группа — docs/screenshots/stage_perf01_expanded_after2.png, конец прокрутки — docs/screenshots/stage_perf01_end.png.
Проверены начало и конец списка, отсутствие обрезки и дублирования, чистое состояние сцены. Wayland сообщил об ограничении курсора.
BRP остановлен. Временная сборка, настройки и дубли удалены. Вердикт проверок PASS, рост FPS зависит от сценария.
