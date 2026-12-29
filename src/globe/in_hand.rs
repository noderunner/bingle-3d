//! A globe over the board in the hands of a player in a headset: carried where they would have it, turned as the
//! hand is, and drawn larger or smaller between two.
//!
//! - **A grip closed on it takes it** (`grasp::Handhold`, [`Kind::Ball`]), by either hand: from beside it, where it
//!   stays as it is in the hand; or from afar as a figure is had, by pointing at it, holding the grip and yanking:
//!   then it comes to the hand. What stands on it comes with it.
//! - **It goes with the hand as a thing held does**, and is turned with it ([`Rests`]). Let go of, it stays there, but
//!   near where the look hangs it, where it goes back to its own place ([`Place::kept`]).
//! - **Two hands that have it** draw it larger, apart, or smaller, together, and carry and turn it between them
//!   ([`Between`]).
//! - A grip tapped twice, the hand pointing at it, sends it back to its own place and size ([`SentBack`]).
//! - Where it is and how large is kept in `config.toml` as it is let go of (`vr_globe`), and is so for a headset
//!   alone: in a window it hangs where the look has it.
//! - While something is to be looked at there (a scene, dice) no hand takes it.
//!
//! [`Place`], [`Rests`] and [`Between`] have no Bevy systems in them.

use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::transform::helper::TransformHelper;

use super::{Hangs, Hold, Hung, Shows};
use crate::board::BOARD_HEIGHT;
use crate::grasp::{self, GraspHand, Handhold, Kind};
use crate::map_zoom::{MapDrawn, MapZoom};
use crate::net::{Net, Request};
use crate::ray_pointer::Pulse;
use crate::slates::ByHand;
use crate::sounds::Cue;

/// How large the ball may be drawn, against its own size.
const SIZES: [f32; 2] = [1.0, 3.0];
/// How much room there is at the least between its ground and the board's top, for what stands on either; and how
/// far from the middle of the board's top it may be put (to the side, up, and towards the player or away).
const CLEAR: f32 = crate::appearance::GLOBE_CLEAR;
const REACH: Vec3 = Vec3::new(1.2, 1.2, 1.0);
/// From how near its own place it goes back there, let go of, and how near its own size is that, in the player's own
/// metres and against it.
const SNAPS: (f32, f32) = (0.06, 0.12);
/// How far ahead of the hand one had from afar comes to it, its ground from the palm, in the player's own metres.
const AHEAD: f32 = 0.02;
/// From how far off the hand's own reach it is had from afar, in the same.
const AFAR: f32 = 0.12;
/// How long it takes to the hand: at the least, how much longer for each of those metres, and at the most.
const TAKES: [f32; 3] = [0.14, 0.3, 0.5];
/// How near one another two hands that take it are at the least taken to be, in the same: the nearer, the more a
/// little way does.
const APART: f32 = 0.08;
/// How strongly and how long it is felt as it is as large or as small as it may be.
const FELT_END: (f32, f32) = (0.5, 0.03);

/// Where the player has the globe: its middle from the middle of the board's top, in the board's metres, and how
/// large it is, against its own size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub at: Vec3,
    pub size: f32,
}

impl Place {
    /// As the config keeps it; none where that is no place.
    fn read(kept: [f32; 4]) -> Option<Place> {
        let [x, y, z, size] = kept;
        kept.iter().all(|n| n.is_finite()).then_some(Place {
            at: Vec3::new(x, y, z),
            size,
        })
    }

    fn written(self) -> [f32; 4] {
        // To a tenth of a millimetre: nobody puts it nearer.
        let round = |n: f32| (n * 1e4).round() / 1e4;
        let Vec3 { x, y, z } = self.at;
        [x, y, z, self.size].map(round)
    }

    /// The nearest a globe of this radius may be to that, and may be as large as.
    fn within(self, radius: f32) -> Place {
        let size = self.size.clamp(SIZES[0], SIZES[1]);
        let low = radius * size + CLEAR;
        let (least, most) = (Vec3::new(-REACH.x, low, -REACH.z), REACH.with_y(REACH.y));
        Place {
            at: self.at.clamp(least, most.max(least)),
            size,
        }
    }

