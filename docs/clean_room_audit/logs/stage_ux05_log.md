2026-12-05 05:50 UTC | UX-05, контекстные рабочие пространства по исходному аудиту.
Запрос docs/clean_room_audit/prompts/stage_ux05_prompt.md. Graphify устарел, узлов Workspace нет.
src/ui/layout.rs 7ddd77561ca36db4e405eedc1d736abc92847c3737d57e9909736d5837a76b69
src/ui_assets.rs 69a0c73dd529bd2fe6ebbe25b08067aeb1cc5f9094af663845a7d27fceb2586a
src/ui.rs, src/ui/layout.rs, src/ui_toolbar.rs — переключатель Smart, меню раскладок, Ctrl+K и переходы инструментов.
src/projects.rs — стратегия открывает RTS, остальные шаблоны выбирают контекст при активной раскладке Smart.
src/ui_inspector.rs, src/world_environment.rs — инструменты по задаче, вода в ландшафте, свет и тестирование отдельно.
src/ui_assets.rs — каталоги строительства и RTS, восстановление фильтров. src/ui_hud.rs — подписи внутри сцены.
crates/bevy_arc_rts/src/hud.rs, src/ui/i18n.rs — запуск демо из панели модуля, локализация.
cargo check --message-format=short -q --workspace --tests PASS. Нативная сборка arc_studio_app PASS.
cargo test --message-format=short -q -p bevy_arc_studio -p bevy_arc_rts --lib PASS 158 + 11, 5 новых.
Bevy Linux Vulkan, BRP 15745, изолированный профиль, английский и русский интерфейс, 1600×900.
Просмотрены docs/screenshots/stage_ux05_{scene,terrain,build,rts,lighting,testing}.png.
Переключение шести вкладок оставило scene_dirty=false. L → level_builder, возврат в сцену → select.
В каталоге строительства 9 карточек, RTS 10. Проверено устранение перекрытия каталога и подписей.
Тестирование → запуск кнопкой → Playing → Shift+F5 → Edit. Снимок сцены восстановлен.
Панель RTS → Playing, 13 юнитов. Stop сообщил об удалённых ID процедурных объектов.
После регенерации BRP подтвердил 2048 SceneObject и scene_dirty=false. Просмотрен docs/screenshots/stage_ux05_restored.png.
Winit сообщил об ошибке перемещения курсора, действия BRP сработали. Bevy остановлен.
Промежуточные файлы удалены. R2 не менялся. Вердикт PASS.
