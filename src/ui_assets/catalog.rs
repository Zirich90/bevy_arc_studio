//! One searchable view of file-backed assets and live editor registrations.
use super::*;
use crate::editor_registry::SpawnerItem;
use crate::ui::i18n;

#[derive(Clone)]
pub(super) enum Action {
    Model(String),
    Prefab(String),
    Scene(String),
    Spawn(SpawnerItem),
    Room(WallStyle),
    Tavern,
    Sky,
}

#[derive(Clone)]
pub(super) struct Item {
    pub name: String,
    pub group: String,
    pub action: Action,
}

impl Tab {
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::All => ("All", "Все"),
            Self::Models => ("Models", "Модели"),
            Self::Prefabs => ("Prefabs", "Префабы"),
            Self::Scenes => ("Scenes", "Сцены"),
            Self::Kit => ("Objects", "Объекты"),
        }
    }

    pub(super) fn title(self) -> &'static str {
        let (en, ru) = self.names();
        tr(en, ru)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Gesture { Preview, Insert, Drag }

pub(super) fn gesture(preview: bool, click: bool, double: bool, drag: bool) -> Option<Gesture> {
    if drag { return Some(Gesture::Drag); }
    if !click || (double && !preview) { return None; }
    Some(if preview && !double { Gesture::Preview } else { Gesture::Insert })
}

pub(super) fn matches(key: &str, terms: &[&str]) -> bool {
    terms.iter().all(|term| key.contains(term))
}

impl Item {
    pub fn tab(&self) -> Tab {
        match self.action {
            Action::Model(_) => Tab::Models,
            Action::Prefab(_) => Tab::Prefabs,
            Action::Scene(_) => Tab::Scenes,
            _ => Tab::Kit,
        }
    }

    pub fn path(&self) -> &str {
        match &self.action {
            Action::Model(path) | Action::Prefab(path) | Action::Scene(path) => path,
            Action::Spawn(s) => s.preview.unwrap_or_default(),
            _ => "",
        }
    }

    pub(super) fn is_target(&self, target: &Placing) -> bool {
        match (&self.action, target) {
            (Action::Model(path), Placing::Model(kind)) => model_kind(path) == *kind,
            (Action::Prefab(path), Placing::Prefab(key)) => path == key,
            (Action::Spawn(s), Placing::Object { label, .. }) => label == s.label,
            _ => false,
        }
    }

    pub(super) fn search_key(&self) -> String {
        let (en, ru) = self.tab().names();
        [
            self.name.as_str(),
            &captions::title(self, i18n::Lang::En),
            &captions::title(self, i18n::Lang::Ru),
            &self.group,
            i18n::ru(&self.group).unwrap_or_default(),
            self.path(),
            en,
            ru,
        ]
        .join(" ")
        .to_lowercase()
    }

    #[cfg(test)]
    fn matches(&self, terms: &[&str]) -> bool {
        matches(&self.search_key(), terms)
    }

    pub(super) fn activate(&self, d: &mut UiData, x: f32, z: f32, gesture: Gesture) {
        d.assets.dragging = false;
        d.assets.placing = None;
        let target = match &self.action {
            Action::Model(path) => Some(Placing::Model(model_kind(path))),
            Action::Prefab(path) => Some(Placing::Prefab(path.clone())),
            Action::Spawn(item) if gesture != Gesture::Insert => {
                // Capture simple registered spawn commands without executing them in the scene.
                let mut staged = StudioCommandQueue::default();
                (item.spawn)(&mut staged, x, z);
                if let [Cmd::SpawnObject { kind, yaw: 0.0, .. }] = &staged.commands[..] {
                    Some(Placing::Object {
                        kind: kind.clone(), label: item.label.into(), model: item.preview.map(str::to_owned),
                    })
                } else {
                    if gesture != Gesture::Drag {
                        d.queue.commands.extend(staged.commands);
                    }
                    return;
                }
            }
            _ => None,
        };
        if let Some(target) = target {
            if gesture != Gesture::Insert {
                d.studio.tool = crate::editor_registry::TOOL_SELECT.into();
                d.water.picking = false;
                d.assets.dragging = gesture == Gesture::Drag;
                d.assets.placing = Some(target);
            } else {
                d.queue.push(target.command(Vec3::new(x, 0., z)));
            }
            return;
        }
        match &self.action {
            Action::Model(_) | Action::Prefab(_) => unreachable!(),
            Action::Scene(path) => {
                crate::ui_toolbar::run_action(d, Cmd::LoadScene { path: path.clone() })
            }
            Action::Spawn(item) => (item.spawn)(&mut d.queue, x, z),
            Action::Room(style) => {
                let size = d.gset.cell_size;
                let cell = IVec2::new((x / size).round() as i32, (z / size).round() as i32);
                d.queue.push(Cmd::SetGrid {
                    enabled: Some(true),
                    cell_size: None,
                    floor_level: None,
                    floor_height: None,
                    angle_snap_deg: None,
                });
                d.queue.push(Cmd::BuildRoom {
                    min: [cell.x - 2, cell.y - 2],
                    max: [cell.x + 2, cell.y + 1],
                    floor: d.gset.floor_level,
                    style: *style,
                });
            }
            Action::Tavern => {
                for c in demo_tavern_commands(WallStyle::WoodTavern) {
                    d.queue.push(c);
                }
            }
            Action::Sky => {
                crate::ui_toolbar::run_action(d, Cmd::ApplyPreset(WorldPreset::MistyDuskLake))
            }
        }
    }
}