    /// Let go of there, by a player whose metre is `real` of the board's: what is to be kept of it, which is nothing
    /// for one that goes back to where the look has it.
    fn kept(self, hung: &Hung, real: f32) -> Option<Place> {
        let own = (self.size - 1.0).abs() < SNAPS.1;
        let size = if own { 1.0 } else { self.size };
        let home = Place {
            at: from_board(hung.middle),
            size,
        }
        .within(hung.radius);
        let near = self.at.distance(home.at) < SNAPS.0 * real;
        match (near, own) {
            (true, true) => None,
            (true, false) => Some(home),
            (false, _) => Some(Place { size, ..self }),
        }
    }
}

fn from_board(at: Vec3) -> Vec3 {
    at - Vec3::Y * BOARD_HEIGHT
}

/// What `config.toml` keeps (`vr_globe`), put here by the network's plugin, which reads it.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Kept(pub Option<[f32; 4]>);

/// Where the player has the globe, if not where the look has it; and whether that is so now: in a headset.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Placed {
    pub place: Option<Place>,
    pub there: bool,
}

impl Placed {
    /// How it is to hang by that.
    pub fn of(&self, hung: &Hung) -> Hangs {
        let place = self.place.filter(|_| self.there);
        place.map_or(hung.hangs(), |place| {
            let place = place.within(hung.radius);
            Hangs {
                middle: place.at + Vec3::Y * BOARD_HEIGHT,
                turned: Quat::IDENTITY,
                size: place.size,
            }
        })
    }
}

/// The player sends the globe back to its own place and size.
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub struct SentBack;

pub(super) struct InHandPlugin;

impl Plugin for InHandPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Placed>()
            .init_resource::<ByHand>()
            .add_message::<SentBack>()
            .add_message::<Pulse>()
            .add_message::<Cue>()
            .add_systems(Startup, take_kept)
            .add_systems(
                Update,
                (
                    (by_hand, send_back).before(super::turn),
                    offer.after(grasp::Gripped),
                ),
            )
            .add_systems(
                PostUpdate,
                carry
                    .in_set(MapDrawn)
                    .after(crate::map_zoom::fit)
                    .before(super::hang),
            );
    }
}

fn take_kept(kept: Option<Res<Kept>>, mut placed: ResMut<Placed>) {
    if let Some(place) = kept.and_then(|k| k.0).and_then(Place::read) {
        placed.place = Some(place);
    }
}

/// It is where the player has it in a headset, and where what a headset has is looked at in the window.
fn by_hand(by_hand: Res<ByHand>, mut placed: ResMut<Placed>) {
    if placed.there != by_hand.0 {
        placed.there = by_hand.0;
    }
}

fn send_back(mut sent: MessageReader<SentBack>, mut placed: ResMut<Placed>, net: Option<Res<Net>>) {
    if sent.read().count() > 0 {
        placed.place = None;
        remember(None, net.as_deref());
    }
}

fn remember(place: Option<Place>, net: Option<&Net>) {
    if let Some(net) = net {
        net.send(Request::RememberGlobe(place.map(Place::written)));
    }
}

/// Says whether a hand may take it: while there is one, and nothing to be looked at there.
fn offer(
    by_hand: Res<ByHand>,
    zoom: Option<Res<MapZoom>>,
    shows: Shows,
    mut handholds: Query<&mut Handhold>,
) {
    let globe = zoom.as_ref().and_then(|z| z.globe());
    let there = by_hand.0 && globe.is_some_and(|g| !shows.on(g.hung));
    for mut handhold in &mut handholds {
        if matches!(handhold.kind, Kind::Ball(_)) && handhold.there != there {
            handhold.there = there;
        }
    }
}

/// A ball at rest in one hand: how it lies in that, in the player's own metres from the controller, and how much of
/// the way there it has come.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rests {
    from: Transform,
    to: Transform,
    since: f32,
    lasts: f32,
}

impl Rests {
    /// Taken as it hangs by a hand at `hand` whose palm is `palm` from its controller, to stay as it is there or,
    /// had from afar, to come to it.
    fn new(hand: Transform, palm: Vec3, now: Hangs, radius: f32) -> Rests {
        let real = hand.scale.x;
        let back = hand.rotation.inverse();
        let from = Transform {
            translation: back * (now.middle - hand.translation) / real,
            rotation: back * now.turned,
            scale: Vec3::ONE,
        };
        let radius = radius * now.size / real;
        let is_afar = from.translation.distance(palm) - radius > AFAR;
        let beside = from.with_translation(palm + Vec3::NEG_Z * (radius + AHEAD));
        let to = if is_afar { beside } else { from };
        let far = from.translation.distance(to.translation);
        Rests {
            from,
            to,
            since: 0.0,
            lasts: (TAKES[0] + TAKES[1] * far).min(TAKES[2]),
        }
    }

