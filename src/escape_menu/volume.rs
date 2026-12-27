//! *Settings*' row for how loud the place's music is (`music.rs`): a slider, dragged or clicked
//! where it is to stand, between a button for a step down and one for a step up, which are what a
//! controller's directional pad goes to. The figure over it says where it stands. Greyed while
//! the music is off, and never gone: the rows under it stay where they are.
//!
//! **The row is changed in place as the volume changes** ([`draw`]), not drawn again with its
//! page: a page drawn again has a new slider, and the one being dragged would be gone from under
//! the pointer. For the same reason the page waits while it is dragged ([`dragged`]). What is
//! chosen is heard at once and kept once the slider is let go of ([`keep`]).

use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::{
    Slider, SliderDragState, SliderOrientation, SliderPrecision, SliderRange, SliderStep,
    SliderThumb, SliderValue, TrackClick, ValueChange, observe,
};

use super::{MenuAction, greyed_in, labelled};
use crate::browser::colors;
use crate::fonts::UiFonts;
use crate::music::MusicVolume;
use crate::net::{Net, Request};

/// How far a button takes it.
pub const STEP: i8 = 5;

/// How wide what is taken hold of is, and how thick the line it goes along, in logical pixels.
const THUMB: f32 = 16.0;
const LINE: f32 = 6.0;

/// The slider.
#[derive(Component)]
pub struct Volume;

/// What of the row shows where the volume stands: the figure, the line up to the thumb, and
/// what holds the thumb.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Shows {
    Figure,
    Line,
    Thumb,
}

fn figure(volume: MusicVolume) -> String {
    format!("{}%", volume.0)
}

/// The row, as it stands at `volume`; greyed while the music is not `on`.
pub fn row(list: &mut ChildSpawnerCommands, f: &UiFonts, on: bool, volume: MusicVolume) {
    let ink = if on { colors::TEXT } else { colors::DISABLED };
    list.spawn(Node {
        justify_content: JustifyContent::SpaceBetween,
        margin: UiRect::top(px(4)),
        ..default()
    })
    .with_children(|head| {
        head.spawn((
            Text::new("Music volume"),
            f.regular(14.0),
            TextColor(if on { colors::MUTED } else { colors::DISABLED }),
            Pickable::IGNORE,
        ));
        head.spawn((
            Text::new(figure(volume)),
            f.semibold(14.0),
            TextColor(ink),
            Pickable::IGNORE,
            Shows::Figure,
        ));
    });
    list.spawn(Node {
        align_items: AlignItems::Center,
        column_gap: px(10),
        ..default()
    })
    .with_children(|row| {
        let step = |row: &mut ChildSpawnerCommands, label: &str, by: i8| {
            let node = Node {
                width: px(36),
                flex_shrink: 0.0,
                padding: UiRect::vertical(px(5)),
                border_radius: BorderRadius::all(px(6)),
                justify_content: JustifyContent::Center,
                ..default()
            };
            if on {
                let action = MenuAction::MusicVolume(by);
                row.spawn(labelled(f.semibold(16.0), label, action, false, node));
            } else {
                row.spawn(greyed_in(f, label, node));
            }
        };
        step(row, "\u{2212}", -STEP);
        let mut slider = row.spawn((
            Volume,
            Slider {
                track_click: TrackClick::Snap,
                orientation: SliderOrientation::Horizontal,
            },
            SliderValue(f32::from(volume.0)),
            SliderRange::new(0.0, 100.0),
            SliderStep(f32::from(STEP)),
            SliderPrecision(0),
            // Taller than what is seen of it, to be easily hit.
            Node {
                flex_grow: 1.0,
                height: px(30),
                align_items: AlignItems::Center,
                ..default()
            },
            observe(slid),
        ));
        if !on {
            slider.insert(InteractionDisabled);
        }
        slider.with_children(|slider| {
            let line = |width| Node {
                position_type: PositionType::Absolute,
                left: px(0),
                width,
                height: px(LINE),
                border_radius: BorderRadius::MAX,
                ..default()
            };
            let round = |paint| (BackgroundColor(paint), Pickable::IGNORE);
            slider.spawn((line(percent(100)), round(colors::BUTTON)));
            // What the thumb goes along: as much shorter than the slider as the thumb is wide.
            slider
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0),
                        right: px(THUMB),
                        height: percent(100),
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|way| {
                    let stands = percent(f32::from(volume.0));
                    let filled = if on { colors::CHOSEN } else { colors::BLANK };
                    way.spawn((line(stands), round(filled), Shows::Line));
                    way.spawn((
                        SliderThumb,
                        Shows::Thumb,
                        Node {
                            position_type: PositionType::Absolute,
                            left: stands,
                            width: px(THUMB),
                            height: px(THUMB),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(ink),
                    ));
                });
        });
        step(row, "+", STEP);
    });
}

