# R1V — Lasher GLB и BRP

- Время: 2026-12-03T05:31:13+00:00, Europe/London.
- Промпт: docs/clean_room_audit/prompts/stage_r1v_lasher_prompt.md.
- Экспорт: scripts/build_lasher.py, Blender 5.3.0, --no-preview --save-blend.
- Генератор: совместимый Separate Color, проверка встроенных PBR-карт и emissive на выходе GLB.
- Артефакт: assets/rts/lasher.glb, glTF 2.0, 5.95 МБ.
- Геометрия: 2.412 × 4.405 × 1.698 м (Ш × Д × В), 70 336 треугольников, 5 мешей, 24 примитива.
- Иерархия: LasherTank → Lasher_Turret → Lasher_Barrel, независимые точки вращения.
- Материалы: 8 PBR, два встроенных PNG 2048 × 1024, base color и packed roughness/metallic. Два материала с emissive.
- Референс силуэта: target/reference_mo_lasher.png. Модель и текстуры процедурные.
- Cargo check --workspace --tests: PASS, exit 0. Rust, RON-юниты и R2 не менялись.
- Bevy Vulkan/BRP 15722: rts.start_map, 13 юнитов, один Lasher, 5 групп мешей и оба pivot в ECS.
- Команда движения доставила выбранный Lasher на открытый участок около XZ (-39, -36).
- docs/screenshots/stage_r1v_lasher_game_camera.png — RTS Play, тактический наклон камеры, выделенный Lasher.
- docs/screenshots/stage_r1v_lasher_closeup.png — BRP crop 870 × 560, ракурс три четверти, трава отключена только для кадра.
- Оба PNG просмотрены, модель не перекрыта. Stop вышел в Edit, временный процесс завершён. Общий rollback не проверялся.
- Вердикт: технический PASS для Lasher, художественная приёмка владельца отдельно. R2 без изменений.