    /// Where its middle is and how it is turned, `passed` seconds on.
    fn step(&mut self, hand: Transform, passed: f32) -> (Vec3, Quat) {
        self.since += passed;
        let share = (self.since / self.lasts).clamp(0.0, 1.0);
        let share = share * share * (3.0 - 2.0 * share);
        let at = self.from.translation.lerp(self.to.translation, share);
        let turned = self.from.rotation.slerp(self.to.rotation, share);
        (hand.transform_point(at), hand.rotation * turned)
    }
}

/// A ball between two hands: where they were, and how it hung, as the second took it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Between {
    hands: [Vec3; 2],
    was: Hangs,
}

impl Between {
    /// How it hangs with the hands there now: as much larger as they are further apart, a metre of the player's own
    /// being `real` of the board's.
    fn draws(&self, hands: [Vec3; 2], real: f32) -> Hangs {
        let least = APART * real;
        let way = |[a, b]: [Vec3; 2]| b - a;
        let far = |hands: [Vec3; 2]| way(hands).length().max(least);
        let size = self.was.size * far(hands) / far(self.hands);
        let size = size.clamp(SIZES[0], SIZES[1]);
        let turn = match [way(self.hands), way(hands)].map(Vec3::try_normalize) {
            [Some(from), Some(to)] => Quat::from_rotation_arc(from, to),
            _ => Quat::IDENTITY,
        };
        let middle = |[a, b]: [Vec3; 2]| a.midpoint(b);
        let off = self.was.middle - middle(self.hands);
        Hangs {
            middle: middle(hands) + turn * off * (size / self.was.size),
            turned: (turn * self.was.turned).normalize(),
            size,
        }
    }
}

/// Who has the ball.
#[derive(Debug, Default)]
enum Has {
    #[default]
    Nobody,
    One(Entity, Rests),
    Two([Entity; 2], Between),
}

impl Has {
    fn hands(&self) -> Vec<Entity> {
        match self {
            Has::Nobody => Vec::new(),
            Has::One(hand, _) => vec![*hand],
            Has::Two(hands, _) => hands.to_vec(),
        }
    }
}

