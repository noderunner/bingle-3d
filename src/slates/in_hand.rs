//! A seat's slab picked up from the table by a player in a headset, to be read: in place of being shown over the
//! window, which there is a flat picture hung before them.
//!
//! - **A grip closed on a slab takes it** (`grasp::Handhold`, all of it: [`Kind::Flat`]), anybody's, by either
//!   hand: from beside it, or from afar as a figure is had, by pointing at it, holding the grip and yanking. A
//!   click on it is no part of that, and shows nothing ([`ByHand`]).
//! - **It comes into the hand turned to be read** ([`reads`]), however it lay and whoever's it is, held by its
//!   lower corner on that hand's side, as the slate with the game's menu is (`hand_slate.rs`), and goes with that
//!   hand from there on. It stays there while the grip is closed.
//! - **The other hand draws it larger or smaller**, its grip closed on any edge or corner ([`Pull`]): it grows out
//!   of the hand that has it, as far as [`sizes`] says. It is as large as it lay each time it is picked up.
//! - **Let go of, wherever that is, it goes back** to where it lies, and is as large as it was there ([`between`]).
//!   Where the other hand has it by an edge then, that hand has it from there on.
//! - **Its places are what they are on the table**: one that makes a choice is lit, and the other hand's beam
//!   clicks it there.
//! - **Its words are written larger while it is off the table** ([`sharpen`]), as those looked at over a window
//!   are: the small ones it lies there with would be soft so near. They are changed once the larger are ready.
//! - It is moved only as it is drawn, as a figure in a hand is: whoever reads where it lies in `Update` reads that.
//!   It is seen in the hand though what the seats have on the margin is put away meanwhile (`slab_buttons.rs`).
//!
//! [`reads`], [`corner`], [`way`], [`sizes`], [`between`] and [`Hold`] have no Bevy systems in them.

use std::f32::consts::FRAC_PI_2;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::{ByHand, Slate};
use crate::board::WORDS_LOOKED_AT;
use crate::grasp::{self, GraspHand, Handhold, Kind, Side};
use crate::hand_slate;
use crate::inscriptions::{Inscriptions, WordsMaterial};
use crate::map_zoom::{self, MapDrawn};
use crate::slab_buttons::Preview;
use crate::sounds::Cue;
use crate::vr_panels::InHeadset;

/// How far a slab in a hand leans back against that, which points down a little as it is held, and is turned to the
/// player's other side, in radians: as the slate with the menu.
const LEANS: f32 = 0.3;
const LOOKS_ASIDE: f32 = 0.2;

/// How small a slab may be drawn, against how large it lies; and how large its longer side at the most, in the
/// player's own metres.
const SMALLEST: f32 = 0.6;
const LARGEST: f32 = 0.55;

/// How long a slab takes to a hand or back: at the least, how much longer for each of the player's own metres, and
/// at the most, in seconds. How high over the straight way it goes back, for its length.
const TAKES: [f32; 3] = [0.14, 0.3, 0.5];
const ARC: f32 = 0.18;

/// The systems that put a slab where a hand has it, as it is drawn.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Carried;

pub struct InHandPlugin;

impl Plugin for InHandPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ByHand>()
            .init_resource::<InHeadset>()
            .init_resource::<Preview>()
            .add_message::<Cue>()
            .add_systems(First, put_back.before(map_zoom::unfit))
            .add_systems(
                Update,
                (
                    by_hand.before(crate::spread::Waited),
                    (lay_grips, take, pull, offer).chain().after(grasp::Gripped),
                    sharpen.run_if(resource_exists::<Inscriptions>),
                ),
            )
            .add_systems(
                PostUpdate,
                carry
                    .in_set(Carried)
                    .after(hand_slate::Carried)
                    .after(MapDrawn)
                    .before(grasp::Felt)
                    .before(TransformSystems::Propagate),
            );
    }
}

/// Where a slab may be taken hold of, in its model's own metres: the middle of that, and which way it is drawn out
/// (none for all of it, which is not to draw it by but to have it by).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
struct Grip {
    at: Vec2,
    out: Vec2,
}

/// How a slab is held: by which place `on` it, in its model's own metres; how that comes to lie in the hand, in the
/// player's own metres from the controller; how it did as it was taken; and how much of the way there it has come.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hold {
    on: Vec2,
    from: Transform,
    to: Transform,
    since: f32,
    lasts: f32,
}

