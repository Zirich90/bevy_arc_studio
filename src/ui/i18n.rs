use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Lang {
    #[default]
    En,
    Ru,
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub(crate) fn set(lang: Lang) {
    LANG.store(lang as u8, Ordering::Relaxed);
}

pub(crate) fn get() -> Lang {
    if LANG.load(Ordering::Relaxed) == Lang::Ru as u8 { Lang::Ru } else { Lang::En }
}

pub fn tr(en: &'static str, ru: &'static str) -> &'static str {
    if get() == Lang::Ru { ru } else { en }
}

/// Display text of a string owned by a plugin/registry: translated when known, English otherwise.
pub(crate) fn shown<'a>(en: &'a str) -> &'a str {
    if get() == Lang::Ru { ru(en).unwrap_or(en) } else { en }
}

pub(crate) fn label(en: &'static str) -> &'static str {
    shown(en)
}

/// Display spelling of a label: only the first letter changes, so registry keys and file names keep
/// their original spelling for search while the UI shows one consistent case.
pub(crate) fn sentence_case(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// Keep serialized identifiers and user labels intact. Match either spelling in the UI.
pub(crate) fn matches_name(name: &str, query: &str) -> bool {
    name.to_lowercase().contains(query) || ru(name).is_some_and(|alias| alias.to_lowercase().contains(query))
}

/// Short summaries for the status bar. The original command result stays in its tooltip and BRP.
pub(crate) fn feedback(raw: &str, lang: Lang) -> &str {
    let (en, ru) = match raw.split_once(' ').map(|v| v.0) {
        None if raw == "undo" => ("Undone", "Действие отменено"),
        None if raw == "redo" => ("Redone", "Действие повторено"),
        None if raw == "focus" => ("Selection in focus", "Фокус на выделении"),
        None if raw == "ok" => ("Done", "Готово"),
        Some("saved") => ("Scene saved", "Сцена сохранена"),
        Some("loaded") => ("Scene opened", "Сцена открыта"),
        Some("spawned") => ("Object added", "Объект добавлен"),
        Some("deleted") => ("Selection deleted", "Выделение удалено"),
        Some("duplicated") => ("Selection duplicated", "Копия создана"),
        Some("selected") => ("Selection changed", "Выделение изменено"),
        Some("transform") if raw.starts_with("transform set at ") => ("Transform changed", "Объект изменён"),
        Some("spec") => ("World settings changed", "Параметры мира изменены"),
        Some("ERR") => ("Error · Hover for details", "Ошибка · Наведите для подробностей"),
        _ => return raw,
    };
    if lang == Lang::Ru { ru } else { en }
}

pub(crate) fn ru(en: &str) -> Option<&'static str> {
    let ru = match en {
        // panels, tools, spawners
        "Global Settings" => "Общие настройки",
        "Terrain Generation" => "Генерация ландшафта",
        "Objects & Spawner" => "Объекты и спавнер",
        "Terrain Brushes" => "Кисти ландшафта",
        "Level Builder" => "Конструктор уровней",
        "Terrain Layers" => "Слои ландшафта",
        "Materials" => "Материалы",
        "Prefabs" => "Префабы",
        "Node Graph" => "Граф нод",
        "Modules" => "Модули",
        "Select" => "Выбор",
        "Ready" => "Готово",
        "Terrain Brush" => "Кисть рельефа",
        "Select / Move / Rotate / Scale gizmo" => "Выбор / Перемещение / Вращение / Масштаб",
        "Sculpt, paint pines, erase props" => "Лепка, посадка сосен, удаление объектов",
        "Rooms, walls, doors, stairs on a snap grid" => "Комнаты, стены, двери, лестницы по сетке",
        "Props" => "Объекты",
        "Pine" | "PineTree" => "Сосна",
        "GrassClump" => "Трава",
        "Reeds" => "Камыш",
        "WoodenPier" => "Деревянный пирс",
        "CampfireSite" => "Кострище",
        "Boulder" => "Валун",
        "Campfire" => "Костёр",
        "Pier" => "Пирс",
        "Lantern" => "Фонарь",
        "Duck" => "Утка",
        "World" => "Мир",
        "Demo Tavern" => "Демо-таверна",
        "Misty Dusk" => "Туманный закат",
        "prefabs" => "Префабы",
        "scenes" => "Сцены",
        "models" => "Модели",
        "nature" => "Природа",
        "castle" => "Замок",
        "Stone Dungeon" => "Каменное подземелье",
        "Wood Tavern" => "Деревянная таверна",
        "Castle Brick" => "Замковый кирпич",
        "Room Box" => "Комната",
        "Wall Line" => "Стена",
        "Floor Brush" => "Кисть пола",
        "Eraser" => "Ластик",
        "Place Door" => "Дверь",
        "Place Arch" => "Арка",
        "Place Stairs" => "Лестница",
        "Place Pillar" => "Колонна",
        "Place Torch" => "Факел",
        // inspector sections
        "Terrain & Erosion" => "Ландшафт и эрозия",
        "Biome Foliage" => "Растительность биома",
        "Lake & Water" => "Озеро и вода",
        "Sun & Atmosphere" => "Солнце и атмосфера",
        "Fog & God Rays" => "Туман и лучи",
        "Quality" => "Качество",
        // world parameters
        "empty grid scene" => "пустая сетка",
        "seed" => "сид",
        "size" => "размер",
        "resolution" => "разрешение",
        "base height" => "базовая высота",
        "mountain height" => "высота гор",
        "max height" => "макс. высота",
        "noise frequency" => "частота шума",
        "domain warp" => "искажение домена",
        "erosion droplets" => "капли эрозии",
        "thermal iterations" => "термальные итерации",
        "forest density" => "плотность леса",
        "boulder density" => "плотность валунов",
        "grass density" => "плотность травы",
        "lake x" => "озеро X",
        "lake z" => "озеро Z",
        "lake radius" => "радиус озера",
        "lake depth" => "глубина озера",
        "water level" => "уровень воды",
        "shore foam" => "пена у берега",
        "camp x" => "лагерь X",
        "camp z" => "лагерь Z",
        "clearing radius" => "радиус поляны",
        "time of day" => "время суток",
        "auto sun" => "авто-солнце",
        "sun speed" => "скорость солнца",
        "sun intensity" => "яркость солнца",
        "shadows" => "тени",
        "bloom" => "свечение",
        "reflections" => "отражения",
        "fog" => "туман",
        "fog density" => "плотность тумана",
        "fog color" => "цвет тумана",
        "god rays" => "лучи",
        // terrain brush
        "Brush" => "Кисть",
        "Raise" => "Поднять",
        "Lower" => "Опустить",
        "Smooth" => "Сгладить",
        "Flatten" => "Выровнять",
        "Paint Pines" => "Сажать сосны",
        "Erase Props" => "Стирать объекты",
        "Brush Radius (m)" => "Радиус кисти (м)",
        "Strength" => "Сила",
        // terrain surface slots
        "Terrain master" => "Мастер-поверхность",
        "Sand" => "Песок",
        "Gravel" => "Гравий",
        "Grass" => "Трава",
        "Moss" => "Мох",
        "Rock" => "Скала",
        "Snow" => "Снег",
        _ => return None,
    };
    Some(ru)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_search_accepts_both_names_and_preserves_custom_labels() {
        assert!(matches_name("PineTree", "сосн"));
        assert!(matches_name("PineTree", "pine"));
        assert!(matches_name("Куст №2", "куст"));
        assert_eq!(ru("PineTree"), Some("Сосна"));
        assert_eq!(ru("PineTree №2"), None);
        assert!(!matches_name("Reeds", "сосн"));
    }

    #[test]
    fn sentence_case_changes_only_the_first_letter() {
        assert_eq!(sentence_case("seed"), "Seed");
        assert_eq!(sentence_case("сид"), "Сид");
        assert_eq!(sentence_case("base height"), "Base height");
        assert_eq!(sentence_case("RTS (Epsilon)"), "RTS (Epsilon)");
        assert_eq!(sentence_case(""), "");
    }

    #[test]
    fn undo_redo_status_tracks_language() {
        assert_eq!(feedback("undo", Lang::Ru), "Действие отменено");
        assert_eq!(feedback("redo", Lang::Ru), "Действие повторено");
        assert_eq!(feedback("undo", Lang::En), "Undone");
        assert_eq!(feedback("redo", Lang::En), "Redone");
    }

    #[test]
    fn scene_feedback_translates_known_actions_and_preserves_unknown_messages() {
        assert_eq!(feedback("loaded /tmp/test.arc (v3)", Lang::Ru), "Сцена открыта");
        assert_eq!(feedback("spawned PineTree", Lang::En), "Object added");
        assert!(feedback("ERR invalid path", Lang::Ru).starts_with("Ошибка"));
        assert_eq!(feedback("custom event", Lang::Ru), "custom event");
    }

    #[test]
    fn tr_follows_language_and_defaults_to_english() {
        set(Lang::En);
        assert_eq!(tr("Assets", "Ассеты"), "Assets");
        assert_eq!(label("Terrain Brushes"), "Terrain Brushes");
        assert_eq!(shown("mountain height"), "mountain height");
        set(Lang::Ru);
        assert_eq!(tr("Assets", "Ассеты"), "Ассеты");
        assert_eq!(label("Terrain Brushes"), "Кисти ландшафта");
        assert_eq!(label("Quillshade"), "Quillshade");
        assert_eq!(shown("mountain height"), "высота гор");
        set(Lang::En);
    }
}