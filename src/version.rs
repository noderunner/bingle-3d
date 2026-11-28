//! The client's own version, as it is shown to the player: at the foot of the login screen and
//! of the escape menu. A release's is the version Bingle's logo menu offers it as (the release
//! workflow writes it into Cargo.toml for the build: docs/plan.md, decision 11); a build from
//! the source as it is says `-dev`.

use bevy::prelude::*;

use crate::browser::{colors, line};
use crate::fonts::UiFonts;

/// The line that shows the version.
pub const SHOWN: &str = concat!("bingle-3d ", env!("CARGO_PKG_VERSION"));

/// Marks the line that shows the version.
#[derive(Component)]
pub struct VersionLine;

/// The line, small and muted, in the middle of the panel it ends.
pub fn version_line(f: &UiFonts) -> impl Bundle {
    (
        VersionLine,
        line(f.regular(12.0), colors::MUTED, SHOWN),
        Node {
            align_self: AlignSelf::Center,
            margin: UiRect::top(px(6)),
            ..default()
        },
    )
}

/// The texts of the version lines `world` holds, for a test of a panel that shows one.
#[cfg(test)]
pub fn shown_in(world: &mut World) -> Vec<String> {
    world
        .query_filtered::<&Text, With<VersionLine>>()
        .iter(world)
        .map(|t| t.0.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_is_the_compiled_in_version() {
        assert_eq!(SHOWN, format!("bingle-3d {}", env!("CARGO_PKG_VERSION")));
    }
}
