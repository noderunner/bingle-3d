//! What a hand has moved (`grasp.rs`), told on a slate of stone that stands past the board's far edge, across
//! from the player (`stone_slate.rs`): the figure, where it came from and where it went, and what the moves have
//! cost so far (`grasp/told.rs`).
//!
//! - **Where**: its foot is beyond the far edge and over the slab's top, and it leans back to face the player's
//!   eyes ([`stands`]): so it hides nothing of the board from them, and is out of the hands' way. It is far off,
//!   so it is large, and so is what is written on it.
//! - **When**: from the first figure put down, once the server has said what that comes to, for as long as the
//!   moves are being made; one taken back, it tells of the one before. A banner, which hangs over the far side
//!   too, has the place to itself while it shows (`vr_panels.rs`).
//!
//! What a button does is told elsewhere, over the buttons (`slab_tooltip.rs`), on a slate written as this one is.
//!
//! [`stands`] has no Bevy systems in it.

use bevy::prelude::*;

use crate::action_panel::Now;
use crate::appearance::{Appearances, Face};
use crate::banners::BannerShowing;
use crate::board::BoardOutline;
use crate::drag::LetGoOf;
use crate::grasp::told::{Step, step};
use crate::net::WatchStatus;
use crate::panel_art::BONE;
use crate::play::Stage;
use crate::ray_pointer::Panel;
use crate::slab_tooltip::{Said, Setting, Writing, page};
use crate::stone_slate::{self, Coming, Eyes, Made, Making, Places, Shape, on_foot};

/// The slate: a face 0.69 by 0.34 metres. A player sits a metre and more from it, twice as far as from the
/// slate over the buttons, and its words are four times as large as that one's.
const SHAPE: Shape = Shape {
    pixels: UVec2::new(840, 410),
    metres: 0.00082,
    scale: 1.5,
    grain: 4.0,
};
const SETTING: Setting = Setting {
    face: SHAPE.pixels,
    pad: 28.0,
    picture: 200.0,
    between: 28.0,
    head: 60.0,
    mark: 60.0,
    largest: 48.0,
    smallest: 28.0,
    note: BONE,
};

/// How far past the board's far edge its foot is, and how far over the slab, in metres.
const BEYOND: f32 = 0.04;
const OVER: f32 = 0.05;

pub struct MovedSlatePlugin;

impl Plugin for MovedSlatePlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<stone_slate::StoneSlatePlugin>() {
            app.add_plugins(stone_slate::StoneSlatePlugin);
        }
        add_systems(app);
    }
}

fn add_systems(app: &mut App) {
    app.init_resource::<Now>()
        .init_resource::<crate::action_panel::Pictures>()
        .init_resource::<BoardOutline>()
        .init_resource::<BannerShowing>()
        .init_resource::<Moved>()
        .add_message::<LetGoOf>()
        .add_systems(Startup, make)
        .add_systems(
            Update,
            (tell, write, stand).chain().after(crate::drag::Dragging),
        );
}

/// Where the slate stands beyond a board of this outline (x, z), for `eyes`; nowhere with no board.
pub fn stands(outline: &[Vec2], eyes: Vec3) -> Option<Transform> {
    let far = outline.iter().map(|p| p.y).reduce(f32::min)?;
    let (left, right) = outline
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, r), p| (l.min(p.x), r.max(p.x)));
    let foot = Vec3::new((left + right) / 2.0, OVER, far - BEYOND);
    let mut at = on_foot(foot, SHAPE, eyes);
    // Turned to somebody at a side, its nearer end would be over the board: it stands further off for them.
    let half = SHAPE.whole() / 2.0;
    let near = [-half.x, half.x].map(|x| (at.rotation * Vec3::new(x, -half.y, 0.0)).z);
    let over = at.translation.z + near[0].max(near[1]) - foot.z;
    at.translation.z -= over.max(0.0);
    Some(at)
}

/// Whether a hand has moved something this impulse, whether there is something to tell of that, and what: the
/// last of it, once it is over, while the slate goes.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
struct Moved {
    by_hand: bool,
    on: bool,
    said: Option<Said>,
}

impl Said {
    /// Of a figure moved, whose portrait is `picture`.
    fn moved(step: Step, picture: Option<String>, paint: Color, face: Face) -> Self {
        let spent = step.spent;
        Said {
            picture,
            label: step.label,
            hint: format!("From: {}\nTo: {}", step.from, step.to),
            note: spent.map_or_else(String::new, |(what, n)| format!("{what} spent so far: {n}")),
            order: Vec::new(),
            paint,
            face,
        }
    }
}

