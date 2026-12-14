//! Render-only placement. No user objects, selection, IDs or history until the click.
use super::*;
use crate::{
    arc_core::HeightfieldGrid, level_builder as level, prefabs, props, studio::StudioState,
};
use bevy::{
    ecs::system::SystemParam,
    light::{DirectionalLight, NotShadowCaster, PointLight, SpotLight},
};

impl Placing {
    pub(super) fn command(&self, p: Vec3) -> Cmd {
        match self {
            Self::Model(kind) | Self::Object { kind, .. } => Cmd::SpawnObject {
                kind: kind.clone(),
                x: p.x,
                z: p.z,
                yaw: 0.,
            },
            Self::Prefab(path) => Cmd::SpawnPrefab {
                path: path.clone(),
                position: p,
                rotation_y_deg: 0.,
            },
        }
    }
}

/// Optional template-specific model scale and platform half-size, evaluated once on arming.
#[derive(Resource)]
pub struct ModelFit(pub fn(&str) -> Option<(f32, Vec2)>);

fn target(mut hit: Vec3, terrain: &HeightfieldGrid, g: &GridSettings, tiled: bool) -> Option<Vec3> {
    if g.enabled || tiled {
        hit.x = g.snap(hit.x);
        hit.z = g.snap(hit.z);
    }
    if !hit.is_finite() || hit.x.abs().max(hit.z.abs()) > terrain.size * 0.5 {
        return None;
    }
    hit.y = terrain.sample_height(hit.x, hit.z);
    hit.is_finite().then_some(hit)
}

#[derive(Component)]
pub(super) struct Ghost(Handle<StandardMaterial>);

#[derive(Component)]
pub(super) struct Tinted;

/// GLTF children arrive asynchronously. Replace only their handles, never the source material.
pub(super) fn tint(
    mut commands: Commands,
    roots: Query<(Entity, &Ghost)>,
    children: Query<&Children>,
    meshes: Query<(), (With<Mesh3d>, Without<Tinted>)>,
    lights: Query<(), Or<(With<PointLight>, With<SpotLight>, With<DirectionalLight>)>>,
) {
    for (root, ghost) in &roots {
        for e in children.iter_descendants(root) {
            if meshes.contains(e) {
                commands.entity(e).insert((
                    MeshMaterial3d(ghost.0.clone()),
                    Tinted,
                    NotShadowCaster,
                    Pickable::IGNORE,
                ));
            }
            if lights.contains(e) {
                commands
                    .entity(e)
                    .remove::<(PointLight, SpotLight, DirectionalLight)>();
            }
        }
    }
}

#[derive(SystemParam)]
pub(super) struct Visuals<'w, 's> {
    commands: Commands<'w, 's>,
    server: Res<'w, AssetServer>,
    assets: Res<'w, props::PropAssets>,
    next: Res<'w, props::NextObjectId>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    meshes: ResMut<'w, Assets<Mesh>>,
    fit: Option<Res<'w, ModelFit>>,
}

#[derive(Default)]
pub(super) struct Preview {
    root: Option<Entity>,
    key: Option<Placing>,
    id: u32,
    offset: Transform,
    half: Vec2,
    tiles: Vec<level::LevelTile>,
}

impl Preview {
    fn clear(&mut self, commands: &mut Commands) {
        if let Some(root) = self.root.take() {
            commands.entity(root).try_despawn();
        }
        *self = default();
    }
}

impl Visuals<'_, '_> {
    fn visual(
        &mut self,
        e: Entity,
        kind: &str,
        model: Option<&str>,
        id: u32,
        mut tf: Transform,
        standalone: bool,
    ) {
        if let Some(path) = kind
            .strip_prefix("model:")
            .map(props::model_asset_path)
            .or_else(|| model.map(str::to_owned))
        {
            let scene = self.server.load(GltfAssetLabel::Scene(0).from_asset(path));
            self.commands.entity(e).insert((WorldAssetRoot(scene), tf));
        } else if let Some((mesh, scale)) = self.assets.variation(kind, id) {
            if standalone {
                tf.scale *= scale;
            }
            self.commands.entity(e).insert((Mesh3d(mesh), tf));
        } else {
            // Static geometry only. Terrain-adaptive parts are shown on the local base plane.
            let (main, extra, local) = match kind {
                "pier" => {
                    let (deck, boat, _) = props::pier_meshes(10., |_, _| 0.);
                    (
                        deck,
                        self.meshes.add(boat),
                        Transform::from_xyz(5.5, -0.52, 2.4)
                            .with_rotation(Quat::from_rotation_y(0.18)),
                    )
                }
                "campfire" => {
                    let (camp, offset) = props::camp_mesh(|_, _| 0.);
                    (
                        camp,
                        self.assets.tent.clone(),
                        Transform::from_xyz(offset.x, 0., offset.y)
                            .with_rotation(Quat::from_rotation_y(0.9)),
                    )
                }
                "lantern" => {
                    let (post, lamp) = props::lantern_mesh();
                    (
                        post,
                        self.meshes.add(Cuboid::new(0.18, 0.26, 0.18)),
                        Transform::from_translation(lamp),
                    )
                }
                _ => {
                    self.commands.entity(e).insert(tf).with_child((
                        Mesh3d(self.meshes.add(Cuboid::new(1., 1.8, 1.))),
                        Transform::from_xyz(0., 0.9, 0.),
                    ));
                    return;
                }
            };
            self.commands
                .entity(e)
                .insert((tf, Mesh3d(self.meshes.add(main))))
                .with_child((Mesh3d(extra), local));
        }
    }

