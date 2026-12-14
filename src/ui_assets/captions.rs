//! Display aliases only. Registry labels and relative paths remain the catalog keys.
use super::catalog::{Action, Item};
use crate::ui::i18n::{self, Lang};

fn words(name: &str) -> String {
    let mut out = String::new();
    let mut chars = name.chars().peekable();
    let mut prev = ' ';
    while let Some(c) = chars.next() {
        if c == '_' || c == '-' || c.is_whitespace() {
            prev = ' ';
            continue;
        }
        let boundary = c.is_uppercase()
            && (prev.is_lowercase()
                || prev.is_numeric()
                || (prev.is_uppercase() && chars.peek().is_some_and(|n| n.is_lowercase())));
        if !out.is_empty() && (prev == ' ' || boundary) {
            out.push(' ');
        }
        out.push(c);
        prev = c;
    }
    i18n::sentence_case(if out.is_empty() { name } else { &out })
}

pub(super) fn title(item: &Item, lang: Lang) -> String {
    if let Action::Model(path) = &item.action {
        if let Some(title) = nature_variant(path, lang) {
            return title;
        }
        if let Some((en, ru)) = bundled(path) {
            return if lang == Lang::Ru { ru } else { en }.into();
        }
    }
    if lang == Lang::Ru
        && let Some(ru) = i18n::ru(&item.name)
    {
        return ru.into();
    }
    words(&item.name)
}

fn nature_variant(path: &str, lang: Lang) -> Option<String> {
    let stem = path
        .strip_prefix("showcase/nature/")?
        .strip_suffix(".glb")?;
    let base = stem.strip_suffix("_detailed").unwrap_or(stem);
    let letter = base.chars().next_back().filter(char::is_ascii_uppercase)?;
    let (en, ru) = match base.strip_suffix(letter)? {
        "rock_large" => ("Large rock", "Большая скала"),
        "rock_small" => ("Small rock", "Малая скала"),
        "rock_tall" => ("Tall rock", "Высокая скала"),
        "stone_large" => ("Large stone", "Большой камень"),
        "stone_tall" => ("Tall stone", "Высокий камень"),
        "tree_pineDefault" => ("Pine", "Сосна"),
        "tree_pineGround" => ("Low pine", "Низкая сосна"),
        "tree_pineRound" => ("Round pine", "Пышная сосна"),
        "tree_pineSmall" => ("Small pine", "Малая сосна"),
        "tree_pineTall" if base != stem => ("Tall pine HD", "Высокая сосна HD"),
        "tree_pineTall" => ("Tall pine", "Высокая сосна"),
        _ => return None,
    };
    Some(format!(
        "{} {letter}",
        if lang == Lang::Ru { ru } else { en }
    ))
}

