# R1V — Epsilon Ore Refinery

- Время: 2026-12-04T03:39:33+00:00, Europe/London.
- Промпт: docs/clean_room_audit/prompts/stage_r1v_orerefinery_prompt.md.
- Референс: https://mentalomega.com/index.php?page=epsilon_structures — официальное изображение и портрет. Картинки не входят в GLB.
- Силуэт: два светлых резервуара с дугами труб, тёмная рёберная дробилка, наклонный конвейер и раздвоенный задний маяк.
- Генератор: scripts/build_orerefinery.py, portable Blender 5.3.0. Геометрия и текстуры процедурные.
- Артефакт: assets/rts/orerefinery.glb, glTF 2.0, 4.11 МБ, 33 626 треугольников, восемь групп мешей.
- Восемь PBR-материалов, два встроенных PNG 1536 × 768, base color и metallic/roughness.
- Стекло alphaMode BLEND, alpha 0.31, отдельные центры сортировки. Руда и индикаторы используют emissive.
- Габариты по земле 6.285 × 7.066 м, шпиль до 6.116 м над нулём, цоколь заглублён на 1.35 м.
- Шаблон modules/rts/units/orerefinery.ron добавлен в спавнер RTS (Epsilon) и тест шаблонов. Исходный состав базы неизменен.
- Cargo check --workspace --tests: PASS. Нативная сборка arc_studio_app: PASS. Тесты bevy_arc_rts: 11 PASS.
- Bevy / Vulkan / BRP 15729: rts.spawn загрузил Ore Refinery и все восемь групп мешей. Визуальный подъём основания 0.497 м.
- docs/screenshots/stage_r1v_orerefinery_game_camera.png — выделенная фабрика с Bio Reactor рядом со штатной RTS-базой.
- docs/screenshots/stage_r1v_orerefinery_closeup.png — BRP crop 1024 × 687. Проверены стекло, конвейер, руда и силуэт антенны.
- Оба кадра просмотрены. Stop вернул Edit, временный процесс завершён. Полный rollback не проверялся.
- Вердикт: технический PASS для Ore Refinery. Добыча, обработка руды, экономика и R2 не менялись.
