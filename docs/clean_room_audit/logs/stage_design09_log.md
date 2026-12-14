# DESIGN-09 — пропорции и интервалы
2026-12-05 13:41 UTC. Вердикт PASS.
Эталоны ArcStudio_01_Classic_Studio.png, ArcStudio_02_Focus_Mode.png, ArcStudio_03_Smart_Workspaces.png.
Изменены src/ui/layout.rs, src/ui_inspector.rs, src/ui_outliner.rs, src/ui_toolbar.rs и src/world_environment.rs.
Граф от 2026-11-01 устарел. Текущие исходники проверены по target/design09/sources.sha256.
При 1600×900 Classic делит ширину на 264 / 1024 / 312, Smart на 252 / 1000 / 348.
Focus — окно кисти около 416×412 при ориентире 415×417. Интервал 12, бегунки сохранены.
При ширине менее 1450 или высоте менее 840 сохранены компактные интервалы.
Cargo check для workspace с тестами и сборка редактора Linux прошли.
Тесты библиотеки прошли, 233 из 233. Добавлены три теста и расширены проверки сетки кистей и координат.
Bevy BRP 15765, временный профиль RU. Просмотрены снимки brp_extras/screenshot в docs/screenshots/.
stage_design09_classic.png и stage_design09_classic_small.png — объект и координаты.
stage_design09_focus.png и stage_design09_focus_small.png — окно кисти и панели инструментов.
stage_design09_smart.png и stage_design09_smart_small.png — генерация, кисти и каталог.
stage_design09_settings.png — вкладки в один ряд, stage_design09_snapping.png — обе команды привязки.
stage_design09_advanced.png — дополнительные кисти и прокрутка подсказок.
Wayland ограничивал перемещение системного указателя. Действия подтверждены BRP-кадрами.
Статус сцены без изменений. Тестовый процесс закрыт, R2 не затронут. Проверка пробелов прошла.
