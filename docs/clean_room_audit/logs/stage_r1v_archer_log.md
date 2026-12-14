# R1V — Epsilon Archer

- Время: 2026-12-03T05:56:37+00:00, Europe/London.
- Промпт: docs/clean_room_audit/prompts/stage_r1v_archer_prompt.md.
- Референс: https://mentalomega.com/index.php?page=epsilon_infantry — портрет Archer и спрайт в восьми ракурсах, не входят в GLB.
- Силуэт: закрытый шлем с голубой оптикой, массивные руки, фиолетовые акценты, высокий лук с янтарной подсветкой и заплечный колчан.
- Генератор: scripts/build_archer.py, общие геометрические и PBR-хелперы. Экспорт в имеющемся portable Blender 5.3.0, без установки.
- Артефакт: assets/rts/archer.glb, glTF 2.0, 2.99 МБ, 13 816 треугольников, 6 мешей.
- PBR: 8 материалов, встроенные base color и metallic/roughness PNG 1536 × 768. Emissive у оптики и янтарных элементов.
- Статичная поза, без скелета и анимации. Модель и текстуры процедурные.
- crates/bevy_arc_rts/src/units.rs: штатный спавнер подключает GLB и границы выделения только для archer.
- Cargo check --workspace --tests: PASS. Нативная сборка arc_studio_app: PASS.
- Bevy / Vulkan / BRP 15724: три Archer созданы штатной командой rts.spawn в существующей RTS-арене. Все шесть групп мешей на каждом загружены.
- Отряд выполнил команду движения в район XZ (-31, -30). Начальный сценарий арены не менялся.
- docs/screenshots/stage_r1v_archer_game_camera.png — три Archer выделены в RTS Play.
- docs/screenshots/stage_r1v_archer_closeup.png — BRP crop 720 × 610, одиночный юнит, трава и служебные кольца скрыты для кадра.
- Оба кадра просмотрены. Stop вернул режим Edit. Полный rollback не проверялся.
- Вердикт: технический PASS для Archer. Игровая логика, RON, существующие GLB и R2 без изменений.