/// The slider moved: heard at once.
fn slid(change: On<ValueChange<f32>>, mut commands: Commands, mut volume: ResMut<MusicVolume>) {
    let now = MusicVolume::at(change.value);
    volume.set_if_neq(now);
    // At once, not as the row is drawn: a press on the line and the drag it begins may come
    // together, and the drag goes on from here.
    commands
        .entity(change.source)
        .insert(SliderValue(f32::from(now.0)));
}

/// Whether the slider is being dragged.
pub fn dragged(sliders: &Query<&SliderDragState, With<Volume>>) -> bool {
    sliders.iter().any(|s| s.dragging)
}

/// Shows on the row where the volume stands now.
pub fn draw(
    mut commands: Commands,
    volume: Res<MusicVolume>,
    sliders: Query<(Entity, &SliderValue), With<Volume>>,
    mut parts: Query<(&Shows, &mut Node, Option<&mut Text>)>,
) {
    let value = f32::from(volume.0);
    for (slider, at) in &sliders {
        if at.0 != value {
            commands.entity(slider).insert(SliderValue(value));
        }
    }
    for (shows, mut node, text) in &mut parts {
        match shows {
            Shows::Figure => {
                if let Some(mut text) = text {
                    text.0 = figure(*volume);
                }
            }
            Shows::Line => node.width = percent(value),
            Shows::Thumb => node.left = percent(value),
        }
    }
}