/// Keeps what the last of the moves was, as the server has it.
fn tell(
    mut let_go: MessageReader<LetGoOf>,
    watch: Option<Res<WatchStatus>>,
    now: Res<Now>,
    appearances: Option<Res<Appearances>>,
    mut moved: ResMut<Moved>,
) {
    let put_down = let_go.read().filter(|l| l.to.is_some()).count() > 0;
    let Some(watch) = watch.filter(|w| put_down || w.is_changed()) else {
        return;
    };
    let mut next = moved.clone();
    next.by_hand |= put_down;
    let made = (watch.table.as_ref()).zip(watch.turn.as_ref().filter(|t| !t.made.is_empty()));
    match made {
        // Until the server has said what a move comes to, the one before it is told.
        Some((table, turn)) if matches!(turn.stage, Stage::Choosing | Stage::Ready) => {
            let game = &table.info.id;
            let look = appearances.as_ref().and_then(|a| a.for_game(game));
            let step = step(table, turn, look.and_then(|l| l.action_panel.as_ref()));
            let said = step.filter(|_| next.by_hand).map(|step| {
                let picture = (appearances.as_ref())
                    .zip(table.yours())
                    .and_then(|(a, seat)| a.piece_picture(game, &step.piece, &seat.color))
                    .map(String::from);
                let paint = now.0.as_ref().map_or(Color::WHITE, |n| n.paint);
                let bar = now.0.as_ref().and_then(|n| n.bar.as_ref());
                Said::moved(
                    step,
                    picture,
                    paint,
                    bar.map_or_else(Face::default, |b| b.face),
                )
            });
            next.on = said.is_some();
            next.said = said.or(next.said);
        }
        Some(_) => {}
        // All taken back, or the impulse is over.
        None => (next.by_hand, next.on) = (false, false),
    }
    moved.set_if_neq(next);
}

/// The slate, the node its words are in, and what is on it.
#[derive(Resource, Debug, Clone)]
struct TheSlate {
    made: Made,
    page: Entity,
    said: Option<Said>,
}

fn make(mut commands: Commands, mut making: Making) {
    let made = stone_slate::make(&mut commands, &mut making, "Slate past the board", SHAPE);
    // Read, never pointed at: a beam goes on through it.
    commands
        .entity(made.hung.quad)
        .remove::<Panel>()
        .insert(Pickable::IGNORE);
    let page = page(&mut commands, made, "What was moved", &SETTING);
    commands.insert_resource(TheSlate {
        made,
        page,
        said: None,
    });
}

/// Writes it on the slate's face, again only as it changes.
fn write(slate: Option<ResMut<TheSlate>>, moved: Res<Moved>, mut writing: Writing) {
    if let Some(mut slate) = slate
        && let Some(said) = &moved.said
        && slate.said.as_ref() != Some(said)
    {
        writing.write(slate.made, slate.page, said, &SETTING);
        slate.said = Some(said.clone());
    }
}

