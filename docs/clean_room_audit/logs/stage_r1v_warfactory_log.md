# R1V — Epsilon War Factory

- Время: 2026-12-04T03:14:03+00:00, Europe/London.
- Промпт: docs/clean_room_audit/prompts/stage_r1v_warfactory_prompt.md.
- Референсы: https://mentalomega.com/images/bld/epswarfactory.png и официальный портрет War Factory. Исходные картинки не входят в GLB.
- Силуэт: продольный серебристый свод, наклонный секционный выезд, парные изогнутые рамы, фиолетовые панели и задние антенны.
- Генератор: scripts/build_warfactory.py, portable Blender 5.3.0. Геометрия и текстуры процедурные.
- Артефакт: assets/rts/warfactory.glb, glTF 2.0, 3.76 МБ, 25 892 треугольника, 5 групп мешей.
- Восемь PBR-материалов, два встроенных PNG 1536 × 768, base color и metallic/roughness. Смотровые огни emissive.
- Габариты по земле 5.57 × 6.77 м. Верх антенны на 4.717 м над нулём, основание заглублено на 1.26 м.
- crates/bevy_arc_rts/src/units.rs: штатный спавнер использует GLB и существующую визуальную посадку на склон, без правок рельефа или навигации.
- Cargo check --workspace --tests: PASS. Нативная сборка arc_studio_app: PASS.
- Bevy / Vulkan / BRP 15727: rts.start_map загрузил War Factory на штатной базе, в ECS видны все пять групп мешей. Подъём платформы 0.312 м.
- docs/screenshots/stage_r1v_warfactory_game_camera.png — выделенная War Factory в штатной базе, справа от Lasher.
- docs/screenshots/stage_r1v_warfactory_closeup.png — BRP crop 1000 × 687, временный экземпляр с видимыми выездом, крышей и антеннами.
- Оба кадра просмотрены. Stop вернул режим Edit, временный процесс завершён. Полный rollback не проверялся.
- Вердикт: технический PASS для War Factory. RON, состав базы, производство и R2 без изменений.
