//! Left outliner (E2): tree of scene objects via `ChildOf`, click / ctrl+click selection, double-click rename, drag-and-drop reparent.
//! Every edit goes through `StudioCommand` (`SetComponent`, `Reparent`), so it is undoable and scriptable like the rest.

use std::collections::HashMap;

use bevy::prelude::*;
use bevy_egui::egui;

use crate::mcp_commands::StudioCommand as Cmd;
use crate::operators::Target;
use crate::ui::*;
use crate::ui::i18n::tr;
use crate::ui::icons::{self, Icon};

/// Default tree width outside the wide desktop layouts.
pub const OUTLINER_W: f32 = 260.0;

/// Outliner-local UI state.
#[derive(Resource, Default)]
pub struct OutlinerState {
    pub search: String,
    collapsed: bool,
    /// (entity, text buffer) of the row being renamed.
    renaming: Option<(Entity, String)>,
}

use crate::level_builder::{LevelTile, TileKind};
use crate::props::SceneObject;
use crate::selection::Deleted;

pub type TreeQuery<'w, 's> = Query<'w, 's,
    (Entity, &'static SceneObject, Option<&'static ChildOf>, Option<&'static LevelTile>),
    (With<Transform>, Without<Deleted>)>;

#[derive(Default)]
pub struct Tree {
    nodes: Vec<Node>,
    order: Vec<usize>,
    roots: Vec<Group>,
    filter: String,
    matches: Vec<usize>,
}

struct Node {
    entity: Entity,
    name: String,
    id: u32,
    parent: Option<Entity>,
    tile: Option<(TileKind, i32)>,
    kids: Vec<Group>,
}

struct Group {
    key: String,
    members: Vec<usize>,
    flat: bool,
}

// Compare only what the tree displays, in ECS iteration order. This also catches removals
// and edits made while the panel was closed, without tracking transform animation.
impl Tree {
    fn refresh(&mut self, objects: &TreeQuery) -> bool {
        let rows = || objects.iter().map(|(e, so, parent, tile)| {
            (e, so.id, so.name.as_str(), parent.map(ChildOf::parent), tile.map(|t| (t.kind, t.grid_pos.y)))
        });
        if rows().eq(self.nodes.iter().map(|n| (n.entity, n.id, n.name.as_str(), n.parent, n.tile))) {
            return false;
        }
        self.filter.clear();
        self.matches.clear();
        self.nodes = rows().map(|(entity, id, name, parent, tile)| Node {
            entity, id, name: name.to_owned(), parent, tile, kids: Vec::new(),
        }).collect();
        let nodes = &mut self.nodes;
        let indices: HashMap<_, _> = nodes.iter().enumerate().map(|(i, n)| (n.entity, i)).collect();
        self.order = (0..nodes.len()).collect();
        self.order.sort_unstable_by_key(|&i| (nodes[i].id, nodes[i].entity));
        let mut children = HashMap::<usize, Vec<usize>>::new();
        let mut roots = Vec::new();
        for &i in &self.order {
            if let Some(&parent) = nodes[i].parent.and_then(|p| indices.get(&p)) {
                children.entry(parent).or_default().push(i);
            } else {
                roots.push(i);
            }
        }
        let group = |rows: Vec<usize>, root: bool| {
            let mut groups = Vec::<Group>::new();
            let mut by_key = HashMap::new();
            for i in rows {
                let n = &nodes[i];
                let key = n.tile.map(|(kind, y)| format!("{kind:?} L{y}"))
                    .unwrap_or_else(|| if root { n.name.clone() } else { String::new() });
                if key.is_empty() {
                    groups.push(Group { key, members: vec![i], flat: !children.contains_key(&i) });
                    continue;
                }
                let index = *by_key.entry(key.clone()).or_insert_with(|| {
                    groups.push(Group { key, members: Vec::new(), flat: true });
                    groups.len() - 1
                });
                groups[index].members.push(i);
                groups[index].flat &= !children.contains_key(&i);
            }
            groups
        };
        self.roots = group(roots, true);
        let grouped: Vec<_> = children.iter().map(|(&i, rows)| (i, group(rows.clone(), false))).collect();
        for (i, groups) in grouped {
            nodes[i].kids = groups;
        }
        true
    }

    fn search(&mut self, filter: &str) {
        if self.filter == filter { return; }
        self.filter = filter.to_owned();
        self.matches.clear();
        if !filter.is_empty() {
            self.matches.extend(self.order.iter().copied().filter(|&i| {
                let n = &self.nodes[i];
                i18n::matches_name(&n.name, filter) || n.id.to_string().contains(filter)
            }));
        }
    }
}

fn drag_payload_over_root(ui: &egui::Ui) -> bool {
    egui::DragAndDrop::has_payload_of_type::<Entity>(ui.ctx())
}

pub fn draw(ui: &mut egui::Ui, d: &mut UiData, st: &mut OutlinerState, tree: &mut Tree, objects: &TreeQuery) {
    tree.refresh(objects);
    let frame = egui::Frame::new().fill(d.layout.panel_fill()).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::same(8));
    let width = d.layout.active().panel_widths(ui.ctx().viewport_rect().size(), false).0;
    egui::Panel::left("outliner").exact_size(width).resizable(false).frame(frame).show(ui, |ui| {
        let hierarchy = d.layout.active() != layout::Layout::Focus;
        let collections = hierarchy && d.layout.supports_assets() && ui.available_height() >= 460.;
        let title = if hierarchy { tr("SCENE HIERARCHY", "ИЕРАРХИЯ СЦЕНЫ") } else { tr("SCENE TREE", "ДЕРЕВО СЦЕНЫ") };
        ui.horizontal(|ui| {
            ui.set_min_height(30.);
            heading(ui, egui::RichText::new(title).size(14.0).color(TEAL));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                if icons::button(ui, false, Icon::Close, tr("Hide Scene Tree (reopen from the dock or Window menu)", "Скрыть дерево сцены (вернуть из дока или меню Окно)"), 20.0).clicked() {
                    d.layout.toggle(crate::ui::layout::Panel::SceneTree);
                }
                if d.layout.supports_assets() && ui.available_width() >= 22.
                    && icons::button(ui, false, Icon::Plus, tr("Open asset catalog", "Открыть каталог ассетов"), 22.).clicked() {
                    d.layout.open(layout::Panel::Assets);
                }
            });
        });
        panel_search(ui, &mut st.search, tr("Search objects…", "Поиск объектов…"), ui.available_width());
        ui.add_space(4.);
        // The root remains a drop target for detaching a child.
        let root = format!("      {}   ·  {}", tr("Scene", "Сцена"), tree.nodes.len());
        let root_row = ui.add(egui::Button::new(root).frame(false).min_size(egui::vec2(ui.available_width(), 30.)).right_text(""))
            .on_hover_text(tr("Drop here to move to the scene root", "Перетащите сюда, чтобы вынести в корень сцены"));
        let center = egui::pos2(root_row.rect.left() + 15., root_row.rect.center().y);
        let dir = if st.collapsed && st.search.is_empty() { egui::Vec2::X } else { egui::Vec2::Y };
        ui.painter().add(egui::Shape::convex_polygon(vec![
            center + dir * 3., center - dir * 3. + dir.rot90() * 3., center - dir * 3. - dir.rot90() * 3.,
        ], TEXT, egui::Stroke::NONE));
        if root_row.clicked() && st.search.is_empty() { st.collapsed = !st.collapsed; }
        if drag_payload_over_root(ui) && root_row.dnd_hover_payload::<Entity>().is_some() {
            ui.painter().rect_stroke(root_row.rect.expand(2.0), 3.0, egui::Stroke::new(1.5, TEAL), egui::StrokeKind::Outside);
        }
        if let Some(child) = root_row.dnd_release_payload::<Entity>() {
            if d.parents.get(*child).is_ok() {
                d.queue.push(Cmd::Reparent { child: Target::Entity(*child), parent: None });
            }
        }

        tree.search(&st.search.to_lowercase());
        let mut acts = Acts::default();
        let height = ui.available_height() - if collections { 116. } else { 0. };
        egui::ScrollArea::vertical().max_height(height).id_salt("outliner_scroll").auto_shrink([false, false]).show(ui, |ui| {
            if tree.filter.is_empty() {
                if st.collapsed { return; }
                list(ui, &tree.roots, Entity::PLACEHOLDER, &tree.nodes, d, st, &mut acts);
            } else {
                leaves(ui, &tree.matches, &tree.nodes, d, st, &mut acts);
            }
        });
        if collections {
            ui.separator();
            heading(ui, egui::RichText::new(tr("COLLECTIONS", "КОЛЛЕКЦИИ")).size(12.).color(MUTED));
            ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
            for (prefabs, label) in [(false, tr("Assets", "Ассеты")), (true, tr("Prefabs", "Префабы"))] {
                if icon_chip(ui, false, Icon::Folder, label, label).clicked() {
                    d.assets.open_collection(prefabs);
                    d.thumbs.clear_waiting();
                    d.layout.open(layout::Panel::Assets);
                }
            }
        }
        if let Some((child, parent)) = acts.reparent {
            if child != parent && d.parents.get(child).ok().map(|p| p.parent()) != Some(parent) {
                d.queue.push(Cmd::Reparent { child: Target::Entity(child), parent: Some(Target::Entity(parent)) });
            }
        }
        if let Some((e, name)) = acts.rename {
            d.queue.push(Cmd::SetComponent { target: Target::Entity(e), component: "SceneObject".into(), value: serde_json::json!({ "name": name }).to_string() });
        }
    });
}