impl Hold {
    /// Taken by a hand at `hand`, the place `on` it, which is at `now` in the world, to come to `to` from that.
    fn new(on: Vec2, hand: Transform, now: Transform, to: Transform) -> Self {
        let to_hand = hand.compute_affine().inverse();
        let from = Transform {
            translation: to_hand.transform_point3(now.translation),
            rotation: hand.rotation.inverse() * now.rotation,
            scale: Vec3::ONE,
        };
        Hold {
            on,
            from,
            to,
            since: 0.0,
            lasts: takes(from.translation.distance(to.translation)),
        }
    }

    /// Where the place it is held by is in the world, and how the slab is turned, `passed` seconds on.
    fn step(&mut self, hand: Transform, passed: f32) -> Transform {
        self.since += passed;
        let share = eased(self.since / self.lasts);
        hand * Transform {
            translation: self.from.translation.lerp(self.to.translation, share),
            rotation: self.from.rotation.slerp(self.to.rotation, share),
            scale: Vec3::ONE,
        }
    }
}

/// What words of a slab that is off the table are shown in while it lies there.
#[derive(Component)]
struct Small(Handle<WordsMaterial>);

/// Whose hand has the slab, or how long it has been on its way back and how long that takes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Has {
    Hand(Entity, Hold),
    Nobody { from: Transform, since: f32 },
}

/// A slab that is off the table.
#[derive(Component, Debug)]
pub struct Lifted {
    has: Has,
    /// How large it is drawn, against how large it lies.
    size: f32,
    /// Where it lies, in the space it is laid in, while it is drawn elsewhere.
    own: Option<Transform>,
    /// The hand that draws it by an edge.
    pulled: Option<Pull>,
}

/// A hand that has an edge or a corner: by what the slab was held as it took that, how large it was then, and how
/// far along its way the hand was.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pull {
    hand: Entity,
    on: Vec2,
    size: f32,
    along: f32,
}

/// How a slab whose top is +y and which is read from its +z side is turned in a hand that points along its −z, for
/// the player to read it.
fn reads(side: Side) -> Quat {
    Quat::from_rotation_y(-side.sign() * LOOKS_ASIDE)
        * Quat::from_rotation_x(-LEANS)
        * Quat::from_rotation_x(FRAC_PI_2)
}

/// The corner a hand of this side holds a slab by: the lower one there.
fn corner(covers: Rect, side: Side) -> Vec2 {
    let x = match side {
        Side::Left => covers.min.x,
        Side::Right => covers.max.x,
    };
    Vec2::new(x, covers.max.y)
}

/// Which way over a slab it is drawn out by the grip `at` there, whose own way is `out`, and how far off that is:
/// from the place it is held `on`; but where that is near what is drawn, as from the other side, or a little way
/// would be many times the size.
fn way(covers: Rect, (at, out): (Vec2, Vec2), on: Vec2) -> (Vec2, f32) {
    let whole = covers.size().dot(out.abs());
    let far = (at - on).dot(out);
    (out, if far < whole / 3.0 { whole } else { far })
}

/// How small and how large a slab may be drawn, against how large it lies: one whose longer side is `long` there,
/// in the player's own metres.
fn sizes(long: f32) -> [f32; 2] {
    [SMALLEST, (LARGEST / long.max(1e-3)).max(1.0)]
}

/// How long a slab takes over a way so long.
fn takes(far: f32) -> f32 {
    (TAKES[0] + TAKES[1] * far).min(TAKES[2])
}

