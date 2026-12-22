//! A row of small buttons under the status board, at the foot of the column on the right: what a
//! player turns on and off most while a game goes on, without the escape menu's *Game Options*,
//! which keep the same settings.
//!
//! - **Map layers** opens beside itself a button for each kind of layer the board's picture has
//!   (`board::MapLayers`: its names, its marks), with the look's icon for it
//!   (`[[board.areas.layers]] icon`, look format 61) or the first letters of its label; a click
//!   on one shows or hides it. There is no such button where the picture has no layers.
//! - **Camera follows** and **confirm** turn the camera's following of the other seats' moves
//!   (`follow::CameraFollows`) and the confirming of their turns (`banners::ConfirmTurns`) on
//!   and off, and keep it as the menu does.
//!
//! What is on is lit, and what is off dim; the card of words says which is which. The row shows
//! while a status board does, which leaves it its room ([`TALL`]), and is as large.
//!
//! [`buttons`] and [`letters`] have no Bevy systems in them.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button, observe};

use crate::appearance::Appearances;
use crate::banners::{self, ConfirmTurns};
use crate::board::MapLayers;
use crate::browser::colors;
use crate::follow::{self, CameraFollows};
use crate::fonts::UiFonts;
use crate::net::{Net, Request, WatchStatus};
use crate::panel_art::{BONE, GOLD, INK};
use crate::side::SideColumn;
use crate::sounds::Cue;
use crate::status_board::{self, Board, StatusBoard};
use crate::textures;
use crate::words_card::{Say, Saying, Words};

pub struct QuickRowPlugin;

impl Plugin for QuickRowPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LayersOpen>()
            .add_systems(PostStartup, spawn_row)
            .add_systems(Update, (rebuild, light).chain())
            .add_systems(Update, explain.in_set(Say));
    }
}

/// How large a button is, how far apart they are, and how far the row stands under the board, at
/// the status board's scale 1.
const BUTTON: f32 = 34.0;
const GAP: f32 = 6.0;
const UNDER: f32 = 6.0;
const ICON: f32 = 21.0;
/// What the row takes of the column's height, at scale 1: the status board keeps to what is left
/// (`status_board::room`).
pub const TALL: f32 = BUTTON + UNDER;

const LAYERS_ICON: &str = "textures/icons/layers_albedo.png";
const FOLLOW_ICON: &str = "textures/icons/follow_albedo.png";
const CONFIRM_ICON: &str = "textures/icons/confirm_albedo.png";

/// The row, under the status board.
#[derive(Component)]
struct QuickRow;

/// Whether the layers' buttons are out.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
struct LayersOpen(bool);

/// A button of the row.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub enum Quick {
    /// Brings out the layers' buttons.
    Layers,
    /// Shows or hides the layers of a label.
    Layer(String),
    Follow,
    Confirm,
}

/// What a button shows in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Face {
    Picture(String),
    Letters(String),
}

/// The first letters of a label's first two words ("Area names": "AN"), for a layer whose look
/// gives it no icon.
pub fn letters(label: &str) -> String {
    label
        .split_whitespace()
        .take(2)
        .filter_map(|w| w.chars().next())
        .flat_map(char::to_uppercase)
        .collect()
}

/// The row's buttons, left to right: the layers' first, each of them after it while they are out
/// (`layers`: their labels, and their icons where the look has them).
pub fn buttons(layers: &[(String, Option<String>)], open: bool) -> Vec<(Quick, Face)> {
    let picture = |file: &str| Face::Picture(file.to_string());
    let mut out = Vec::new();
    if !layers.is_empty() {
        out.push((Quick::Layers, picture(LAYERS_ICON)));
    }
    if open {
        out.extend(layers.iter().map(|(label, icon)| {
            let face = match icon {
                Some(file) => picture(file),
                None => Face::Letters(letters(label)),
            };
            (Quick::Layer(label.clone()), face)
        }));
    }
    out.push((Quick::Follow, picture(FOLLOW_ICON)));
    out.push((Quick::Confirm, picture(CONFIRM_ICON)));
    out
}