    fn build(&mut self, key: &Placing) -> Result<Preview, String> {
        let file = match key {
            Placing::Prefab(path) => Some(prefabs::load_file(&assets_dir(), path)?),
            _ => None,
        };
        let mat = self.materials.add(StandardMaterial {
            base_color: Color::srgba(0.08, 0.98, 0.87, 0.36),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.8,
            emissive: LinearRgba::rgb(0.0, 0.12, 0.09),
            ..default()
        });
        let root = self
            .commands
            .spawn((
                Name::new("PlacementPreview"),
                Ghost(mat),
                Transform::IDENTITY,
                Visibility::Hidden,
            ))
            .id();
        let id = self.next.0 + 1;
        let mut out = Preview {
            root: Some(root),
            key: Some(key.clone()),
            id,
            ..default()
        };
        if let Some(file) = file {
            let ids: Vec<_> = file
                .entities
                .iter()
                .map(|m| {
                    m.tile
                        .is_none()
                        .then(|| self.commands.spawn(Visibility::default()).id())
                })
                .collect();
            let mut next = id;
            for (i, m) in file.entities.iter().enumerate() {
                if let Some(tile) = m.tile {
                    out.tiles.push(tile);
                    continue;
                }
                next += 1;
                let e = ids[i].unwrap();
                let parent = m
                    .parent
                    .and_then(|p| ids.get(p).copied().flatten())
                    .unwrap_or(root);
                self.commands.entity(e).insert(ChildOf(parent));
                let tf = Transform {
                    translation: m.pos.into(),
                    rotation: Quat::from_array(m.rot),
                    scale: m.scale.into(),
                };
                self.visual(e, &m.kind, None, next, tf, false);
            }
        } else {
            let (kind, model) = match key {
                Placing::Model(k) => (k, None),
                Placing::Object { kind, model, .. } => (kind, model.as_deref()),
                _ => unreachable!(),
            };
            if let Some(file) = kind.strip_prefix("model:") {
                asset_meta::load(&props::model_asset_path(file)).apply(&mut out.offset);
            } else if let Some((scale, half)) = self.fit.as_ref().and_then(|fit| (fit.0)(kind)) {
                out.offset.scale = Vec3::splat(scale);
                out.half = half;
            }
            let e = self
                .commands
                .spawn((ChildOf(root), Visibility::default()))
                .id();
            self.visual(e, kind, model, id, Transform::IDENTITY, true);
        }
        Ok(out)
    }
}

#[derive(PartialEq, Debug)]
enum PlacementInput { Wait, Cancel, Commit { repeat: bool } }

fn placement_input(dragging: bool, pressed: bool, held: bool, valid: bool, shift: bool) -> PlacementInput {
    if dragging && !held {
        return if valid { PlacementInput::Commit { repeat: false } } else { PlacementInput::Cancel };
    }
    if !dragging && pressed && valid {
        return PlacementInput::Commit { repeat: shift };
    }
    PlacementInput::Wait
}

