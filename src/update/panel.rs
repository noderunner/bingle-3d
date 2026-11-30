//! What the player sees of the update: one question when a newer build is on offer, its
//! download's progress with a way to stop, and what came of it. Shown on the main screen only,
//! with no game open, no link's question open (those go first) and no call under way; news that
//! comes while a game is open waits until the player is back. Once the new program is in place,
//! it is started and this one quits, there too.
//!
//! The words are in [`WORDS`], under keys in Bingle's form, for the client's catalogs when it has
//! them (`docs/languages.md`).

use bevy::prelude::*;
use bevy::ui_widgets::Activate;

use super::install::{self, Place};
use super::offer::Offer;
use super::{Call, Failed, News};
use crate::browser::{Action, button, buttons, colors, line};
use crate::call::{DirectCalling, Phase};
use crate::fonts::UiFonts;
use crate::link_channel::Inbox;
use crate::link_open::{LinkOpen, LinkSetting};
use crate::login::Screen;
use crate::net::api::ClientBuild;
use crate::net::{Connection, Net, Request, ServerStatus, WatchStatus};

/// The update's words, by key.
pub const WORDS: &[(&str, &str)] = &[
    ("update.offer", "Update to {version}?"),
    ("update.update", "Update"),
    ("update.not_now", "Not now"),
    ("update.downloading", "Downloading: {done} of {total} MB"),
    ("update.stop", "Stop"),
    ("update.installing", "Installing"),
    ("update.not_checked", "The update could not be checked."),
    (
        "update.not_downloaded",
        "The update could not be downloaded.",
    ),
    ("update.not_installed", "The update could not be installed."),
    (
        "update.start_again",
        "The update is installed: start bingle-3d again.",
    ),
    (
        "update.elsewhere",
        "Version {version} is on offer at {address}",
    ),
    ("update.ok", "OK"),
];

/// The words of `key`, with each `{name}` given.
fn say(key: &str, values: &[(&str, &str)]) -> String {
    let text = WORDS
        .iter()
        .find(|(k, _)| *k == key)
        .map_or(key, |(_, text)| text);
    values.iter().fold(text.to_string(), |t, (name, value)| {
        t.replace(&format!("{{{name}}}"), value)
    })
}

/// Where the update stands, for this run.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq)]
pub struct UpdateState {
    /// The server has been asked, once this run.
    looked: bool,
    pub stage: Stage,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum Stage {
    /// Nothing to show.
    #[default]
    Quiet,
    /// The question: update to this build?
    Ask(ClientBuild),
    /// This build is on offer, and cannot be installed where the program is.
    Elsewhere(ClientBuild),
    Downloading {
        done: u64,
        total: u64,
    },
    Installing,
    /// In place: to start, and this copy to quit, once the player is free.
    Installed,
    /// What the player is told, until they close it.
    Told(Failed),
    /// Answered, for this run: nothing more is shown.
    Done,
}

impl UpdateState {
    /// Takes the network thread's news. What comes after the player answered no more is
    /// dropped (a download stopped may still say how far it got).
    pub fn news(&mut self, news: News) {
        if self.stage == Stage::Done {
            return;
        }
        self.stage = match news {
            News::Offer(Offer::Install(build)) => Stage::Ask(build),
            News::Offer(Offer::Elsewhere(build)) => Stage::Elsewhere(build),
            News::Offer(Offer::Nothing) => Stage::Quiet,
            News::Progress { done, total } => Stage::Downloading { done, total },
            News::Installing => Stage::Installing,
            News::Installed => Stage::Installed,
            News::Failed(failed) => Stage::Told(failed),
        };
    }
}

/// What the panel's buttons do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Update,
    NotNow,
    Stop,
    Ok,
}

/// What the panel shows: a line, and its buttons.
type Shown = (String, Vec<(String, Answer)>);

fn megabytes(bytes: u64) -> String {
    format!("{:.0}", bytes as f64 / 1e6)
}