fn eased(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// Where a slab is on its way back, so much of that done: over what stands between.
fn between(from: Transform, to: Transform, share: f32) -> Transform {
    let share = eased(share);
    let over = from.translation.distance(to.translation) * ARC * 4.0 * share * (1.0 - share);
    Transform {
        translation: from.translation.lerp(to.translation, share) + Vec3::Y * over,
        rotation: from.rotation.slerp(to.rotation, share),
        scale: from.scale.lerp(to.scale, share),
    }
}

/// Slabs are picked up in a headset, and in the window where what a headset has, or a hand, is looked at there.
fn by_hand(
    (headset, preview): (Res<InHeadset>, Res<Preview>),
    hands: Query<(), With<GraspHand>>,
    mut by_hand: ResMut<ByHand>,
) {
    by_hand.set_if_neq(ByHand(headset.0 || preview.0 || !hands.is_empty()));
}

/// Gives each slab what it is taken hold of by: all of it, its edges and its corners.
fn lay_grips(mut commands: Commands, slabs: Query<(Entity, &Slate), Added<Slate>>) {
    for (slab, slate) in &slabs {
        let (middle, half) = (slate.covers.center(), slate.covers.half_size());
        let mut lay = |name: &'static str, kind: Kind, grip: Grip, turn: f32| {
            commands.spawn((
                Name::new(name),
                Handhold::new(kind),
                grip,
                Transform::from_xyz(grip.at.x, slate.top, grip.at.y)
                    .with_rotation(Quat::from_rotation_y(turn)),
                ChildOf(slab),
            ));
        };
        let all = Kind::Flat(Rect::from_center_half_size(Vec2::ZERO, half));
        let whole = Grip {
            at: middle,
            out: Vec2::ZERO,
        };
        lay("A slate, to be picked up", all, whole, 0.0);
        for (out, long, turn) in [
            (Vec2::X, half.y, FRAC_PI_2),
            (Vec2::NEG_X, half.y, FRAC_PI_2),
            (Vec2::Y, half.x, 0.0),
            (Vec2::NEG_Y, half.x, 0.0),
        ] {
            let at = middle + half * out;
            lay(
                "An edge of a slate",
                Kind::Edge(long),
                Grip { at, out },
                turn,
            );
        }
        for way in [
            Vec2::ONE,
            Vec2::NEG_ONE,
            Vec2::new(1.0, -1.0),
            Vec2::new(-1.0, 1.0),
        ] {
            let (at, out) = (middle + half * way, (half * way).normalize_or_zero());
            lay("A corner of a slate", Kind::Corner, Grip { at, out }, 0.0);
        }
    }
}

/// The hands with what they have hold of, for the slabs, as they were drawn last.
#[derive(SystemParam)]
struct Hands<'w, 's> {
    all: Query<'w, 's, (Entity, &'static GraspHand, &'static GlobalTransform)>,
    grips: Query<'w, 's, (&'static Grip, &'static ChildOf)>,
}

/// A hand that has hold of a slab: which hand, where its controller is, which slab, and by what.
struct OnSlab<'a> {
    entity: Entity,
    hand: &'a GraspHand,
    at: Transform,
    slab: Entity,
    grip: Grip,
}

impl Hands<'_, '_> {
    fn on(&self, slab: Entity) -> impl Iterator<Item = OnSlab<'_>> {
        (self.all.iter())
            .filter_map(|(entity, hand, at)| {
                let (grip, of) = self.grips.get(hand.takes()?).ok()?;
                Some(OnSlab {
                    entity,
                    hand,
                    at: at.compute_transform(),
                    slab: of.parent(),
                    grip: *grip,
                })
            })
            .filter(move |on| on.slab == slab)
    }
}

/// Where the place `on` a slab that is drawn at `slab` is in the world, turned as that is.
fn place_on(slate: &Slate, slab: Transform, on: Vec2) -> Transform {
    Transform {
        translation: slab.transform_point(Vec3::new(on.x, slate.top, on.y)),
        ..slab
    }
}

