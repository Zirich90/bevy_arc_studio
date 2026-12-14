//! Small flat-shaded illustrations for procedural assets. No scene entities or asset loads.
use super::{WallStyle, catalog::Action};
use bevy_egui::egui::{self, Color32, Mesh, Painter, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Art {
    Pine,
    Boulder,
    Campfire,
    Lantern,
    Pier,
    Room(WallStyle),
    Tavern,
    Dusk,
    Soldier,
    Vehicle,
    Fighter,
    Wizard,
    Goblin,
    Guard,
    Trigger,
}

impl Art {
    pub(super) fn for_action(action: &Action) -> Option<Self> {
        Some(match action {
            Action::Room(style) => Self::Room(*style),
            Action::Tavern => Self::Tavern,
            Action::Sky => Self::Dusk,
            // Use untranslated registry identities. Never invoke a spawner to draw its card.
            Action::Spawn(s) if s.preview.is_none() => match (s.owner.as_deref(), s.category, s.label) {
                (None, "Props", "Pine") => Self::Pine,
                (None, "Props", "Boulder") => Self::Boulder,
                (None, "Props", "Campfire") => Self::Campfire,
                (None, "Props", "Lantern") => Self::Lantern,
                (None, "Props", "Pier") => Self::Pier,
                (Some("rts"), "RTS (Enemy)", "Rifleman") => Self::Soldier,
                (Some("rts"), "RTS (Enemy)", "Battle Tank") => Self::Vehicle,
                (Some("pf2e"), "RPG (pf2e)", "Hero Fighter") => Self::Fighter,
                (Some("pf2e"), "RPG (pf2e)", "Hero Wizard") => Self::Wizard,
                (Some("pf2e"), "RPG (pf2e)", "Goblin Warrior") => Self::Goblin,
                (Some("pf2e"), "RPG (pf2e)", "Dungeon Guard") => Self::Guard,
                (Some("pf2e"), "RPG (pf2e)", "Trigger Volume") => Self::Trigger,
                _ => return None,
            },
            _ => return None,
        })
    }

    pub(super) fn paint(self, painter: &Painter, rect: Rect) {
        painter.rect_filled(rect, 4., Color32::from_rgb(62, 76, 89));
        painter.add(self.mesh(rect));
    }

    fn mesh(self, rect: Rect) -> Mesh {
        let mut m = Tile {
            rect,
            mesh: Mesh::default(),
        };
        use Art::*;
        m.oval(0x303d49, 40, 65, 26, 5);
        match self {
            Pine => {
                m.block(0xad7856, 36, 48, 44, 66);
                for (y, w, light, dark) in [
                    (28, 25, 0x55b094, 0x27776b),
                    (17, 20, 0x73c9a2, 0x368e77),
                    (6, 15, 0x96deaf, 0x48a788),
                ] {
                    m.face(light, &[(40, y), (40, y + 32), (40 - w, y + 26)]);
                    m.face(dark, &[(40, y), (40 + w, y + 26), (40, y + 32)]);
                }
            }
            Boulder => {
                m.face(
                    0x8793a4,
                    &[(8, 45), (19, 25), (43, 17), (64, 27), (73, 51), (52, 64), (22, 61)],
                );
                m.face(0xd6d9d8, &[(19, 25), (43, 17), (64, 27), (39, 36)]);
                m.face(0xb3bfc5, &[(8, 45), (19, 25), (39, 36), (28, 53)]);
                m.face(0x68778b, &[(39, 36), (64, 27), (73, 51), (52, 64)]);
                m.face(0x57667b, &[(28, 53), (39, 36), (52, 64), (22, 61)]);
                m.face(0x99a9af, &[(55, 56), (66, 49), (75, 60), (64, 65)]);
            }
            Campfire => {
                m.oval(0x684845, 40, 49, 29, 17);
                for (x, y) in [(16, 51), (23, 59), (39, 63), (55, 60), (65, 53)] {
                    m.oval(0x98a3ae, x, y, 7, 5);
                }
                m.face(0xc58859, &[(17, 45), (21, 39), (63, 53), (58, 60)]);
                m.face(0xedb57a, &[(18, 53), (59, 39), (64, 45), (22, 60)]);
                m.face(
                    0xf36a39,
                    &[(24, 38), (31, 22), (41, 9), (54, 30), (56, 42), (42, 54), (30, 50)],
                );
                m.face(0xffb332, &[(26, 33), (23, 22), (45, 38), (55, 24), (52, 45), (39, 53)]);
                m.face(0xffed9b, &[(32, 44), (39, 24), (48, 43), (41, 53)]);
            }
            Lantern => {
                m.oval(0x645654, 49, 38, 24, 24);
                m.oval(0x976c47, 49, 38, 18, 18);
                m.block(0x764b38, 18, 11, 26, 66);
                m.block(0xcb9260, 18, 11, 21, 66);
                m.face(0xa3704a, &[(25, 28), (25, 21), (38, 13), (44, 13)]);
                m.block(0xd8a46e, 15, 10, 61, 15);
                m.block(0x242e38, 47, 15, 51, 26);
                m.block(0xf7a82b, 39, 30, 59, 49);
                m.block(0xffefb0, 42, 32, 54, 47);
                m.face(0x293542, &[(35, 31), (44, 23), (54, 23), (63, 31)]);
                m.block(0x293542, 37, 48, 61, 52);
                m.block(0x795030, 49, 31, 51, 48);
            }
            Pier => {
                m.face(0x397c90, &[(4, 48), (47, 20), (76, 35), (76, 52), (35, 74), (4, 61)]);
                for (x, y) in [(9, 53), (52, 58), (57, 36), (25, 64)] {
                    m.block(0x83c9ca, x, y, x + 12, y + 2);
                }
                for (x, y) in [(16, 41), (42, 55), (39, 25), (65, 39)] {
                    m.block(0x754c39, x, y, x + 5, y + 14);
                }
                for i in 0..6 {
                    let (x, y) = (9 + 6 * i, 41 - 4 * i);
                    m.face(
                        if i % 2 == 0 { 0xe8b981 } else { 0xc88c5d },
                        &[(x, y), (x + 5, y - 4), (x + 35, y + 11), (x + 30, y + 15)],
                    );
                }
                for (x, y) in [(15, 33), (41, 46), (44, 14), (67, 26)] {
                    m.block(0x936344, x - 3, y, x + 3, y + 12);
                    m.oval(0xffd59b, x, y, 4, 2);
                }
            }
            Room(style) => {
                let (top, left, right) = match style {
                    WallStyle::StoneDungeon => (0xcbd5de, 0x77899f, 0x53647b),
                    WallStyle::WoodTavern => (0xf3cc93, 0xc89058, 0x905433),
                    WallStyle::CastleBrick => (0xf1b5a2, 0xbb735e, 0x814d4a),
                };
                m.face(top, &[(7, 48), (40, 31), (73, 48), (40, 67)]);
                m.face(left, &[(7, 25), (40, 8), (40, 36), (7, 53)]);
                m.face(right, &[(40, 8), (73, 25), (73, 53), (40, 36)]);
                for i in [0, 1, 2] {
                    let x = 7 + 11 * i;
                    let y = 25 - 6 * i;
                    m.face(top, &[(x, y), (x + 10, y - 5), (x + 14, y - 2), (x + 4, y + 3)]);
                    m.face(top, &[(80 - x, y), (70 - x, y - 5), (66 - x, y - 2), (76 - x, y + 3)]);
                    if style == WallStyle::WoodTavern {
                        m.block(right, x, y + 2, x + 3, y + 27);
                    }
                }
                m.face(0x344051, &[(50, 41), (50, 26), (56, 24), (63, 32), (63, 48)]);
                m.face(left, &[(7, 48), (40, 65), (40, 70), (7, 53)]);
                m.face(right, &[(40, 65), (73, 48), (73, 53), (40, 70)]);
            }
            Tavern => {
                m.block(0xb77856, 53, 9, 61, 30);
                m.block(0xdda673, 13, 35, 67, 64);
                m.block(0x905436, 39, 35, 67, 64);
                m.face(0xf5c989, &[(9, 36), (26, 12), (43, 36)]);
                m.face(0xbf5640, &[(26, 12), (54, 12), (73, 36), (43, 36)]);
                m.face(0x663d35, &[(6, 38), (25, 10), (30, 12), (12, 38)]);
                m.block(0x653b30, 20, 44, 32, 64);
                for x in [43, 56] {
                    m.block(0xffdd86, x, 43, x + 7, 53);
                }
                m.oval(0x704136, 26, 29, 4, 4);
            }
            Dusk => {
                m.block(0xdb8975, 5, 8, 75, 49);
                m.oval(0xffdd9b, 49, 30, 12, 12);
                m.face(0x795e79, &[(6, 49), (24, 20), (50, 49)]);
                m.face(0x514e69, &[(28, 49), (63, 26), (75, 43), (75, 49)]);
                m.block(0x558297, 5, 49, 75, 71);
                for (y, w) in [(51, 13), (56, 8), (61, 5)] {
                    m.block(0xffbe89, 49 - w, y, 49 + w, y + 2);
                }
            }
            Trigger => {
                m.face(0x58c7cf, &[(10, 24), (40, 8), (70, 24), (40, 40)]);
                m.face(0x358096, &[(10, 24), (40, 40), (40, 72), (10, 56)]);
                m.face(0x295071, &[(40, 40), (70, 24), (70, 56), (40, 72)]);
                m.oval(0xfde8aa, 40, 24, 7, 4);
            }
            Vehicle => {
                m.block(0x242f39, 9, 45, 71, 62);
                for x in [18, 32, 46, 60] {
                    m.oval(0x76838d, x, 54, 5, 5);
                }
                m.face(0xb85b52, &[(5, 47), (14, 33), (58, 33), (75, 47)]);
                m.face(0xdc8471, &[(20, 33), (28, 20), (49, 20), (57, 33)]);
                m.block(0xffd197, 34, 24, 44, 28);
            }
            Soldier | Fighter | Wizard | Goblin | Guard => {
                let (cloth, trim, skin) = match self {
                    Soldier => (0xa34849, 0xe07d63, 0xe1b79b),
                    Fighter => (0x40699d, 0xebbc6b, 0xb67f60),
                    Wizard => (0x6551ad, 0xbc9ded, 0xf0bf92),
                    Goblin => (0x875036, 0xbca064, 0x95c56f),
                    _ => (0x607486, 0xc5d8e6, 0x92644c),
                };
                m.face(cloth, &[(10, 66), (16, 49), (40, 38), (64, 49), (70, 66)]);
                m.face(trim, &[(19, 48), (40, 40), (61, 48), (40, 61)]);
                if self == Goblin {
                    m.face(skin, &[(6, 20), (40, 31), (74, 20), (50, 42), (30, 42)]);
                }
                m.face(skin, &[(24, 20), (56, 20), (53, 40), (40, 49), (27, 40)]);
                if self == Wizard {
                    m.face(cloth, &[(14, 28), (45, 4), (58, 22), (67, 28)]);
                    m.face(0xe2ddda, &[(26, 38), (54, 38), (40, 60)]);
                } else if self != Goblin {
                    m.face(trim, &[(20, 27), (26, 13), (40, 8), (54, 13), (60, 27)]);
                    if self == Guard {
                        m.block(trim, 37, 25, 43, 42);
                    }
                }
                for x in [31, 45] {
                    m.block(0x293446, x, 31, x + 4, 35);
                }
            }
        }
        m.mesh
    }
}

// Badge-local coordinates keep the same framing at every card size.
struct Tile {
    rect: Rect,
    mesh: Mesh,
}

impl Tile {
    fn face(&mut self, rgb: u32, points: &[(i32, i32)]) {
        let base = self.mesh.vertices.len() as u32;
        let color = Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8);
        for &(x, y) in points {
            self.mesh.colored_vertex(
                self.rect.min + egui::vec2(x as f32, y as f32) * (self.rect.width() / 80.),
                color,
            );
        }
        for i in 2..points.len() as u32 {
            self.mesh.add_triangle(base, base + i - 1, base + i);
        }
    }

    fn block(&mut self, rgb: u32, x: i32, y: i32, r: i32, b: i32) {
        self.face(rgb, &[(x, y), (r, y), (r, b), (x, b)]);
    }

    fn oval(&mut self, rgb: u32, x: i32, y: i32, w: i32, h: i32) {
        let points = [
            (10, 0),
            (9, 5),
            (5, 9),
            (0, 10),
            (-5, 9),
            (-9, 5),
            (-10, 0),
            (-9, -5),
            (-5, -9),
            (0, -10),
            (5, -9),
            (9, -5),
        ];
        self.face(rgb, &points.map(|(a, b)| (x + a * w / 10, y + b * h / 10)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor_registry::SpawnerItem;
    use std::sync::Arc;

    fn spawner(owner: Option<&str>, category: &'static str, label: &'static str) -> SpawnerItem {
        SpawnerItem {
            owner: owner.map(str::to_owned),
            category,
            label,
            preview: None,
            spawn: Arc::new(|_, _, _| panic!("drawing must not invoke placement")),
        }
    }

    #[test]
    fn all_procedural_cards_have_distinct_art_inside_compact_and_large_badges() {
        let mut actions = vec![Action::Tavern, Action::Sky];
        actions.extend(WallStyle::ALL.map(Action::Room));
        for (owner, category, names) in [
            (None, "Props", &["Pine", "Boulder", "Campfire", "Lantern", "Pier"][..]),
            (Some("rts"), "RTS (Enemy)", &["Battle Tank", "Rifleman"]),
            (
                Some("pf2e"),
                "RPG (pf2e)",
                &[
                    "Hero Fighter",
                    "Hero Wizard",
                    "Goblin Warrior",
                    "Dungeon Guard",
                    "Trigger Volume",
                ],
            ),
        ] {
            actions.extend(names.iter().map(|name| Action::Spawn(spawner(owner, category, name))));
        }
        for side in [36., 54., 76.] {
            let badge = Rect::from_min_size(egui::pos2(7., 11.), egui::Vec2::splat(side));
            let mut seen = Vec::new();
            for action in &actions {
                let art = Art::for_action(action).unwrap();
                let mesh = art.mesh(badge);
                assert!(mesh.is_valid() && !mesh.indices.is_empty());
                assert!(mesh.vertices.iter().all(|v| badge.contains(v.pos)), "{art:?}");
                assert!(!seen.contains(&mesh.vertices), "{art:?}");
                seen.push(mesh.vertices);
            }
            assert_eq!(seen.len(), 17);
        }
    }

    #[test]
    fn foreign_registrations_and_explicit_model_previews_keep_their_own_rendering() {
        for mut s in [
            spawner(Some("external"), "Props", "Pine"),
            spawner(None, "Other", "Boulder"),
            spawner(None, "Props", "Unknown"),
            spawner(None, "Props", "Duck"),
        ] {
            assert_eq!(Art::for_action(&Action::Spawn(s.clone())), None);
            s.preview = Some("models/Duck.glb");
            assert_eq!(Art::for_action(&Action::Spawn(s)), None);
        }
        let mut pine = spawner(None, "Props", "Pine");
        pine.preview = Some("custom.glb");
        assert_eq!(Art::for_action(&Action::Spawn(pine)), None);
        for action in [
            Action::Model("pine.glb".into()),
            Action::Scene("Pine".into()),
            Action::Prefab("Pine".into()),
        ] {
            assert_eq!(Art::for_action(&action), None);
        }
    }
}
