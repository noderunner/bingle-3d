//! The camera follows what the other seats play (*Game Options*' *Camera Follows Opponents*,
//! `CameraFollows`, kept as `camera_follows` in `config.toml`; on when nothing is kept).
//!
//! As each selection of another seat is shown (after the pace releases it, as its banner is:
//! `Table::played`), the camera glides to where it happened, keeping the angle the player looks
//! from (`camera::Glide`), or a seat's slab is shown large. Where is read from the selection and
//! from what it changed between the position before it and the one after ([`aim`]), the first
//! of:
//!
//! 0. **the positions a badge has come to that its look heralds** (`[badges.<key>] heralded`);
//! 1. **the positions it names** on the board (where from, where to, what it aimed at);
//! 2. **a battle under way** the view keeps (`[battle]`), or one this selection ended: its
//!    position, so a hit assigned or a retreat chosen keeps the battle in sight;
//! 3. **the positions whose pieces changed**;
//! 4. **the track** (`[track]`), where its marker moved;
//! 5. **a seat's slab** (`[slates]`): the place whose choices hold the selection's action (an
//!    ability of the tablet lying there, a requirement taken as an action), else the first
//!    place whose words or tablet changed (one gained), the mover's own slab first. The camera
//!    stays where it is: the slab is shown large over the darkened window, as a click on it
//!    shows it (`slates::Asked`), that place lit (`slates::Pointed`), with no button to leave
//!    by. It goes by itself as a later selection is followed anywhere else, or as the camera
//!    goes back for the player's turn, or they are asked something, and with any click as ever; it never covers something else spread;
//! 6. where it already is, if the camera followed an earlier selection of the same move (the
//!    one that ends it, which changes nothing it shows);
//! 7. else **the board as it is framed** (`camera::Framed`), which it then follows as the room
//!    changes, as a camera never moved does.
//!
//! **As the player's own turn comes, the camera goes back to the board as it is framed**
//! ([`Homeward`]), once what the last of the others did has been seen: when what the table shows
//! of it is over (`net::Paced::held`, and a battle that asks them something, `moment.rs`), after
//! [`HOME_MOST`] at the latest, or, where the player confirms each turn, when they have confirmed
//! it. Not when they are asked something in
//! another seat's turn (`banners::turn_of`): what they are asked about is where the camera is. The
//! player's hand on the camera meanwhile leaves it where they put it.
//!
//! **A piece that rises out of a sea** (`sea.rs`) is a scene to be seen, whoever called it up: the
//! camera goes low for it, so that the piece stands against the storm
//! (`sea::Rising::seen_from`), and as it ends goes on to where it was going, or back to where
//! it was ([`attend`]). Another selection followed takes it from there, from the angle the
//! player looks from. The way back to the board waits for the piece to wake.
//!
//! **A move of the player's own is followed only where it puts a heralded badge on the board**
//! (what it does there is to be seen, and is more than the piece they clicked): the camera goes to
//! it, stays while it is seen ([`VISIT`]), and goes back to the board, from which they choose on.
//!
//! Nothing here names a game or reads a key of a view by name: what a battle, a track or a slab
//! is, is the look's, and what happened, the view's. Not at a table of only this client's seats,
//! not for any other move of its own (nor one made for it), not while an earlier position is shown, and
//! not in a run whose camera a script places (`--view`, `--center-on`). The player's hand on
//! the camera stops a glide where it is. A slab shown by following goes with the player's own
//! next move.
//!
//! [`aim`] has no Bevy in it.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::aim::StartAim;
use crate::appearance::{Appearances, BattleLook, SlatesLook, TrackLook};
use crate::board::Places;
use crate::camera::{Closest, Floor, Framed, Glide, OrbitCamera, Reach, Room, StartView};
use crate::net::api::{Played, Position};
use crate::net::{Paced, WatchStatus};
use crate::slates::{Asked, Pointed};
use crate::spread::Open;

pub struct FollowPlugin;

impl Plugin for FollowPlugin {
    fn build(&self, app: &mut App) {
        let kept = app
            .world()
            .get_resource::<Kept>()
            .copied()
            .unwrap_or_default();
        app.insert_resource(CameraFollows(kept.0.unwrap_or(true)))
            .init_resource::<WatchStatus>()
            .init_resource::<Room>()
            .init_resource::<Floor>()
            .init_resource::<Reach>()
            .init_resource::<Closest>()
            .init_resource::<StartView>()
            .init_resource::<StartAim>()
            .init_resource::<Framed>()
            .init_resource::<Glide>()
            .init_resource::<Asked>()
            .init_resource::<Pointed>()
            .init_resource::<Open>()
            .init_resource::<Attends>()
            .add_systems(
                Update,
                (follow, attend).chain().before(crate::camera::frame_board),
            );
    }
}

/// What `config.toml` keeps (`camera_follows`), put here by the network's plugin, which reads
/// it.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct Kept(pub Option<bool>);

/// Whether the camera follows what the other seats play: what *Game Options* changes.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CameraFollows(pub bool);

/// The row of *Game Options* that turns it on and off.
pub fn row(on: bool) -> &'static str {
    if on {
        "Camera Follows Opponents: On"
    } else {
        "Camera Follows Opponents: Off"
    }
}

/// How long the camera stays, at the least and at the most, once the player's turn has come,
/// before it goes back to the board: what the last seat did is seen first.
pub const HOME_LEAST: f32 = 0.3;
pub const HOME_MOST: f32 = 3.0;

