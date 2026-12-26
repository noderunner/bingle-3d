//! What the window shows while the table is in a headset ([`Shows`]): what the player sees, and not the table
//! a third time, unless it is asked for.
//!
//! The window's own camera (`camera.rs`) has every effect the flat table has and its own shadows of the
//! sun, so with it a frame of the headset's was the two eyes' and that one's on top, for a picture nobody
//! with a headset on can see. It draws nothing while a headset's session runs (`InHeadset`), and is as it
//! was once that ends. The window has a copy of an eye's picture instead (`eye_mirror.rs`), for somebody else in
//! the room or to record, which costs next to nothing. `vr_mirror = false` in `config.toml` leaves only a few
//! words there; and `vr_window = true`, or `--vr-window` for a run, has the table drawn from the window's own
//! camera as ever, which takes as much from the headset's frames as is said above.
//!
//! The interface is not missed: a session has every root of the window's hung in the world
//! (`vr_panels.rs`). The words have a camera of their own, which is why they are not taken along.

use bevy::prelude::*;

use crate::camera::OrbitCamera;
use crate::eye_mirror::EyeMirrorPlugin;
use crate::fonts::UiFonts;
use crate::vr_panels::InHeadset;

const WORDS: &str = "The table is in the headset";
const GROUND: Color = Color::srgb(0.040, 0.050, 0.060);

/// What `config.toml` keeps (`vr_window`, `vr_mirror`), put here by the network's plugin, which reads it.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Kept(pub Option<Shows>);

/// What the window shows while the table is in a headset.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Shows {
    /// What the player sees (`eye_mirror.rs`), and until there is a picture of that, the words.
    #[default]
    Player,
    /// That it is there, in a few words.
    Words,
    /// The table, from the window's own camera.
    Table,
}

impl Shows {
    /// What is asked for by what is said of these two, if anything is: what the player sees where both are to
    /// be shown, since the window has room for one, and the words where that is not wanted, nor the table.
    pub fn asked(table: Option<bool>, player: Option<bool>) -> Option<Shows> {
        match (table, player) {
            (_, Some(true)) => Some(Shows::Player),
            (Some(true), _) => Some(Shows::Table),
            (_, Some(false)) => Some(Shows::Words),
            _ => None,
        }
    }
}

/// The camera that draws the words, and what the player sees over them.
#[derive(Component)]
pub struct WordsCamera;

/// For a run in a headset.
pub struct WindowRestsPlugin {
    /// What the run's options ask for (`--vr-window`, `--vr-mirror`), before what is kept.
    pub asked: Option<Shows>,
}

impl Plugin for WindowRestsPlugin {
    fn build(&self, app: &mut App) {
        let kept = app.world().get_resource::<Kept>().and_then(|k| k.0);
        let shows = self.asked.or(kept).unwrap_or_default();
        if shows == Shows::Player {
            app.add_plugins(EyeMirrorPlugin);
        }
        app.insert_resource(shows)
            .init_resource::<InHeadset>()
            .add_systems(Startup, spawn_words)
            .add_systems(PreUpdate, rest);
    }
}