fn drop_area(ctx: &egui::Context, pos: egui::Pos2) -> bool {
    // A dragged card owns egui's pointer until release. Check the actual destination instead.
    ctx.data(|data| data.get_temp::<egui::Rect>(egui::Id::new("studio_viewport")))
        .is_some_and(|rect| rect.contains(pos))
        && ctx.layer_id_at(pos).is_none_or(|layer| layer.order == egui::Order::Background)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut egui: EguiContexts,
    cam: Single<(&Camera, &GlobalTransform), With<crate::camera::EditorCamera>>,
    terrain: Res<TerrainGrid>,
    g: Res<GridSettings>,
    mut st: ResMut<AssetBrowserState>,
    mut focused: Local<bool>,
    mut queue: ResMut<StudioCommandQueue>,
    mut gizmos: Gizmos,
    mut preview: Local<Preview>,
    mut visuals: Visuals,
    mut studio: ResMut<StudioState>,
    projects: Option<Res<crate::projects::Projects>>,
) {
    let lost_focus = std::mem::replace(&mut *focused, window.focused) && !window.focused;
    if st.placing.is_none() && preview.root.is_none() {
        return;
    }
    if !studio.gizmo_active()
        || (st.dragging && lost_focus)
        || projects.is_some_and(|p| p.visible)
        || studio.file.dialog != crate::scene_file::Dialog::None
        || keys.just_pressed(KeyCode::Escape)
        || mouse.just_pressed(MouseButton::Right)
    {
        st.placing = None;
        st.dragging = false;
    }
    if preview.key != st.placing || preview.id != visuals.next.0 + 1 {
        preview.clear(&mut visuals.commands);
    }
    let Some(key) = &st.placing else { return };
    let over_ui = egui.ctx_mut().map(|c| {
        if st.dragging {
            !c.pointer_latest_pos().is_some_and(|pos| drop_area(c, pos))
        } else {
            crate::ui::pointer_over_ui(c) || c.egui_wants_pointer_input()
        }
    }).unwrap_or(true);
    let (camera, gtf) = *cam;
    let hit = window
        .cursor_position()
        .filter(|_| !over_ui && !keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]))
        .and_then(|c| camera.viewport_to_world(gtf, c).ok())
        .and_then(|r| terrain.0.raycast(r.origin, *r.direction));
    if preview.root.is_none() && hit.is_some() {
        match visuals.build(key) {
            Ok(v) => *preview = v,
            Err(err) => {
                studio.status = err;
                st.placing = None;
                return;
            }
        }
    }
    let point = hit.and_then(|h| target(h, &terrain.0, &g, !preview.tiles.is_empty()));
    let input = placement_input(
        st.dragging, mouse.just_pressed(MouseButton::Left), mouse.pressed(MouseButton::Left),
        point.is_some(), keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]),
    );
    if let (PlacementInput::Commit { .. }, Some(p)) = (&input, point) {
        queue.push(key.command(p));
    }
    if matches!(input, PlacementInput::Cancel | PlacementInput::Commit { repeat: false }) {
        st.placing = None;
        st.dragging = false;
        preview.clear(&mut visuals.commands);
        return;
    }
    let Some(root) = preview.root else { return };
    let Some(p) = point else {
        visuals.commands.entity(root).insert(Visibility::Hidden);
        return;
    };
    let mut tf = preview.offset;
    tf.translation += p;
    if preview.half != Vec2::ZERO {
        tf.translation.y += terrain.0.platform_lift(tf, preview.half);
    }
    visuals
        .commands
        .entity(root)
        .insert((tf, Visibility::Inherited));
    let color = Color::srgb(0.12, 0.95, 0.84);
    for tile in &preview.tiles {
        let tile = prefabs::tile_for_root(tile, &tf, &g, g.floor_level, p.y);
        let base = level::tile_transform(&tile, &g);
        let (parts, hinge) = level::tile_parts(&tile, g.cell_size, g.floor_height);
        for mut part in parts {
            if part.leaf {
                part.tf.translation += hinge.unwrap_or_default();
            }
            let t = base.mul_transform(part.tf);
            crate::selection::draw_box(
                &mut gizmos,
                t.translation,
                t.scale * 0.5,
                t.rotation,
                color,
            );
        }
    }
    gizmos.circle(
        Isometry3d::new(p + Vec3::Y * 0.08, Quat::from_rotation_x(FRAC_PI_2)),
        1.1,
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn drag_commits_only_on_valid_release_and_never_repeats() {
        use PlacementInput::*;
        assert_eq!(placement_input(true, true, true, true, false), Wait);
        assert_eq!(placement_input(true, false, true, false, false), Wait);
        assert_eq!(placement_input(true, false, false, false, false), Cancel);
        assert_eq!(placement_input(true, false, false, true, true), Commit { repeat: false });
    }

    #[test]
    fn placement_requires_a_hit_and_repeats_only_with_shift() {
        use PlacementInput::*;
        assert_eq!(placement_input(false, true, true, false, false), Wait);
        assert_eq!(placement_input(false, false, false, true, false), Wait);
        for shift in [false, true] {
            assert_eq!(placement_input(false, true, true, true, shift), Commit { repeat: shift });
        }
    }

    #[test]
    fn drop_rejects_panels_and_floating_windows() {
        let ctx = egui::Context::default();
        let viewport = egui::Rect::from_min_max(egui::pos2(100., 80.), egui::pos2(700., 500.));
        assert!(!drop_area(&ctx, viewport.center()));
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("studio_viewport"), viewport));
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800., 600.))),
                ..default()
            }, |ui| {
                egui::Window::new("tour").fixed_pos(egui::pos2(140., 100.)).fixed_size(egui::vec2(200., 150.)).show(ui.ctx(), |ui| {ui.label("F1");});
            }).drop_without_applying_deltas();
        }
        assert!(drop_area(&ctx, egui::pos2(500., 350.)));
        assert!(!drop_area(&ctx, egui::pos2(155., 112.)));
        assert!(!drop_area(&ctx, egui::pos2(500., 520.)));
    }

    #[test]
    fn grid_resamples_ground_and_tiles_force_snapping() {
        let mut grid = HeightfieldGrid::new(5, 8.);
        grid.heights[13] = 3.;
        let mut g = GridSettings::default();
        let hit = Vec3::new(1.3, 77., 0.3);
        let expected = Vec3::new(2., 3., 0.);
        assert_eq!(target(hit, &grid, &g, true), Some(expected));
        assert_eq!(target(hit, &grid, &g, false).unwrap().x, hit.x);
        g.enabled = true;
        assert_eq!(target(hit, &grid, &g, false), Some(expected));
    }

    #[test]
    fn invalid_or_off_map_snap_has_no_target() {
        let grid = HeightfieldGrid::new(5, 7.);
        let g = GridSettings {
            enabled: true,
            ..default()
        };
        assert_eq!(target(Vec3::new(3.4, 0., 0.), &grid, &g, false), None);
        assert_eq!(target(Vec3::NAN, &grid, &g, false), None);
    }

    #[test]
    fn platform_uses_scaled_footprint_and_preserves_pivot() {
        let mut grid = HeightfieldGrid::new(9, 8.);
        grid.heights[42] = 4.;
        assert_eq!(grid.platform_lift(Transform::IDENTITY, Vec2::ONE), 0.);
        assert_eq!(
            grid.platform_lift(Transform::from_scale(Vec3::splat(2.)), Vec2::ONE),
            4.
        );
    }

    #[test]
    fn commit_preserves_registered_kind_and_prefab_height() {
        let p = Vec3::new(8., 3., -2.);
        let obj = Placing::Object {
            kind: "rts:conyard".into(),
            label: "Yard".into(),
            model: Some("rts/conyard.glb".into()),
        };
        assert_eq!(
            obj.command(p),
            Cmd::SpawnObject {
                kind: "rts:conyard".into(),
                x: 8.,
                z: -2.,
                yaw: 0.
            }
        );
        assert_eq!(
            Placing::Prefab("yard".into()).command(p),
            Cmd::SpawnPrefab {
                path: "yard".into(),
                position: p,
                rotation_y_deg: 0.
            }
        );
    }

    fn preview_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::asset::AssetPlugin::default()))
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<props::NextObjectId>()
            .init_resource::<StudioCommandQueue>();
        let w = app.world_mut();
        w.run_system_once(props::build_assets).unwrap();
        app
    }

    #[test]
    fn prefab_variant_resolves_members_and_failed_load_leaves_no_ghost() {
        let mut app = preview_app();
        let w = app.world_mut();
        let root = w
            .run_system_once(|mut visuals: Visuals| {
                assert!(
                    visuals
                        .build(&Placing::Prefab("prefabs/missing_ux04.prefab.json".into()))
                        .is_err()
                );
                visuals
                    .build(&Placing::Prefab(
                        "prefabs/boulder_pair_blue.prefab.json".into(),
                    ))
                    .unwrap()
                    .root
                    .unwrap()
            })
            .unwrap();
        assert_eq!(w.query::<&Ghost>().iter(w).count(), 1);
        assert_eq!(w.get::<Children>(root).unwrap().len(), 2);
        assert_eq!(w.query::<&props::UserProp>().iter(w).count(), 0);
    }

    #[test]
    fn preview_is_render_only_and_cancel_removes_descendants() {
        let mut app = preview_app();
        let w = app.world_mut();
        let id = w.resource::<props::NextObjectId>().0;
        let mut preview = w
            .run_system_once(|mut visuals: Visuals| {
                visuals
                    .build(&Placing::Object {
                        kind: "pine".into(),
                        label: "Pine".into(),
                        model: None,
                    })
                    .unwrap()
            })
            .unwrap();
        let root = preview.root.unwrap();
        let child = w.get::<Children>(root).unwrap()[0];
        w.run_system_once(tint).unwrap();
        assert!(w.get::<Pickable>(child).is_some());
        assert!(w.get::<NotShadowCaster>(child).is_some());
        assert_eq!(w.query::<&props::SceneObject>().iter(w).count(), 0);
        assert_eq!(w.query::<&props::UserProp>().iter(w).count(), 0);
        assert_eq!(w.resource::<props::NextObjectId>().0, id);
        assert!(w.resource::<StudioCommandQueue>().commands.is_empty());
        w.run_system_once(move |mut commands: Commands| {
            preview.clear(&mut commands);
        })
        .unwrap();
        assert!(w.get_entity(root).is_err() && w.get_entity(child).is_err());
    }
}
