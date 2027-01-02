//! Bingle 3D: a native client for the Bingle game server.
//!
//! A main screen that connects to a Bingle server and lists its games, and a table in 3D on which
//! a game can be watched or played, from the API alone (docs/plan.md).

mod abyss;
mod action_panel;
mod action_tray;
mod aim;
mod air;
mod alike;
mod ambience;
mod appearance;
mod arcs;
mod area_view;
mod areas;
mod assets;
mod aura;
mod awakening;
mod backdrop;
mod badges;
mod bag_tray;
mod banners;
mod battle;
mod blizzard;
mod board;
mod bowls;
mod breach;
mod browser;
mod call;
mod camera;
mod card_layout;
mod card_pictures;
mod card_table;
mod cast;
mod chat;
mod chess_clock;
mod choice_grid;
mod clearing;
mod cli;
mod clock;
mod clouds;
mod codex;
mod config;
mod coordinates;
mod counts;
mod crest_wait;
mod crowd;
mod cursor;
mod daze;
mod deal;
mod depths;
mod direct_messages;
mod display;
mod downloads;
mod drag;
mod emblems;
mod engine;
mod environment;
mod environment_choice;
mod escape_menu;
#[cfg_attr(not(feature = "vr"), allow(dead_code))]
mod eye_mirror;
#[cfg_attr(not(feature = "vr"), allow(dead_code))]
mod eye_shadows;
mod families;
mod fences;
mod first;
mod fonts;
mod frame_pace;
mod frame_times;
mod free_camera;
mod friends;
mod front;
mod front_room;
mod game_panel;
mod gamepad;
mod gateway;
mod genesis;
mod global_chat;
mod globe;
mod gpu_memory;
mod graphics;
mod grasp;
#[cfg(any(feature = "vr", test))]
mod grip_taps;
mod hand;
mod hand_slate;
mod hand_strip;
mod hellmouth;
mod highlight;
mod history;
mod hud;
mod ice;
mod icebound;
mod inscriptions;
mod key_bindings;
mod kinds;
mod limbs;
mod link;
mod link_channel;
mod link_handler;
mod link_open;
mod loading;
mod lobby;
mod login;
mod look;
mod map_zoom;
mod masque;
mod mire;
mod model_view;
mod moment;
mod moonlit;
mod move_tiles;
mod moves;
mod music;
mod net;
mod new_game;
mod nova;
mod other_layout;
mod outline;
mod pace;
#[cfg(test)]
mod paint_contract;
mod panel_art;
mod panel_grip;
mod patience;
mod picks;
mod picture_record;
mod piece_words;
mod pit;
mod play;
mod plot;
mod pond;
mod pools;
mod portal;
mod props;
mod pyramid;
mod quick_row;
mod rift;
mod rig;
mod rite;
mod scourge;
// Used only by the headset so far.
#[cfg_attr(not(feature = "vr"), allow(dead_code))]
mod ray_pointer;
mod reactions;
mod refused_frames;
mod relief;
// Signing is the release tool's (`tools/release-sign` includes the file): the client only checks.
mod captives;
mod flame;
mod follow;
mod landmarks;
mod last_move;
mod leaves;
#[allow(dead_code)]
mod release_signature;
mod run_limit;
mod scene;
mod sea;
mod seat_boards;
mod seat_markers;
mod seating;
mod setup;
mod setup_picks;
mod shifts;
mod showcase;
mod side;
mod sides;
mod sign_in;
mod simplify;
mod sitters;
mod slab;
mod slab_buttons;
mod slab_tooltip;
mod slates;
mod slumber;
mod sounds;
mod space;
mod spread;
mod stages;
mod status_board;
mod stock;
mod stone_slate;
mod strike;
mod supply;
mod table;
mod table_size;
mod tags;
mod tallies;
mod telemetry;
mod test_hand;
mod test_room;
mod textures;
mod tints;
mod toggles;
mod tokens_aloft;
mod toon;
mod track;
mod travel;
mod trays;
mod umbra;
mod update;
mod verdict;
mod version;
mod voice;
mod voice_chat;
mod vr;
mod vr_hud;
// These are used only by the headset so far.
#[cfg_attr(not(feature = "vr"), allow(dead_code))]
mod vr_keyboard;
#[cfg_attr(not(feature = "vr"), allow(dead_code))]
mod vr_panels;
mod vr_trades;
mod warm;
mod waves;
mod webs;
mod wheel_slate;
mod wheels;
mod wind;
mod window_rests;
mod wood_choice;
mod words_card;
mod world_panel;
mod wormholes;

