2026-12-05 04:59 UTC | UX-01 | PASS
Промпт docs/clean_room_audit/prompts/stage_ux01_prompt.md
Graphify устарел, новый src/scene_file.rs отсутствует. Сверены актуальные файлы.
SHA-256 src/scene_file.rs 23c0430869750762bc95b2c34d6402568d8c588629b515d4e7a694913f8c7342
src/studio.rs, src/lib.rs, src/scene_file.rs — путь, отслеживание содержимого и защита.
src/world_io.rs, src/mcp_commands.rs — фиксация пути после успеха, откат при ошибке записи пары.
src/ui.rs, src/ui_toolbar.rs, src/ui/layout.rs, src/ui_assets.rs, src/ui_hud.rs — единые действия.
crates/arc_studio_app/src/main.rs — обработка закрытия окна.
cargo check --message-format=short -q --workspace --tests PASS.
cargo test --message-format=short -q -p bevy_arc_studio --lib PASS, 136/136, 6 новых тестов.
Включая ошибку записи пары, закрытие окна, отмену, откат правок и смену пути.
Bevy Linux 1600×900, BRP 15741, отдельный конфиг, контрольные сцены в target/ux01.
Ctrl+S обновил A, Ctrl+Shift+S создал C с автоматическим расширением.
BRP LoadScene при правках заблокирован, Escape в диалоге сохранил правки.
«Сохранить» перед открытием A записало C. Повторный Ctrl+S изменил только A.
Проверены координаты X объектов в JSON — A [1,2,4], C [1,2,3].
Просмотрен docs/screenshots/stage_ux01_save_as.png — выделение пути, кнопки видны.
Просмотрен docs/screenshots/stage_ux01_unsaved.png — три действия и отметка изменений.
Закрытие окна проверено тестом Bevy. Аппаратный сбой при замене пары не моделировался.
Bevy остановлен. R2 без изменений.