#[derive(Default)]
struct Acts {
    reparent: Option<(Entity, Entity)>,
    rename: Option<(Entity, String)>,
}

fn row(ui: &mut egui::Ui, n: &Node, nodes: &[Node], d: &mut UiData, st: &mut OutlinerState, acts: &mut Acts) {
    let e = n.entity;
    let shown = format!("{} #{}", i18n::shown(&n.name), n.id);
    if n.kids.is_empty() {
        leaf(ui, e, &n.name, &shown, d, st, acts);
        return;
    }
    let id = ui.make_persistent_id(("outliner", e));
    egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true)
        .show_header(ui, |ui| leaf(ui, e, &n.name, &shown, d, st, acts))
        .body(|ui| list(ui, &n.kids, e, nodes, d, st, acts));
}

fn visible_range(top: f32, clip: egui::Rect, stride: f32, len: usize) -> std::ops::Range<usize> {
    let first = ((clip.top() - top) / stride).floor() as usize;
    let last = ((clip.bottom() - top) / stride).ceil() as usize;
    first.saturating_sub(1).min(len)..last.saturating_add(1).min(len)
}

// Only flat runs have a fixed height. Preserve all scroll space and stable widget IDs.
fn leaves(ui: &mut egui::Ui, rows: &[usize], nodes: &[Node], d: &mut UiData, st: &mut OutlinerState, acts: &mut Acts) {
    let height = 32_f32.max(ui.spacing().interact_size.y).max(ui.text_style_height(&egui::TextStyle::Button) + 2. * ui.spacing().button_padding.y);
    let stride = height + ui.spacing().item_spacing.y;
    let range = visible_range(ui.cursor().top(), ui.clip_rect(), stride, rows.len());
    ui.add_space(range.start as f32 * stride);
    for &i in &rows[range.clone()] {
        let n = &nodes[i];
        let shown = format!("{} #{}", i18n::shown(&n.name), n.id);
        ui.push_id(n.entity, |ui| {
            ui.set_min_height(height);
            leaf(ui, n.entity, &n.name, &shown, d, st, acts);
        });
    }
    ui.add_space((rows.len() - range.end) as f32 * stride);
}