fn bundled(path: &str) -> Option<(&'static str, &'static str)> {
    let stem = path.strip_prefix("showcase/")?.strip_suffix(".glb")?;
    Some(match stem {
        "nature/plant_bushDetailed" => ("Leafy bush", "Густой куст"),
        "nature/log_stack" => ("Log pile", "Поленница"),
        "nature/log_stackLarge" => ("Large log pile", "Большая поленница"),
        "nature/stump_old" => ("Old stump", "Старый пень"),
        "nature/tree_cone" => ("Conifer", "Хвойное дерево"),
        "nature/tree_cone_dark" => ("Dark conifer", "Тёмная хвоя"),
        "nature/tree_cone_fall" => ("Autumn conifer", "Осенняя хвоя"),
        "castle/bridge-draw" => ("Drawbridge", "Подъёмный мост"),
        "castle/bridge-straight-pillar" => ("Bridge pillar", "Опора моста"),
        "castle/bridge-straight" => ("Straight bridge", "Прямой мост"),
        "castle/door" => ("Door", "Дверь"),
        "castle/flag-banner-long" => ("Long banner", "Длинное знамя"),
        "castle/flag-banner-short" => ("Short banner", "Короткое знамя"),
        "castle/flag-pennant" => ("Pennant", "Вымпел"),
        "castle/flag-wide" => ("Wide flag", "Широкий флаг"),
        "castle/flag" => ("Flag", "Флаг"),
        "castle/gate" => ("Gate", "Ворота"),
        "castle/ground-hills" => ("Hills", "Холмы"),
        "castle/ground" => ("Ground", "Земля"),
        "castle/metal-gate" => ("Iron gate", "Железные ворота"),
        "castle/rocks-large" => ("Large rocks", "Крупные скалы"),
        "castle/rocks-small" => ("Small rocks", "Мелкие скалы"),
        "castle/siege-ballista-demolished" => ("Broken ballista", "Обломки баллисты"),
        "castle/siege-ballista" => ("Ballista", "Баллиста"),
        "castle/siege-catapult-demolished" => ("Broken catapult", "Обломки катапульты"),
        "castle/siege-catapult" => ("Catapult", "Катапульта"),
        "castle/siege-ram-demolished" => ("Broken ram", "Обломки тарана"),
        "castle/siege-ram" => ("Battering ram", "Таран"),
        "castle/siege-tower-demolished" => ("Ruined siege tower", "Обломки осадной башни"),
        "castle/siege-tower" => ("Siege tower", "Осадная башня"),
        "castle/siege-trebuchet-demolished" => ("Broken trebuchet", "Обломки требушета"),
        "castle/siege-trebuchet" => ("Trebuchet", "Требушет"),
        "castle/stairs-stone-square" => ("Square steps", "Квадратные ступени"),
        "castle/stairs-stone" => ("Stone steps", "Каменные ступени"),
        "castle/tower-base" => ("Tower base", "Основание башни"),
        "castle/tower-hexagon-base" => ("Hex base", "Гранёный цоколь"),
        "castle/tower-hexagon-mid" => ("Hex tier", "Гранёный ярус"),
        "castle/tower-hexagon-roof-secondary" => ("Small hex roof", "Малая шатровая крыша"),
        "castle/tower-hexagon-roof" => ("Hex roof", "Шатровая крыша"),
        "castle/tower-hexagon-top-wood" => ("Wooden top", "Верх из дерева"),
        "castle/tower-hexagon-top" => ("Hex top", "Гранёный верх"),
        "castle/tower-slant-roof" => ("Sloped roof", "Скатная крыша"),
        "castle/tower-square-arch" => ("Tower arch", "Арка башни"),
        "castle/tower-square-base-border" => ("Base trim", "Бордюр цоколя"),
        "castle/tower-square-base-color" => ("Painted base", "Цветной цоколь"),
        "castle/tower-square-base" => ("Square base", "Квадратный цоколь"),
        "castle/tower-square-mid-color" => ("Painted tier", "Цветной ярус"),
        "castle/tower-square-mid-door" => ("Tier with door", "Ярус с дверью"),
        "castle/tower-square-mid-open-simple" => ("Simple opening", "Простой проём"),
        "castle/tower-square-mid-open" => ("Open tier", "Открытый ярус"),
        "castle/tower-square-mid-windows" => ("Window tier", "Ярус с окнами"),
        "castle/tower-square-mid" => ("Square tier", "Квадратный ярус"),
        "castle/tower-square-roof" => ("Tower roof", "Крыша башни"),
        "castle/tower-square-top-color" => ("Painted top", "Цветной верх"),
        "castle/tower-square-top-roof-high-windows" => ("Window roof", "Крыша с окнами"),
        "castle/tower-square-top-roof-high" => ("High roof", "Высокая крыша"),
        "castle/tower-square-top-roof-rounded" => ("Round roof", "Круглая крыша"),
        "castle/tower-square-top-roof" => ("Square roof", "Кровля башни"),
        "castle/tower-square-top" => ("Square top", "Верх башни"),
        "castle/tower-square" => ("Square tower", "Квадратная башня"),
        "castle/tower-top" => ("Tower top", "Вершина башни"),
        "castle/tree-large" => ("Large tree", "Большое дерево"),
        "castle/tree-log" => ("Log", "Бревно"),
        "castle/tree-small" => ("Small tree", "Малое дерево"),
        "castle/tree-trunk" => ("Tree trunk", "Ствол дерева"),
        "castle/wall-corner-half-tower" => ("Tower corner", "Угол с башней"),
        "castle/wall-corner-half" => ("Half corner", "Низкий угол"),
        "castle/wall-corner-slant" => ("Slant corner", "Косой угол"),
        "castle/wall-corner" => ("Wall corner", "Угол стены"),
        "castle/wall-doorway" => ("Doorway", "Дверной проём"),
        "castle/wall-half-modular" => ("Modular half wall", "Модуль полустены"),
        "castle/wall-half" => ("Half wall", "Полустена"),
        "castle/wall-narrow-corner" => ("Narrow corner", "Узкий угол"),
        "castle/wall-narrow-gate" => ("Narrow gate", "Узкие ворота"),
        "castle/wall-narrow-stairs-rail" => ("Stair rail", "Перила лестницы"),
        "castle/wall-narrow-stairs" => ("Narrow stairs", "Узкая лестница"),
        "castle/wall-narrow-wood-fence" => ("Wooden fence", "Деревянный забор"),
        "castle/wall-narrow-wood" => ("Palisade", "Частокол"),
        "castle/wall-narrow" => ("Narrow wall", "Узкая стена"),
        "castle/wall-pillar" => ("Wall pillar", "Столб стены"),
        "castle/wall-stud" => ("Wall stud", "Стойка стены"),
        "castle/wall-to-narrow" => ("Wall taper", "Переход стены"),
        "castle/wall" => ("Wall", "Стена"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::super::catalog;
    use super::*;

    fn model(name: &str) -> Item {
        Item {
            name: name.into(),
            group: "nature".into(),
            action: Action::Model(format!("showcase/nature/{name}.glb")),
        }
    }

    #[test]
    fn aliases_search_in_both_languages_without_changing_the_model_key() {
        let item = model("plant_bushDetailed");
        assert_eq!(title(&item, Lang::Ru), "Густой куст");
        assert_eq!(title(&item, Lang::En), "Leafy bush");
        let key = item.search_key();
        assert!(catalog::matches(
            &key,
            &["куст", "leafy", "природа", "plant_bushdetailed.glb"]
        ));
        assert!(!catalog::matches(&key, &["куст", "rock"]));
        assert_eq!(item.path(), "showcase/nature/plant_bushDetailed.glb");
        assert_eq!(item.name, "plant_bushDetailed");
        let target = super::super::Placing::Model(super::super::model_kind(item.path()));
        assert!(item.is_target(&target));
        assert!(!model("tree_cone").is_target(&target));
    }

    #[test]
    fn variants_keep_their_letter_and_detail_level() {
        for lang in [Lang::En, Lang::Ru] {
            let a = title(&model("tree_pineTallA"), lang);
            let b = title(&model("tree_pineTallB"), lang);
            let detailed = title(&model("tree_pineTallA_detailed"), lang);
            assert!(a.ends_with(" A") && b.ends_with(" B"));
            assert_ne!(a, detailed);
        }
    }

    #[test]
    fn file_names_keep_acronyms_numbers_and_unicode_outside_bundled_paths() {
        assert_eq!(words("HDRSky__night-02"), "HDR Sky night 02");
        assert_eq!(words("ёлкаЗимняя_A"), "Ёлка Зимняя A");
        let mut item = model("plant_bushDetailed");
        item.action = Action::Model("models/plant_bushDetailed.glb".into());
        assert_eq!(title(&item, Lang::Ru), "Plant bush Detailed");
    }
}
