//! What moves in the middle of a panel's crest while the server is waited for: a look's
//! `[waiting]` (format 71) is a sheet of frames shown over the crest of the status board
//! (`status_board.rs`) and of the action panel (`action_panel/bar.rs`), in place of what the
//! crest has there (the frames are drawn to cover it), from when the player's move is sent until it is answered. So a player whose
//! click has done its work sees that it has, however slow the server or the way to it is.
//!
//! A panel puts [`Crest`] on the node its crest lies in, which is as wide as the panel; what
//! moves is a child of that node, made as the crest is and hidden while nothing is waited for.
//!
//! It shows a moment after the move is sent ([`AFTER`]), so that a server that answers at once
//! has nothing flicker, and once shown stays a little ([`LEAST`]). When is [`shown`], and which
//! frame is [`frame`]: neither has Bevy in it.

use bevy::prelude::*;

use crate::appearance::{Appearances, WaitingLook};
use crate::net::WatchStatus;
use crate::play::Stage;

/// How long after a move is sent it shows, and how long it stays once it has, in seconds.
pub const AFTER: f32 = 0.12;
pub const LEAST: f32 = 0.6;

pub struct CrestWaitPlugin;

impl Plugin for CrestWaitPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WatchStatus>()
            .init_resource::<Waited>()
            .add_systems(Update, (make, wait, turn).chain());
    }
}

/// The node a panel's crest lies in, as wide as the panel: how far down it the crest's middle
/// is, in pixels, and the scale the panel is drawn at.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Crest {
    pub middle: f32,
    pub scale: f32,
}

/// What moves in a crest.
#[derive(Component)]
struct Moving;

/// How long the server has been waited for, and how long what moves has been shown.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
struct Waited {
    waiting: Option<f32>,
    shown: Option<f32>,
}

/// Whether it shows: the server has been waited for `waiting` seconds, if it is; it has been
/// shown for `shown`, if it is.
pub fn shown(waiting: Option<f32>, shown: Option<f32>) -> bool {
    match shown {
        Some(for_) => waiting.is_some() || for_ < LEAST,
        None => waiting.is_some_and(|w| w >= AFTER),
    }
}

/// The frame of `look`'s sheet `at` seconds after it began: its column and its row.
pub fn frame(look: &WaitingLook, at: f32) -> (u32, u32) {
    let frames = (look.columns * look.rows).max(1);
    let through = (at / look.seconds.max(0.1)).rem_euclid(1.0);
    let index = ((through * frames as f32) as u32).min(frames - 1);
    let columns = look.columns.max(1);
    (index % columns, index / columns)
}

/// The watched game's look of it, if it has one.
fn look_of<'a>(watch: &WatchStatus, looks: Option<&'a Appearances>) -> Option<&'a WaitingLook> {
    let table = watch.table.as_ref()?;
    looks?.for_game(&table.info.id)?.waiting.as_ref()
}

/// Puts what moves, hidden, into each crest as it is made.
fn make(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    looks: Option<Res<Appearances>>,
    server: Option<Res<AssetServer>>,
    crests: Query<(Entity, &Crest), Added<Crest>>,
) {
    if crests.is_empty() {
        return;
    }
    let Some(look) = look_of(&watch, looks.as_deref()) else {
        return;
    };
    let picture = server.map_or_else(Handle::default, |server| {
        server.load(crate::assets::path(&look.picture))
    });
    for (crest, at) in &crests {
        let size = look.size * at.scale;
        commands.spawn((
            Name::new("What moves while the server is waited for"),
            Moving,
            Node {
                position_type: PositionType::Absolute,
                left: percent(50),
                top: px(at.middle - size / 2.0),
                margin: UiRect::left(px(-size / 2.0)),
                width: px(size),
                height: px(size),
                ..default()
            },
            ImageNode::new(picture.clone()),
            ZIndex(1),
            Visibility::Hidden,
            Pickable::IGNORE,
            ChildOf(crest),
        ));
    }
}

/// Counts how long the server has been waited for.
fn wait(time: Res<Time>, watch: Res<WatchStatus>, mut waited: ResMut<Waited>) {
    let sent = watch
        .turn
        .as_ref()
        .is_some_and(|t| t.stage == Stage::Sending);
    let dt = time.delta_secs();
    let waiting = sent.then(|| waited.waiting.map_or(0.0, |w| w + dt));
    let on = shown(waiting, waited.shown);
    waited.set_if_neq(Waited {
        waiting,
        shown: on.then(|| waited.shown.map_or(0.0, |s| s + dt)),
    });
}