// Tests of this repository's files and scripts. In here rather than in `tests/`: a test there
// is a program of its own, and for its sake `cargo test` builds the client itself too.
#[cfg(test)]
mod played;
#[cfg(all(test, unix))]
mod release_scripts;
#[cfg(test)]
mod spelling;

use bevy::picking::mesh_picking::{MeshPickingPlugin, MeshPickingSettings};
use bevy::prelude::*;
use bevy::window::WindowResolution;

/// The private folder of games' looks (`assets::read_private`): the command line's, else the
/// variable's, else `config.toml`'s, else the one a build carries beside the program
/// (`assets::private_beside`).
fn private_dir(opts: &cli::Options) -> Option<std::path::PathBuf> {
    opts.private_dir
        .clone()
        .or_else(|| {
            std::env::var_os(assets::PRIVATE_DIR_VAR)
                .filter(|v| !v.is_empty())
                .map(Into::into)
        })
        .or_else(|| {
            config::Store::load(config::Store::default_dir())
                .config
                .private_dir
        })
        .or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|exe| assets::private_beside(&exe))
        })
}

/// The game a link opens, once connected: its room, to sit in or to watch.
fn link_target(opts: &cli::Options) -> Option<net::Target> {
    let link = opts.link.as_ref()?.as_ref().ok()?;
    Some(match link.action {
        link::Action::Join => net::Target::Join(link.room.clone()),
        link::Action::Watch => net::Target::Room(link.room.clone()),
    })
}

/// `--register-link` and `--unregister-link`: done for the current user, said, and kept in the
/// config as *Settings* keeps it.
fn register_link(on: bool) -> AppExit {
    if !link_handler::supported() {
        eprintln!("bingle-3d: this build does not open game links");
        return AppExit::from_code(2);
    }
    let done = if on {
        std::env::current_exe()
            .map_err(|e| format!("where this program is cannot be read ({e})"))
            .and_then(|exe| {
                link_handler::register(&exe)
                    .map(|()| format!("bingle-3d:// links now open {}", exe.display()))
                    .map_err(|e| e.to_string())
            })
    } else {
        link_handler::unregister()
            .map(|()| "bingle-3d:// links no longer open this program".to_string())
            .map_err(|e| e.to_string())
    };
    match done {
        Ok(said) => {
            let mut store = config::Store::load(config::Store::default_dir());
            if let Err(e) = store.remember_open_links(on) {
                eprintln!("bingle-3d: the config could not be written ({e})");
            }
            println!("{said}");
            AppExit::Success
        }
        Err(e) => {
            eprintln!("bingle-3d: {e}");
            AppExit::from_code(1)
        }
    }
}