/// Has the ball where the hands that have it carry it, before anything is drawn on it.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn carry(
    mut has: Local<Has>,
    time: Res<Time>,
    places: TransformHelper,
    hands: Query<(Entity, &PointerId, &GraspHand)>,
    handholds: Query<&Handhold>,
    (mut zoom, mut hold, mut placed): (Option<ResMut<MapZoom>>, ResMut<Hold>, ResMut<Placed>),
    net: Option<Res<Net>>,
    (mut cues, mut pulses): (MessageWriter<Cue>, MessageWriter<Pulse>),
) {
    let is_ball = |e: Entity| {
        let ball = handholds.get(e);
        ball.is_ok_and(|h| h.there && matches!(h.kind, Kind::Ball(_)))
    };
    let had = has.hands();
    let mut now: Vec<(Entity, PointerId, Transform, Vec3)> = (hands.iter())
        .filter(|(.., hand)| hand.takes().is_some_and(is_ball))
        .filter_map(|(entity, id, hand)| {
            let at = places.compute_global_transform(entity).ok()?;
            Some((entity, *id, at.compute_transform(), hand.off_controller()))
        })
        .collect();
    // Whoever had it first is the first still.
    now.sort_by_key(|(e, ..)| had.iter().position(|h| h == e).unwrap_or(had.len()));
    let zoom = zoom.as_mut().map(|z| z.bypass_change_detection());
    let Some((zoom, globe)) = zoom.and_then(|zoom| {
        let globe = zoom.globe()?;
        let of = (globe.hung.clone(), globe.now);
        Some((zoom, of))
    }) else {
        (*has, hold.in_hand) = (Has::Nobody, false);
        return;
    };
    let (hung, hangs) = globe;
    let place = |now: Hangs| Place {
        at: from_board(now.middle),
        size: now.size,
    };
    if now.is_empty() {
        if !had.is_empty() {
            hold.in_hand = false;
            let real = (had.first())
                .and_then(|h| places.compute_global_transform(*h).ok())
                .map_or(1.0, |at| at.compute_transform().scale.x);
            placed.place = place(hangs).kept(&hung, real);
            remember(placed.place, net.as_deref());
            *has = Has::Nobody;
        }
        return;
    }
    now.truncate(2);
    if had != now.iter().map(|(e, ..)| *e).collect::<Vec<_>>() {
        if had.is_empty() {
            cues.write(Cue::Lift);
        }
        *has = match now[..] {
            [(first, _, a, _), (second, _, b, _)] => {
                let hands = [a.translation, b.translation];
                Has::Two([first, second], Between { hands, was: hangs })
            }
            _ => {
                let (hand, _, at, palm) = now[0];
                Has::One(hand, Rests::new(at, palm, hangs, hung.radius))
            }
        };
    }
    let next = match &mut *has {
        Has::Two(_, between) => between.draws(
            [now[0].2.translation, now[1].2.translation],
            now[0].2.scale.x,
        ),
        Has::One(_, rests) => {
            let (middle, turned) = rests.step(now[0].2, time.delta_secs());
            Hangs {
                middle,
                turned,
                size: hangs.size,
            }
        }
        Has::Nobody => return,
    };
    let kept = place(next).within(hung.radius);
    let next = Hangs {
        middle: kept.at + Vec3::Y * BOARD_HEIGHT,
        size: kept.size,
        turned: next.turned.normalize(),
    };
    if SIZES.contains(&next.size) && !SIZES.contains(&hangs.size) {
        for (_, id, ..) in &now {
            pulses.write(Pulse {
                pointer: *id,
                strength: FELT_END.0,
                seconds: FELT_END.1,
            });
        }
    }
    hold.in_hand = true;
    placed.place = Some(kept);
    zoom.hang_globe(next);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hung() -> Hung {
        Hung {
            cell: "hook".into(),
            flat: Vec3::new(0.3, 0.55, 0.1),
            middle: Vec3::new(0.3, BOARD_HEIGHT + 0.2, 0.1),
            radius: 0.05,
        }
    }

    fn near(a: Vec3, b: Vec3) -> bool {
        a.distance(b) < 1e-4
    }

    fn hand(at: Vec3, real: f32) -> Transform {
        Transform::from_translation(at).with_scale(Vec3::splat(real))
    }

    #[test]
    fn it_is_put_clear_of_the_board_and_within_reach_and_no_larger_than_it_may_be() {
        let put = |at: Vec3, size: f32| Place { at, size }.within(0.05);
        let there = put(Vec3::new(0.2, 0.3, -0.1), 1.5);
        assert_eq!((there.at, there.size), (Vec3::new(0.2, 0.3, -0.1), 1.5));
        // Into the board, it stays over what stands there; the larger, the higher.
        assert!((put(Vec3::ZERO, 1.0).at.y - 0.05 - CLEAR).abs() < 1e-6);
        assert!((put(Vec3::ZERO, 2.0).at.y - 0.1 - CLEAR).abs() < 1e-6);
        let far = put(Vec3::new(-9.0, 9.0, 9.0), 90.0);
        assert_eq!(far.at, REACH * Vec3::new(-1.0, 1.0, 1.0));
        assert_eq!(far.size, SIZES[1]);
        assert_eq!(put(Vec3::Y, 0.1).size, SIZES[0]);
    }

    #[test]
    fn let_go_near_its_own_place_it_goes_back_there() {
        let hung = hung();
        let home = Vec3::new(0.3, 0.2, 0.1);
        let kept = |off: Vec3, size: f32, real: f32| {
            let at = home + off;
            Place { at, size }.kept(&hung, real)
        };
        assert_eq!(kept(Vec3::X * 0.04, 1.05, 1.0), None);
        // Larger, it is that there; and elsewhere it stays, at its own size if it is near that.
        let larger = Place {
            at: home,
            size: 1.6,
        };
        assert_eq!(kept(Vec3::X * 0.04, 1.6, 1.0), Some(larger));
        let off = kept(Vec3::X * -0.2, 1.05, 1.0).unwrap();
        assert!(near(off.at, home - Vec3::X * 0.2) && off.size == 1.0);
        // As near as that is to the player: a giant's hand is no steadier.
        assert_eq!(kept(Vec3::X * 0.1, 1.0, 2.0), None);
    }

    #[test]
    fn what_the_config_keeps_is_the_same_place_again_and_nonsense_is_none() {
        let place = Place {
            at: Vec3::new(-0.25, 0.3, 0.125),
            size: 1.5,
        };
        assert_eq!(Place::read(place.written()), Some(place));
        assert_eq!(Place::read([0.0, f32::NAN, 0.0, 1.0]), None);
        // It is there in a headset alone.
        let mut placed = Placed {
            place: Some(place),
            there: false,
        };
        assert_eq!(placed.of(&hung()), hung().hangs());
        placed.there = true;
        let hangs = placed.of(&hung());
        assert!(near(hangs.middle, place.at + Vec3::Y * BOARD_HEIGHT));
        assert_eq!(hangs.size, 1.5);
        placed.place = None;
        assert_eq!(placed.of(&hung()), hung().hangs());
    }

    #[test]
    fn taken_from_beside_it_stays_as_it_is_in_the_hand_and_turns_with_it() {
        let hangs = hung().hangs();
        for real in [1.0, 2.0] {
            let from = hand(hangs.middle + Vec3::new(0.0, 0.0, 0.1) * real, real);
            let mut rests = Rests::new(from, Vec3::ZERO, hangs, 0.05);
            assert_eq!(rests.from, rests.to);
            let (middle, turned) = rests.step(from, 0.01);
            assert!(near(middle, hangs.middle) && turned.angle_between(Quat::IDENTITY) < 1e-3);
            // The hand goes up and turns over: it is where the hand has it, turned as much.
            let turn = Quat::from_rotation_x(1.0);
            let there = Transform {
                translation: from.translation + Vec3::Y * 0.2,
                rotation: turn,
                ..from
            };
            let (middle, turned) = rests.step(there, 0.01);
            assert!(near(
                middle,
                there.translation + turn * Vec3::NEG_Z * 0.1 * real
            ));
            assert!(turned.angle_between(turn) < 1e-3);
        }
    }

    #[test]
    fn had_from_afar_it_comes_to_the_hand_and_not_into_it() {
        let hangs = hung().hangs();
        let from = hand(hangs.middle + Vec3::new(0.0, 0.1, 0.8), 1.0);
        let palm = Vec3::new(0.0, -0.02, 0.03);
        let mut rests = Rests::new(from, palm, hangs, 0.05);
        let (first, _) = rests.step(from, 0.0);
        assert!(near(first, hangs.middle), "from where it hung");
        let mut last = first.distance(from.translation);
        for _ in 0..60 {
            let (middle, _) = rests.step(from, 0.016);
            let far = middle.distance(from.translation);
            assert!(far <= last + 1e-5);
            last = far;
        }
        let (middle, _) = rests.step(from, 0.0);
        let off = middle - from.transform_point(palm);
        assert!((off.length() - 0.05 - AHEAD).abs() < 1e-4, "{off}");
    }

    #[test]
    fn between_two_hands_it_is_larger_the_further_apart_they_are_and_turns_with_them() {
        let hangs = hung().hangs();
        let hands = [Vec3::NEG_X, Vec3::X].map(|way| hangs.middle + way * 0.06);
        let between = Between { hands, was: hangs };
        let same = between.draws(hands, 1.0);
        assert!(near(same.middle, hangs.middle) && (same.size - 1.0).abs() < 1e-5);
        // Twice as far apart, twice as large, in the middle between them still.
        let apart = [Vec3::NEG_X, Vec3::X].map(|way| hangs.middle + way * 0.12);
        let larger = between.draws(apart, 1.0);
        assert!(near(larger.middle, hangs.middle) && (larger.size - 2.0).abs() < 1e-4);
        // Both to one side: it goes along.
        let along = between.draws(hands.map(|at| at + Vec3::Y * 0.1), 1.0);
        assert!(near(along.middle, hangs.middle + Vec3::Y * 0.1));
        // A quarter turn, as a wheel is.
        let turned = [Vec3::NEG_Y, Vec3::Y].map(|way| hangs.middle + way * 0.06);
        let turned = between.draws(turned, 1.0).turned;
        assert!(near(turned * Vec3::X, Vec3::Y));
        // Never past what it may be, nor out of hand where the hands all but met.
        let wide = [Vec3::NEG_X, Vec3::X].map(|way| hangs.middle + way);
        assert_eq!(between.draws(wide, 1.0).size, SIZES[1]);
        let met = Between {
            hands: [hangs.middle; 2],
            was: hangs,
        };
        let size = met.draws(hands, 1.0).size;
        assert!((size - 0.12 / APART).abs() < 1e-4, "{size}");
    }
}