/// How long the camera stays, at the least, where a move of the player's own put a heralded
/// badge: until the ice, say, has closed over the position, and a moment more.
pub const VISIT: f32 = crate::ice::CREEP + 0.4;

/// The way back to the board as the player's own turn comes.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Homeward {
    /// Whether it was the player's turn; not known of a table not seen before.
    mine: Option<bool>,
    /// How long the camera has yet to go back, once it is to.
    waited: Option<f32>,
    /// Where the camera stood, nothing carrying it.
    rests: Option<OrbitCamera>,
    /// Whether it is to go back from what a move of the player's own did, whoever's turn it is
    /// by then.
    visits: bool,
}

/// What [`Homeward`] goes by, in a frame.
#[derive(Debug, Clone, Copy)]
pub struct Sight {
    /// It is the player's own turn, and the game waits for them.
    pub mine: bool,
    /// Another seat's turn waits to be confirmed.
    pub unconfirmed: bool,
    /// What the table shows of the last move is not over.
    pub held: bool,
    /// Where the camera is, where nothing carries it.
    pub rests: Option<OrbitCamera>,
}

impl Homeward {
    /// The camera has been sent to what a move of the player's own did: it goes back once that
    /// has been seen (`VISIT`), and read.
    pub fn visit(&mut self) {
        self.waited = Some(HOME_LEAST - VISIT);
        self.rests = None;
        self.visits = true;
    }

    /// The camera has been sent on from there to what another seat did.
    pub fn called_on(&mut self) {
        if self.visits {
            self.visits = false;
            self.waited = None;
        }
    }

    /// `dt` seconds on: whether the camera goes back now.
    pub fn step(&mut self, dt: f32, sight: Sight) -> bool {
        let came = sight.mine && self.mine == Some(false);
        self.mine = Some(sight.mine);
        if !sight.mine {
            if !self.visits {
                self.waited = None;
            }
        } else if came && !self.visits {
            self.waited = Some(0.0);
            self.rests = None;
        }
        let Some(waited) = &mut self.waited else {
            return false;
        };
        let moved = self.rests.is_some() && sight.rests.is_some() && self.rests != sight.rests;
        self.rests = sight.rests;
        if moved {
            // The player's hand: the camera is theirs.
            self.waited = None;
            self.visits = false;
            return false;
        }
        if sight.unconfirmed {
            return false;
        }
        *waited += dt;
        let goes = *waited >= HOME_MOST || (*waited >= HOME_LEAST && !sight.held);
        if goes {
            self.waited = None;
            self.visits = false;
        }
        goes
    }

    /// Whether the camera is yet to go back.
    pub fn waits(&self) -> bool {
        self.waited.is_some()
    }
}

/// Where the camera goes for a selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aim {
    /// These positions of the board, by id.
    Areas(Vec<String>),
    /// The track.
    Track,
    /// A seat's slab, at one of its places where one is known.
    Slate { seat: u32, place: Option<usize> },
    /// Where it is.
    Stay,
    /// The board as it is framed.
    Board,
}

/// What of the game's look says where things are: its battle, its track and its slabs.
#[derive(Debug, Clone, Copy, Default)]
pub struct Looks<'a> {
    pub battle: Option<&'a BattleLook>,
    pub track: Option<&'a TrackLook>,
    pub slates: Option<&'a SlatesLook>,
}

/// Where the camera goes for `played`, shown as the position went from `before` to `after`:
/// see the module's list. `seats` are the game's seats; `on_board` says whether an id is a
/// position of the board drawn; `same_move` that the camera followed an earlier selection of
/// the move `played` is part of.
pub fn aim(
    (before, after): (&Position, &Position),
    played: &Played,
    seats: &[u32],
    looks: Looks,
    on_board: &dyn Fn(&str) -> bool,
    same_move: bool,
) -> Aim {
    let mut named: Vec<String> = Vec::new();
    let path = if played.path.is_empty() {
        std::slice::from_ref(&played.to)
    } else {
        played.path.as_slice()
    };
    for id in std::iter::once(&played.from)
        .chain(path)
        .chain(std::iter::once(&played.aim))
    {
        if !id.is_empty() && on_board(id) && !named.contains(id) {
            named.push(id.clone());
        }
    }
    if !named.is_empty() {
        return Aim::Areas(named);
    }
    if let Some(look) = looks.battle
        && let Some(now) = crate::battle::read(&after.ext, look)
        && on_board(&now.area)
    {
        let was_on = crate::battle::read(&before.ext, look).is_some_and(|b| !b.resolved);
        if !now.resolved || was_on {
            return Aim::Areas(vec![now.area]);
        }
    }
    let changed: Vec<String> = after
        .cells
        .keys()
        .chain(before.cells.keys())
        .filter(|id| {
            let pieces = |p: &Position| p.cells.get(*id).filter(|c| !c.is_empty()).cloned();
            pieces(before) != pieces(after)
        })
        .filter(|id| on_board(id))
        .fold(Vec::new(), |mut out, id| {
            if !out.contains(id) {
                out.push(id.clone());
            }
            out
        });
    if !changed.is_empty() {
        return Aim::Areas(changed);
    }
    if let Some(track) = looks.track {
        let at = |p: &Position| p.view_number(&track.view, &track.at);
        if at(after).is_some() && at(before) != at(after) {
            return Aim::Track;
        }
    }
    if let Some(slates) = looks.slates
        && let Some(found) = slate_of(before, after, played, seats, slates)
    {
        return found;
    }
    if same_move { Aim::Stay } else { Aim::Board }
}

