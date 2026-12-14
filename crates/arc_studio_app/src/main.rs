use bevy::prelude::*;
use bevy_arc_studio::{arc_core::WorldPreset, prelude::*};

fn main() {
    let spec = std::env::args().nth(1).and_then(|a| match a.as_str() {
        "dusk" => Some(WorldPreset::MistyDuskLake),
        "noon" => Some(WorldPreset::SunnyAlpineNoon),
        "night" => Some(WorldPreset::MidnightCampfire),
        "dawn" => Some(WorldPreset::GoldenAutumnDawn),
        _ => None,
    });
    let plugin = spec.map_or_else(BevyArcStudioPlugin::default, |p| BevyArcStudioPlugin::with_spec(WorldSpec::from_preset(p)));
    let game_scene = std::env::args().skip_while(|a| a != "--game-scene").nth(1);
    let initial_spec = plugin.spec.clone().unwrap_or_default();
    let terrain = std::thread::spawn(move || bevy_arc_studio::terrain_render::InitialTerrain::prepare(initial_spec));
    let mut app = App::new();
    app
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin { close_when_requested: false, primary_window: Some(Window { title: "Bevy ArcStudio".into(), resolution: (1600, 900).into(), ..default() }), ..default() })
                .set(AssetPlugin { file_path: bevy_arc_studio::props::assets_dir().to_string_lossy().into_owned(), watch_for_changes_override: Some(true), ..default() }),
        )
        .add_systems(Last, bevy_arc_studio::scene_file::close_windows)
        .add_plugins(plugin)
        // optional modules: compiled in, connected from the editor's Modules tab
        .add_plugins(bevy_arc_pf2e::Pf2ePlugin)
        .add_plugins(bevy_arc_rts::RtsPlugin);
    if spec.is_none() && game_scene.is_none() {
        app.add_systems(Startup, |mut home: ResMut<bevy_arc_studio::projects::Projects>| home.visible = true);
    }
    if let Some(path) = game_scene { app.insert_resource(GameBoot(path)).add_systems(PostUpdate, boot_game); }
    if std::env::var_os("ARC_PROFILE_RENDER").is_some() {
        app.add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin)
            .add_systems(Last, report_render_costs);
    }
    if std::env::var_os("ARC_FRAME_TIMES").is_some() {
        app.add_systems(Last, report_frame_times);
    }
    app.insert_resource(terrain.join().expect("initial terrain generation failed"));
    app.run();
}

#[derive(Resource)]
struct GameBoot(String);
fn boot_game(world: &mut World) {
    let Some(boot) = world.remove_resource::<GameBoot>() else { return };
    world.resource_mut::<bevy_arc_studio::world_io::ResumeAfterScene>().0 = true;
    world.resource_mut::<bevy_arc_studio::world_io::SceneIoQueue>().0.push(
        bevy_arc_studio::world_io::SceneIo::Load(boot.0));
}

/// Opt-in only. GPU timestamp queries and pipeline statistics affect frame timing.
fn report_render_costs(
    store: Res<bevy::diagnostic::DiagnosticsStore>,
    mut frames: Local<u32>,
) {
    *frames += 1;
    if !frames.is_multiple_of(120) {
        return;
    }
    for diagnostic in store.iter() {
        let path = diagnostic.path().as_str();
        if (path.ends_with("elapsed_cpu") || path.ends_with("elapsed_gpu"))
            && let Some(ms) = diagnostic.average()
        {
            eprintln!("ARC_PROFILE {} {path} {ms:.4}", *frames);
        }
    }
}

/// Wall time between app frames, including presentation waits. Independent of GPU queries.
fn report_frame_times(
    time: Res<Time<Real>>,
    home: Res<bevy_arc_studio::projects::Projects>,
    thumbnails: Res<bevy_arc_studio::thumbnails::Thumbnails>,
    mut previous: Local<Option<(bool, usize)>>,
    mut samples: Local<Vec<f64>>,
) {
    let ms = time.delta_secs_f64() * 1000.;
    if ms <= 0. {
        return;
    }
    let state = (home.visible, thumbnails.ready_count());
    if *previous != Some(state) || ms > 25. {
        eprintln!("ARC_LOAD t={:.4} home={} ready={} ms={ms:.3}", time.elapsed_secs_f64(), state.0, state.1);
        *previous = Some(state);
    }
    samples.push(ms);
    if samples.len() == 600 {
        samples.sort_unstable_by(f64::total_cmp);
        eprintln!(
            "ARC_FRAME_TIMES t={:.2} frames=600 mean_ms={:.3} p95_ms={:.3} p99_ms={:.3} max_ms={:.3} over_25ms={}",
            time.elapsed_secs_f64(),
            samples.iter().sum::<f64>() / 600.,
            samples[569],
            samples[593],
            samples[599],
            samples.iter().filter(|&&v| v > 25.).count()
        );
        samples.clear();
    }
}
