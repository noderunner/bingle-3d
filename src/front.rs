//! What stands behind the main screen, the login screen before it and the lobby's lists: a plain
//! background, and not the place the table stands in.
//!
//! - **The background** (`Front::shown`) covers the window while no game is open: one node that
//!   fills it, under every panel.
//! - **The scene waits** (`Front::scene`, `scene_wanted`): the place, its light and its sounds,
//!   the cameras' effects, and the things kept warm for a game's pipelines (`warm.rs`) are read
//!   and built once a game is opened, or behind the background once the main screen has had
//!   its games and their pictures for a while ([`CALM`]). So nothing of them holds up the client's start,
//!   and a game opened later finds them there.
//! - **Nothing is drawn behind it for long**: once what is kept warm has been drawn and the
//!   renderer has no pipeline left to compile, the window's camera sees nothing until a game is
//!   opened.
//!
//! **In a headset the scene waits for a game to be opened**, however calm the main screen is: building it
//! would hold up the frames the player's head moves by. A plain room of their own stands in its place
//! (`front_room.rs`), and nothing covers the screen that the interface is drawn on there.
//!
//! None of it where a run is to show the scene with no game in it (`--showcase`, `--models`,
//! `--test-hand`, `--view`, `--no-panels`).

use bevy::camera::visibility::RenderLayers;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::browser::CardPictures;
use crate::camera::OrbitCamera;
use crate::card_pictures::Waiting;
use crate::front_room::FrontRoomPlugin;
use crate::game_panel::WatchOnStart;
use crate::net::{Connection, ServerStatus, WatchStatus};
use crate::vr_panels::InHeadset;

/// How long the main screen has had all its pictures before the scene is built behind it.
const CALM: f32 = 1.0;
/// How long the scene behind it is drawn with no pipeline waiting before the camera rests.
const WARMED: f32 = 2.0;

pub struct FrontPlugin {
    /// Not for a run that shows the scene with no game in it.
    pub on: bool,
    /// For a run in a headset.
    pub headset: bool,
}

/// Where it is worked out what is shown while no game is open.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Followed;

impl Plugin for FrontPlugin {
    fn build(&self, app: &mut App) {
        if self.on {
            app.init_resource::<Front>()
                .add_systems(Startup, spawn_background)
                .add_systems(PreUpdate, (follow, rest, show).chain().in_set(Followed));
            if self.headset {
                app.insert_resource(OnlyForAGame)
                    .add_plugins(FrontRoomPlugin);
            }
        }
    }
}

/// The scene waits for a game to be opened: in a headset, and in a run that draws the cards' pictures.
#[derive(Resource)]
pub struct OnlyForAGame;

/// What is shown while no game is open. Without it, the scene is always there and seen.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Front {
    /// Whether the background covers the window.
    pub shown: bool,
    /// Whether the scene is to be built, or is: once it is, it stays.
    pub scene: bool,
}

impl Default for Front {
    fn default() -> Self {
        Front {
            shown: true,
            scene: false,
        }
    }
}

/// Whether the scene is to be there: a condition of what builds it.
pub fn scene_wanted(front: Option<Res<Front>>) -> bool {
    front.is_none_or(|f| f.scene)
}

/// Whether the scene is to be there and this has changed, or has not been seen since the scene
/// was first wanted: `resource_changed` for what builds the scene. (Of several conditions Bevy
/// asks each, so a change `resource_changed` saw while the scene waited would be lost.)
pub fn changed_in_scene<T: Resource>(
    front: Option<Res<Front>>,
    value: Res<T>,
    mut seen: Local<bool>,
) -> bool {
    let wanted = scene_wanted(front);
    let changed = value.is_changed() || !*seen;
    *seen = wanted;
    wanted && changed
}

#[derive(Component)]
struct Background;

fn spawn_background(mut commands: Commands) {
    commands.spawn((
        Name::new("Background"),
        Background,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundGradient::from(LinearGradient::to_bottom(vec![
            ColorStop::auto(Color::srgb(0.100, 0.135, 0.150)),
            ColorStop::auto(Color::srgb(0.040, 0.050, 0.060)),
        ])),
        GlobalZIndex(-1),
        Pickable::IGNORE,
    ));
}