/// The slab `played` has to do with: the place standing for its action, else one that changed
/// (see [`aim`]); the mover's own slab first.
fn slate_of(
    before: &Position,
    after: &Position,
    played: &Played,
    seats: &[u32],
    look: &SlatesLook,
) -> Option<Aim> {
    let mover = played.seat;
    let order: Vec<u32> = mover
        .into_iter()
        .chain(seats.iter().copied().filter(|s| Some(*s) != mover))
        .collect();
    if !played.action.is_empty() {
        for &seat in &order {
            for position in [after, before] {
                let found = position
                    .view_sockets(seat, &look.sockets)
                    .iter()
                    .position(|s| s.choices.contains(&played.action));
                if let Some(place) = found {
                    return Some(Aim::Slate {
                        seat,
                        place: Some(place),
                    });
                }
            }
        }
    }
    for &seat in &order {
        let was = before.view_sockets(seat, &look.sockets);
        let now = after.view_sockets(seat, &look.sockets);
        // What a place shows: its words, whether it is done, the tablet lying in it.
        let shows = |s: &crate::net::api::Socket| (s.words.clone(), s.done, s.tablet.clone());
        let found =
            (0..was.len().max(now.len())).find(|&i| was.get(i).map(shows) != now.get(i).map(shows));
        if let Some(place) = found {
            return Some(Aim::Slate {
                seat,
                place: Some(place).filter(|i| *i < now.len()),
            });
        }
    }
    None
}

/// The position last seen, to tell what a selection changed, and what was followed.
struct Seen {
    room: String,
    /// The selection the table was last told by, and the moves the position has.
    told: Option<u64>,
    moves: u64,
    position: Position,
    /// The move (its seat and impulse) the camera last followed somewhere of its own.
    followed: Option<(u32, u64)>,
}

/// Where things are on the table and in the window, to frame them.
#[derive(SystemParam)]
struct Where<'w, 's> {
    places: Places<'w, 's>,
    tracks: Query<'w, 's, &'static Children, With<crate::track::Track>>,
    spaces: Query<'w, 's, &'static GlobalTransform, With<crate::track::Space>>,
    room: Res<'w, Room>,
    floor: Res<'w, Floor>,
    windows: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    reach: Res<'w, Reach>,
    closest: Res<'w, Closest>,
}

/// The nearest the camera comes to a track, in metres: as near as it may come to anything, a
/// track is small, and the banners over the table's top would hide its far end.
const TRACK_LEAST: f32 = 0.3;

/// How wide round each place found the camera keeps in view, against the distance between
/// neighbouring positions (`aim.rs`'s, for a position).
const ROUND: f32 = 3.0;

impl Where<'_, '_> {
    /// Each of these points with how wide round it is to be seen: `round` times the distance
    /// between the nearest two of them, or `least`.
    fn spaced(points: Vec<Vec3>, least: f32, round: f32) -> Vec<(Vec3, f32)> {
        let mut step = f32::INFINITY;
        for (i, a) in points.iter().enumerate() {
            for b in &points[i + 1..] {
                step = step.min(a.distance(*b));
            }
        }
        let wide = if step.is_finite() { step } else { least }.max(least) * round;
        points.into_iter().map(|p| (p, wide)).collect()
    }

    /// The places of the table an aim is at, each with how wide round it is seen. None where
    /// none is on the table, and for anything but positions and the track.
    fn found(&self, aim: &Aim) -> Option<Vec<(Vec3, f32)>> {
        let found: Vec<(Vec3, f32)> = match aim {
            Aim::Areas(ids) => ids
                .iter()
                .filter_map(|id| self.places.position(id))
                .map(|(at, pitch)| (at, pitch * ROUND))
                .collect(),
            Aim::Track => {
                let points = self
                    .tracks
                    .iter()
                    .flat_map(|children| children.iter())
                    .filter_map(|c| self.spaces.get(c).ok())
                    .map(GlobalTransform::translation)
                    .collect();
                Self::spaced(points, 0.01, 2.0)
            }
            Aim::Slate { .. } | Aim::Stay | Aim::Board => return None,
        };
        (!found.is_empty()).then_some(found)
    }
}

/// Where the camera goes for an aim at places of the table: framing them from the angle it
/// looks from now (`aim.rs`'s framing).
fn framing(found: &[(Vec3, f32)], now: OrbitCamera, closest: f32, reach: f32) -> OrbitCamera {
    crate::aim::framing(found, Some((now.yaw, now.pitch, 0.0)), closest, reach)
}

/// A seat's slab shown large over the window by following, and what it takes away.
#[derive(SystemParam)]
struct Showing<'w, 's> {
    /// Whose slab following shows, while it does.
    by_follow: Local<'s, Option<u32>>,
    asked: ResMut<'w, Asked>,
    pointed: ResMut<'w, Pointed>,
    open: Res<'w, Open>,
}

impl Showing<'_, '_> {
    /// Shows `seat`'s slab large, `place` lit, unless something else is spread over the window:
    /// whether it is.
    fn show(&mut self, seat: u32, place: Option<usize>) -> bool {
        let ours = self.by_follow.is_some() && self.asked.0 == *self.by_follow;
        if self.open.shown() && !ours {
            return false;
        }
        self.asked.set_if_neq(Asked(Some(seat)));
        self.pointed.set_if_neq(Pointed(place.map(|i| (seat, i))));
        *self.by_follow = Some(seat);
        true
    }