pub(super) fn items(index: &AssetIndex, spawners: Vec<&SpawnerItem>, tab: Tab) -> Vec<Item> {
    let mut out = Vec::new();
    let linked: std::collections::HashMap<_, _> = spawners
        .iter()
        .filter_map(|s| s.preview.map(|path| (path, (s.label, s.category))))
        .collect();
    if matches!(tab, Tab::All | Tab::Kit) {
        for s in spawners {
            out.push(Item {
                name: s.label.into(),
                group: s.category.into(),
                action: Action::Spawn(s.clone()),
            });
        }
        for style in WallStyle::ALL {
            out.push(Item {
                name: style.label().into(),
                group: "Level Builder".into(),
                action: Action::Room(style),
            });
        }
        out.push(Item {
            name: "Demo Tavern".into(),
            group: "Level Builder".into(),
            action: Action::Tavern,
        });
        out.push(Item {
            name: "Misty Dusk".into(),
            group: "World".into(),
            action: Action::Sky,
        });
    }
    for (kind, files) in [
        (Tab::Models, &index.models),
        (Tab::Prefabs, &index.prefabs),
        (Tab::Scenes, &index.scenes),
    ] {
        if tab != Tab::All && tab != kind {
            continue;
        }
        for e in files {
            // The all-assets card invokes the live module, not a second decorative copy of its GLB.
            let module = linked.get(e.rel.as_str()).filter(|_| kind == Tab::Models);
            if tab == Tab::All && module.is_some() {
                continue;
            }
            let action = match kind {
                Tab::Models => Action::Model(e.rel.clone()),
                Tab::Prefabs => Action::Prefab(e.rel.clone()),
                Tab::Scenes => Action::Scene(e.rel.clone()),
                _ => unreachable!(),
            };
            out.push(Item {
                name: module.map_or_else(|| e.name.clone(), |(label, _)| (*label).into()),
                group: module.map_or_else(|| e.group.clone(), |(_, group)| (*group).into()),
                action,
            });
        }
    }
    out.sort_by(|a, b| (&a.name, &a.group, a.path()).cmp(&(&b.name, &b.group, b.path())));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor_registry::spawn_kind;
    fn file(name: &str, group: &str, path: &str) -> AssetEntry {
        AssetEntry {
            name: name.into(),
            group: group.into(),
            rel: path.into(),
        }
    }

    #[test]
    fn all_includes_every_source_and_routes_linked_models_once() {
        let ix = AssetIndex {
            models: vec![
                file("orerefinery", "rts", "rts/orerefinery.glb"),
                file("oak", "forest", "models/forest/oak.gltf"),
            ],
            prefabs: vec![file("cottage", "prefabs", "prefabs/cottage.prefab.json")],
            scenes: vec![file("main", "scenes", "/project/scenes/main.scn.json")],
        };
        let s = SpawnerItem {
            label: "Ore Refinery",
            category: "RTS (Epsilon)",
            preview: Some("rts/orerefinery.glb"),
            spawn: spawn_kind("rts:orerefinery"),
            owner: None,
        };
        let all = items(&ix, vec![&s], Tab::All);
        let models = items(&ix, vec![&s], Tab::Models);
        let raw = models
            .iter()
            .find(|i| i.matches(&["epsilon", "refinery"]))
            .unwrap();
        assert!(matches!(&raw.action,Action::Model(path) if path=="rts/orerefinery.glb"));
        for tab in [Tab::Models, Tab::Prefabs, Tab::Scenes, Tab::Kit] {
            assert!(all.iter().any(|i| i.tab() == tab));
            assert!(items(&ix, vec![&s], tab).iter().all(|i| i.tab() == tab));
        }
        assert_eq!(
            all.iter()
                .filter(|i| i.path() == "rts/orerefinery.glb")
                .count(),
            1
        );
        let ore = all
            .iter()
            .find(|i| i.matches(&["epsilon", "ore", "glb"]))
            .unwrap();
        let Action::Spawn(item) = &ore.action else {
            panic!("lost module action")
        };
        let mut q = StudioCommandQueue::default();
        (item.spawn)(&mut q, 1., 2.);
        assert_eq!(
            q.commands,
            [Cmd::SpawnObject {
                kind: "rts:orerefinery".into(),
                x: 1.,
                z: 2.,
                yaw: 0.
            }]
        );
        assert_eq!(items(&ix, vec![&s], Tab::Models).len(), 2);
        assert!(all.iter().any(|i| i.matches(&["project", "main", "сцены"])));
        assert!(all.iter().any(|i| i.matches(&["forest", "oak"])));
        assert!(!all.iter().any(|i| i.matches(&["forest", "refinery"])));
    }

    #[test]
    fn localized_search_filters_rooms_presets_and_demo_too() {
        let all = items(&AssetIndex::default(), vec![], Tab::All);
        assert_eq!(all.iter().filter(|i| i.matches(&["демо"])).count(), 1);
        assert_eq!(
            all.iter()
                .filter(|i| i.matches(&["stone", "подземелье"]))
                .count(),
            1
        );
        assert_eq!(
            all.iter()
                .filter(|i| i.matches(&["misty", "закат"]))
                .count(),
            1
        );
        assert!(all.iter().all(|i| i.matches(&[])));
        assert!(all.iter().all(|i| !i.matches(&["unknown-item"])));
    }
}