/// Whether a game is open, or on its way.
fn in_a_game(watch: &WatchStatus, on_start: Option<&WatchOnStart>) -> bool {
    watch.target.is_some() || watch.table.is_some() || on_start.is_some_and(|s| s.is_pending())
}

/// What the main screen shows that comes after it: the server's games, and the pictures on their cards.
#[derive(SystemParam)]
struct MainScreenParts<'w> {
    status: Option<Res<'w, ServerStatus>>,
    pictures: Option<Res<'w, CardPictures>>,
    server: Option<Res<'w, AssetServer>>,
}

impl MainScreenParts<'_> {
    fn are_here(&self) -> bool {
        let (Some(status), Some(pictures), Some(server)) =
            (&self.status, &self.pictures, &self.server)
        else {
            return false;
        };
        matches!(status.connection, Connection::Ready(_)) && pictures.are_here(server)
    }
}

fn follow(
    time: Res<Time<Real>>,
    watch: Res<WatchStatus>,
    on_start: Option<Res<WatchOnStart>>,
    (only, headset): (Option<Res<OnlyForAGame>>, Option<Res<InHeadset>>),
    main_screen: MainScreenParts,
    mut front: ResMut<Front>,
    mut calm: Local<f32>,
) {
    let game = in_a_game(&watch, on_start.as_deref());
    if front.scene || only.is_some() {
        *calm = 0.0;
    } else if main_screen.are_here() {
        if *calm == 0.0 {
            debug!("the main screen has all it shows");
        }
        *calm += time.delta_secs();
    }
    let next = Front {
        shown: !game && !headset.is_some_and(|h| h.0),
        scene: front.scene || game || *calm >= CALM,
    };
    front.set_if_neq(next);
}

/// Lets the window's camera see nothing behind the background, once the scene has been drawn
/// there and all it is drawn with is compiled.
fn rest(
    mut commands: Commands,
    time: Res<Time<Real>>,
    front: Res<Front>,
    waiting: Option<Res<Waiting>>,
    cameras: Query<(Entity, Has<RenderLayers>), With<OrbitCamera>>,
    mut warmed: Local<f32>,
) {
    let busy = waiting.is_some_and(|w| w.any());
    *warmed = if front.shown && front.scene && !busy {
        *warmed + time.delta_secs()
    } else {
        0.0
    };
    let rests = front.shown && *warmed >= WARMED;
    for (camera, resting) in &cameras {
        if rests && !resting {
            commands.entity(camera).insert(RenderLayers::none());
        } else if !front.shown && resting {
            commands.entity(camera).remove::<RenderLayers>();
        }
    }
}