/// What the panel shows for `stage`, on the server at `server`.
fn shown(stage: &Stage, server: &str) -> Option<Shown> {
    let ok = || vec![(say("update.ok", &[]), Answer::Ok)];
    Some(match stage {
        Stage::Quiet | Stage::Installed | Stage::Done => return None,
        Stage::Ask(build) => (
            say("update.offer", &[("version", &build.version)]),
            vec![
                (say("update.update", &[]), Answer::Update),
                (say("update.not_now", &[]), Answer::NotNow),
            ],
        ),
        Stage::Elsewhere(build) => (
            say(
                "update.elsewhere",
                &[
                    ("version", &build.version),
                    (
                        "address",
                        &format!("{}/client", server.trim_end_matches('/')),
                    ),
                ],
            ),
            ok(),
        ),
        Stage::Downloading { done, total } => (
            say(
                "update.downloading",
                &[("done", &megabytes(*done)), ("total", &megabytes(*total))],
            ),
            vec![(say("update.stop", &[]), Answer::Stop)],
        ),
        Stage::Installing => (say("update.installing", &[]), Vec::new()),
        Stage::Told(failed) => (
            say(
                match failed {
                    Failed::NotDownloaded => "update.not_downloaded",
                    Failed::NotChecked => "update.not_checked",
                    Failed::NotInstalled => "update.not_installed",
                    Failed::StartAgain => "update.start_again",
                },
                &[],
            ),
            ok(),
        ),
    })
}

/// What the answer does: the stage after it, and what to tell the network thread.
fn answered(stage: &Stage, answer: Answer) -> (Stage, Option<Call>) {
    match (stage, answer) {
        (Stage::Ask(build), Answer::Update) => (
            Stage::Downloading {
                done: 0,
                total: build.size,
            },
            Some(Call::Download(build.clone())),
        ),
        (Stage::Downloading { .. }, Answer::Stop) => (Stage::Done, Some(Call::Stop)),
        (Stage::Ask(_) | Stage::Elsewhere(_) | Stage::Told(_), Answer::NotNow | Answer::Ok) => {
            (Stage::Done, None)
        }
        (stage, _) => (stage.clone(), None),
    }
}

pub struct UpdatePanelPlugin;

impl Plugin for UpdatePanelPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UpdateState>()
            .add_observer(on_answer)
            .add_systems(Startup, spawn_panel)
            .add_systems(Update, (look, rebuild, start_again).chain());
    }
}

/// The player is on the main screen, with nothing in the way.
#[derive(bevy::ecs::system::SystemParam)]
struct Free<'w> {
    screen: Option<Res<'w, Screen>>,
    watch: Option<Res<'w, WatchStatus>>,
    open: Option<Res<'w, LinkOpen>>,
    setting: Option<Res<'w, LinkSetting>>,
    calling: Option<Res<'w, DirectCalling>>,
}

impl Free<'_> {
    fn now(&self) -> bool {
        let Some(screen) = self.screen.as_deref() else {
            return false;
        };
        *screen == Screen::Main
            && self.watch.as_ref().is_none_or(|w| w.target.is_none())
            && self
                .calling
                .as_ref()
                .is_none_or(|c| c.call.phase == Phase::Idle)
            && !self
                .setting
                .as_deref()
                .is_some_and(|s| crate::link_open::asking(self.open.as_deref(), s, *screen))
    }
}

/// Once a run, from a player's start that holds the link channel (no script, no second copy),
/// once on the main screen and connected: asks what the server offers.
fn look(
    net: Option<Res<Net>>,
    status: Option<Res<ServerStatus>>,
    inbox: Option<Res<Inbox>>,
    free: Free,
    mut state: ResMut<UpdateState>,
) {
    let (Some(net), Some(status)) = (net, status) else {
        return;
    };
    if state.looked || inbox.is_none() || !matches!(status.connection, Connection::Ready(_)) {
        return;
    }
    if !free.now() {
        return;
    }
    state.looked = true;
    net.send(Request::LookForUpdate);
}

#[derive(Component)]
struct UpdatePanel;

#[derive(Component)]
struct UpdateArea;

fn spawn_panel(mut commands: Commands) {
    commands.spawn((
        UpdatePanel,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(0),
            bottom: px(0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
        // Under a link's question, over the main screen.
        GlobalZIndex(59),
        children![(
            UpdateArea,
            Node {
                width: px(460),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(24)),
                row_gap: px(10),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(12)),
                ..default()
            },
            // Opaque: the interface is blended in linear light (see `browser.rs`).
            BackgroundColor(Color::srgb(0.07, 0.08, 0.10)),
            BorderColor::all(colors::BORDER),
        )],
    ));
}