fn spawn_row(
    mut commands: Commands,
    column: Option<Single<Entity, With<SideColumn>>>,
    board: Option<Single<Entity, With<StatusBoard>>>,
) {
    let row = commands
        .spawn((
            Name::new("Quick row"),
            QuickRow,
            Pickable::IGNORE,
            Node {
                display: Display::None,
                flex_shrink: 0.0,
                align_self: AlignSelf::FlexEnd,
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .id();
    if let (Some(column), Some(_)) = (column, board) {
        // Right under the board, which heads the column.
        commands.entity(*column).insert_children(1, &[row]);
    }
}

/// What the row was last built from.
#[derive(Debug, PartialEq)]
struct Built {
    buttons: Vec<(Quick, Face)>,
    scale: f32,
}

#[allow(clippy::too_many_arguments)]
fn rebuild(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    (board, layers): (Res<Board>, Option<Res<MapLayers>>),
    mut open: ResMut<LayersOpen>,
    fonts: Option<Res<UiFonts>>,
    server: Option<Res<AssetServer>>,
    mut row: Query<(Entity, &mut Node), With<QuickRow>>,
    mut built: Local<Option<Built>>,
) {
    let Ok((row, mut node)) = row.single_mut() else {
        return;
    };
    let now = board.scale().map(|scale| {
        let look = watch
            .table
            .as_ref()
            .zip(appearances.as_deref())
            .and_then(|(t, a)| a.for_game(&t.info.id)?.board.areas());
        let offered: Vec<(String, Option<String>)> = layers
            .iter()
            .flat_map(|l| &l.offered)
            .map(|label| {
                let icon = look
                    .iter()
                    .flat_map(|a| &a.layers)
                    .find(|l| l.label == *label && l.icon.is_some());
                (label.clone(), icon.and_then(|l| l.icon.clone()))
            })
            .collect();
        Built {
            buttons: buttons(&offered, open.0),
            scale,
        }
    });
    if now == *built {
        return;
    }
    commands.entity(row).despawn_related::<Children>();
    *built = now;
    let (Some(built), Some(fonts)) = (built.as_ref(), fonts) else {
        node.display = Display::None;
        open.0 = false;
        return;
    };
    let s = built.scale;
    node.display = Display::Flex;
    node.width = px(status_board::WIDTH * s);
    node.column_gap = px(GAP * s);
    commands.entity(row).with_children(|row| {
        for (quick, face) in &built.buttons {
            let mut button = row.spawn((
                quick.clone(),
                Button,
                Hovered::default(),
                Node {
                    width: px(BUTTON * s),
                    height: px(BUTTON * s),
                    border: UiRect::all(px(1.5 * s)),
                    border_radius: BorderRadius::all(px(BUTTON * s / 2.0)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(INK),
                BorderColor::all(GOLD),
                BoxShadow::default(),
                observe(press),
            ));
            button.with_children(|b| match (face, &server) {
                (Face::Picture(file), Some(server)) => {
                    b.spawn((
                        Node {
                            width: px(ICON * s),
                            height: px(ICON * s),
                            ..default()
                        },
                        ImageNode::new(textures::load(server, file)),
                        Pickable::IGNORE,
                    ));
                }
                (Face::Letters(words), _) => {
                    b.spawn((
                        Text::new(words.clone()),
                        fonts.semibold(13.0 * s),
                        TextColor(BONE),
                        Pickable::IGNORE,
                    ));
                }
                (Face::Picture(_), None) => {}
            });
        }
    });
}

/// The settings the buttons turn on and off.
#[derive(bevy::ecs::system::SystemParam)]
struct Settings<'w> {
    open: ResMut<'w, LayersOpen>,
    layers: Option<ResMut<'w, MapLayers>>,
    follows: Option<ResMut<'w, CameraFollows>>,
    confirms: Option<ResMut<'w, ConfirmTurns>>,
}

impl Settings<'_> {
    /// Whether what the button turns on and off is on.
    fn on(&self, quick: &Quick) -> bool {
        match quick {
            Quick::Layers => self.open.0,
            Quick::Layer(label) => self.layers.as_ref().is_some_and(|l| l.shows(label)),
            Quick::Follow => self.follows.as_ref().is_some_and(|f| f.0),
            Quick::Confirm => self.confirms.as_ref().is_some_and(|c| c.0),
        }
    }
}

fn press(
    activate: On<Activate>,
    buttons: Query<&Quick>,
    mut settings: Settings,
    net: Option<Res<Net>>,
    mut cues: MessageWriter<Cue>,
) {
    let Ok(quick) = buttons.get(activate.entity) else {
        return;
    };
    cues.write(Cue::Choose);
    // Kept as the menu keeps it.
    let keep = |what: Request| {
        if let Some(net) = &net {
            net.send(what);
        }
    };
    match quick {
        Quick::Layers => settings.open.0 = !settings.open.0,
        Quick::Layer(label) => {
            if let Some(layers) = &mut settings.layers {
                layers.flip(label);
            }
        }
        Quick::Follow => {
            if let Some(follows) = &mut settings.follows {
                follows.0 = !follows.0;
                keep(Request::RememberCameraFollows(follows.0));
            }
        }
        Quick::Confirm => {
            if let Some(confirms) = &mut settings.confirms {
                confirms.0 = !confirms.0;
                keep(Request::RememberConfirmTurns(confirms.0));
            }
        }
    }
}

/// How a button is drawn: its ground, its edge, and what is in it.
fn paints(on: bool, hovered: bool) -> (Color, Color, Color) {
    let ground = if hovered { colors::ACCENT_SOFT } else { INK };
    match (on, hovered) {
        (true, _) => (ground, GOLD, BONE),
        (false, true) => (ground, GOLD.with_alpha(0.7), BONE.with_alpha(0.75)),
        (false, false) => (ground, GOLD.with_alpha(0.3), BONE.with_alpha(0.38)),
    }
}

type Drawn<'w> = (
    &'w Quick,
    &'w Hovered,
    &'w mut BackgroundColor,
    &'w mut BorderColor,
    &'w mut BoxShadow,
    &'w Children,
);

/// Lights what is on, dims what is off.
fn light(
    settings: Settings,
    mut buttons: Query<Drawn>,
    mut inside: Query<(Option<&mut ImageNode>, Option<&mut TextColor>)>,
) {
    for (quick, hovered, mut ground, mut edge, mut glow, children) in &mut buttons {
        let on = settings.on(quick);
        let (fill, border, face) = paints(on, hovered.get());
        ground.set_if_neq(BackgroundColor(fill));
        edge.set_if_neq(BorderColor::all(border));
        let light = if on {
            BoxShadow::new(GOLD.with_alpha(0.35), px(0), px(0), px(0.5), px(4))
        } else {
            BoxShadow::default()
        };
        glow.set_if_neq(light);
        for child in children {
            let Ok((image, text)) = inside.get_mut(*child) else {
                continue;
            };
            if let Some(mut image) = image.filter(|i| i.color != face) {
                image.color = face;
            }
            if let Some(mut text) = text.filter(|t| t.0 != face) {
                text.0 = face;
            }
        }
    }
}

/// The card of words for the button under the pointer: what it is, and whether it is on.
fn explain(settings: Settings, buttons: Query<(&Quick, &Hovered)>, mut saying: ResMut<Saying>) {
    let Some((quick, _)) = buttons.iter().find(|(_, h)| h.get()) else {
        return;
    };
    let on = settings.on(quick);
    let (heading, meaning) = match quick {
        Quick::Layers => ("Map Layers".to_string(), "What is drawn over the map."),
        Quick::Layer(label) => (
            format!("{label}: {}", if on { "Shown" } else { "Hidden" }),
            "",
        ),
        Quick::Follow => (
            follow::row(on).to_string(),
            "The camera goes to what the other players do.",
        ),
        Quick::Confirm => (
            banners::confirm_row(on).to_string(),
            "Each turn of another player waits for your click.",
        ),
    };
    saying.0 = Some(Words::plain(heading, meaning.to_string()));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layers() -> Vec<(String, Option<String>)> {
        vec![
            ("Area names".into(), None),
            ("Marks".into(), Some("marks.png".into())),
        ]
    }

    #[test]
    fn the_layers_come_out_beside_their_button() {
        let which = |open| -> Vec<Quick> {
            buttons(&layers(), open)
                .into_iter()
                .map(|(quick, _)| quick)
                .collect()
        };
        assert_eq!(which(false), [Quick::Layers, Quick::Follow, Quick::Confirm]);
        assert_eq!(
            which(true),
            [
                Quick::Layers,
                Quick::Layer("Area names".into()),
                Quick::Layer("Marks".into()),
                Quick::Follow,
                Quick::Confirm
            ]
        );
        // The look's icon, or the label's letters.
        let out = buttons(&layers(), true);
        assert_eq!(out[1].1, Face::Letters("AN".into()));
        assert_eq!(out[2].1, Face::Picture("marks.png".into()));
    }

    #[test]
    fn a_board_without_layers_has_no_button_for_them() {
        for open in [false, true] {
            let out = buttons(&[], open);
            assert_eq!(out.len(), 2);
            assert_eq!(out[0].0, Quick::Follow);
        }
    }

    #[test]
    fn a_click_turns_its_setting_over() {
        let mut app = App::new();
        app.init_resource::<LayersOpen>()
            .insert_resource(MapLayers {
                offered: vec!["Marks".into()],
                ..default()
            })
            .insert_resource(CameraFollows(true))
            .insert_resource(ConfirmTurns(false))
            .add_message::<Cue>();
        let mut click = |quick: Quick| {
            let button = app.world_mut().spawn((quick, observe(press))).id();
            app.world_mut().trigger(Activate { entity: button });
            app.world_mut().flush();
            let world = app.world();
            (
                world.resource::<LayersOpen>().0,
                world.resource::<MapLayers>().shows("Marks"),
                world.resource::<CameraFollows>().0,
                world.resource::<ConfirmTurns>().0,
            )
        };
        assert_eq!(click(Quick::Layers), (true, true, true, false));
        assert_eq!(
            click(Quick::Layer("Marks".into())),
            (true, false, true, false)
        );
        assert_eq!(click(Quick::Follow), (true, false, false, false));
        assert_eq!(click(Quick::Confirm), (true, false, false, true));
        assert_eq!(click(Quick::Layers), (false, false, false, true));
    }

    #[test]
    fn the_icons_are_there() {
        for file in [LAYERS_ICON, FOLLOW_ICON, CONFIRM_ICON] {
            assert!(crate::assets::exists(file), "{file}");
        }
    }
}