    /// Takes away the slab following showed, if it still shows.
    fn end(&mut self) {
        if let Some(seat) = self.by_follow.take()
            && self.asked.0 == Some(seat)
        {
            self.asked.set_if_neq(Asked(None));
            self.pointed.set_if_neq(Pointed(None));
        }
    }

    /// Forgets the slab following showed once something else took it away (a click).
    fn forget_if_gone(&mut self) {
        if self.by_follow.is_some() && self.asked.0 != *self.by_follow {
            *self.by_follow = None;
        }
    }
}

/// How long after a scene begins the camera is still taken to it.
const BEGINS: f32 = 0.3;

/// A scene the camera has been taken to (a piece rising out of a sea), and where it is from.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
struct Attends(Option<Attended>);

#[derive(Debug, Clone, Copy, PartialEq)]
struct Attended {
    scene: Entity,
    /// Where it was taken, and where it goes after: where it was, or was going, and whether that
    /// is the board as it is framed.
    to: OrbitCamera,
    back: OrbitCamera,
    home: bool,
}

/// Takes the camera to a piece rising out of a sea as it begins, and back as the scene ends. The
/// player's hand on the camera meanwhile leaves it where they put it.
fn attend(
    on: Res<CameraFollows>,
    (start, aimed, framed): (Res<StartView>, Res<StartAim>, Res<Framed>),
    (mut attends, mut glide): (ResMut<Attends>, ResMut<Glide>),
    scenes: Query<(Entity, &crate::sea::Rising, &GlobalTransform)>,
    cameras: Query<&OrbitCamera>,
) {
    if let Some(at) = attends.0 {
        let ours = glide.to == Some(at.to)
            || (glide.to.is_none() && cameras.iter().next().is_some_and(|c| *c == at.to));
        if !ours {
            // Another selection followed, the board, or the player's hand.
            attends.0 = None;
        } else if !scenes.get(at.scene).is_ok_and(|(_, s, _)| s.plays()) {
            if at.home {
                glide.home(at.back);
            } else {
                glide.to(at.back);
            }
            attends.0 = None;
        }
        return;
    }
    if !on.0 || start.0.is_some() || !aimed.targets.is_empty() {
        return;
    }
    let Some((scene, rising, foot)) = scenes.iter().find(|(_, s, _)| s.secs < BEGINS) else {
        return;
    };
    let (back, home) = match (glide.to, cameras.iter().next()) {
        (Some(to), _) => (to, glide.home),
        (None, Some(now)) => (*now, framed.at == Some(*now)),
        (None, None) => return,
    };
    let to = rising.seen_from(foot.translation(), back.yaw);
    glide.to(to);
    attends.0 = Some(Attended {
        scene,
        to,
        back,
        home,
    });
}

