//! Pure RTS data: faction, `.ron` unit templates and formation math. No ECS systems here.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Component, Reflect, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[reflect(Component)]
pub enum RtsFaction {
    #[default]
    Epsilon,
    Enemy,
}

impl RtsFaction {
    pub const ALL: [RtsFaction; 2] = [RtsFaction::Epsilon, RtsFaction::Enemy];

    pub fn label(self) -> &'static str {
        match self {
            RtsFaction::Epsilon => "Epsilon",
            RtsFaction::Enemy => "Enemy",
        }
    }

    /// Epsilon purple; the placeholder enemy is red.
    pub fn color(self) -> Color {
        match self {
            RtsFaction::Epsilon => Color::srgb(0.62, 0.25, 0.95),
            RtsFaction::Enemy => Color::srgb(0.95, 0.22, 0.15),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitKind {
    Infantry,
    Vehicle,
    Building,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Weapon {
    pub range: f32,
    pub damage: f32,
    pub cooldown: f32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct UnitTemplate {
    pub name: String,
    pub kind: UnitKind,
    #[serde(default)]
    pub faction: RtsFaction,
    pub hp: f32,
    /// Ground speed in m/s (0 for buildings).
    #[serde(default)]
    pub speed: f32,
    #[serde(default = "default_radius")]
    pub radius: f32,
    #[serde(default)]
    pub cost: u32,
    /// Production time in seconds.
    #[serde(default)]
    pub build_time: f32,
    #[serde(default)]
    pub weapon: Option<Weapon>,
    /// Body colour (sRGB); the faction disc uses the faction colour instead.
    pub color: (f32, f32, f32),
    #[serde(default = "default_scale")]
    pub scale: f32,
    /// Building footprint half extents (x, y, z); ignored for mobile units.
    #[serde(default)]
    pub size: (f32, f32, f32),
}

fn default_radius() -> f32 {
    0.5
}

fn default_scale() -> f32 {
    1.0
}

impl UnitTemplate {
    pub fn parse(text: &str) -> Result<Self, String> {
        let template: UnitTemplate = ron::from_str(text).map_err(|e| e.to_string())?;
        for (field, value) in [("hp", template.hp), ("radius", template.radius), ("scale", template.scale)] {
            if !value.is_finite() || value <= 0.0 {
                return Err(format!("{field} must be finite and positive"));
            }
        }
        for (field, value) in [("speed", template.speed), ("build_time", template.build_time)] {
            if !value.is_finite() || value < 0.0 {
                return Err(format!("{field} must be finite and nonnegative"));
            }
        }
        for (field, value) in [("color.r", template.color.0), ("color.g", template.color.1), ("color.b", template.color.2)] {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(format!("{field} must be finite and in 0..=1"));
            }
        }
        for (field, value) in [("size.x", template.size.0), ("size.y", template.size.1), ("size.z", template.size.2)] {
            if !value.is_finite() {
                return Err(format!("{field} must be finite"));
            }
            if template.kind == UnitKind::Building && value <= 0.0 {
                return Err(format!("{field} must be positive for buildings"));
            }
        }
        if let Some(weapon) = &template.weapon {
            for (field, value) in [("weapon.range", weapon.range), ("weapon.cooldown", weapon.cooldown)] {
                if !value.is_finite() || value <= 0.0 {
                    return Err(format!("{field} must be finite and positive"));
                }
            }
            if !weapon.damage.is_finite() || weapon.damage < 0.0 {
                return Err("weapon.damage must be finite and nonnegative".into());
            }
        }
        Ok(template)
    }

    /// Loads `<units_dir>/<name>.ron`; `name` is a bare file stem.
    pub fn load(name: &str) -> Result<Self, String> {
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return Err(format!("invalid unit template name '{name}'"));
        }
        let path = units_dir().join(format!("{name}.ron"));
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

}

/// Folder with unit templates: a game's own `assets/units` wins over `modules/rts/units`.
pub fn units_dir() -> std::path::PathBuf {
    let game = bevy_arc_studio::props::assets_dir().join("units");
    if game.is_dir() { game } else { bevy_arc_studio::modules::modules_dir().join(crate::MODULE_ID).join("units") }
}

/// Stems of `*.ron` in [`units_dir`].
pub fn available_templates() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(units_dir())
        .map(|rd| rd.flatten().filter_map(|e| e.file_name().into_string().ok()).filter_map(|n| n.strip_suffix(".ron").map(str::to_string)).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// Centered grid of move-order offsets for `n` units (rows of `ceil(sqrt(n))`), so a group does not stack on one point.
pub fn formation_offsets(n: usize, spacing: f32) -> Vec<Vec2> {
    if n == 0 {
        return Vec::new();
    }
    let cols = (n as f32).sqrt().ceil() as usize;
    let rows = n.div_ceil(cols);
    let raw: Vec<Vec2> = (0..n)
        .map(|i| {
            let (r, c) = (i / cols, i % cols);
            let in_row = if r == rows - 1 { n - r * cols } else { cols };
            Vec2::new((c as f32 - (in_row as f32 - 1.0) * 0.5) * spacing, (r as f32 - (rows as f32 - 1.0) * 0.5) * spacing)
        })
        .collect();
    // a partial last row shifts the centroid; recenter so the group lands on the order point
    let mean = raw.iter().copied().sum::<Vec2>() / n as f32;
    raw.into_iter().map(|p| p - mean).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formation_is_centered_and_unique() {
        let pts = formation_offsets(5, 2.0);
        assert_eq!(pts.len(), 5);
        let sum: Vec2 = pts.iter().copied().sum();
        assert!(sum.length() < 1e-4, "centered: {sum:?}");
        for i in 0..pts.len() {
            for j in i + 1..pts.len() {
                assert!(pts[i].distance(pts[j]) >= 1.9, "no stacking");
            }
        }
        assert!(formation_offsets(0, 2.0).is_empty());
        assert_eq!(formation_offsets(1, 2.0), vec![Vec2::ZERO]);
    }

    #[test]
    fn all_bundled_templates_parse() {
        for (name, text) in [
            ("archer", include_str!("../../../modules/rts/units/archer.ron")),
            ("barracks", include_str!("../../../modules/rts/units/barracks.ron")),
            ("bioreactor", include_str!("../../../modules/rts/units/bioreactor.ron")),
            ("orerefinery", include_str!("../../../modules/rts/units/orerefinery.ron")),
            ("conyard", include_str!("../../../modules/rts/units/conyard.ron")),
            ("enemy_rifleman", include_str!("../../../modules/rts/units/enemy_rifleman.ron")),
            ("enemy_tank", include_str!("../../../modules/rts/units/enemy_tank.ron")),
            ("initiate", include_str!("../../../modules/rts/units/initiate.ron")),
            ("lasher", include_str!("../../../modules/rts/units/lasher.ron")),
            ("warfactory", include_str!("../../../modules/rts/units/warfactory.ron")),
        ] {
            let result = UnitTemplate::parse(text);
            assert!(result.is_ok(), "{name}: {result:?}");
        }
    }

    #[test]
    fn template_rejects_invalid_dimensions_and_numbers() {
        let valid = r#"(
            name: "Test", kind: Building, hp: 100.0, speed: 1.0,
            radius: 0.5, cost: 0, build_time: 0.0, scale: 1.0,
            size: (1.0, 2.0, 3.0), color: (0.0, 0.5, 1.0),
            weapon: Some((range: 12.0, damage: 0.0, cooldown: 0.8)),
        )"#;
        assert!(UnitTemplate::parse(valid).is_ok());
        for (from, to, field) in [
            ("hp: 100.0", "hp: 0.0", "hp"),
            ("hp: 100.0", "hp: NaN", "hp"),
            ("radius: 0.5", "radius: -0.5", "radius"),
            ("scale: 1.0", "scale: 0.0", "scale"),
            ("scale: 1.0", "scale: inf", "scale"),
            ("speed: 1.0", "speed: -1.0", "speed"),
            ("build_time: 0.0", "build_time: -1.0", "build_time"),
            ("size: (1.0, 2.0, 3.0)", "size: (0.0, 2.0, 3.0)", "size.x"),
            ("size: (1.0, 2.0, 3.0)", "size: (1.0, -2.0, 3.0)", "size.y"),
            ("size: (1.0, 2.0, 3.0)", "size: (1.0, 2.0, NaN)", "size.z"),
            ("color: (0.0, 0.5, 1.0)", "color: (-0.1, 0.5, 1.0)", "color.r"),
            ("color: (0.0, 0.5, 1.0)", "color: (0.0, NaN, 1.0)", "color.g"),
            ("color: (0.0, 0.5, 1.0)", "color: (0.0, 0.5, 1.1)", "color.b"),
            ("range: 12.0", "range: 0.0", "weapon.range"),
            ("cooldown: 0.8", "cooldown: 0.0", "weapon.cooldown"),
            ("damage: 0.0", "damage: -1.0", "weapon.damage"),
            ("damage: 0.0", "damage: inf", "weapon.damage"),
        ] {
            let text = valid.replace(from, to);
            let _: UnitTemplate = ron::from_str(&text).unwrap();
            let error = UnitTemplate::parse(&text).unwrap_err();
            assert!(error.contains(field), "{field}: {error}");
        }
        assert!(UnitTemplate::parse(&valid.replace("cost: 0", "cost: -1")).is_err());
    }

    #[test]
    fn template_roundtrip_and_bad_names() {
        let t = UnitTemplate {
            name: "Test".into(),
            kind: UnitKind::Infantry,
            faction: RtsFaction::Epsilon,
            hp: 100.0,
            speed: 4.0,
            radius: 0.5,
            cost: 200,
            build_time: 4.0,
            weapon: Some(Weapon { range: 12.0, damage: 10.0, cooldown: 0.8 }),
            color: (0.6, 0.3, 0.9),
            scale: 1.0,
            size: (0.0, 0.0, 0.0),
        };
        let text = ron::to_string(&t).unwrap();
        assert_eq!(UnitTemplate::parse(&text).unwrap(), t);
        assert!(UnitTemplate::load("../evil").is_err());
        assert!(UnitTemplate::load("").is_err());
    }
}