#[allow(clippy::too_many_arguments)]
fn rebuild(
    mut commands: Commands,
    state: Res<UpdateState>,
    status: Option<Res<ServerStatus>>,
    free: Free,
    fonts: Option<Res<UiFonts>>,
    mut last: Local<Option<Shown>>,
    mut panel: Query<&mut Node, With<UpdatePanel>>,
    area: Query<Entity, With<UpdateArea>>,
) {
    let server = status.as_ref().map_or("", |s| s.server.as_str());
    let now = if free.now() {
        shown(&state.stage, server)
    } else {
        None
    };
    if *last == now {
        return;
    }
    let (Some(fonts), Ok(mut panel), Ok(area)) = (fonts, panel.single_mut(), area.single()) else {
        return;
    };
    *last = now.clone();
    panel.display = if now.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    let f = &*fonts;
    commands
        .entity(area)
        .despawn_related::<Children>()
        .with_children(|area| {
            let Some((text, answers)) = now else { return };
            area.spawn(line(f.semibold(18.0), colors::TEXT, &text));
            if !answers.is_empty() {
                area.spawn(buttons()).with_children(|row| {
                    for (label, answer) in answers {
                        row.spawn(button(f, &label, Action::Update(answer)));
                    }
                });
            }
        });
}

fn on_answer(
    activate: On<Activate>,
    actions: Query<&Action>,
    net: Option<Res<Net>>,
    mut state: ResMut<UpdateState>,
) {
    let Ok(Action::Update(answer)) = actions.get(activate.entity) else {
        return;
    };
    let (stage, call) = answered(&state.stage, *answer);
    state.stage = stage;
    if let (Some(call), Some(net)) = (call, net) {
        net.send(Request::Update(call));
    }
}