/// As each selection of another seat is shown, sends the camera where it happened.
#[expect(
    clippy::too_many_arguments,
    reason = "a system takes what it reads as parameters"
)]
fn follow(
    on: Res<CameraFollows>,
    watch: Res<WatchStatus>,
    appearances: Res<Appearances>,
    (start, aimed): (Res<StartView>, Res<StartAim>),
    framed: Res<Framed>,
    places: Where,
    (mut glide, mut showing): (ResMut<Glide>, Showing),
    (mut seen, mut homeward): (Local<Option<Seen>>, Local<Homeward>),
    (time, paced, waits): (Res<Time>, Option<Res<Paced>>, crate::moment::Waits),
    cameras: Query<&OrbitCamera>,
    (attends, scenes): (Res<Attends>, Query<&crate::sea::Rising>),
) {
    showing.forget_if_gone();
    let Some(table) = watch.table.as_ref() else {
        showing.end();
        *seen = None;
        *homeward = Homeward::default();
        return;
    };
    let scripted = start.0.is_some() || !aimed.targets.is_empty();
    // While an earlier position is shown, nothing is played on the table: the position the
    // game goes on from is the one seen before.
    if table.again.is_some() {
        return;
    }
    if seen.as_ref().is_some_and(|s| s.room != table.room_code) {
        *homeward = Homeward::default();
    }
    let banner = appearances
        .for_game(&table.info.id)
        .and_then(|l| l.banner.as_ref());
    let one_seat = table.game.seats.iter().filter(|s| s.yours).count() == 1;
    let own_turn = one_seat
        && crate::banners::turn_of(table, banner)
            .is_some_and(|t| table.yours().is_some_and(|s| s.seat == t.seat));
    let goes_home = homeward.step(
        time.delta_secs(),
        Sight {
            mine: table.to_play() && own_turn,
            // Nor before what rises has woken.
            unconfirmed: paced.as_ref().is_some_and(|p| !p.confirmed())
                || scenes.iter().any(crate::sea::Rising::sleeps),
            // A battle that asks the player something is what they are asked about.
            held: paced.as_ref().is_some_and(|p| p.held()) || waits.now().banners_wait(),
            rests: cameras
                .iter()
                .next()
                .copied()
                .filter(|_| glide.to.is_none()),
        },
    );
    if goes_home
        && on.0
        && !scripted
        && let Some(orbit) = framed.framing(
            &start,
            (*places.room, *places.floor),
            places.windows.single().ok().map(Window::size),
        )
    {
        glide.home(orbit);
    }
    // The player is to choose: what was shown of the others' is in the way.
    if table.to_play() && !homeward.waits() {
        showing.end();
    }
    let told = table.played.as_ref().map(|(seq, _)| *seq);
    let moves = table.state.move_seq;
    let previous = seen.take().filter(|s| s.room == table.room_code);
    let unchanged = previous
        .as_ref()
        .is_some_and(|s| s.told == told && s.moves == moves);
    if unchanged {
        *seen = previous;
        return;
    }
    let mut followed = previous.as_ref().and_then(|s| s.followed);
    let new_selection = told.is_some() && previous.as_ref().is_some_and(|s| s.told != told);
    if let (true, Some(before), Some((_, played))) =
        (new_selection, previous.as_ref(), table.played.as_ref())
    {
        let mine: Vec<u32> = table
            .game
            .seats
            .iter()
            .filter(|s| s.yours)
            .map(|s| s.seat)
            .collect();
        let others = played.seat.is_some_and(|s| !mine.contains(&s));
        let all_mine = !table.game.seats.is_empty() && table.game.seats.iter().all(|s| s.yours);
        let look = appearances.for_game(&table.info.id);
        let on_board = |id: &str| places.places.position(id).is_some();
        // What the look heralds is seen whoever played it.
        let mut heralded = crate::badges::come(
            &before.position.badges(),
            &table.state.state.badges(),
            |key| look.is_some_and(|l| l.badges.get(key).is_some_and(|b| b.heralded)),
        );
        heralded.retain(|id| on_board(id));
        if !others || all_mine {
            showing.end();
            followed = None;
            if on.0
                && !scripted
                && !heralded.is_empty()
                && let Some(found) = places.found(&Aim::Areas(heralded))
            {
                let now = cameras.iter().next().copied().unwrap_or_default();
                glide.to(framing(&found, now, places.closest.0, places.reach.0));
                homeward.visit();
            }
        } else if on.0 && !scripted {
            homeward.called_on();
            let looks = Looks {
                battle: look.and_then(|l| l.battle.as_ref()),
                track: look.and_then(|l| l.track.as_ref()),
                slates: look.and_then(|l| l.slates.as_ref()),
            };
            let seats: Vec<u32> = table.game.seats.iter().map(|s| s.seat).collect();
            let this_move = played.seat.map(|s| (s, played.impulse));
            let aim = if heralded.is_empty() {
                aim(
                    (&before.position, &table.state.state),
                    played,
                    &seats,
                    looks,
                    &on_board,
                    followed.is_some() && followed == this_move,
                )
            } else {
                Aim::Areas(heralded)
            };
            debug!(
                "seat {:?}'s {:?} ({}): followed to {aim:?}",
                played.seat, played.action, played.impulse
            );
            let mut now = cameras.iter().next().copied().unwrap_or_default();
            if let Some(at) = attends.0 {
                // From the player's own angle, not the one a scene is seen from.
                (now.yaw, now.pitch) = (at.back.yaw, at.back.pitch);
            }
            let window = places.windows.single().ok().map(Window::size);
            if !matches!(aim, Aim::Stay | Aim::Slate { .. }) {
                showing.end();
            }
            match aim {
                Aim::Stay => {}
                Aim::Slate { seat, place } => {
                    // Shown large, the camera staying where it is.
                    if showing.show(seat, place) {
                        followed = this_move;
                    }
                }
                Aim::Board => {
                    if let Some(orbit) =
                        framed.framing(&start, (*places.room, *places.floor), window)
                    {
                        glide.home(orbit);
                    }
                    followed = None;
                }
                aim => {
                    if let Some(found) = places.found(&aim) {
                        // A track is small: seen from a little further, with the table round it.
                        let least = if aim == Aim::Track { TRACK_LEAST } else { 0.0 };
                        let closest = places.closest.0.max(least);
                        glide.to(framing(&found, now, closest, places.reach.0));
                        followed = this_move;
                    }
                }
            }
        }
    }
    *seen = Some(Seen {
        room: table.room_code.clone(),
        told,
        moves,
        position: table.state.state.clone(),
        followed,
    });
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn position(value: serde_json::Value) -> Position {
        serde_json::from_value(value).unwrap()
    }

    fn played(seat: u32, action: &str, from: &str, to: &str) -> Played {
        Played {
            action: action.into(),
            from: from.into(),
            to: to.into(),
            seat: Some(seat),
            impulse: 7,
            ..Default::default()
        }
    }

    const BOARD: [&str; 4] = ["north", "south", "east", "west"];

    fn on_board(id: &str) -> bool {
        BOARD.contains(&id)
    }

    fn slates() -> SlatesLook {
        SlatesLook {
            sockets: "sockets".into(),
            ..Default::default()
        }
    }

    fn track() -> TrackLook {
        TrackLook {
            view: "count".into(),
            spaces: "steps".into(),
            at: "marker".into(),
            ..Default::default()
        }
    }

    fn battle() -> BattleLook {
        BattleLook {
            view: "fight".into(),
            ..Default::default()
        }
    }

    fn looks<'a>(s: &'a SlatesLook, t: &'a TrackLook, b: &'a BattleLook) -> Looks<'a> {
        Looks {
            battle: Some(b),
            track: Some(t),
            slates: Some(s),
        }
    }

    /// A position with these pieces, the track's marker here, the slabs' places, and a fight.
    fn at(
        cells: serde_json::Value,
        marker: i64,
        sockets: serde_json::Value,
        fight: serde_json::Value,
    ) -> Position {
        position(json!({
            "cells": cells,
            "ext": { "view": {
                "count": { "marker": marker, "steps": [5, 6, 7] },
                "seats": sockets,
                "fight": fight,
            } },
        }))
    }

    fn sockets(tablet: Option<&str>) -> serde_json::Value {
        let tablet = tablet.map_or(
            json!(null),
            |t| json!({ "title": t, "words": "Does a thing." }),
        );
        json!({
            "1": { "sockets": [{ "words": "Do it" }, { "words": "Do more" }] },
            "2": { "sockets": [
                { "words": "Gain it", "done": true },
                { "words": "Gain more", "tablet": tablet, "choices": ["shout", "shout-at-1"] },
            ] },
        })
    }

    fn quiet() -> Position {
        at(
            json!({ "north": [{ "piece": "pawn", "color": "red" }] }),
            0,
            sockets(None),
            json!(null),
        )
    }

    /// What a test asks of [`Showing`], one step at a time.
    #[derive(Resource, Clone, Copy)]
    enum Step {
        Show(u32, Option<usize>),
        End,
        Nothing,
    }

    fn step(step: Res<Step>, mut showing: Showing) {
        showing.forget_if_gone();
        match *step {
            Step::Show(seat, place) => {
                showing.show(seat, place);
            }
            Step::End => showing.end(),
            Step::Nothing => {}
        }
    }

    fn showing_app() -> (App, bevy::ecs::system::SystemId) {
        let mut app = App::new();
        app.init_resource::<Asked>()
            .init_resource::<Pointed>()
            .init_resource::<Open>()
            .insert_resource(Step::Nothing);
        let id = app.register_system(step);
        (app, id)
    }

    fn run(app: &mut App, id: bevy::ecs::system::SystemId, what: Step) {
        app.insert_resource(what);
        app.world_mut().run_system(id).unwrap();
    }

    fn shown(app: &App) -> (Option<u32>, Option<(u32, usize)>) {
        (
            app.world().resource::<Asked>().0,
            app.world().resource::<Pointed>().0,
        )
    }

    /// A storm `secs` in, by a camera that stands where the board is framed, or not.
    fn stormy_app(follows: bool, framed: bool) -> (App, Entity, OrbitCamera) {
        let mut app = App::new();
        let stands = OrbitCamera {
            yaw: 0.4,
            ..default()
        };
        app.insert_resource(CameraFollows(follows))
            .init_resource::<StartView>()
            .init_resource::<StartAim>()
            .insert_resource(Framed {
                board: None,
                at: framed.then_some(stands),
            })
            .init_resource::<Glide>()
            .init_resource::<Attends>()
            .add_systems(Update, attend);
        app.world_mut().spawn(stands);
        let storm = app
            .world_mut()
            .spawn((
                crate::sea::Rising::new(
                    "a1".into(),
                    0.02,
                    0.07,
                    crate::sea::Element::Sea(Default::default()),
                    2,
                ),
                GlobalTransform::from_xyz(0.2, 0.0, 0.1),
            ))
            .id();
        app.update();
        (app, storm, stands)
    }

    fn glide_of(app: &App) -> Glide {
        *app.world().resource::<Glide>()
    }

    /// Carries the camera to where it is going, as `camera::glide` does in the end.
    fn arrive(app: &mut App) {
        let to = app.world_mut().resource_mut::<Glide>().to.take().unwrap();
        let mut q = app.world_mut().query::<&mut OrbitCamera>();
        *q.single_mut(app.world_mut()).unwrap() = to;
    }

    fn storm_at(app: &mut App, storm: Entity, secs: f32) {
        app.world_mut()
            .get_mut::<crate::sea::Rising>(storm)
            .unwrap()
            .secs = secs;
        app.update();
    }

    #[test]
    fn the_camera_goes_to_a_piece_rising_out_of_a_sea_and_back_as_it_ends() {
        for framed in [true, false] {
            let (mut app, storm, stands) = stormy_app(true, framed);
            let to = glide_of(&app).to.expect("it goes to it");
            assert_eq!(to.yaw, stands.yaw, "from the player's side");
            assert!(to.pitch < stands.pitch && to.radius < stands.radius);
            assert!(to.focus.xz().distance(Vec2::new(0.2, 0.1)) < 1e-5);
            arrive(&mut app);
            storm_at(&mut app, storm, crate::sea::WAKES);
            assert_eq!(
                glide_of(&app).to,
                None,
                "it stays while there is much to see"
            );
            storm_at(&mut app, storm, crate::sea::LENGTH - 0.5);
            assert_eq!(
                glide_of(&app),
                Glide {
                    to: Some(stands),
                    home: framed
                }
            );
        }
    }

    #[test]
    fn a_camera_the_player_moves_or_keeps_to_themselves_is_not_taken_to_a_sea() {
        let (app, ..) = stormy_app(false, true);
        assert_eq!(glide_of(&app), Glide::default(), "it follows nothing");

        // Moved while the storm is on, it is left where it was put.
        let (mut app, storm, _) = stormy_app(true, true);
        arrive(&mut app);
        let mut q = app.world_mut().query::<&mut OrbitCamera>();
        q.single_mut(app.world_mut()).unwrap().yaw += 0.3;
        storm_at(&mut app, storm, crate::sea::WAKES);
        storm_at(&mut app, storm, crate::sea::LENGTH - 0.5);
        assert_eq!(glide_of(&app), Glide::default());
    }

    #[test]
    fn a_slab_followed_is_shown_large_and_goes_by_itself() {
        let (mut app, id) = showing_app();
        run(&mut app, id, Step::Show(2, Some(3)));
        assert_eq!(
            shown(&app),
            (Some(2), Some((2, 3))),
            "the place it had to do with lit"
        );
        // Shown by the slates as a slab looked at: over the window, any click ends it.
        app.world_mut().resource_mut::<Open>().0 = Some(crate::spread::Spread {
            who: crate::slates::LOOKED,
            title: "Two".into(),
            items: vec![Default::default()],
            paint: Color::WHITE,
            leave: None,
            any_click_ends: true,
            tray: false,
        });
        run(&mut app, id, Step::Show(3, None));
        assert_eq!(shown(&app), (Some(3), None), "another's, in its place");
        run(&mut app, id, Step::End);
        assert_eq!(
            shown(&app),
            (None, None),
            "gone as the next is followed elsewhere"
        );
    }

    #[test]
    fn a_slab_followed_covers_nothing_else_and_leaves_the_players_own_alone() {
        let (mut app, id) = showing_app();
        // The player looks at a slab of their own choosing.
        app.world_mut().resource_mut::<Asked>().0 = Some(1);
        app.world_mut().resource_mut::<Open>().0 = Some(crate::spread::Spread {
            who: crate::slates::LOOKED,
            title: "One".into(),
            items: vec![Default::default()],
            paint: Color::WHITE,
            leave: None,
            any_click_ends: true,
            tray: false,
        });
        run(&mut app, id, Step::Show(2, Some(0)));
        assert_eq!(shown(&app), (Some(1), None), "not covered");
        run(&mut app, id, Step::End);
        assert_eq!(shown(&app), (Some(1), None), "not following's to take away");

        // One following showed, closed by a click: forgotten, so a slab looked at later stays.
        let (mut app, id) = showing_app();
        run(&mut app, id, Step::Show(2, None));
        app.world_mut().resource_mut::<Asked>().0 = None;
        run(&mut app, id, Step::Nothing);
        app.world_mut().resource_mut::<Asked>().0 = Some(3);
        run(&mut app, id, Step::End);
        assert_eq!(shown(&app).0, Some(3));
    }

    #[test]
    fn a_selection_is_followed_to_the_positions_it_names_on_the_board() {
        let (s, t, b) = (slates(), track(), battle());
        let before = quiet();
        let mut after = before.clone();
        after.cells.clear();
        let moved = played(2, "go", "north", "south");
        assert_eq!(
            aim(
                (&before, &after),
                &moved,
                &[1, 2],
                looks(&s, &t, &b),
                &on_board,
                false
            ),
            Aim::Areas(vec!["north".into(), "south".into()]),
        );
        // A jump's path stands for where to, and what is not on the board is left out.
        let jumped = Played {
            path: vec!["east".into(), "west".into()],
            aim: "nowhere".into(),
            ..played(2, "go", "north", "south")
        };
        assert_eq!(
            aim(
                (&before, &after),
                &jumped,
                &[1, 2],
                looks(&s, &t, &b),
                &on_board,
                false
            ),
            Aim::Areas(vec!["north".into(), "east".into(), "west".into()]),
        );
    }

    #[test]
    fn a_battle_under_way_or_just_ended_keeps_its_position_in_sight() {
        let (s, t, b) = (slates(), track(), battle());
        let fight = |resolved: bool| {
            json!({ "area": "east", "part": "dice", "resolved": resolved,
                    "sides": [{ "seat": 1 }, { "seat": 2 }] })
        };
        let before = quiet();
        let during = at(
            json!({ "north": [{ "piece": "pawn", "color": "red" }] }),
            0,
            sockets(None),
            fight(false),
        );
        let assigned = played(2, "assign", "", "");
        let all = looks(&s, &t, &b);
        assert_eq!(
            aim(
                (&before, &during),
                &assigned,
                &[1, 2],
                all,
                &on_board,
                false
            ),
            Aim::Areas(vec!["east".into()]),
        );
        let over = at(
            json!({ "north": [{ "piece": "pawn", "color": "red" }] }),
            0,
            sockets(None),
            fight(true),
        );
        assert_eq!(
            aim((&during, &over), &assigned, &[1, 2], all, &on_board, false),
            Aim::Areas(vec!["east".into()]),
            "the selection that ended it",
        );
        assert_eq!(
            aim((&over, &over), &assigned, &[1, 2], all, &on_board, false),
            Aim::Board,
            "a battle over before it is no longer where things happen",
        );
    }

    #[test]
    fn positions_whose_pieces_changed_are_followed_where_the_selection_names_none() {
        let (s, t, b) = (slates(), track(), battle());
        let before = quiet();
        let after = at(
            json!({ "north": [{ "piece": "pawn", "color": "red" }],
                    "west": [{ "piece": "pawn", "color": "blue" }] }),
            0,
            sockets(None),
            json!(null),
        );
        assert_eq!(
            aim(
                (&before, &after),
                &played(2, "call", "", ""),
                &[1, 2],
                looks(&s, &t, &b),
                &on_board,
                false
            ),
            Aim::Areas(vec!["west".into()]),
        );
    }

    #[test]
    fn the_track_is_followed_where_its_marker_moved() {
        let (s, t, b) = (slates(), track(), battle());
        let before = quiet();
        let mut after = before.clone();
        after.ext["view"]["count"]["marker"] = json!(1);
        // A place of a slab changing beside it (a requirement met) does not take it elsewhere.
        after.ext["view"]["seats"]["1"]["sockets"][0]["done"] = json!(true);
        assert_eq!(
            aim(
                (&before, &after),
                &played(2, "rite", "", ""),
                &[1, 2],
                looks(&s, &t, &b),
                &on_board,
                false
            ),
            Aim::Track,
        );
        // Without a track in the look, the slab.
        let no_track = Looks {
            track: None,
            ..looks(&s, &t, &b)
        };
        assert_eq!(
            aim(
                (&before, &after),
                &played(2, "rite", "", ""),
                &[1, 2],
                no_track,
                &on_board,
                false
            ),
            Aim::Slate {
                seat: 1,
                place: Some(0)
            },
        );
    }

    #[test]
    fn a_slab_is_followed_to_the_place_its_action_stands_for_or_that_changed() {
        let (s, t, b) = (slates(), track(), battle());
        let all = looks(&s, &t, &b);
        let before = quiet();
        // An ability of a tablet used: its place, though nothing it shows changed.
        assert_eq!(
            aim(
                (&before, &before),
                &played(2, "shout-at-1", "", ""),
                &[1, 2],
                all,
                &on_board,
                false
            ),
            Aim::Slate {
                seat: 2,
                place: Some(1)
            },
        );
        // A tablet gained: the place it lies in, of whoever's slab it is.
        let after = at(
            json!({ "north": [{ "piece": "pawn", "color": "red" }] }),
            0,
            sockets(Some("Loud")),
            json!(null),
        );
        assert_eq!(
            aim(
                (&before, &after),
                &played(1, "book", "", ""),
                &[1, 2],
                all,
                &on_board,
                false
            ),
            Aim::Slate {
                seat: 2,
                place: Some(1)
            },
        );
    }

    #[test]
    fn a_selection_with_nowhere_of_its_own_stays_in_its_move_and_else_sees_the_whole_board() {
        let (s, t, b) = (slates(), track(), battle());
        let all = looks(&s, &t, &b);
        let before = quiet();
        let done = played(2, "done", "", "");
        assert_eq!(
            aim((&before, &before), &done, &[1, 2], all, &on_board, true),
            Aim::Stay,
        );
        assert_eq!(
            aim((&before, &before), &done, &[1, 2], all, &on_board, false),
            Aim::Board,
        );
        // A look with none of them: the board.
        assert_eq!(
            aim(
                (&before, &before),
                &done,
                &[1, 2],
                Looks::default(),
                &on_board,
                false
            ),
            Aim::Board,
        );
    }

    /// The camera goes back as the player's own turn comes, once: when the last move has been
    /// seen, not when the table is opened on their turn, nor while a turn is to be confirmed.
    #[test]
    fn the_camera_goes_back_to_the_board_as_the_players_turn_comes() {
        let theirs = Sight {
            mine: false,
            unconfirmed: false,
            held: false,
            rests: None,
        };
        let mine = Sight {
            mine: true,
            ..theirs
        };
        let mut h = Homeward::default();
        assert!(!h.step(9.0, mine) && !h.waits(), "opened on their turn");
        assert!(!h.step(9.0, theirs));
        assert!(!h.step(0.1, mine) && h.waits(), "seen first");
        assert!(h.step(0.3, mine));
        assert!(!h.step(9.0, mine) && !h.waits(), "once a turn");
        // While what the table shows of the last move is not over, but not for ever.
        h.step(0.1, theirs);
        let held = Sight { held: true, ..mine };
        assert!(!h.step(1.0, held));
        assert!(h.step(HOME_MOST, held));
        // Until the turn before is confirmed, however long.
        h.step(0.1, theirs);
        let unconfirmed = Sight {
            unconfirmed: true,
            ..mine
        };
        assert!(!h.step(60.0, unconfirmed) && h.waits());
        assert!(h.step(0.3, mine));
    }

    /// Sent to what the player's own move did, the camera stays until that has been seen and
    /// read, and goes back whoever's turn it is by then; not once it was sent on elsewhere.
    #[test]
    fn the_camera_goes_back_from_what_the_players_own_move_did_once_it_is_seen() {
        let sight = |mine: bool, held: bool| Sight {
            mine,
            unconfirmed: false,
            held,
            rests: None,
        };
        let mut h = Homeward::default();
        assert!(!h.step(0.1, sight(true, false)));
        h.visit();
        assert!(!h.step(VISIT - 0.1, sight(true, false)) && h.waits());
        assert!(!h.step(0.2, sight(true, true)), "still read");
        assert!(h.step(0.1, sight(true, false)) && !h.waits());
        // The turn passes on meanwhile, and comes back: it goes when it was to go.
        h.visit();
        assert!(!h.step(1.0, sight(false, false)) && h.waits());
        assert!(!h.step(1.0, sight(true, false)) && h.waits());
        assert!(h.step(VISIT - 1.9, sight(true, false)));
        // Another seat's move is followed instead.
        h.visit();
        h.called_on();
        assert!(!h.waits());
        assert!(!h.step(9.0, sight(false, false)));
        // Which takes nothing from the way back as the player's turn comes.
        assert!(!h.step(0.1, sight(true, true)));
        h.called_on();
        assert!(h.waits());
    }

    #[test]
    fn the_players_hand_on_the_camera_keeps_it_from_going_back() {
        let at = |yaw: f32| Sight {
            mine: true,
            unconfirmed: false,
            held: true,
            rests: Some(OrbitCamera {
                yaw,
                ..OrbitCamera::default()
            }),
        };
        let mut h = Homeward::default();
        h.step(
            0.1,
            Sight {
                mine: false,
                ..at(0.0)
            },
        );
        assert!(!h.step(0.1, at(0.0)) && h.waits());
        assert!(!h.step(0.1, at(0.2)) && !h.waits(), "turned by hand");
        assert!(!h.step(9.0, at(0.2)));
    }
}
