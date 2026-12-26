//! What the window draws while the table is in a headset: a few words, and not the table a third time.
//!
//! The window's own camera (`camera.rs`) has every effect the flat table has and its own shadows of the
//! sun, so with it a frame of the headset's was the two eyes' and that one's on top, for a picture nobody
//! with a headset on can see. It draws nothing while a headset's session runs (`InHeadset`), and is as it
//! was once that ends. `vr_window = true` in `config.toml`, or `--vr-window` for a run, has it draw as
//! ever, for somebody else in the room to watch by; it takes from the headset's frames.
//!
//! The interface is not missed: a session has every root of the window's hung in the world
//! (`vr_panels.rs`). The words have a camera of their own, which is why they are not taken along.

use bevy::prelude::*;

use crate::camera::OrbitCamera;
use crate::fonts::UiFonts;
use crate::vr_panels::InHeadset;

const WORDS: &str = "The table is in the headset";
const GROUND: Color = Color::srgb(0.040, 0.050, 0.060);

/// What `config.toml` keeps (`vr_window`), put here by the network's plugin, which reads it.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Kept(pub Option<bool>);

/// Whether the window goes on drawing the table while a headset does.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
struct Draws(bool);

/// The camera that draws the words.
#[derive(Component)]
struct WordsCamera;

/// For a run in a headset.
pub struct WindowRestsPlugin {
    /// `--vr-window`.
    pub draws: bool,
}

impl Plugin for WindowRestsPlugin {
    fn build(&self, app: &mut App) {
        let kept = app.world().get_resource::<Kept>().and_then(|k| k.0);
        app.insert_resource(Draws(self.draws || kept.unwrap_or(false)))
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
    draws: Res<Draws>,
    mut tables: Query<&mut Camera, (With<OrbitCamera>, Without<WordsCamera>)>,
    mut words: Query<&mut Camera, With<WordsCamera>>,
) {
    let rests = in_headset.0 && !draws.0;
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
    fn drawn(kept: Option<bool>, asked: bool, in_headset: &[bool]) -> Vec<(bool, bool)> {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Kept(kept))
            .add_plugins(WindowRestsPlugin { draws: asked });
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
            drawn(None, false, &[true, false, true]),
            [(false, true), (true, false), (false, true)]
        );
    }

    #[test]
    fn it_is_for_whoever_asks() {
        assert_eq!(drawn(Some(true), false, &[true]), [(true, false)]);
        assert_eq!(drawn(None, true, &[true]), [(true, false)]);
        assert_eq!(drawn(Some(false), false, &[true]), [(false, true)]);
    }

    /// An interface with no camera of its own goes to the camera of the highest order: the table's.
    #[test]
    fn the_words_camera_is_nobody_else_s() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_plugins(WindowRestsPlugin { draws: false });
        app.update();
        let world = app.world_mut();
        let mut words = world.query_filtered::<&Camera, With<WordsCamera>>();
        assert!(words.single(world).unwrap().order < Camera::default().order);
    }
}