/// The new program in place: started, once the player is free, and this one quits.
fn start_again(mut state: ResMut<UpdateState>, free: Free, mut exit: MessageWriter<AppExit>) {
    if state.stage != Stage::Installed || !free.now() {
        return;
    }
    let options = install::carried(&std::env::args().skip(1).collect::<Vec<_>>());
    let started = std::env::current_exe()
        .ok()
        .as_deref()
        .and_then(Place::of)
        .ok_or_else(|| std::io::Error::other("the program's folder is not known"))
        .and_then(|place| install::restart(&place, &options, env!("CARGO_PKG_VERSION")));
    match started {
        Ok(()) => {
            info!("the update: the new program is started, and this one quits");
            state.stage = Stage::Done;
            exit.write(AppExit::Success);
        }
        Err(e) => {
            warn!("the update: the new program did not start: {e}");
            state.stage = Stage::Told(Failed::StartAgain);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build() -> ClientBuild {
        ClientBuild {
            platform: "linux-x86_64".into(),
            version: "0.0.20".into(),
            file: "bingle-3d-linux-x86_64.tar.gz".into(),
            size: 60_413_321,
            sha256: "0".repeat(64),
            signature: None,
        }
    }

    #[test]
    fn every_word_is_there_and_every_name_given() {
        for (key, _) in WORDS {
            assert!(key.starts_with("update."), "{key}");
        }
        assert_eq!(
            say("update.offer", &[("version", "0.0.20")]),
            "Update to 0.0.20?"
        );
        assert_eq!(say("update.no_such", &[]), "update.no_such");
        let stages = [
            Stage::Ask(build()),
            Stage::Elsewhere(build()),
            Stage::Downloading { done: 1, total: 2 },
            Stage::Installing,
            Stage::Told(Failed::NotDownloaded),
            Stage::Told(Failed::NotChecked),
            Stage::Told(Failed::NotInstalled),
            Stage::Told(Failed::StartAgain),
        ];
        for stage in stages {
            let (text, answers) = shown(&stage, "games.example.com").unwrap();
            assert!(
                !text.contains('{') && !text.starts_with("update."),
                "{text}"
            );
            for (label, _) in answers {
                assert!(!label.starts_with("update."), "{label}");
            }
        }
    }

    #[test]
    fn the_question_and_its_answers() {
        let (text, answers) = shown(&Stage::Ask(build()), "").unwrap();
        assert_eq!(text, "Update to 0.0.20?");
        assert_eq!(answers[0], ("Update".into(), Answer::Update));
        assert_eq!(answers[1], ("Not now".into(), Answer::NotNow));
        let (stage, call) = answered(&Stage::Ask(build()), Answer::Update);
        assert_eq!(
            stage,
            Stage::Downloading {
                done: 0,
                total: 60_413_321
            }
        );
        assert_eq!(call, Some(Call::Download(build())));
        // Not now holds for this run: nothing more is shown, whatever comes.
        let (stage, call) = answered(&Stage::Ask(build()), Answer::NotNow);
        assert_eq!((stage.clone(), call), (Stage::Done, None));
        let mut state = UpdateState {
            looked: true,
            stage,
        };
        state.news(News::Offer(Offer::Install(build())));
        assert_eq!(state.stage, Stage::Done);
        assert_eq!(shown(&state.stage, ""), None);
    }

    #[test]
    fn the_download_shows_how_far_it_got_and_stops() {
        let stage = Stage::Downloading {
            done: 30_000_000,
            total: 60_413_321,
        };
        let (text, answers) = shown(&stage, "").unwrap();
        assert_eq!(text, "Downloading: 30 of 60 MB");
        assert_eq!(answers, [("Stop".to_string(), Answer::Stop)]);
        assert_eq!(
            answered(&stage, Answer::Stop),
            (Stage::Done, Some(Call::Stop))
        );
        let mut state = UpdateState {
            looked: true,
            stage: Stage::Done,
        };
        state.news(News::Progress {
            done: 31_000_000,
            total: 60_413_321,
        });
        assert_eq!(state.stage, Stage::Done, "a range that came after Stop");
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_told_where_the_build_is() {
        let (text, answers) =
            shown(&Stage::Elsewhere(build()), "https://games.example.com/").unwrap();
        assert_eq!(
            text,
            "Version 0.0.20 is on offer at https://games.example.com/client"
        );
        assert_eq!(answers, [("OK".to_string(), Answer::Ok)]);
    }

    #[test]
    fn what_the_network_thread_says() {
        let mut state = UpdateState::default();
        state.news(News::Offer(Offer::Nothing));
        assert_eq!(state.stage, Stage::Quiet);
        state.news(News::Offer(Offer::Install(build())));
        assert_eq!(state.stage, Stage::Ask(build()));
        state.news(News::Installing);
        assert_eq!(
            shown(&state.stage, "").unwrap().1,
            [],
            "no button while installing"
        );
        state.news(News::Installed);
        assert_eq!(shown(&state.stage, ""), None, "started, not shown");
        state.news(News::Failed(Failed::NotChecked));
        assert_eq!(
            shown(&state.stage, "").unwrap().0,
            "The update could not be checked."
        );
        assert_eq!(answered(&state.stage, Answer::Ok).0, Stage::Done);
    }

    /// A headless app: the question waits for the main screen and for a game to be closed.
    #[test]
    fn the_panel_is_shown_only_when_the_player_is_free() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_message::<AppExit>()
            .insert_resource(Screen::Login)
            .add_plugins(UpdatePanelPlugin);
        app.world_mut().resource_mut::<UpdateState>().stage = Stage::Ask(build());
        app.update();
        let display = |app: &mut App| {
            app.world_mut()
                .query_filtered::<&Node, With<UpdatePanel>>()
                .single(app.world())
                .unwrap()
                .display
        };
        assert_eq!(display(&mut app), Display::None, "on the login screen");
        *app.world_mut().resource_mut::<Screen>() = Screen::Main;
        app.update();
        // No fonts in this app: the panel is not built, and says so by staying hidden.
        assert_eq!(display(&mut app), Display::None);
        let free = |app: &mut App| {
            let mut state: bevy::ecs::system::SystemState<Free> =
                bevy::ecs::system::SystemState::new(app.world_mut());
            state.get(app.world()).unwrap().now()
        };
        assert!(free(&mut app), "the main screen, nothing in the way");
        let mut watch = WatchStatus::default();
        watch.target = Some(crate::net::Target::Room("ABCD".into()));
        app.insert_resource(watch);
        assert!(!free(&mut app), "a game is open");
    }
}
