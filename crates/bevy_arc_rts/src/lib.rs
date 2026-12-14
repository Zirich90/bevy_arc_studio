//! RTS pilot for Bevy ArcStudio, as a plugin on top of the universal editor (same pattern as `bevy_arc_pf2e`).
//!
//! Mental Omega-inspired Epsilon faction with a C&C3 Kane's Wrath-style HUD. All visuals are original
//! placeholder meshes; no Mental Omega / EA assets are used or imported.
//!
//! - [`data`]: pure unit templates (`.ron`), faction, formation math.
//! - [`units`]: reflect components, spawn kinds, inspector, agent commands.
//! - [`control`]: RTS selection (click + box), right-click move orders, top-down camera.
//! - [`hud`]: top bar, production sidebar, command bar, minimap, health bars.
//! - [`map`]: `rts.start_map` — the arena pilot map with starting forces.
//!
//! Stages: R1 map/selection/movement/HUD shell (this), R2 economy + production, R3 combat + win/lose,
//! R4 fog of war + polish. While this module is active it owns Play-mode input; run one game module at a time.

pub mod control;
pub mod data;
pub mod hud;
pub mod map;
pub mod units;

use bevy::prelude::*;
use bevy_arc_studio::modules::{AppModuleExt, ModuleDef};

pub const MODULE_ID: &str = "rts";

/// Registers the `rts` module. Requires `BevyArcStudioPlugin` first. Connect it from the Modules tab (or `SetModule`).
pub struct RtsPlugin;

impl Plugin for RtsPlugin {
    fn build(&self, app: &mut App) {
        let def = ModuleDef::new(MODULE_ID, "RTS: Epsilon")
            .version("0.1.0")
            .description("Mental Omega-inspired Epsilon RTS pilot with a C&C3-style HUD. Owns Play-mode input while active; run one game module at a time.")
            .on_deactivate(|w| {
                if w.resource::<map::RtsSession>().active {
                    let _ = bevy_arc_studio::play_mode::cmd_set_play_mode(w, bevy_arc_studio::studio::StudioMode::Edit);
                    map::finish_session(w);
                }
            });
        app.register_module(def, |app| {
            app.add_plugins((units::UnitsPlugin, control::ControlPlugin, hud::HudPlugin, map::MapPlugin));
        });
    }
}