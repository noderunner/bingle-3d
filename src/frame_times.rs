//! What a frame costs, logged every second, for finding what is slow (`--frame-times`): how long the
//! frame took ([`FRAME`]), and each pass of its drawing as the processor and the graphics card took it.

use std::time::Instant;

use bevy::diagnostic::{
    Diagnostic, DiagnosticPath, Diagnostics, EntityCountDiagnosticsPlugin, LogDiagnosticsPlugin,
    RegisterDiagnostic,
};
use bevy::prelude::*;
use bevy::render::diagnostic::RenderDiagnosticsPlugin;

/// From the start of a frame to the start of the next, by the wall clock. Bevy's own `frame_time`,
/// which a debug build measures for the frame rate it shows (`hud.rs`), is by the game's clock: a run
/// a script limits gives that the same step every frame, however long the frame took.
pub const FRAME: DiagnosticPath = DiagnosticPath::const_new("frame_wall_time");

pub struct FrameTimesPlugin;

impl Plugin for FrameTimesPlugin {
    fn build(&self, app: &mut App) {
        app.register_diagnostic(Diagnostic::new(FRAME).with_suffix("ms"))
            .add_systems(First, measure)
            .add_plugins((
                EntityCountDiagnosticsPlugin::default(),
                LogDiagnosticsPlugin::default(),
            ));
        // `--telemetry` reads it too.
        if !app.is_plugin_added::<RenderDiagnosticsPlugin>() {
            app.add_plugins(RenderDiagnosticsPlugin);
        }
    }
}

fn measure(mut diagnostics: Diagnostics, mut began: Local<Option<Instant>>) {
    let now = Instant::now();
    if let Some(before) = began.replace(now) {
        diagnostics.add_measurement(&FRAME, || (now - before).as_secs_f64() * 1000.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::diagnostic::{DiagnosticsPlugin, DiagnosticsStore, FrameTimeDiagnosticsPlugin};
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    /// With and without what a debug build adds (`hud.rs`), and by the wall clock though a script
    /// gives the game's clock its steps.
    #[test]
    fn a_frames_own_time_is_measured_in_every_build() {
        for debug in [false, true] {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, DiagnosticsPlugin));
            if debug {
                app.add_plugins(FrameTimeDiagnosticsPlugin::default());
            }
            app.add_plugins(FrameTimesPlugin)
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(9)));
            app.update();
            std::thread::sleep(Duration::from_millis(5));
            app.update();
            let store = app.world().resource::<DiagnosticsStore>();
            let took = store.get_measurement(&FRAME).map(|m| m.value);
            assert!(
                took.is_some_and(|ms| (5.0..9000.0).contains(&ms)),
                "{took:?}"
            );
        }
    }
}
