//! Text over the scene: the frame rate, in debug builds. What the keys and the mouse do is the
//! escape menu's *Key Bindings* page (`key_bindings.rs`), not a line along the window's bottom.

use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::picking::Pickable;
use bevy::prelude::*;

use crate::fonts::UiFonts;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        if cfg!(debug_assertions) {
            app.add_plugins(FrameTimeDiagnosticsPlugin::default())
                .add_systems(Startup, spawn_fps)
                .add_systems(Update, update_fps);
        }
    }
}

#[derive(Component)]
struct FpsText;

fn spawn_fps(mut commands: Commands, fonts: Res<UiFonts>) {
    commands.spawn((
        FpsText,
        Text::new("- fps"),
        fonts.regular(15.0),
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.7)),
        // Only words: the wheel and clicks go through to the table.
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            right: px(12),
            top: px(10),
            ..default()
        },
    ));
}

fn update_fps(diagnostics: Res<DiagnosticsStore>, mut text: Single<&mut Text, With<FpsText>>) {
    if let Some(fps) = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
    {
        text.0 = format!("{fps:.0} fps");
    }
}
