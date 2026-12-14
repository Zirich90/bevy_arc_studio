2026-12-05 05:21 UTC | UX-03
Запрос docs/clean_room_audit/prompts/stage_ux03_prompt.md.
Graphify не содержит новых узлов. Исходники и SHA-256 проверены.
src/ui_assets/catalog.rs fff39be944f6afe2a8cb7c2f33a5561d331ac6672ac242e87a980b7cda180ab9
src/ui_assets/preview.rs 28ea7e6c4134fa2c316810e65d547ce87ce06e0ac3839a4a20668159e6538328
src/ui_assets.rs, src/ui/i18n.rs — единая выдача, категории, поиск по словам и пути, видимые строки.
src/editor_registry.rs, src/world_environment.rs, crates/bevy_arc_rts/src/units.rs — пути моделей для карточек.
src/thumbnails.rs — при смене фильтра снимаются ожидающие задания, готовые текстуры сохраняются.
GLB/glTF — рендер Bevy, сцены — карта высот, префабы — схема корневых объектов и плиток.
cargo check --message-format=short -q --workspace --tests PASS.
cargo test --message-format=short -q -p bevy_arc_studio -p bevy_arc_rts --lib PASS, 147 + 11.
Добавлено 5 тестов, расширена проверка сканирования папки rts.
Bevy Linux, BRP 15743, 1600×900, отдельный профиль EN/RU.
Вкладка All — 162 карточки. Поиск epsilon — 8 объектов без дублей.
Фильтр RTS (Epsilon) + Ore Ref → Ore Refinery. Проверено размещение rts:orerefinery через карточку.
Открытие сцены вызывает диалог UX-01, Escape сохранил правки.
Просмотрены docs/screenshots/stage_ux03_{prefab_ru,scene_ru,unsaved}.png.
Просмотрены docs/screenshots/stage_ux03_epsilon.png и docs/screenshots/stage_ux03_ore.png.
Winit сообщил об ошибке перемещения курсора, проверенные действия прошли.
Bevy остановлен. Временные файлы удалены. R2 не менялся. Вердикт PASS.
