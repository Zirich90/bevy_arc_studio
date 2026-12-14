# R1V — Epsilon Construction Yard

- Время: 2026-12-03T06:45:54+00:00, Europe/London.
- Промпт: docs/clean_room_audit/prompts/stage_r1v_conyard_prompt.md.
- Референс: https://mentalomega.com/images/bld/epsconyard.png, официальное изометрическое изображение. В GLB не входит.
- Силуэт: асимметричная площадка, серебристый арочный ангар, бронзовый кран слева, фиолетовые панели и раздвоенный шпиль.
- Генератор: scripts/build_conyard.py, portable Blender 5.3.0. Геометрия и текстуры процедурные.
- Артефакт: assets/rts/conyard.glb, glTF 2.0, 4.06 МБ, 30 860 треугольников, 6 групп мешей.
- Восемь PBR-материалов, два встроенных PNG 1536 × 768, base color и metallic/roughness. Отдельный emissive-материал.
- Габариты 7.76 × 7.72 м, шпиль до 5.64 м над нулём. Цоколь заглублён до 1.48 м.
- src/props.rs и crates/bevy_arc_rts/src/units.rs: при спавне только визуальная модель conyard поднимается по выборке высот в контуре, не меняя рельеф и навигацию.
- Cargo check --workspace --tests: PASS. Нативная сборка arc_studio_app: PASS.
- Bevy / Vulkan / BRP 15725: штатный rts.start_map создал базу с одним conyard и шестью группами мешей модели.
- Визуальный подъём площадки на штатной позиции составил 0.732 м, основание и эмблема больше не перекрываются рельефом.
- docs/screenshots/stage_r1v_conyard_game_camera.png — штатная позиция в базе и выделение.
- docs/screenshots/stage_r1v_conyard_closeup.png — BRP crop 1000 × 715, отдельный экземпляр на открытом участке, служебное кольцо скрыто.
- Оба кадра визуально проверены. Stop вернул режим Edit. Временный процесс завершён, полный rollback не проверялся.
- Вердикт: технический PASS для Construction Yard. Остальные GLB, RON, сценарий карты и R2 без изменений.