/// Keeps the volume for the next run, once nobody drags it: a file is not written at every step
/// of the way. A slider gone from under the pointer, its menu closed, was let go of too.
pub fn keep(
    volume: Res<MusicVolume>,
    net: Res<Net>,
    sliders: Query<&SliderDragState, With<Volume>>,
    mut kept: Local<Option<MusicVolume>>,
) {
    // What the run began with is what is kept already.
    let was = *kept.get_or_insert(*volume);
    if was != *volume && !dragged(&sliders) {
        *kept = Some(*volume);
        net.send(Request::RememberMusicVolume(volume.0));
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::drawn;
    use super::super::{EscapeMenu, Page};
    use super::*;
    use crate::music::MusicOn;
    use crate::net::WatchStatus;
    use bevy::ui_widgets::Activate;

    /// *Settings*, open, with the volume's systems as the plugin has them.
    fn settings() -> (App, std::sync::mpsc::Receiver<Request>) {
        let (mut app, requests) = drawn();
        app.init_resource::<MusicOn>()
            .init_resource::<MusicVolume>()
            .add_systems(
                Update,
                (draw.run_if(resource_changed::<MusicVolume>), keep)
                    .chain()
                    .after(super::super::show),
            );
        app.world_mut()
            .resource_mut::<EscapeMenu>()
            .open_at(Page::Settings);
        app.update();
        app.update();
        (app, requests)
    }

    fn slider(app: &mut App) -> Entity {
        let mut sliders = app.world_mut().query_filtered::<Entity, With<Volume>>();
        sliders.single(app.world()).unwrap()
    }

    /// What the row shows: the slider's value, the figure, where the thumb is and how long the
    /// line up to it is.
    fn shown(app: &mut App) -> (f32, String, Val, Val) {
        let slider = slider(app);
        let value = app.world().get::<SliderValue>(slider).unwrap().0;
        let mut out = (value, String::new(), Val::Auto, Val::Auto);
        let mut parts = app.world_mut().query::<(&Shows, &Node, Option<&Text>)>();
        for (shows, node, text) in parts.iter(app.world()) {
            match shows {
                Shows::Figure => out.1 = text.unwrap().0.clone(),
                Shows::Thumb => out.2 = node.left,
                Shows::Line => out.3 = node.width,
            }
        }
        out
    }

    fn slide(app: &mut App, value: f32, dragging: bool) {
        let source = slider(app);
        app.world_mut()
            .get_mut::<SliderDragState>(source)
            .unwrap()
            .dragging = dragging;
        app.world_mut().trigger(ValueChange {
            source,
            value,
            is_final: !dragging,
        });
        app.update();
    }

    fn kept(requests: &std::sync::mpsc::Receiver<Request>) -> Vec<u8> {
        requests
            .try_iter()
            .filter_map(|r| match r {
                Request::RememberMusicVolume(v) => Some(v),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_slider_is_heard_as_it_is_dragged_and_kept_once_let_go() {
        let (mut app, requests) = settings();
        let at = |v: f32| (v, format!("{v}%"), percent(v), percent(v));
        assert_eq!(shown(&mut app), at(50.0));
        assert!(
            kept(&requests).is_empty(),
            "what was read is not written again"
        );
        let first = slider(&mut app);
        for value in [62.0, 71.0, 80.0] {
            slide(&mut app, value, true);
            assert_eq!(app.world().resource::<MusicVolume>().0, value as u8);
            assert_eq!(shown(&mut app), at(value));
            // A game goes on under the menu: the page waits, and the slider is the same one.
            app.world_mut().resource_mut::<WatchStatus>().set_changed();
            app.update();
            assert_eq!(slider(&mut app), first);
        }
        assert!(kept(&requests).is_empty(), "not at every step of the way");
        slide(&mut app, 81.0, false);
        assert_eq!(kept(&requests), [81]);
        // What waited is drawn now, with the slider where it was left.
        app.update();
        assert_ne!(slider(&mut app), first);
        assert_eq!(shown(&mut app), at(81.0));
    }

    #[test]
    fn the_buttons_beside_it_go_a_step_and_no_further_than_the_ends() {
        let (mut app, requests) = settings();
        let press = |app: &mut App, by: i8| {
            let want = crate::browser::Action::Menu(MenuAction::MusicVolume(by));
            let mut buttons = app.world_mut().query::<(Entity, &crate::browser::Action)>();
            let entity = buttons
                .iter(app.world())
                .find(|(_, action)| **action == want)
                .unwrap()
                .0;
            app.world_mut().trigger(Activate { entity });
            app.update();
        };
        press(&mut app, STEP);
        assert_eq!(shown(&mut app).1, "55%");
        assert_eq!(kept(&requests), [55]);
        app.insert_resource(MusicVolume(3));
        press(&mut app, -STEP);
        assert_eq!(shown(&mut app).1, "0%");
        press(&mut app, -STEP);
        assert_eq!(shown(&mut app).0, 0.0);
    }

    #[test]
    fn the_music_is_turned_off_with_its_volume_greyed_and_kept() {
        let (mut app, requests) = settings();
        let greyed = |app: &mut App| {
            let slider = slider(app);
            app.world().get::<InteractionDisabled>(slider).is_some()
        };
        assert!(!greyed(&mut app));
        let want = crate::browser::Action::Menu(MenuAction::Music);
        for on in [false, true] {
            let mut buttons = app.world_mut().query::<(Entity, &crate::browser::Action)>();
            let entity = buttons
                .iter(app.world())
                .find(|(_, action)| **action == want)
                .unwrap()
                .0;
            app.world_mut().trigger(Activate { entity });
            app.update();
            assert_eq!(app.world().resource::<MusicOn>().0, on);
            assert_eq!(greyed(&mut app), !on);
            assert_eq!(shown(&mut app).1, "50%", "the volume is as it was");
            let sent = requests
                .try_iter()
                .any(|r| matches!(r, Request::RememberMusic(kept) if kept == on));
            assert!(sent);
        }
    }
}
