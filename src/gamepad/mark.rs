//! What the player with a controller has chosen, marked: a ring round it, of the interface's own
//! shape round a button or a field, and round a place on the table, but an area of a map, whose
//! own border is marked (`border.rs`). It stands in for the pointer, which is not drawn then
//! (`super::Plays`).

use bevy::picking::Pickable;
use bevy::prelude::*;

use super::Plays;
use super::border::{Border, Bordered};
use super::jump::{Chosen, Jump, Panel, jump};
use crate::cursor::{Feel, HandShown};
use crate::free_camera::FreeCamera;

pub struct MarkPlugin;

impl Plugin for MarkPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_ring)
            .add_systems(Update, show.after(jump).after(Border));
    }
}

/// The ring, its dark rim within it.
#[derive(Component)]
struct Ring;

/// How far the ring stands off what it is round, how thick it is and how round its corners are
/// round one of the interface's, in logical pixels.
const OFF: f32 = 3.0;
const THICK: f32 = 3.0;
const CORNER: f32 = 9.0;

/// The ring's paint, and its dark rim's, which tells it from a light board.
const RING: Color = Color::srgb(1.0, 0.82, 0.32);
const RIM: Color = Color::srgb(0.07, 0.05, 0.03);

/// The ring's rectangle and how round its corners are.
fn round(chosen: &Chosen) -> (Rect, f32) {
    let rect = chosen.rect.inflate(OFF + THICK);
    match chosen.panel {
        Panel::Table => (rect, rect.width() / 2.0),
        Panel::Ui(_) => (rect, CORNER),
    }
}

fn spawn_ring(mut commands: Commands) {
    commands
        .spawn((
            Name::new("what is chosen"),
            Ring,
            Node {
                position_type: PositionType::Absolute,
                border: UiRect::all(px(THICK)),
                ..default()
            },
            BorderColor::all(RING),
            // Over every panel and menu, as the pointer is.
            GlobalZIndex(i32::MAX),
            Pickable::IGNORE,
            Visibility::Hidden,
        ))
        .with_child((
            Node {
                width: percent(100),
                height: percent(100),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(CORNER - THICK)),
                ..default()
            },
            BorderColor::all(RIM),
            Pickable::IGNORE,
        ));
}

/// The ring round what is chosen; round the middle of the free camera's view where a click
/// would take something there.
fn show(
    plays: Res<Plays>,
    (jump, bordered): (Res<Jump>, Option<Res<Bordered>>),
    scale: Res<UiScale>,
    (free, hand): (Option<Res<FreeCamera>>, Option<Res<HandShown>>),
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut rings: Query<(&mut Node, &mut Visibility, &Children), With<Ring>>,
    mut rims: Query<&mut Node, Without<Ring>>,
) {
    let aimed = || {
        let takes = hand.as_ref().is_some_and(|h| h.feel != Feel::Open);
        let at = windows.single().ok()?.cursor_position()?;
        let flies = free.as_ref().is_some_and(|f| f.flies() && f.parked);
        (flies && takes).then(|| {
            let rect = Rect::from_center_size(at, Vec2::splat(super::jump::PLACE));
            (rect, rect.width() / 2.0)
        })
    };
    let border = bordered.is_some_and(|b| b.marks());
    let now = (*plays == Plays::Pad && !border)
        .then(|| jump.chosen.as_ref().map(round).or_else(aimed))
        .flatten();
    for (mut node, mut seen, children) in &mut rings {
        let Some((rect, corner)) = now else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        // Nodes are laid out in the interface's scale; what is chosen is in the window's.
        let s = scale.0;
        let wanted = Node {
            left: px(rect.min.x / s),
            top: px(rect.min.y / s),
            width: px(rect.width() / s),
            height: px(rect.height() / s),
            border_radius: BorderRadius::all(px(corner / s)),
            ..node.clone()
        };
        if *node != wanted {
            *node = wanted;
        }
        for child in children {
            if let Ok(mut rim) = rims.get_mut(*child) {
                let radius = BorderRadius::all(px((corner - THICK).max(0.0) / s));
                if rim.border_radius != radius {
                    rim.border_radius = radius;
                }
            }
        }
        seen.set_if_neq(Visibility::Inherited);
    }
}