/// Has a slab in the hand whose grip closes on it, sees who has it as that opens, and sends it back once nobody
/// does.
fn take(
    mut commands: Commands,
    hands: Hands,
    mut slabs: Query<(Entity, &Slate, &GlobalTransform, Option<&mut Lifted>)>,
    mut cues: MessageWriter<Cue>,
) {
    for (slab, slate, drawn, lifted) in &mut slabs {
        let has = lifted.as_ref().map(|l| l.has);
        if let Some(Has::Hand(holder, _)) = has
            && hands.on(slab).any(|on| on.entity == holder)
        {
            continue;
        }
        let drawn = drawn.compute_transform();
        // One that is held already goes over to whoever has it by an edge; one that is not is taken by all of it.
        let held = matches!(has, Some(Has::Hand(..)));
        let next = (hands.on(slab)).find(|on| held || on.grip.out == Vec2::ZERO);
        let now = next.map(|by| {
            let side = by.hand.side();
            let on = if held {
                by.grip.at
            } else {
                corner(slate.covers, side)
            };
            let to =
                Transform::from_translation(by.hand.off_controller()).with_rotation(reads(side));
            let hold = Hold::new(on, by.at, place_on(slate, drawn, on), to);
            Has::Hand(by.entity, hold)
        });
        let back = Has::Nobody {
            from: drawn,
            since: 0.0,
        };
        let Some(now) = now.or(held.then_some(back)) else {
            continue;
        };
        if matches!(now, Has::Hand(..)) {
            cues.write(Cue::Lift);
        }
        match lifted {
            Some(mut lifted) => {
                if let Has::Nobody { from, .. } = lifted.has {
                    // Caught on its way back: as large as it is there.
                    lifted.size *= drawn.scale.x / from.scale.x;
                }
                lifted.has = now;
                lifted.pulled = None;
            }
            None => {
                commands.entity(slab).insert((
                    Lifted {
                        has: now,
                        size: 1.0,
                        own: None,
                        pulled: None,
                    },
                    // Though what lies on the margin with it is put away.
                    Visibility::Visible,
                ));
            }
        }
    }
}

/// Makes a slab in a hand as large as another draws it by an edge or a corner.
fn pull(hands: Hands, mut slabs: Query<(Entity, &Slate, &GlobalTransform, &mut Lifted)>) {
    for (slab, slate, drawn, mut lifted) in &mut slabs {
        let Has::Hand(holder, hold) = lifted.has else {
            continue;
        };
        let before = lifted.pulled.map(|p| p.hand);
        let puller = (hands.on(slab))
            .filter(|on| on.entity != holder)
            .max_by_key(|on| Some(on.entity) == before);
        let Some(by) = puller else {
            if lifted.pulled.is_some() {
                lifted.pulled = None;
            }
            continue;
        };
        // How far the hand is over the slab from the place that is held, as it would be on one as large as it lies.
        let drawn = drawn.compute_transform();
        let held = place_on(slate, drawn, hold.on).translation;
        let lies = drawn.scale.x / lifted.size;
        let off = drawn.rotation.inverse() * (by.hand.own_place() - held) / lies;
        let (way, far) = way(slate.covers, (by.grip.at, by.grip.out), hold.on);
        let along = off.xz().dot(way);
        let pulled = (lifted.pulled)
            .filter(|p| p.hand == by.entity && p.on == hold.on)
            .unwrap_or(Pull {
                hand: by.entity,
                on: hold.on,
                size: lifted.size,
                along,
            });
        let [least, most] = sizes(slate.covers.size().max_element() * lies / by.at.scale.x);
        lifted.size = (pulled.size + (along - pulled.along) / far).clamp(least, most);
        lifted.pulled = Some(pulled);
    }
}

/// Has the words of each slab that is off the table written as large as those looked at over a window, once they
/// are; and as they were on one that lies there again, where so large a picture would break up.
fn sharpen(
    mut commands: Commands,
    mut inscriptions: ResMut<Inscriptions>,
    (mut images, mut materials): (ResMut<Assets<Image>>, ResMut<Assets<WordsMaterial>>),
    lifted: Query<Entity, With<Lifted>>,
    (children, parents): (Query<&Children>, Query<&ChildOf>),
    small: Query<&MeshMaterial3d<WordsMaterial>, Without<Small>>,
    large: Query<(Entity, &Small)>,
) {
    for words in lifted.iter().flat_map(|s| children.iter_descendants(s)) {
        let Ok(MeshMaterial3d(shown)) = small.get(words) else {
            continue;
        };
        let sharp = inscriptions.sharper(shown, WORDS_LOOKED_AT, &mut images, &mut materials);
        if let Some(sharp) = sharp {
            (commands.entity(words)).insert((MeshMaterial3d(sharp), Small(shown.clone())));
        }
    }
    for (words, Small(shown)) in &large {
        if !parents.iter_ancestors(words).any(|e| lifted.contains(e)) {
            (commands.entity(words))
                .remove::<Small>()
                .insert(MeshMaterial3d(shown.clone()));
        }
    }
}

