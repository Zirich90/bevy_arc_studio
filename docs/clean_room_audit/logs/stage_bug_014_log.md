# BUG-014 — сохранность сцены при ошибке шаблона

- Время: 2026-12-03T05:04:29+00:00, Europe/London.
- Промпт: docs/clean_room_audit/prompts/stage_bug_014_prompt.md.
- src/props.rs, src/studio.rs: подготовка сохраняет загруженный шаблон, спавн не читает его повторно.
- src/world_io.rs: .scn.json проверяется до замены сущностей, ресурсов, высот и выделения.
- src/mcp_commands.rs: preflight также включён в legacy LoadScene.
- src/game_process.rs: scene.switch оставляет Play-сессию активной при ошибке подготовки.
- RTS/PF2e переведены на общий контракт подготовки. Lasher GLB, генератор и ветка выбора модели не изменены.
- Cargo check --workspace --tests: PASS, exit 0, из локального кэша.
- Регрессия scene_load_rejects_missing_or_broken_template_without_replacing_live_scene: 1 PASS.
- Нативная сборка arc_studio_app: PASS. BRP-проверка на локальном порту 15721.
- BRP: missing.ron вернул OS error 2; broken.ron вернул ошибку синтаксиса UnitTemplate.
- Сохранённый JSON сцены до/после BRP равен, файл высот идентичен побайтно.
- Кадр docs/screenshots/stage_bug_014_load_rejected.png снят через brp_extras/screenshot и просмотрен. Сосна, выделение и сообщение об ошибке видны.
- Полный прогон тестов не запускался. Процесс проверки завершён.
- Вердикт Oracle: PASS для BUG-014.