/// Stands the slate past the board, facing the eyes, and shows it or hides it.
fn stand(
    slate: Option<Res<TheSlate>>,
    (moved, banner, outline): (Res<Moved>, Res<BannerShowing>, Res<BoardOutline>),
    eyes: Eyes,
    time: Res<Time>,
    mut coming: Local<Coming>,
    mut places: Places,
) {
    let Some(slate) = slate else {
        return;
    };
    let passed = time.delta_secs();
    let wanted = (eyes.at()).and_then(|eyes| stands(&outline.0, eyes.translation));
    *coming = coming.step(moved.on && !banner.0 && wanted.is_some(), passed);
    places.put(slate.made, wanted, *coming, passed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action_panel::{Showing as Panel, Shown};
    use crate::appearance::Appearance;
    use crate::grasp::told::tests as made;
    use crate::vr_hud::HudHead;
    use crate::vr_panels::InHeadset;
    use bevy::picking::pointer::PointerId;
    use std::time::Duration;

    fn board() -> Vec<Vec2> {
        vec![
            Vec2::new(-0.5, -0.3),
            Vec2::new(0.5, -0.3),
            Vec2::new(0.5, 0.3),
            Vec2::new(-0.5, 0.3),
        ]
    }

    #[test]
    fn it_stands_past_the_far_edge_hides_nothing_of_the_board_and_is_easily_read() {
        assert_eq!(stands(&[], Vec3::Y), None);
        // Sat at the table, leaning over it, standing, and off to a side.
        for eyes in [
            Vec3::new(0.0, 0.45, 0.75),
            Vec3::new(0.0, 0.6, 0.35),
            Vec3::new(0.0, 0.95, 0.7),
            Vec3::new(0.6, 0.5, 0.6),
        ] {
            let at = stands(&board(), eyes).unwrap();
            let half = SHAPE.whole() / 2.0;
            for corner in [-1.0, 1.0]
                .iter()
                .flat_map(|x| [-1.0, 1.0].map(|y| Vec2::new(*x, y)))
            {
                let corner = at.transform_point((corner * half).extend(0.0));
                // On the line from the eyes to it, there is nothing of the board beyond: it is over the
                // table where it is past the edge, and the line comes down on nothing nearer.
                assert!(corner.z < -0.3, "{corner} from {eyes}");
                assert!(corner.y > 0.03, "{corner} from {eyes}");
            }
            // Its face is towards them.
            let to = (eyes - at.translation).normalize();
            assert!((at.rotation * Vec3::Z).dot(to) > 0.95);
            // Its smallest words are larger to them than a finger's nail at arm's length.
            let words = SETTING.smallest * SHAPE.metres / eyes.distance(at.translation);
            assert!(words.to_degrees() > 0.9, "{}", words.to_degrees());
        }
    }

    #[test]
    fn what_a_hand_has_put_down_is_told_once_the_server_has_said_what_it_costs() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(100),
            ))
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<WatchStatus>()
            .insert_resource(crate::fonts::UiFonts::for_test())
            .insert_resource(InHeadset(true))
            .insert_resource(HudHead(Some(Transform::from_xyz(0.0, 0.45, 0.76))));
        add_systems(&mut app);
        let mut look = Appearance::parse(&format!(
            "format = {}\ngames = [\"g\"]\n",
            crate::appearance::FORMAT
        ))
        .unwrap();
        look.action_panel = Some(made::look());
        app.insert_resource(Appearances(vec![look]));
        app.world_mut().resource_mut::<Now>().0 = Some(Panel {
            shown: Shown::default(),
            paint: Color::srgb(0.1, 0.6, 0.2),
            bar: None,
            marks: Default::default(),
            playing: true,
            seal: Default::default(),
            end: None,
        });
        app.world_mut().resource_mut::<BoardOutline>().0 = board();
        let mut turn = made::turn();
        made::make(&mut turn, 0);
        {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            watch.table = Some(made::table(9));
            watch.turn = Some(turn);
        }
        app.update();
        let slate = app.world().resource::<TheSlate>().made;
        let seen =
            |app: &App| *app.world().get::<Visibility>(slate.node).unwrap() == Visibility::Visible;
        let run = |app: &mut App, frames: usize| (0..frames).for_each(|_| app.update());
        let pointer = PointerId::Mouse;
        let put_down = |app: &mut App, to: Option<&str>| {
            let to = to.map(String::from);
            app.world_mut().write_message(LetGoOf { pointer, to });
        };

        // Put down, and the server asked: nothing yet.
        put_down(&mut app, Some("b2"));
        run(&mut app, 5);
        assert!(!seen(&app));
        let answered = |app: &mut App, grain: i64| {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            made::answered(watch.turn.as_mut().unwrap(), grain);
        };
        answered(&mut app, 8);
        run(&mut app, 5);
        assert!(seen(&app));
        let said = |app: &mut App| -> Vec<String> {
            let mut all: Vec<String> = app
                .world_mut()
                .query::<&Text>()
                .iter(app.world())
                .map(|t| t.0.clone())
                .collect();
            all.sort();
            all
        };
        assert_eq!(
            said(&mut app),
            [
                "From: Low Meadow\nTo: Mill Pond",
                "Grain spent so far: 1",
                "Plough Ox"
            ]
        );
        let at = app.world().get::<Transform>(slate.node).unwrap();
        assert!(at.translation.z < -0.3, "past the far edge: {at:?}");

        // It stays, also while the server is asked about the next one, then tells of that.
        run(&mut app, 100);
        assert!(seen(&app));
        let mut watch = app.world_mut().resource_mut::<WatchStatus>();
        made::make(watch.turn.as_mut().unwrap(), 1);
        put_down(&mut app, Some("c3"));
        run(&mut app, 5);
        assert!(seen(&app) && said(&mut app).contains(&"Plough Ox".to_string()));
        answered(&mut app, 6);
        run(&mut app, 5);
        let last = said(&mut app);
        assert!(
            last.contains(&"Grain spent so far: 3".to_string()),
            "{last:?}"
        );

        // Out of the way of a banner, and back after it.
        app.world_mut().resource_mut::<BannerShowing>().0 = true;
        run(&mut app, 5);
        assert!(!seen(&app));
        app.world_mut().resource_mut::<BannerShowing>().0 = false;
        run(&mut app, 5);
        assert!(seen(&app));

        // The last one taken back, it tells of the one before; that too, and there is nothing to tell.
        let back = |app: &mut App| {
            let mut watch = app.world_mut().resource_mut::<WatchStatus>();
            let turn = watch.turn.as_mut().unwrap();
            // What it moved is in hand first, then back where it stood.
            let made = turn.made.len();
            while turn.made.len() == made {
                assert!(turn.back());
            }
            run(app, 5);
        };
        back(&mut app);
        assert!(said(&mut app).contains(&"Grain spent so far: 1".to_string()));
        assert!(seen(&app));
        back(&mut app);
        assert!(!seen(&app));
        // Let go of where it may not go, it moved nothing, and nothing is told.
        put_down(&mut app, None);
        run(&mut app, 10);
        assert!(!seen(&app));
    }
}