fn list(ui: &mut egui::Ui, groups: &[Group], parent: Entity, nodes: &[Node], d: &mut UiData, st: &mut OutlinerState, acts: &mut Acts) {
    for g in groups {
        let mut draw = |ui: &mut egui::Ui| {
            if g.flat && g.members.len() > 1 {
                leaves(ui, &g.members, nodes, d, st, acts);
            } else {
                for &i in &g.members {
                    row(ui, &nodes[i], nodes, d, st, acts);
                }
            }
        };
        if g.members.len() == 1 || g.key.is_empty() {
            draw(ui);
        } else {
            egui::CollapsingHeader::new(format!("{} ×{}", i18n::shown(&g.key), g.members.len()))
                .id_salt(("outliner_group", parent, &g.key)).default_open(false).show(ui, draw);
        }
    }
}

/// `name` is the real object name (rename buffer, change detection); `shown` is the row text.
fn leaf(ui: &mut egui::Ui, e: Entity, name: &str, shown: &str, d: &mut UiData, st: &mut OutlinerState, acts: &mut Acts) {
    if let Some((re, buf)) = st.renaming.as_mut() {
        if *re == e {
            let r = ui.add(egui::TextEdit::singleline(buf).desired_width(f32::INFINITY));
            if !r.has_focus() && !r.lost_focus() {
                r.request_focus();
            }
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
            if r.lost_focus() && enter && !buf.trim().is_empty() && buf.as_str() != name {
                acts.rename = Some((e, buf.trim().to_string()));
            }
            if r.lost_focus() || esc {
                st.renaming = None;
            }
            return;
        }
    }
    let selected = d.sel.selected.contains(&e);
    let primary = d.sel.primary == Some(e);
    let text = egui::RichText::new(format!("      {shown}")).color(if primary { ON_SELECTED } else { TEXT });
    let button = egui::Button::selectable(selected, text)
        .min_size(egui::vec2(ui.available_width(), 32.)).right_text("").truncate();
    let r = ui.add(button.sense(egui::Sense::click_and_drag())).on_hover_text(name);
    let center = egui::pos2(r.rect.left() + 15., r.rect.center().y);
    icons::draw(ui.painter(), egui::Rect::from_center_size(center, egui::Vec2::splat(11.)), Icon::Diamond, if selected { TEAL } else { MUTED });
    if r.drag_started() {
        egui::DragAndDrop::set_payload(ui.ctx(), e);
    }
    if r.dnd_hover_payload::<Entity>().is_some_and(|p| *p != e) {
        ui.painter().rect_stroke(r.rect, 3.0, egui::Stroke::new(1.5, TEAL), egui::StrokeKind::Inside);
    }
    if let Some(child) = r.dnd_release_payload::<Entity>() {
        if *child != e {
            acts.reparent = Some((*child, e));
        }
    }
    if r.double_clicked() {
        st.renaming = Some((e, name.to_string()));
    } else if r.clicked() {
        let (shift, ctrl) = ui.input(|i| (i.modifiers.shift, i.modifiers.command));
        if shift || ctrl {
            if selected {
                d.sel.selected.remove(&e);
                if d.sel.primary == Some(e) {
                    d.sel.primary = d.sel.selected.iter().copied().next();
                }
            } else {
                d.sel.selected.insert(e);
                d.sel.primary = Some(e);
            }
        } else {
            d.sel.set_one(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::SystemState;

    fn object(id: u32) -> impl Bundle {
        (Transform::default(), SceneObject {
            id, name: "PineTree".into(), category: default(), aabb_half_extents: Vec3::ONE,
        })
    }

    #[test]
    fn dense_tree_reuses_order_until_metadata_changes() {
        let mut w = World::new();
        for id in (1..=1705).rev() {
            w.spawn(object(id));
        }
        let mut query = SystemState::<TreeQuery>::new(&mut w);
        let mut tree = Tree::default();
        assert!(tree.refresh(&query.get(&w).unwrap()));
        assert_eq!(tree.roots.len(), 1);
        assert_eq!(tree.roots[0].members.len(), 1705);
        tree.search("сосна");
        assert_eq!(tree.matches.len(), 1705);
        let first = &tree.nodes[tree.matches[0]];
        assert_eq!(first.id, 1);
        let e = first.entity;
        w.get_mut::<Transform>(e).unwrap().translation.x += 1.;
        assert!(!tree.refresh(&query.get(&w).unwrap()));
        w.get_mut::<SceneObject>(e).unwrap().name = "Oak".into();
        assert!(tree.refresh(&query.get(&w).unwrap()));
        tree.search("сосна");
        assert_eq!(tree.matches.len(), 1704);
        tree.search("oak");
        assert_eq!(tree.matches.len(), 1);
        assert_eq!(tree.nodes[tree.matches[0]].entity, e);
    }

    #[test]
    fn tree_tracks_reparent_tile_floor_deletion_and_restore() {
        let mut w = World::new();
        let a = w.spawn(object(1)).id();
        let b = w.spawn(object(2)).id();
        let mut query = SystemState::<TreeQuery>::new(&mut w);
        let mut tree = Tree::default();
        tree.refresh(&query.get(&w).unwrap());
        assert!(tree.roots[0].flat);
        w.entity_mut(b).insert((ChildOf(a), LevelTile::default()));
        assert!(tree.refresh(&query.get(&w).unwrap()));
        assert!(!tree.roots[0].flat);
        assert_eq!(tree.nodes[tree.order[0]].kids[0].key, "Floor L0");
        w.get_mut::<LevelTile>(b).unwrap().grid_pos.y = 3;
        assert!(tree.refresh(&query.get(&w).unwrap()));
        assert_eq!(tree.nodes[tree.order[0]].kids[0].key, "Floor L3");
        w.entity_mut(a).insert(Deleted);
        assert!(tree.refresh(&query.get(&w).unwrap()));
        assert_eq!(tree.nodes.len(), 1);
        assert_eq!(tree.roots[0].key, "Floor L3");
        w.entity_mut(a).remove::<Deleted>();
        w.entity_mut(b).remove::<(ChildOf, LevelTile)>();
        assert!(tree.refresh(&query.get(&w).unwrap()));
        assert_eq!(tree.roots[0].members.len(), 2);
        w.despawn(b);
        assert!(tree.refresh(&query.get(&w).unwrap()));
        assert_eq!(tree.nodes.len(), 1);
    }

    #[test]
    fn virtual_rows_cover_viewport_and_bound_widget_count() {
        let clip = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(200., 600.));
        for len in [0, 1, 1168, 100_000] {
            for offset in [0., 31., 4412., 30. * len as f32] {
                let range = visible_range(-offset, clip, 30., len);
                assert!(range.start <= range.end && range.end <= len);
                assert!(range.len() <= 23);
                assert!(range.start <= ((offset / 30.).floor() as usize).min(len));
                assert!(range.end >= (((offset + 600.) / 30.).ceil() as usize).min(len));
            }
        }
    }
}