fn spawn_words(mut commands: Commands, fonts: Option<Res<UiFonts>>) {
    let camera = commands
        .spawn((
            Camera2d,
            Camera {
                // Under the table's, which is the one an interface with no camera of its own is given.
                order: -1,
                is_active: false,
                clear_color: ClearColorConfig::Custom(GROUND),
                ..default()
            },
            WordsCamera,
        ))
        .id();
    commands.spawn((
        Name::new("The window's words while the table is in a headset"),
        Node {
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        UiTargetCamera(camera),
        Pickable::IGNORE,
        children![(
            Text::new(WORDS),
            fonts.map(|f| f.regular(22.0)).unwrap_or_default(),
            TextColor(Color::srgb(0.62, 0.66, 0.68)),
            Pickable::IGNORE,
        )],
    ));
}

/// Every frame, and not only as the session starts or ends: the table's camera is made after that, too.
fn rest(
    in_headset: Res<InHeadset>,
    shows: Res<Shows>,
    mut tables: Query<&mut Camera, (With<OrbitCamera>, Without<WordsCamera>)>,
    mut words: Query<&mut Camera, With<WordsCamera>>,
) {
    let rests = in_headset.0 && *shows != Shows::Table;
    let put = |mut camera: Mut<Camera>, active: bool| {
        if camera.is_active != active {
            camera.is_active = active;
        }
    };
    tables.iter_mut().for_each(|camera| put(camera, !rests));
    words.iter_mut().for_each(|camera| put(camera, rests));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the table's camera draws, and the words'.
    fn drawn(kept: Option<Shows>, asked: Option<Shows>, in_headset: &[bool]) -> Vec<(bool, bool)> {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Kept(kept))
            .add_plugins(WindowRestsPlugin { asked });
        app.update();
        // Made after the session began, too.
        app.insert_resource(InHeadset(in_headset[0]));
        app.world_mut()
            .spawn((Camera::default(), OrbitCamera::default()));
        let mut seen = vec![];
        for now in in_headset {
            app.insert_resource(InHeadset(*now));
            app.update();
            let world = app.world_mut();
            let on = |c: &Camera| c.is_active;
            let mut table = world.query_filtered::<&Camera, With<OrbitCamera>>();
            let table = on(table.single(world).unwrap());
            let mut words = world.query_filtered::<&Camera, With<WordsCamera>>();
            seen.push((table, on(words.single(world).unwrap())));
        }
        seen
    }

    #[test]
    fn the_table_is_not_drawn_in_the_window_while_it_is_in_a_headset() {
        assert_eq!(
            drawn(Some(Shows::Words), None, &[true, false, true]),
            [(false, true), (true, false), (false, true)]
        );
    }

    #[test]
    fn it_is_for_whoever_asks() {
        let table = Some(Shows::Table);
        assert_eq!(drawn(table, None, &[true]), [(true, false)]);
        assert_eq!(drawn(None, table, &[true]), [(true, false)]);
    }

    #[test]
    fn what_the_player_sees_comes_before_the_table_and_a_run_s_options_before_what_is_kept() {
        let (yes, no) = (Some(true), Some(false));
        assert_eq!(Shows::asked(yes, None), Some(Shows::Table));
        assert_eq!(Shows::asked(yes, no), Some(Shows::Table));
        assert_eq!(Shows::asked(None, yes), Some(Shows::Player));
        assert_eq!(Shows::asked(yes, yes), Some(Shows::Player));
        // Asked for in this run, the table is drawn, whatever is kept.
        let kept = Some(Shows::Player);
        assert_eq!(drawn(kept, Some(Shows::Table), &[true]), [(true, false)]);
    }

    #[test]
    fn the_window_shows_what_the_player_sees_unless_that_is_turned_off() {
        assert_eq!(Shows::asked(None, None), None);
        assert_eq!(Shows::asked(Some(false), None), None);
        assert_eq!(Shows::default(), Shows::Player);
        assert_eq!(Shows::asked(None, Some(false)), Some(Shows::Words));
    }

    /// The table's camera rests then as ever: the picture is an eye's.
    #[test]
    fn the_table_is_not_drawn_again_for_what_the_player_sees() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(InHeadset(true))
            .insert_resource(Shows::Player)
            .add_systems(PreUpdate, rest);
        let table = (Camera::default(), OrbitCamera::default());
        let table = app.world_mut().spawn(table).id();
        app.update();
        assert!(!app.world().get::<Camera>(table).unwrap().is_active);
    }

    /// An interface with no camera of its own goes to the camera of the highest order: the table's.
    #[test]
    fn the_words_camera_is_nobody_else_s() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(WindowRestsPlugin {
                asked: Some(Shows::Words),
            });
        app.update();
        let world = app.world_mut();
        let mut words = world.query_filtered::<&Camera, With<WordsCamera>>();
        assert!(words.single(world).unwrap().order < Camera::default().order);
    }
}