/// Says what of each slab may be taken hold of: all of one that lies on the table and is seen there, and the edges
/// and corners of one in a hand.
fn offer(
    by_hand: Res<ByHand>,
    slabs: Query<(&InheritedVisibility, Option<&Lifted>), With<Slate>>,
    mut grips: Query<(&Grip, &ChildOf, &mut Handhold)>,
) {
    for (grip, of, mut handhold) in &mut grips {
        let there = slabs.get(of.parent()).is_ok_and(|(seen, lifted)| {
            let held = lifted.is_some_and(|l| matches!(l.has, Has::Hand(..)));
            by_hand.0 && seen.get() && held == (grip.out != Vec2::ZERO)
        });
        if handhold.there != there {
            handhold.there = there;
        }
    }
}

/// The slabs that are off the table, with what each is laid on, and where anything is.
type OffTheTable<'w, 's> = (
    TransformHelper<'w, 's>,
    Query<'w, 's, (Entity, &'static Lifted, &'static ChildOf)>,
);

type ToCarry<'w, 's> = Query<'w, 's, (&'static Slate, &'static mut Lifted, &'static mut Transform)>;

/// Puts each slab that is off the table where it is seen, and lays it down once it is back.
fn carry(
    mut commands: Commands,
    time: Res<Time>,
    mut placed: ParamSet<(OffTheTable, ToCarry)>,
    mut cues: MessageWriter<Cue>,
) {
    // Where what each is laid on is, and the hand that has it.
    let (places, lifted) = placed.p0();
    let at = |entity: Entity| places.compute_global_transform(entity).ok();
    let all: Vec<(Entity, GlobalTransform, Option<Transform>)> = (lifted.iter())
        .filter_map(|(slab, lifted, laid)| {
            let hand = match lifted.has {
                Has::Hand(hand, _) => at(hand).map(|at| at.compute_transform()),
                Has::Nobody { .. } => None,
            };
            Some((slab, at(laid.parent())?, hand))
        })
        .collect();
    let mut slabs = placed.p1();
    for (slab, under, hand) in all {
        let Ok((slate, mut lifted, mut at)) = slabs.get_mut(slab) else {
            continue;
        };
        let lies = under.mul_transform(*at).compute_transform();
        let (size, passed) = (lifted.size, time.delta_secs());
        let drawn = match &mut lifted.has {
            Has::Hand(_, hold) => hand.map(|hand| {
                let place = hold.step(hand, passed);
                let scale = lies.scale * size;
                let on = Vec3::new(hold.on.x, slate.top, hold.on.y) * scale;
                Transform {
                    translation: place.translation - place.rotation * on,
                    rotation: place.rotation,
                    scale,
                }
            }),
            Has::Nobody { from, since } => {
                *since += passed;
                let far = from.translation.distance(lies.translation);
                let share = *since / takes(far);
                (share < 1.0).then(|| between(*from, lies, share))
            }
        };
        let Some(drawn) = drawn else {
            // It lies there again, or whoever had it is gone.
            cues.write(Cue::Put);
            (commands.entity(slab))
                .remove::<Lifted>()
                .insert(Visibility::Inherited);
            continue;
        };
        lifted.own = Some(*at);
        *at = Transform::from_matrix(under.to_matrix().inverse() * drawn.to_matrix());
    }
}

/// Puts each back where it lies, before anything reads where that is.
fn put_back(mut slabs: Query<(&mut Lifted, &mut Transform)>) {
    for (mut lifted, mut at) in &mut slabs {
        if let Some(own) = lifted.own.take() {
            *at = own;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grasp::both_hands;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    const COVERS: Rect = Rect {
        min: Vec2::new(-0.04, -0.035),
        max: Vec2::new(0.04, 0.035),
    };
    const TOP: f32 = 0.003;

    #[test]
    fn a_slab_in_a_hand_faces_the_player_and_stands_the_right_way_up() {
        for side in [Side::Left, Side::Right] {
            let turn = reads(side);
            let face = turn * Vec3::Y;
            assert!(face.z > 0.9, "its face to the player: {face}");
            assert!(face.y > 0.1, "and up to their eyes");
            assert!(face.x * side.sign() < -0.1, "and to their other side");
            assert!((turn * Vec3::NEG_Z).y > 0.9, "the tops of its words up");
            let held = corner(COVERS, side);
            assert!(held.x * side.sign() > 0.0 && held.y == COVERS.max.y);
        }
    }

    #[test]
    fn it_is_drawn_from_where_it_is_held_or_from_the_other_side() {
        let on = corner(COVERS, Side::Left);
        let far = |at: Vec2, out: Vec2| way(COVERS, (at, out), on).1;
        // What is across from the hand is as far off as it is.
        assert!((far(Vec2::new(0.04, 0.0), Vec2::X) - 0.08).abs() < 1e-6);
        assert!((far(Vec2::new(0.0, -0.035), Vec2::NEG_Y) - 0.07).abs() < 1e-6);
        // What the hand is on already is drawn as fast as that.
        assert!((far(Vec2::new(-0.04, 0.0), Vec2::NEG_X) - 0.08).abs() < 1e-6);
        assert!((far(Vec2::new(0.0, 0.035), Vec2::Y) - 0.07).abs() < 1e-6);
        let half = COVERS.half_size();
        let low = far(on, on.normalize());
        assert!((low - half.length() * 2.0).abs() < 1e-6, "{low}");
    }

    #[test]
    fn it_may_be_as_large_as_a_page_and_not_a_dot() {
        let [least, most] = sizes(0.08);
        assert!(least < 1.0 && (most * 0.08 - LARGEST).abs() < 1e-6);
        assert_eq!(sizes(0.9)[1], 1.0, "one that is large as it lies");
        assert!(sizes(0.0)[1].is_finite());
    }

    #[test]
    fn it_goes_back_over_what_stands_between() {
        let from = Transform::from_xyz(0.0, 0.3, 0.4).with_scale(Vec3::splat(2.0));
        let to = Transform::from_xyz(0.6, 0.0, -0.2).with_rotation(Quat::from_rotation_y(2.0));
        assert_eq!(between(from, to, 0.0), from);
        let last = between(from, to, 1.0);
        assert!(last.translation.distance(to.translation) < 1e-6 && last.scale == to.scale);
        let half = between(from, to, 0.5);
        assert!(half.translation.y > 0.2 && (half.scale.x - 1.5).abs() < 1e-5);
    }

    struct Table {
        app: App,
        hands: [Entity; 2],
        slab: Entity,
        lies: Transform,
    }

    impl Table {
        fn new() -> Self {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, TransformPlugin, InHandPlugin))
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                    20,
                )));
            let hands = both_hands::add(&mut app);
            // Another player's: its words the other way round.
            let emblem = Transform::from_xyz(0.2, 0.01, -0.3)
                .with_rotation(Quat::from_rotation_y(2.8))
                .with_scale(Vec3::splat(1.25));
            let emblem = app.world_mut().spawn(emblem).id();
            let lies = Transform::from_xyz(-0.05, 0.002, 0.0).with_scale(Vec3::splat(0.8));
            let slate = Slate {
                seat: 2,
                covers: COVERS,
                top: TOP,
            };
            let shown = (Visibility::Inherited, InheritedVisibility::VISIBLE);
            let slab = (slate, lies, shown, ChildOf(emblem));
            let slab = app.world_mut().spawn(slab).id();
            let mut table = Table {
                app,
                hands,
                slab,
                lies,
            };
            table.pass(3);
            table
        }

        fn pass(&mut self, frames: usize) {
            (0..frames).for_each(|_| self.app.update());
        }

        /// Where a place on the slab is as it is drawn.
        fn on(&self, at: Vec2) -> Vec3 {
            self.drawn().transform_point(Vec3::new(at.x, TOP, at.y))
        }

        fn drawn(&self) -> Transform {
            let at = self.app.world().get::<GlobalTransform>(self.slab).unwrap();
            at.compute_transform()
        }

        fn lifted(&self) -> Option<&Lifted> {
            self.app.world().get::<Lifted>(self.slab)
        }

        fn bring(&mut self, hand: usize, to: Vec3) {
            both_hands::put(&mut self.app, self.hands[hand], to);
            self.pass(30);
        }

        fn squeeze(&mut self, hand: usize, closed: bool) {
            both_hands::squeeze(&mut self.app, self.hands[hand], closed);
        }

        /// Has the slab in this hand, held up before the player.
        fn pick_up(&mut self, hand: usize) {
            self.bring(hand, self.on(Vec2::ZERO) + Vec3::Y * 0.01);
            self.squeeze(hand, true);
            self.bring(hand, Vec3::new(0.0, 0.3, 0.4));
        }

        /// How many places a hand may take hold of now: all of it, or its edges and corners.
        fn offers(&mut self) -> (usize, usize) {
            let mut grips = self.app.world_mut().query::<(&Grip, &Handhold)>();
            let there = grips.iter(self.app.world()).filter(|(_, h)| h.there);
            let (all, edges): (Vec<_>, Vec<_>) = there.partition(|(g, _)| g.out == Vec2::ZERO);
            (all.len(), edges.len())
        }

        /// It lies where it lay, as large as it was.
        fn is_home(&self) -> bool {
            let world = self.app.world();
            self.lifted().is_none()
                && *world.get::<Transform>(self.slab).unwrap() == self.lies
                && *world.get::<Visibility>(self.slab).unwrap() == Visibility::Inherited
        }
    }

    #[test]
    fn a_slab_taken_with_the_grip_is_in_the_hand_to_be_read_until_that_opens() {
        for hand in [0, 1] {
            let mut table = Table::new();
            let lay = table.drawn();
            assert_eq!(table.offers(), (1, 0));
            table.pick_up(hand);
            assert_eq!(table.offers(), (0, 8), "the other hand's");
            let side = [Side::Left, Side::Right][hand];
            let at = *table
                .app
                .world()
                .get::<Transform>(table.hands[hand])
                .unwrap();
            let drawn = table.drawn();
            // Whoever's it is, it is read by the player, and no larger than it lay.
            assert!(drawn.rotation.angle_between(at.rotation * reads(side)) < 1e-3);
            assert!((drawn.scale.x - lay.scale.x).abs() < 1e-5);
            // Its lower corner is between the fingers.
            let fingers = both_hands::drawn(&mut table.app, table.hands[hand]);
            let held = table.on(corner(COVERS, side));
            assert!(held.distance(fingers) < 2e-3, "{held} {fingers}");
            // Let go of anywhere, it goes back, and is not there at once.
            table.squeeze(hand, false);
            assert!(table.lifted().is_some());
            table.pass(40);
            assert!(table.is_home());
            assert!(table.drawn().translation.distance(lay.translation) < 1e-6);
            assert_eq!(table.offers(), (1, 0));
        }
    }

    #[test]
    fn the_other_hand_draws_it_larger_by_an_edge_and_it_is_as_it_was_the_next_time() {
        let mut table = Table::new();
        let lay = table.drawn().scale.x;
        table.pick_up(0);
        let (edge, held) = (Vec2::new(0.04, 0.0), corner(COVERS, Side::Left));
        let was = table.on(held);
        table.bring(1, table.on(edge));
        table.squeeze(1, true);
        assert!((table.drawn().scale.x - lay).abs() < lay * 0.02, "not yet");
        // Drawn out by as much as it is wide: twice as large, the edge under the hand.
        let to = table.on(edge) + (table.on(edge) - table.on(Vec2::new(-0.04, 0.0)));
        table.bring(1, to);
        let size = table.drawn().scale.x / lay;
        assert!((size - 2.0).abs() < 0.06, "{size}");
        let out = (table.on(edge) - table.on(Vec2::ZERO)).normalize();
        assert!((table.on(edge) - to).dot(out).abs() < 0.01);
        assert!(table.on(held).distance(was) < 1e-3, "out of the first hand");
        // No larger than it may be.
        table.bring(1, to + Vec3::X * 2.0);
        let long = table.drawn().scale.x * COVERS.size().max_element();
        assert!((long - LARGEST).abs() < 1e-3, "{long}");
        // Let go of, it stays so while it is held.
        table.squeeze(1, false);
        table.pass(5);
        assert!((table.drawn().scale.x * COVERS.width() - LARGEST).abs() < 1e-3);
        table.squeeze(0, false);
        table.pass(40);
        assert!(table.is_home());
        table.pick_up(1);
        assert!((table.drawn().scale.x - lay).abs() < 1e-5);
    }

    #[test]
    fn a_hand_that_has_it_by_an_edge_has_it_when_the_first_lets_go() {
        let mut table = Table::new();
        table.pick_up(0);
        table.bring(1, table.on(Vec2::new(0.04, 0.0)));
        table.squeeze(1, true);
        table.squeeze(0, false);
        table.pass(40);
        let other = table.hands[1];
        assert!(matches!(table.lifted().unwrap().has, Has::Hand(hand, _) if hand == other));
        table.squeeze(1, false);
        table.pass(40);
        assert!(table.is_home());
    }

    #[test]
    fn one_on_its_way_back_may_be_caught() {
        let mut table = Table::new();
        table.pick_up(0);
        table.squeeze(0, false);
        let was = table.drawn();
        table.squeeze(0, true);
        let by = table.lifted().map(|l| l.has);
        let hand = table.hands[0];
        assert!(matches!(by, Some(Has::Hand(h, _)) if h == hand), "{by:?}");
        assert!(table.drawn().translation.distance(was.translation) < 0.1);
    }

    #[test]
    fn one_from_afar_is_yanked_over() {
        let mut table = Table::new();
        let to = table.on(Vec2::ZERO);
        let hand = table.hands[1];
        both_hands::aim(&mut table.app, hand, Vec3::new(0.2, 0.4, 0.6), to);
        let [far, _] = both_hands::has(&mut table.app, hand);
        assert!(far.is_some(), "its beam is on it");
        table.squeeze(1, true);
        table.pass(20);
        assert!(table.lifted().is_none(), "not before it is yanked at");
        for _ in 0..5 {
            both_hands::get::<Transform>(&mut table.app, hand)
                .translation
                .z += 0.02;
            table.pass(1);
        }
        assert!(table.lifted().is_some());
        table.pass(40);
        let fingers = both_hands::drawn(&mut table.app, hand);
        let held = table.on(corner(COVERS, Side::Right));
        assert!(held.distance(fingers) < 2e-3, "{held} {fingers}");
        table.squeeze(1, false);
        table.pass(60);
        assert!(table.is_home());
    }

    #[test]
    fn one_that_is_put_away_is_not_taken_but_stays_in_the_hand_that_has_it() {
        let mut table = Table::new();
        let slab = table.slab;
        let hide = |table: &mut Table, seen: InheritedVisibility| {
            table.app.world_mut().entity_mut(slab).insert(seen);
            table.pass(2);
        };
        hide(&mut table, InheritedVisibility::HIDDEN);
        assert_eq!(table.offers(), (0, 0));
        hide(&mut table, InheritedVisibility::VISIBLE);
        table.pick_up(0);
        let shown = table.app.world().get::<Visibility>(slab);
        assert_eq!(shown, Some(&Visibility::Visible));
    }

    #[test]
    fn its_words_are_written_larger_while_it_is_off_the_table() {
        use crate::inscriptions::{Inscription, add_for_test};
        use bevy::ecs::system::RunSystemOnce;
        let mut table = Table::new();
        add_for_test(&mut table.app);
        let said = Inscription::new("", "Words.", [0.03, 0.02], 384, Color::BLACK);
        let write = move |mut all: ResMut<Inscriptions>,
                          mut images: ResMut<Assets<Image>>,
                          mut materials: ResMut<Assets<WordsMaterial>>| {
            all.material(&said, &mut images, &mut materials)
        };
        let small = table.app.world_mut().run_system_once(write).unwrap();
        let place = table.app.world_mut().spawn(ChildOf(table.slab)).id();
        let words = (MeshMaterial3d(small.clone()), ChildOf(place));
        let words = table.app.world_mut().spawn(words).id();
        let shown = |table: &Table| {
            let of = (table.app.world()).get::<MeshMaterial3d<WordsMaterial>>(words);
            of.unwrap().0.clone()
        };
        table.pass(20);
        assert_eq!(shown(&table), small, "while it lies there");
        table.pick_up(0);
        let large = shown(&table);
        assert_ne!(large, small);
        table.pass(5);
        assert_eq!(shown(&table), large);
        table.squeeze(0, false);
        table.pass(40);
        assert!(table.is_home());
        assert_eq!(shown(&table), small);
    }

    #[test]
    fn whoever_reads_where_it_lies_reads_that_while_it_is_in_a_hand() {
        #[derive(Resource)]
        struct Read(Option<Transform>);
        let mut table = Table::new();
        table.app.insert_resource(Read(None)).add_systems(
            Update,
            |slabs: Query<&Transform, With<Slate>>, mut read: ResMut<Read>| {
                read.0 = slabs.single().ok().copied();
            },
        );
        table.pick_up(0);
        assert!(table.drawn().translation.y > 0.2);
        assert_eq!(table.app.world().resource::<Read>().0, Some(table.lies));
    }
}