fn show(front: Res<Front>, mut background: Query<&mut Node, With<Background>>) {
    let display = if front.shown {
        Display::Flex
    } else {
        Display::None
    };
    for mut node in &mut background {
        if node.display != display {
            node.display = display;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Target;
    use std::time::Duration;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(FrontPlugin {
            on: true,
            headset: false,
        })
        .init_resource::<Time<Real>>()
        .init_resource::<WatchStatus>();
        app.world_mut().spawn(OrbitCamera::default());
        app
    }

    /// The server has said what games it has, and none has a picture.
    fn listed(app: &mut App) {
        app.add_plugins(AssetPlugin::default())
            .init_asset::<Image>()
            .init_resource::<CardPictures>()
            .insert_resource(ServerStatus {
                server: "https://box:8443".into(),
                connection: Connection::Ready(crate::net::session::Snapshot {
                    server: "https://box:8443".into(),
                    version: "1".into(),
                    api_version: "1.49.0".into(),
                    defs: vec![],
                    games: vec![],
                    own: vec![],
                    account: None,
                    session_ended: false,
                }),
                notices: vec![],
                retry_in: None,
            });
    }

    fn after(app: &mut App, seconds: f32) -> Front {
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(Duration::from_secs_f32(seconds));
        app.update();
        *app.world().resource::<Front>()
    }

    fn background(app: &mut App) -> Display {
        let mut nodes = app.world_mut().query_filtered::<&Node, With<Background>>();
        nodes.single(app.world()).unwrap().display
    }

    fn rests(app: &mut App) -> bool {
        let mut cameras = app
            .world_mut()
            .query_filtered::<Has<RenderLayers>, With<OrbitCamera>>();
        cameras.single(app.world()).unwrap()
    }

    #[test]
    fn a_game_opened_has_the_scene_in_the_backgrounds_place() {
        let mut app = app();
        let front = after(&mut app, 60.0);
        assert!(
            front.shown && !front.scene,
            "nothing known of the games yet"
        );
        assert_eq!(background(&mut app), Display::Flex);

        app.world_mut().resource_mut::<WatchStatus>().target = Some(Target::Room("ABC123".into()));
        let front = after(&mut app, 0.1);
        assert!(!front.shown && front.scene);
        assert_eq!(background(&mut app), Display::None);

        // Left again, the scene is kept, behind the background.
        app.world_mut().resource_mut::<WatchStatus>().target = None;
        let front = after(&mut app, 0.1);
        assert!(front.shown && front.scene);
        assert_eq!(background(&mut app), Display::Flex);
    }

    #[test]
    fn the_scene_is_built_behind_a_calm_main_screen_and_then_rests() {
        let mut app = app();
        listed(&mut app);
        let reading = app.world().resource::<Assets<Image>>().reserve_handle();
        let mut pictures = app.world_mut().resource_mut::<CardPictures>();
        pictures.insert("a".into(), reading);
        assert!(
            !after(&mut app, CALM * 5.0).scene,
            "a picture is being read"
        );
        app.insert_resource(CardPictures::default());
        assert!(!after(&mut app, CALM * 0.6).scene);
        let front = after(&mut app, CALM * 0.6);
        assert!(front.shown && front.scene);
        assert!(!rests(&mut app), "it is drawn, to be warm");
        after(&mut app, WARMED);
        after(&mut app, 0.1);
        assert!(rests(&mut app));

        app.world_mut().resource_mut::<WatchStatus>().target = Some(Target::Room("ABC123".into()));
        after(&mut app, 0.1);
        assert!(!rests(&mut app), "a game is seen at once");
    }

    #[test]
    fn a_change_made_while_the_scene_waits_is_seen_once_it_is_wanted() {
        #[derive(Resource, Default)]
        struct Runs(u32);
        #[derive(Resource)]
        struct Place(&'static str);
        let mut app = app();
        app.init_resource::<Runs>()
            .insert_resource(Place("a"))
            .add_systems(
                Update,
                (|mut runs: ResMut<Runs>| runs.0 += 1).run_if(changed_in_scene::<Place>),
            );
        let runs = |app: &App| app.world().resource::<Runs>().0;
        after(&mut app, 0.1);
        after(&mut app, 0.1);
        assert_eq!(runs(&app), 0, "it waits");
        app.world_mut().resource_mut::<WatchStatus>().target = Some(Target::Room("ABC123".into()));
        after(&mut app, 0.1);
        after(&mut app, 0.1);
        assert_eq!(runs(&app), 1);
        app.world_mut().resource_mut::<Place>().0 = "b";
        after(&mut app, 0.1);
        after(&mut app, 0.1);
        assert_eq!(runs(&app), 2);
    }

    #[test]
    fn a_headsets_scene_waits_for_a_game_however_calm_the_main_screen_is() {
        let mut app = app();
        app.insert_resource(OnlyForAGame)
            .insert_resource(InHeadset(true));
        listed(&mut app);
        let front = after(&mut app, CALM * 5.0);
        assert!(!front.shown, "nothing is behind the panels in the world");
        assert!(!front.scene);

        app.world_mut().resource_mut::<WatchStatus>().target = Some(Target::Room("ABC123".into()));
        assert!(after(&mut app, 0.1).scene);

        // With no session yet, or none any more, the window has it as ever.
        app.world_mut().resource_mut::<WatchStatus>().target = None;
        app.insert_resource(InHeadset(false));
        assert!(after(&mut app, 0.1).shown);
    }
}
