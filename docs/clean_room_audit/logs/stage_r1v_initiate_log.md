# R1V — Epsilon Initiate

- Время: 2026-12-03T05:42:18+00:00, Europe/London.
- Промпт: docs/clean_room_audit/prompts/stage_r1v_initiate_prompt.md.
- Референс: https://mentalomega.com/index.php?page=epsilon_infantry — портрет Initiate и восемь ракурсов спрайта. Изображения не входят в GLB.
- Силуэт: поза с рукой у виска, светлый раздельный бронежилет, тёмная форма, голубая оптика, наплечники и компактный пси-блок.
- Генератор: scripts/build_initiate.py, Blender 5.3.0. Геометрия и атласы процедурные.
- Артефакт: assets/rts/initiate.glb, glTF 2.0, 2.88 МБ, 14 368 треугольников, 5 мешей.
- Восемь PBR-материалов. Два встроенных PNG 1536 × 768, base color и roughness/metallic, emissive у оптики.
- Рост 1.890 м. Экспорт в статичной позе, без скелета и анимации.
- crates/bevy_arc_rts/src/units.rs: штатный спавнер подключает GLB для initiate, прежний Lasher сохранён.
- Cargo check --workspace --tests: PASS. Нативная сборка arc_studio_app: PASS.
- Bevy Vulkan/BRP 15723: штатный запуск RTS, три Initiate и все пять групп мешей у каждого.
- Отряд принял и выполнил команду движения на открытый участок около XZ (-35, -35).
- docs/screenshots/stage_r1v_initiate_game_camera.png — штатный Play, камера RTS и три выделенных Initiate.
- docs/screenshots/stage_r1v_initiate_closeup.png — BRP crop 650 × 610, служебные кольца и трава временно скрыты только для кадра.
- Оба PNG просмотрены. Stop вернул режим Edit, временный процесс завершён. Общий rollback не проверялся.
- Вердикт: технический PASS для Initiate. RON, поведение, остальные юниты и R2 без изменений.
