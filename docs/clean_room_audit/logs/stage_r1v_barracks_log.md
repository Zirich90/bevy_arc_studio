# R1V — Epsilon Barracks

- Время: 2026-12-04T02:31:57+00:00, Europe/London.
- Промпт: docs/clean_room_audit/prompts/stage_r1v_barracks_prompt.md.
- Референсы: официальные epsbarracks.png и brckicon.png от Mental Omega. Исходные изображения не входят в GLB.
- Силуэт: стальной бюст Юрия, голубые глаза, дуги кабелей, расходящиеся опоры и парадная лестница.
- Генератор: scripts/build_barracks.py, portable Blender 5.3.0. Геометрия и текстуры процедурные.
- Артефакт: assets/rts/barracks.glb; glTF 2.0, 3.80 МБ, 35 446 треугольников, пять групп мешей.
- Восемь PBR-материалов, два встроенных PNG 1536 × 768, base color и metallic/roughness. Голубая подсветка emissive.
- Габариты 4.86 × 4.54 м, антенна до 4.56 м над нулём, основание заглублено до 1.05 м.
- crates/bevy_arc_rts/src/units.rs: GLB подключён к штатному Barracks, переиспользована визуальная адаптация основания. RON и навигация не менялись.
- Cargo check --workspace --tests: PASS. Нативная сборка arc_studio_app: PASS.
- Bevy / Vulkan / BRP 15726: штатный rts.start_map загрузил Barracks со всеми пятью группами мешей. Визуальный подъём платформы 0.601 м.
- docs/screenshots/stage_r1v_barracks_closeup.png — BRP crop 920 × 687, отдельный экземпляр на открытом участке, кольцо скрыто только для кадра.
- docs/screenshots/stage_r1v_barracks_game_camera.png — выделенный Barracks на штатной RTS-базе.
- Оба финальных кадра просмотрены. Лицевые панели не конфликтуют с поверхностью, модель целиком в кадре. Stop вернул Edit, временный процесс завершён.
- Вердикт: технический PASS для Barracks. Производство, экономика и R2 без изменений.