/// Shows it, at its frame, or hides it.
fn turn(
    waited: Res<Waited>,
    watch: Res<WatchStatus>,
    looks: Option<Res<Appearances>>,
    images: Option<Res<Assets<Image>>>,
    mut moving: Query<(&mut ImageNode, &mut Visibility), With<Moving>>,
) {
    let look = look_of(&watch, looks.as_deref());
    let show = if waited.shown.is_some() && look.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for (_, mut visibility) in &mut moving {
        visibility.set_if_neq(show);
    }
    let Some(look) = look else {
        return;
    };
    let (column, row) = frame(look, waited.shown.unwrap_or(0.0));
    for (mut node, _) in &mut moving {
        let Some(size) = images
            .as_ref()
            .and_then(|i| i.get(&node.image))
            .map(Image::size_f32)
        else {
            continue;
        };
        let one = size / Vec2::new(look.columns as f32, look.rows as f32);
        let from = one * Vec2::new(column as f32, row as f32);
        let rect = Some(Rect::from_corners(from, from + one));
        if node.rect != rect {
            node.rect = rect;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> WaitingLook {
        WaitingLook {
            picture: "glass.png".into(),
            columns: 4,
            rows: 3,
            size: 30.0,
            seconds: 2.4,
        }
    }

    fn table() -> crate::table::Table {
        let json = |text: &str| serde_json::from_str(text).unwrap();
        crate::table::Table::new(crate::net::session::Opened {
            room_code: "AB12CD".into(),
            info: crate::net::api::GameInfo {
                id: "g".into(),
                ..default()
            },
            game: serde_json::from_value(json(
                r#"{"game_def_id":"g","status":"active","seats":[]}"#,
            ))
            .unwrap(),
            state: serde_json::from_value(json(
                r#"{"state":{"cells":{}},"status":"active","move_seq":4,"impulse_seat":1}"#,
            ))
            .unwrap(),
            bots: vec![],
            factions: Default::default(),
        })
    }

    #[test]
    fn it_shows_a_moment_after_a_move_is_sent_and_stays_a_little() {
        assert!(!shown(None, None));
        assert!(!shown(Some(0.0), None), "a server that answers at once");
        assert!(shown(Some(AFTER), None));
        assert!(shown(Some(9.0), Some(9.0)), "as long as it takes");
        assert!(shown(None, Some(LEAST / 2.0)), "not gone as it came");
        assert!(!shown(None, Some(LEAST)));
    }

    #[test]
    fn its_frames_are_read_along_the_rows_and_begin_again() {
        let look = look();
        assert_eq!(frame(&look, 0.0), (0, 0));
        assert_eq!(frame(&look, 0.21), (1, 0));
        assert_eq!(frame(&look, 0.81), (0, 1));
        assert_eq!(frame(&look, 2.39), (3, 2));
        assert_eq!(frame(&look, 2.41), (0, 0));
    }

    #[test]
    fn a_crest_has_what_moves_in_it_only_while_a_sent_move_is_waited_for() {
        use std::time::Duration;
        let with = r#"
            games = ["g"]
            [waiting]
            picture = "glass.png"
            columns = 4
            rows = 3
            size = 30.0
            seconds = 2.4
        "#;
        let mut app = App::new();
        app.add_plugins(CrestWaitPlugin)
            .init_resource::<Time>()
            .insert_resource(Appearances(vec![toml::from_str(with).unwrap()]));
        app.world_mut().resource_mut::<WatchStatus>().table = Some(table());
        let crest = app
            .world_mut()
            .spawn(Crest {
                middle: 20.0,
                scale: 1.0,
            })
            .id();
        let step = |app: &mut App, seconds: f32| {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(Duration::from_secs_f32(seconds));
            app.update();
            let mut rounds = app
                .world_mut()
                .query_filtered::<(&Visibility, &ChildOf), With<Moving>>();
            let (visibility, parent) = rounds.single(app.world()).unwrap();
            assert_eq!(parent.0, crest);
            *visibility != Visibility::Hidden
        };
        assert!(!step(&mut app, 0.1));
        let stage = |app: &mut App, stage: Option<Stage>| {
            app.world_mut().resource_mut::<WatchStatus>().turn = stage.map(|stage| {
                let mut turn = crate::play::Turn::new(1);
                turn.stage = stage;
                turn
            });
        };
        stage(&mut app, Some(Stage::Ready));
        assert!(!step(&mut app, 1.0), "the player is waited for");
        stage(&mut app, Some(Stage::Sending));
        assert!(!step(&mut app, 0.1));
        assert!(step(&mut app, 0.2));
        assert!(step(&mut app, 3.0));
        stage(&mut app, None);
        assert!(!step(&mut app, 0.1), "it has been shown long enough");
    }
}