fn main() -> AppExit {
    let opts = match cli::Options::parse(std::env::args().skip(1)) {
        Ok(opts) => opts,
        Err(msg) => {
            eprintln!("bingle-3d: {msg}\n\n{}", cli::USAGE);
            return AppExit::from_code(2);
        }
    };
    if opts.help {
        println!("{}", cli::USAGE);
        return AppExit::Success;
    }
    // Only after every other option has been read: an update runs a new program with the
    // options it will be started with and this, and a refusal there installs nothing (#150).
    if opts.version {
        println!("{}", version::SHOWN);
        return AppExit::Success;
    }
    // From a script: open game links with this program, or with nothing, and quit.
    if let Some(on) = opts.register_link {
        return register_link(on);
    }
    // A link clicked while a copy runs goes to that copy, which says it took it; on anything
    // else (none running, no answer in time) this copy starts on its own, as it always has.
    if let Some(text) = link_channel::hands_over(&opts) {
        match link_channel::hand_over(text) {
            Ok(()) => {
                println!("bingle-3d: the link was handed over to the copy already running");
                return AppExit::Success;
            }
            Err(link_channel::NotHanded::NoneRunning) => {}
            Err(why) => eprintln!("bingle-3d: game links: {why}: this copy opens the link"),
        }
    }
    if opts.voice_check {
        return match voice::check::run() {
            Ok(()) => AppExit::Success,
            Err(e) => {
                eprintln!("bingle-3d: voice check: {e}");
                AppExit::from_code(1)
            }
        };
    }

    if opts.vr && !cfg!(feature = "vr") {
        eprintln!("bingle-3d: this build has no VR in it: build it with `--features vr`");
        return AppExit::from_code(2);
    }

    let mut app = App::new();
    let plugins = DefaultPlugins
        .set(WindowPlugin {
            primary_window: Some(Window {
                title: "Bingle".into(),
                // As `display.rs` puts it, once the config is read.
                resolution: WindowResolution::new(display::WINDOWED.0, display::WINDOWED.1),
                ..default()
            }),
            ..default()
        })
        .set(assets::threads())
        // Bevy warns that `textures.rs` reads images in place of its own loader, as is meant.
        .set(bevy::log::LogPlugin {
            filter: format!(
                "{},bevy_asset::server::loaders=error",
                bevy::log::DEFAULT_FILTER
            ),
            ..default()
        })
        // Uploads wait in system memory, never in a small window into the card's.
        .set(gpu_memory::render_plugin());
    // `gamepad/driver.rs` reads the controllers.
    let plugins = plugins.disable::<bevy::gilrs::GilrsPlugin>();
    // Bevy's audio opens the speaker as it starts: not in a run that keeps the devices off.
    let plugins = if opts.no_audio_devices {
        plugins.disable::<bevy::audio::AudioPlugin>()
    } else {
        plugins
    };
    // In a headset: when asked, or when one is waiting (its runtime already running).
    #[cfg(feature = "vr")]
    let in_headset = opts.vr
        || (opts.looks_for_headset()
            && vr::runtime_running().is_some_and(|runtime| {
                eprintln!(
                    "bingle-3d: {runtime} is running: starting in the headset \
                     (--desktop stays in the window)"
                );
                true
            }));
    #[cfg(not(feature = "vr"))]
    let in_headset = false;
    #[cfg(feature = "vr")]
    let plugins = if in_headset {
        let kept = config::Store::load(config::Store::default_dir())
            .config
            .vr_trade;
        let trades = vr_trades::chosen(opts.vr_trade, kept.as_deref());
        vr::with_headset(plugins, trades.pipelined)
    } else {
        plugins
    };
    // These show the scene with no game in it.
    let has_front = !(opts.showcase
        || opts.models.is_some()
        || opts.test_hand.is_some()
        || opts.view.is_some()
        || opts.no_panels);
    app.add_plugins(plugins);
    // In place of Bevy's way with a frame the graphics card refuses, which is to end the program.
    app.add_plugins(refused_frames::RefusedFramesPlugin);
    // After the headset's own plugins: one of them makes a schedule anew, and what was put in
    // it before would be lost.
    #[cfg(feature = "vr")]
    if in_headset {
        app.add_plugins(vr::VrPlugin);
    }
    app
        // Only what is marked `Pickable` (the board's cells and pieces) is picked, from cameras marked
        // for it, so the table and the lights' meshes never get in the way of a click.
        .add_plugins(MeshPickingPlugin)
        .insert_resource(MeshPickingSettings {
            require_markers: true,
            ..default()
        })
        // The files the scene is drawn with, and how each game looks.
        .add_plugins((
            assets::AssetsPlugin {
                private_dir: private_dir(&opts),
            },
            textures::TexturesPlugin,
            appearance::AppearancePlugin,
            coordinates::CoordinatesPlugin,
            toggles::TogglesPlugin,
            // The screen before the main one.
            login::LoginPlugin,
        ))
        // The network first: it reads the config, which remembers where the table stands.
        .add_plugins(net::NetPlugin {
            server: opts.server.clone(),
            start: opts.start(),
            setup: opts.setup.clone(),
            link: opts.link.clone(),
        })
        // The looks a server offers, fetched as the games are listed and opened.
        .add_plugins((downloads::DownloadsPlugin, stock::StockPlugin))
        .insert_resource(status_board::card::OpenAtStart(opts.card.clone()))
        .insert_resource(camera::StartView(
            opts.view
                .as_deref()
                .and_then(|v| camera::StartView::parse(v).ok()),
        ))
        .insert_resource(aim::StartAim {
            targets: opts.center_on.clone().unwrap_or_default(),
            view: opts
                .view
                .as_deref()
                .and_then(|v| camera::StartView::numbers(v).ok())
                .map(|(yaw, pitch, radius, _)| (yaw.to_radians(), pitch.to_radians(), radius)),
        })
        .insert_resource(aim::NoPanels(opts.no_panels))
        // Where the table stands.
        .add_plugins((
            environment::EnvironmentPlugin {
                chosen: opts.environment.clone(),
            },
            environment_choice::EnvironmentChoicePlugin,
        ))
        .add_plugins((
            (
                fonts::FontsPlugin,
                front::FrontPlugin {
                    on: has_front,
                    headset: in_headset,
                },
                loading::LoadingPlugin {
                    on: has_front,
                    headset: in_headset,
                    stays: opts.loading_screen,
                },
            ),
            (scene::ScenePlugin, sitters::SittersPlugin),
            (
                camera::OrbitCameraPlugin,
                (aim::AimPlugin, area_view::AreaViewPlugin),
                (
                    follow::FollowPlugin,
                    awakening::AwakeningPlugin,
                    (other_layout::OtherLayoutPlugin, globe::GlobePlugin),
                    clearing::ClearingPlugin,
                ),
            ),
            hud::HudPlugin,
            browser::BrowserPlugin {
                new_game: opts.new_game.clone(),
            },
            sign_in::SignInPlugin,
            (
                side::SidePlugin,
                chat::ChatPlugin { open: opts.chat },
                history::HistoryPlugin { at: opts.at_ply },
                global_chat::GlobalChatPlugin {
                    open: opts.global_chat,
                },
                friends::FriendsPlugin,
                direct_messages::DirectMessagesPlugin {
                    talk: opts.talk.clone(),
                },
            ),
            call::CallPlugin {
                no_devices: opts.no_audio_devices,
                call: opts.call.clone(),
                relay_only: opts.relay_only,
            },
            voice_chat::VoiceChatPlugin {
                no_devices: opts.no_audio_devices,
                join: opts.voice,
                relay_only: opts.relay_only,
            },
            // Tab moves between the fields of a form.
            bevy::input_focus::tab_navigation::TabNavigationPlugin,
            (
                board::BoardPlugin,
                (board::RehearsedBoardsPlugin, map_zoom::MapZoomPlugin),
                card_table::CardTablePlugin,
                card_pictures::CardPicturesPlugin {
                    scripted: opts.last_frame().is_some(),
                    into: opts.card_pictures.clone(),
                },
                hand_strip::HandStripPlugin,
                (
                    words_card::WordsCardPlugin,
                    piece_words::PieceWordsPlugin,
                    choice_grid::ChoiceGridPlugin,
                    seat_markers::SeatMarkersPlugin,
                ),
                move_tiles::MoveTilesPlugin,
                highlight::HighlightPlugin,
                arcs::ArcsPlugin,
                (last_move::LastMovePlugin, travel::TravelPlugin),
                (counts::CountsPlugin, tags::TagsPlugin),
                (
                    portal::PortalPlugin,
                    (air::AirPlugin, sea::SeaPlugin),
                    blizzard::BlizzardPlugin,
                    icebound::IceboundPlugin,
                    umbra::UmbraPlugin,
                    cast::CastPlugin,
                    mire::MirePlugin,
                    masque::MasquePlugin,
                    (
                        abyss::AbyssPlugin,
                        pyramid::PyramidPlugin,
                        gateway::GatewayPlugin,
                        slumber::SlumberPlugin,
                        genesis::GenesisPlugin,
                        moonlit::MoonlitPlugin,
                        nova::NovaPlugin,
                        hellmouth::HellmouthPlugin,
                    ),
                    (breach::BreachPlugin, breach::BreachSystems),
                    (depths::DepthsPlugin, depths::DepthsSystems),
                    (
                        daze::DazePlugin,
                        verdict::VerdictPlugin,
                        rite::RitePlugin,
                        scourge::ScourgePlugin,
                        first::FirstPlugin,
                    ),
                ),
                (
                    toon::ToonPlugin,
                    (flame::FlamePlugin, engine::EnginePlugin, rift::RiftPlugin),
                    waves::WavesPlugin,
                    (leaves::LeavesPlugin, pond::PondPlugin, clouds::CloudsPlugin),
                    backdrop::BackdropPlugin,
                    limbs::LimbsPlugin,
                    pools::PoolsPlugin,
                    ice::IcePlugin,
                    (
                        pit::PitPlugin,
                        strike::StrikePlugin,
                        landmarks::LandmarksPlugin,
                        webs::WebsPlugin,
                    ),
                    (space::SpacePlugin, wind::WindPlugin),
                    wormholes::WormholesPlugin,
                ),
                rig::RigPlugin,
                (
                    outline::OutlinePlugin,
                    aura::AuraPlugin,
                    emblems::EmblemsPlugin,
                    wheels::WheelsPlugin,
                    spread::SpreadPlugin,
                    action_tray::ActionTrayPlugin,
                    (tallies::TalliesPlugin, tokens_aloft::TokensAloftPlugin),
                    bag_tray::BagTrayPlugin,
                    slates::SlatesPlugin,
                    captives::CaptivesPlugin,
                    inscriptions::InscriptionsPlugin,
                    track::TrackPlugin,
                ),
            ),
            (
                sounds::SoundsPlugin {
                    on: !opts.no_audio_devices,
                },
                ambience::AmbiencePlugin {
                    on: !opts.no_audio_devices,
                },
                music::MusicPlugin {
                    on: !opts.no_audio_devices,
                },
            ),
            escape_menu::EscapeMenuPlugin {
                start:
                    opts.menu
                        .or((opts.friends || opts.talk.is_some())
                            .then_some(escape_menu::Page::Friends)),
            },
            (
                play::PlayPlugin,
                drag::DragPlugin,
                action_panel::ActionPanelPlugin,
                (
                    battle::BattlePlugin,
                    moment::MomentPlugin,
                    stages::StagesPlugin,
                ),
                quick_row::QuickRowPlugin,
                crest_wait::CrestWaitPlugin,
                reactions::ReactionsPlugin,
                test_room::TestRoomPlugin,
            ),
            game_panel::GamePanelPlugin {
                on_start: link_target(&opts).or(opts.watch.clone().map(|w| match w {
                    cli::Watch::Room(code) => net::Target::Room(code),
                    cli::Watch::Bots(game_def_id) => net::Target::Bots { game_def_id },
                    cli::Watch::PlayBots(game_def_id) => net::Target::AgainstBots { game_def_id },
                    cli::Watch::Host(game_def_id) => net::Target::Host { game_def_id },
                    cli::Watch::Join(code) => net::Target::Join(code),
                    cli::Watch::TestRoom(what) => {
                        net::Target::TestRoom(Box::new(test_room::start_of(&what)))
                    }
                })),
            },
        ));
    // The pointer, in place of the system's cursor: a headset's pointers are its
    // controllers' rays.
    if !in_headset {
        app.add_plugins(cursor::CursorPlugin);
        // Nor has it this: its controllers move the player about by themselves (`vr.rs`).
        app.add_plugins((free_camera::FreeCameraPlugin, gamepad::GamepadPlugin));
    }
    // Nobody sees the window's own view of the table while it is in a headset, unless it is asked for.
    if in_headset {
        app.add_plugins(window_rests::WindowRestsPlugin {
            asked: window_rests::Shows::asked(
                opts.vr_window.then_some(true),
                opts.vr_mirror.then_some(true),
            ),
        });
        app.add_plugins(vr_trades::VrTradesPlugin {
            asked: opts.vr_trade,
        });
    }
    // The headset's HUD in the window, to look at it there (`--hud`); a headset has its own.
    if opts.hud && !in_headset {
        app.add_plugins(vr_hud::VrHudPlugin { preview: true });
    }
    // How wide the place's own table is, for the game on it; and how large a headset's player has made it.
    if let Some(size) = opts.table_size {
        app.insert_resource(table_size::AskedAtStart(size));
    }
    app.add_plugins(table_size::TableSizePlugin);
    // And what of the interface lies on the table there (`--vr-ui`).
    if opts.vr_ui && !in_headset {
        app.add_plugins(slab_buttons::SlabButtonsPlugin { preview: true });
    }
    // And the slate the left hand has there (`--vr-slate`).
    if opts.vr_slate && !in_headset {
        app.add_plugins(hand_slate::HandSlatePlugin { preview: true });
    }
    // And a hand to move figures with, as its controllers are there: over the board (`--vr-hand`), or before the
    // camera, to have them from afar with (`--vr-pull`).
    let preview = match (opts.vr_pull, opts.vr_hand) {
        (true, _) => Some(grasp::Preview::Afar),
        (false, true) => Some(grasp::Preview::Near),
        (false, false) => None,
    };
    if preview.is_some() && !in_headset {
        app.add_plugins(grasp::GraspPlugin { preview });
    }
    app.add_plugins(link_open::LinkOpenPlugin {
        limited: opts.last_frame().is_some(),
        in_headset,
    });
    app.add_plugins(update::panel::UpdatePanelPlugin);
    app.add_plugins(link_channel::LinkChannelPlugin {
        listen: link_channel::listens(&opts, in_headset),
        after_update: opts.updated_from.is_some(),
    });
    app.add_plugins(display::DisplayPlugin {
        fullscreen: opts.fullscreen,
        limited: opts.last_frame().is_some(),
        in_headset,
    });
    app.add_plugins(graphics::GraphicsPlugin {
        limited: opts.last_frame().is_some(),
        off: graphics::HeldOff {
            bloom: opts.no_bloom,
            depth_of_field: opts.no_dof,
        },
        in_headset,
    });
    app.add_plugins(chess_clock::ChessClockPlugin {
        limited: opts.last_frame().is_some(),
    });
    app.add_plugins(banners::BannersPlugin {
        limited: opts.last_frame().is_some(),
    });
    app.add_plugins(status_board::StatusBoardPlugin);
    app.add_plugins(codex::CodexPlugin);
    app.add_plugins(frame_pace::FramePacePlugin {
        max_fps: opts.max_fps,
        vr_refresh_rate: opts.vr_refresh_rate,
        limited: opts.last_frame().is_some(),
        in_headset,
    });
    app.insert_resource(scene::BloomOn(!opts.no_bloom && !in_headset))
        .insert_resource(board::ShowLegalMoves(opts.legal_moves));
    if opts.showcase {
        app.add_plugins(showcase::ShowcasePlugin {
            card_face: opts.card_face.clone(),
            card_back: opts.card_back.clone(),
            scripted: opts.last_frame().is_some(),
        });
    }
    if let Some(names) = &opts.models {
        app.add_plugins(model_view::ModelViewPlugin {
            names: names.clone(),
            view: opts.view.clone(),
            environment: opts.environment.clone(),
            scripted: opts.last_frame().is_some(),
        });
        // Before anything is drawn: a name nothing answers to shows nothing worth a picture.
        if let Some(unknown) = app.world().get_resource::<model_view::Unknown>() {
            eprintln!("bingle-3d: {unknown}");
            return AppExit::from_code(2);
        }
    }
    if let Some(cards) = opts.test_hand {
        app.add_plugins(test_hand::TestHandPlugin {
            cards,
            deal: opts.test_deal,
            scripted: opts.last_frame().is_some(),
        });
    }
    if opts.frame_times {
        app.add_plugins(frame_times::FrameTimesPlugin);
    }
    if let Some(limit) = run_limit::RunLimit::from_options(&opts) {
        app.add_plugins(run_limit::RunLimitPlugin(limit));
    }
    let Some(file) = &opts.telemetry else {
        return app.run();
    };
    let writer = match telemetry::Writer::start(file) {
        Ok(writer) => writer,
        Err(e) => {
            eprintln!(
                "bingle-3d: --telemetry: {} cannot be made: {e}",
                file.display()
            );
            return AppExit::from_code(2);
        }
    };
    app.add_plugins(writer.plugin());
    #[cfg(feature = "vr")]
    if in_headset {
        app.add_systems(First, vr::tell_display.before(telemetry::Begins));
    }
    let exit = app.run();
    writer.finish();
    exit
}
