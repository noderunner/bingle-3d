//! A piece that takes others down with it under their area, and later comes up with them in another, for a
//! piece whose look says `depths` (format 109). Two acts of one scene ([`Act`]):
//!
//! - **They go under**: the area floods from its middle, and the water darkens and turns, faster and faster.
//!   Those that go with the piece are dragged round it and pulled under, one after another; the piece stands
//!   in the middle and goes last. Where it went one swell runs out to the area's edge ([`Sinking::closes`]);
//!   then the water lies flat and dark for a moment, and is gone.
//! - **They come up**: something far larger than the piece passes under the area, on land as on water; the
//!   water bulges, and the piece breaks out of it in a column of it ([`BURSTS`]), and all that were with it
//!   are thrown up round it and land where they stand. The water falls back and drains away.
//!
//! It is told, waited for, looked at and cut short as a piece awakening is (`sea::Rising`, whose `Element`
//! this is), on the stage set for one (`awakening.rs`), and keeps to its area as every scene does
//! (`plot.rs`). **Nothing is cleared for it** (`clearing.rs`): what stays there stays, and those dragged
//! round go under before they would go through it ([`round`]).
//!
//! **The move is played before any of it is seen**: the table has taken them off the board, or put them on
//! it, by the time the scene begins. So the board (`board::begin_depths`) says who goes, from what stood in
//! the area before the first of the move's selections that did it (`Table::move_told`), and this module draws
//! them where they stood ([`Sinker`]) until they are gone; meanwhile those left behind are held where they
//! stood ([`Stays`]), and what shows who is under (a seat's pool, `pools.rs`) leaves out who is still over
//! the water ([`Afloat`]). Such a move takes the piece first and each of the others by a selection of its
//! own, so the scene asks for the rest of the move at once (`net::Paced::together`), and one that comes
//! after it has begun is taken down as it comes ([`Sinking::joined`]). Those that come up are the board's
//! own models, out of sight until they do ([`Surfacer`]).
//!
//! Three shaders draw it: the water on the area (`depths/water.wesl`, a `StandardMaterial` extended, on the
//! sea's grid), with the whirl, the eddy of each that goes under, the swell, and the shadow that passes; the
//! column (`depths/column.wesl`); and what flies (`depths/spray.wesl`). Nothing in it flashes (tested).
//!
//! [`Sinking`], [`Now`], [`Drawn`], [`Flung`], [`round`] and [`order`] have no systems in them.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialPipeline, MaterialPipelineKey};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::environment::{Chosen, Environments};
use crate::hand::{Hands, Rest};
use crate::net::api::PieceOnBoard;
use crate::plot::Plots;
use crate::rig;
use crate::sea::{CUT, Element, Rising, Shared, Swell, about_its_foot, linear, quads, smooth};
use crate::umbra::scene_material;

const WATER_SHADER: &str = "shaders/depths_water.wesl";
const COLUMN_SHADER: &str = "shaders/depths_column.wesl";
const SPRAY_SHADER: &str = "shaders/depths_spray.wesl";

// --- When ------------------------------------------------------------------------------------

/// What such a scene is of.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    /// They go under.
    Sinks(Sinking),
    /// They come up.
    Surges,
}

/// When each of those that go with the piece begins to, in the order they go, and when the piece does.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sinking {
    pub with: Vec<f32>,
    pub last: f32,
    /// When the water, closed already, was stirred again for one that came late, and which of them that was.
    pub again: Vec<(f32, usize)>,
}

/// When the first of those that go with it does, and how long after one the next does: less where there
/// are many, for all of them to have begun within `SPREAD` of the first.
const FIRST: f32 = 1.1;
const APART: f32 = 0.34;
const SPREAD: f32 = 2.4;
/// How long one of them takes to be gone; and how long after the last of them began the piece does, and
/// when it does alone.
pub const GOES: f32 = 1.5;
const AFTER: f32 = 1.0;
const ALONE: f32 = 1.5;
/// How long the piece takes to be gone: a look's `sinks` clip is made to it.
pub const SINKS: f32 = 2.3;
/// How long after the water has closed over it that lies still, and starts to go; how long it is looked at
/// and what is next waits; and when nothing is left of it.
const LIES: f32 = 1.25;
const LOOKED_AT: f32 = 1.5;
const WAITED: f32 = 1.7;
const GONE: f32 = 2.2;
/// How long after one comes late, the water having closed, it begins to go.
const STIRS: f32 = 0.5;
/// How long the swell takes to the area's edge.
const RUNS: f32 = 0.95;

/// When the piece breaks out of the water, how long it takes to be all out of it, and how long before
/// that its `surges` clip begins, to be faded into.
pub const BURSTS: f32 = 1.35;
pub const RAISE: f32 = 0.4;
pub const LEAD: f32 = 0.25;
/// When the water falls back, and when it starts to drain.
const FALLS: f32 = BURSTS + 0.6;
const DRAINS: f32 = 2.9;
const LENGTH: f32 = 5.0;

/// When things happen in an act, in seconds from its beginning.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Times {
    /// When the piece starts to go or comes, and how long that takes.
    pub starts: f32,
    pub takes: f32,
    /// When all of it starts to go, until when it is looked at, how long whatever is next waits, and how
    /// long the whole lasts.
    pub goes: f32,
    pub plays: f32,
    pub holds: f32,
    pub length: f32,
}

impl Sinking {
    /// So many go with it, known from the first.
    pub fn of(many: usize) -> Sinking {
        let apart = APART.min(SPREAD / many.saturating_sub(1).max(1) as f32);
        let with: Vec<f32> = (0..many).map(|i| FIRST + apart * i as f32).collect();
        let last = with.last().map_or(ALONE, |at| at + AFTER);
        Sinking {
            with,
            last,
            again: Vec::new(),
        }
    }

    /// One more goes, `secs` into it: soon, and after those that go already. The piece waits for it, if it
    /// has not begun to go itself. The water is stirred again for it if that has closed.
    pub fn joined(&mut self, secs: f32) {
        let next = self.with.last().map_or(FIRST, |at| at + APART);
        let soon = if secs >= self.closes() {
            self.again.push((secs, self.with.len()));
            STIRS
        } else {
            0.1
        };
        let at = next.max(secs + soon);
        self.with.push(at);
        if secs < self.last {
            self.last = self.last.max(at + AFTER);
        }
    }

    /// When the water has closed over the last of them.
    pub fn closes(&self) -> f32 {
        self.stirred().last().map_or(0.0, |(_, closes)| closes)
    }

    /// From when to when the water turns: for the piece and those with it, and again for each that came after
    /// it had closed over them.
    fn stirred(&self) -> impl Iterator<Item = (f32, f32)> {
        let from = std::iter::once((0.0, 0)).chain(self.again.iter().copied());
        from.enumerate().map(|(i, (from, first))| {
            let next = self.again.get(i).map_or(self.with.len(), |(_, n)| *n);
            let with = self.with[first..next].last().map_or(0.0, |at| at + GOES);
            let closes = if i == 0 {
                with.max(self.last + SINKS)
            } else {
                with
            };
            (from, closes)
        })
    }
}

impl Act {
    pub fn times(&self) -> Times {
        match self {
            Act::Sinks(sinking) => {
                let closes = sinking.closes();
                Times {
                    starts: sinking.last,
                    takes: SINKS,
                    goes: closes + LIES,
                    plays: closes + LOOKED_AT,
                    holds: closes + WAITED,
                    length: closes + GONE,
                }
            }
            Act::Surges => Times {
                starts: BURSTS,
                takes: RAISE,
                goes: DRAINS,
                plays: 3.7,
                holds: 4.4,
                length: LENGTH,
            },
        }
    }

    /// Its look's sounds, each when it is played, in that order.
    pub fn sounds<'a>(
        &self,
        look: &'a crate::appearance::DepthsLook,
    ) -> Vec<(f32, Option<&'a String>)> {
        let s = &look.sounds;
        match self {
            Act::Sinks(sinking) => {
                let mut out = vec![(0.0, s.turns.as_ref())];
                out.extend(sinking.with.iter().map(|at| (*at, s.drags.as_ref())));
                out.push((sinking.last, s.sinks.as_ref()));
                out.push((sinking.closes(), s.closes.as_ref()));
                // One that came late goes after the piece has begun to.
                out.sort_by(|a, b| a.0.total_cmp(&b.0));
                out
            }
            Act::Surges => vec![
                (0.0, s.passes.as_ref()),
                (BURSTS, s.bursts.as_ref()),
                (FALLS, s.falls.as_ref()),
            ],
        }
    }
}

/// How strong each part of it is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Now {
    /// How far out the water has come, how hard it turns, how wild it is and how still and dark it lies.
    pub flood: f32,
    pub turns: f32,
    pub wild: f32,
    pub calm: f32,
    /// How far out the swell has run, and how high it stands.
    pub runs: f32,
    pub swell: f32,
    /// What passes under it: how much of it is seen, and how far it has come to the middle.
    pub shadow: f32,
    pub comes: f32,
    /// How far the water bulges over what is about to break out of it, and the light from under it.
    pub bulge: f32,
    pub glow: f32,
    /// What is left of all of it once it was cut short.
    pub left: f32,
}

impl Now {
    /// `secs` into it, having been cut short at `cut`, if it was.
    pub fn at(act: &Act, secs: f32, cut: Option<f32>) -> Now {
        let (then, left) = match cut {
            Some(cut) => (cut, 1.0 - smooth(0.0, CUT, secs - cut)),
            None => (secs, 1.0),
        };
        let whole = match act {
            Act::Sinks(sinking) => {
                let last = sinking.last;
                let mut now = Now { left, ..default() };
                for (i, (from, closes)) in sinking.stirred().enumerate() {
                    if then < from {
                        break;
                    }
                    // For one that comes late it only stirs, in the dark.
                    let hard = match i {
                        0 => 0.45 + 0.55 * smooth(1.0, last + 1.2, then),
                        _ => 0.45,
                    };
                    let flood = Swell(from, from + 1.0, closes + LIES, closes + GONE - 0.1);
                    let turns = Swell(from + 0.2, from + 1.6, closes - 0.1, closes + 0.7);
                    let wild = Swell(from + 0.2, from + 1.2, closes, closes + 0.8);
                    now.flood = now.flood.max(flood.at(then));
                    now.turns = now.turns.max(hard * turns.at(then));
                    now.wild = now.wild.max(0.35 * hard * wild.at(then));
                    now.calm *= 1.0 - smooth(from, from + 0.6, then);
                    now.calm = (now.calm).max(smooth(closes + 0.2, closes + LIES - 0.25, then));
                    if then >= closes {
                        now.runs = ((then - closes) / RUNS).min(1.0);
                        now.swell = hard * smooth(0.0, 0.08, now.runs) * (1.0 - now.runs).powf(0.7);
                    }
                    if i == 0 {
                        now.glow = Swell(0.7, last, closes - 0.6, closes).at(then);
                    }
                }
                now
            }
            Act::Surges => Now {
                flood: Swell(BURSTS - 0.55, BURSTS + 0.15, DRAINS, LENGTH - 0.35).at(then),
                wild: Swell(BURSTS - 0.4, BURSTS + 0.1, BURSTS + 0.9, DRAINS + 0.8).at(then),
                shadow: Swell(0.0, 0.35, BURSTS - 0.05, BURSTS + 0.25).at(then),
                comes: smooth(0.0, BURSTS - 0.1, then),
                bulge: smooth(BURSTS - 0.5, BURSTS, then).powi(2)
                    * (1.0 - smooth(BURSTS, BURSTS + 0.3, then)),
                glow: Swell(BURSTS - 0.7, BURSTS, BURSTS + 0.4, BURSTS + 1.6).at(then),
                left,
                ..default()
            },
        };
        Now {
            swell: whole.swell * left,
            shadow: whole.shadow * left,
            bulge: whole.bulge * left,
            glow: whole.glow * left,
            ..whole
        }
    }
}

/// How fast the water goes round where it turns so hard, in radians a second.
pub fn spins(turns: f32) -> f32 {
    0.15 + 2.1 * turns
}

// --- What moves ------------------------------------------------------------------------------

/// The way the water turns, seen as x runs into z: the shader's, too.
fn turned(p: Vec2, by: f32) -> Vec2 {
    Vec2::from_angle(by).rotate(p)
}

/// How far round the middle one is dragged at the most (radians), and in, against how far off it stood.
const ROUND: f32 = 2.5;
const IN: f32 = 0.32;
/// How near one dragged round comes to another, against how far both reach, before it is to be under.
const BRUSHES: f32 = 0.8;

/// One that is dragged round the middle and pulled under it: where it stood from there, how far round it
/// goes, how deep it is out of sight, and a number of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drawn {
    pub from: Vec2,
    pub round: f32,
    pub depth: f32,
    pub own: f32,
}

impl Drawn {
    /// Where it is `since` it began to go, from where it stood, and how it is turned: none once it is gone.
    pub fn at(&self, since: f32) -> Option<(Vec3, Quat)> {
        let t = since.max(0.0) / GOES;
        if t >= 1.0 {
            return None;
        }
        let by = self.round * t.powf(1.6);
        let at = self.level(t);
        // To its knees at once, a struggle, and then all at once.
        let struggles = 0.05 * (since.max(0.0) * 13.0 + TAU * self.own).sin() * smooth(0.0, 0.2, t);
        let down = 0.20 * smooth(0.0, 0.35, t) + 0.80 * smooth(0.42, 1.0, t).powf(1.2);
        let down = (down + struggles * (1.0 - t)).max(0.0);
        // Its head away from the middle, which has it by the feet.
        let out = at.normalize_or(Vec2::from_angle(TAU * self.own));
        let lean = 0.55 * smooth(0.05, 0.6, t) * (0.8 + 0.4 * self.own);
        let lean = Quat::from_axis_angle(Vec3::Y.cross(Vec3::new(out.x, 0.0, out.y)), lean);
        let moved = at - self.from;
        Some((
            Vec3::new(moved.x, -self.depth * down, moved.y),
            lean * Quat::from_rotation_y(-by),
        ))
    }

    /// Where it is from the middle at that share of its way.
    fn level(&self, t: f32) -> Vec2 {
        turned(self.from, self.round * t.powf(1.6)) * (1.0 - IN * smooth(0.1, 1.0, t))
    }
}

/// How far round the middle one that stands at `from` and reaches so far can be dragged before it would go
/// through one of the `others` that stay (where each stands and how far it reaches), or out of where the
/// water is (`inside`).
pub fn round(from: Vec2, reach: f32, others: &[(Vec2, f32)], inside: impl Fn(Vec2) -> bool) -> f32 {
    const STEPS: u32 = 24;
    let whole = Drawn {
        from,
        round: ROUND,
        depth: 0.0,
        own: 0.0,
    };
    let mut before = from;
    for i in 1..=STEPS {
        let t = i as f32 / STEPS as f32;
        let at = whole.level(t);
        let blocked = others.iter().any(|(p, r)| {
            let near = at.distance(*p);
            near < BRUSHES * (r + reach) && near < before.distance(*p)
        });
        if blocked || !inside(at) {
            return ROUND * ((i - 1) as f32 / STEPS as f32).powf(1.6);
        }
        before = at;
    }
    ROUND
}

/// The order in which those that stand so from the middle go: first the one with the most room ahead of it
/// on the way round, then each one behind the last, so that none is dragged into one that still stands.
pub fn order(at: &[Vec2]) -> Vec<usize> {
    let angle = |i: &usize| at[*i].to_angle().rem_euclid(TAU);
    let mut round: Vec<usize> = (0..at.len()).collect();
    round.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
    let ahead = |k: usize| {
        let next = round[(k + 1) % round.len()];
        let gap = (angle(&next) - angle(&round[k])).rem_euclid(TAU);
        if gap == 0.0 && round.len() == 1 {
            TAU
        } else {
            gap
        }
    };
    let widest = (0..round.len()).max_by(|a, b| ahead(*a).total_cmp(&ahead(*b)));
    let first = widest.unwrap_or(0);
    (0..round.len())
        .map(|k| round[(first + round.len() - k) % round.len()])
        .collect()
}

/// How far down the piece itself is, `since` it began to go, against how deep it is out of sight, and how
/// far the water has turned it; none once it is gone.
pub fn sunk(since: f32) -> Option<(f32, f32)> {
    let t = since.max(0.0) / SINKS;
    (t < 1.0).then(|| (smooth(0.06, 1.0, t).powf(1.25), 0.55 * t * t))
}

/// How high over where it stands the piece is, `since` it broke out of the water, in how deep it was
/// (less than nought) and in how tall it is: it leaps out of it and comes down. None before.
pub fn risen(since: f32) -> Option<(f32, f32)> {
    (since >= 0.0).then(|| {
        let under = (1.0 - (since / RAISE).min(1.0)).powf(2.6);
        let k = ((since - 0.18) / 0.62).clamp(0.0, 1.0);
        (-under, 0.17 * 4.0 * k * (1.0 - k))
    })
}

/// How long one that is thrown out of the water flies.
const FLIES: f32 = 0.85;

/// One thrown up out of the water about the middle: where it lands from there, how high it is thrown, how
/// deep it was, and a number of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flung {
    pub to: Vec2,
    pub high: f32,
    pub depth: f32,
    pub own: f32,
}

impl Flung {
    fn begins(&self) -> f32 {
        0.04 + 0.16 * self.own
    }

    /// How long after the piece broke out it lands.
    pub fn lands(&self) -> f32 {
        self.begins() + FLIES
    }

    /// Where it is `since` the piece broke out, from where it lands, and how it is turned: none before it is
    /// thrown.
    pub fn at(&self, since: f32) -> Option<(Vec3, Quat)> {
        let since = since - self.begins();
        if since < 0.0 {
            return None;
        }
        let u = (since / FLIES).min(1.0);
        let out = self.to.normalize_or(Vec2::from_angle(TAU * self.own));
        let level = -self.to * 0.68 * (1.0 - u);
        let high = 4.0 * self.high * u * (1.0 - u) - self.depth * (1.0 - u).powi(4);
        // Over, once, and upright as it lands.
        let axis = Vec3::Y.cross(Vec3::new(out.x, 0.0, out.y));
        let over = Quat::from_axis_angle(axis, -TAU * (1.0 - smooth(0.0, 1.0, u)));
        Some((Vec3::new(level.x, high, level.y), over))
    }
}

// --- On the board ----------------------------------------------------------------------------

/// Beside such a scene's `Rising`: the move it is of (which goes on by selections of its own: `Rising::seq`
/// follows them), what of the water it is told besides (`Spot`), and how large the map is seen in it, by
/// which everything on the board is larger on the table.
#[derive(Component, Debug, Clone, Default, PartialEq)]
pub struct Deep {
    /// The selection that began it, by its event's `seq`.
    pub began: u64,
    pub impulse: u64,
    pub by: f32,
    /// Where the middle of it is, and who has gone under in it so far.
    pub foot: Vec3,
    pub went: Vec<Went>,
    /// How far round its water has gone, in radians, and as of when.
    pub gone: f32,
    pub seen: f32,
    pub spots: Vec<Vec4>,
    /// What is built there: where its middle is from the scene's, and how far it reaches, on the map.
    pub dry: Vec<Vec3>,
}

/// One that went under: which of those that stood there it was, and the `nth` of those that go with the
/// piece, or the piece itself.
#[derive(Debug, Clone, PartialEq)]
pub struct Went {
    pub piece: PieceOnBoard,
    pub was: usize,
    pub nth: Option<usize>,
}

/// The most places of the water one scene tells it of, one for each that goes under or lands.
pub const SPOTS: usize = 14;
/// The most of what is built in the area that the water goes round.
pub const DRY: usize = 4;

/// A piece where it stood, going under in that scene: the `nth` of those that go with the piece, or the
/// piece itself.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Sinker {
    pub scene: Entity,
    pub piece: PieceOnBoard,
    pub nth: Option<usize>,
    /// Where it stood.
    pub from: Transform,
    pub way: Drawn,
    pub begun: bool,
}

/// A piece of the board's that comes up in that scene, unseen until it does: thrown, but for the piece
/// itself.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Surfacer {
    pub scene: Entity,
    pub to: Transform,
    pub depth: f32,
    pub tall: f32,
    pub thrown: Option<Flung>,
    pub begun: bool,
}

/// Something that stays in an area others go under in that scene: held where it stood until it is over, for
/// the board has already closed the gaps they left.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Stays {
    pub scene: Entity,
    pub at: Transform,
    /// Where it was last drawn, whatever else has moved it since.
    now: Option<Transform>,
}

impl Stays {
    /// From where it is; or there `at_once`.
    pub fn at(scene: Entity, at: Transform, at_once: bool) -> Stays {
        Stays {
            scene,
            at,
            now: at_once.then_some(at),
        }
    }
}

/// Who the game says is under, and is still seen going there.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct Afloat(pub Vec<PieceOnBoard>);

/// What the scene is of, if it is one of these.
pub fn act_of(rising: &Rising) -> Option<&Act> {
    match &rising.element {
        Element::Depths(_, act) => Some(act),
        _ => None,
    }
}

/// When one that goes under in it begins to.
fn begins(act: &Act, nth: Option<usize>) -> f32 {
    let Act::Sinks(sinking) = act else {
        return 0.0;
    };
    nth.and_then(|n| sinking.with.get(n).copied())
        .unwrap_or(sinking.last)
}

/// How long what still stands in the water takes to be gone when it is cut short.
const DROPS: f32 = 0.45;

/// Takes each that goes under round and down, the piece itself by its `sinks`, and away once it is gone. What
/// was cut short is gone at once.
fn take_down(
    mut commands: Commands,
    scenes: Query<&Rising>,
    rigs: Res<rig::Rigs>,
    mut afloat: ResMut<Afloat>,
    mut pieces: Query<(Entity, &mut Sinker, &mut Transform, &Mesh3d)>,
) {
    let mut over = Vec::new();
    for (entity, mut sinker, mut t, mesh) in &mut pieces {
        let Some((rising, act)) = scenes
            .get(sinker.scene)
            .ok()
            .and_then(|rising| Some((rising, act_of(rising)?)))
        else {
            commands.entity(entity).despawn();
            continue;
        };
        let then = rising.cut.unwrap_or(rising.secs);
        let since = then - begins(act, sinker.nth);
        if since >= -LEAD && !sinker.begun && sinker.nth.is_none() {
            sinker.begun = true;
            if rigs.has_moment(mesh.id(), rig::SINKS) {
                commands
                    .entity(entity)
                    .insert((rig::Play(rig::SINKS.into()), rig::Final));
            }
        }
        let way = match sinker.nth {
            Some(_) => sinker.way.at(since),
            None => sunk(since).map(|(down, by)| {
                let down = Vec3::NEG_Y * down * sinker.way.depth;
                (down, Quat::from_rotation_y(-by))
            }),
        };
        let dropped = rising
            .cut
            .map_or(0.0, |cut| smooth(0.0, DROPS, rising.secs - cut));
        let Some((moved, turned)) = way.filter(|_| dropped < 1.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        over.push(sinker.piece.clone());
        let from = sinker.from;
        t.set_if_neq(Transform {
            translation: from.translation + moved - Vec3::Y * dropped * sinker.way.depth,
            rotation: turned * from.rotation,
            scale: from.scale,
        });
    }
    over.sort_by(|a, b| (&a.piece, &a.color).cmp(&(&b.piece, &b.color)));
    afloat.set_if_neq(Afloat(over));
}

/// Brings each that comes up out of the water once the piece breaks out of it, the piece by its `surges` and
/// the others by their `arrives`, and lets it go where it rests: at once where the scene was cut short. After
/// whatever carries it there (`Hands`).
#[allow(clippy::type_complexity)]
fn bring_out(
    mut commands: Commands,
    scenes: Query<&Rising>,
    rigs: Res<rig::Rigs>,
    mut pieces: Query<(
        Entity,
        &mut Surfacer,
        &mut Transform,
        &mut Visibility,
        Option<&Rest>,
        &Mesh3d,
    )>,
) {
    for (entity, mut piece, mut t, mut seen, rest, mesh) in &mut pieces {
        let scene = scenes.get(piece.scene).ok().filter(|s| s.cut.is_none());
        let since = scene.map(|s| s.secs - BURSTS);
        let lands = piece.thrown.map_or(1.0, |way| way.lands());
        let Some(since) = since.filter(|since| *since < lands) else {
            seen.set_if_neq(Visibility::Inherited);
            commands.entity(entity).remove::<Surfacer>();
            continue;
        };
        if since >= -LEAD && !piece.begun && piece.thrown.is_none() {
            piece.begun = true;
            let mut clips = [rig::SURGES, rig::ARRIVES].into_iter();
            if let Some(clip) = clips.find(|clip| rigs.has_moment(mesh.id(), clip)) {
                commands.entity(entity).insert(rig::Play(clip.into()));
            }
        }
        // As large as it is to be where it stands, which may have changed.
        let to = rest.map_or(piece.to, |r| r.0);
        let way = match piece.thrown {
            Some(way) => way.at(since),
            None => risen(since).map(|(under, over)| {
                (
                    Vec3::Y * (under * piece.depth + over * piece.tall),
                    Quat::IDENTITY,
                )
            }),
        };
        let out = way.is_some();
        let (moved, turned) = way.unwrap_or((Vec3::NEG_Y * piece.depth, Quat::IDENTITY));
        t.set_if_neq(Transform {
            translation: to.translation + moved,
            rotation: turned * to.rotation,
            scale: to.scale,
        });
        seen.set_if_neq(if out {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// How fast what stays goes back to where it stood, where the player's own move had closed the gaps before
/// it was played.
const BACK: f32 = 7.0;

/// Holds what stays where it stood until the water has closed over the others, or the scene was cut short.
fn hold_back(
    mut commands: Commands,
    time: Res<Time>,
    scenes: Query<&Rising>,
    mut pieces: Query<(Entity, &mut Stays, &mut Transform)>,
) {
    let part = 1.0 - (-BACK * time.delta_secs()).exp();
    for (entity, mut stays, mut t) in &mut pieces {
        let on = scenes.get(stays.scene).is_ok_and(|rising| {
            let closes = act_of(rising).is_some_and(|act| match act {
                Act::Sinks(sinking) => rising.secs < sinking.closes(),
                Act::Surges => false,
            });
            rising.cut.is_none() && closes
        });
        if !on {
            commands.entity(entity).remove::<Stays>();
            continue;
        }
        let (was, at) = (stays.now.unwrap_or(*t), stays.at);
        let near = was.translation.distance_squared(at.translation) < 1e-8;
        let now = if near {
            at
        } else {
            Transform {
                translation: was.translation.lerp(at.translation, part),
                rotation: was.rotation.slerp(at.rotation, part),
                scale: was.scale.lerp(at.scale, part),
            }
        };
        stays.now = Some(now);
        t.set_if_neq(now);
    }
}

/// Tells the water where each that goes under is, and each that lands: where from the middle, how hard the
/// water turns there or how it was struck, and how long since it closed or was struck (less than nought
/// before).
fn mark_spots(
    mut scenes: Query<(Entity, &Rising, &mut Deep, &Transform), Without<Sinker>>,
    sinking: Query<(&Sinker, &Transform)>,
    coming: Query<(&Surfacer, &Transform), Without<Rising>>,
) {
    for (scene, rising, mut deep, foot) in &mut scenes {
        let Some(act) = act_of(rising) else {
            continue;
        };
        if rising.secs > deep.seen {
            let turns = Now::at(act, rising.secs, rising.cut).turns;
            deep.gone += spins(turns) * (rising.secs - deep.seen);
            deep.seen = rising.secs;
        }
        let by = deep.by;
        let place = |at: Vec3| (at - foot.translation).xz() * by;
        // Those gone already stay where they were last told of, and grow older.
        let mut spots = deep.spots.clone();
        for (sinker, at) in sinking.iter().filter(|(s, _)| s.scene == scene) {
            let Some(nth) = sinker.nth.filter(|n| *n < SPOTS) else {
                continue;
            };
            if spots.len() <= nth {
                spots.resize(nth + 1, Vec4::ZERO);
            }
            let since = rising.secs - begins(act, sinker.nth);
            let at = place(at.translation);
            spots[nth] = at.extend(smooth(-0.3, 0.5, since)).extend(since - GOES);
        }
        if let Act::Sinks(sinking) = act {
            for (spot, at) in spots.iter_mut().zip(&sinking.with) {
                spot.w = rising.secs - at - GOES;
            }
        }
        for (n, (piece, _)) in coming
            .iter()
            .filter(|(p, _)| p.scene == scene && p.thrown.is_some())
            .enumerate()
        {
            // Told once: each is let go as it lands.
            if deep.spots.is_empty()
                && n < SPOTS
                && let Some(way) = piece.thrown
            {
                spots.push(place(piece.to.translation).extend(1.0).extend(way.lands()));
            }
        }
        if deep.spots != spots {
            deep.spots = spots;
        }
    }
}

// --- The scene -------------------------------------------------------------------------------

/// The water's material.
pub type WaterMaterial = ExtendedMaterial<StandardMaterial, Dark>;

/// What it adds to a `StandardMaterial` (`water.wesl` says what each means).
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Dark {
    #[uniform(100)]
    pub water: Water,
    #[texture(101)]
    #[sampler(102)]
    pub field: Handle<Image>,
    #[texture(103, dimension = "3d")]
    #[sampler(104)]
    pub noise: Handle<Image>,
}

#[derive(ShaderType, Reflect, Debug, Clone, Copy, PartialEq)]
pub struct Water {
    pub level: Vec4,
    pub size: Vec4,
    pub moves: Vec4,
    pub gone: Vec4,
    pub shade: Vec4,
    pub deep: Vec4,
    pub glow: Vec4,
    pub spots: [Vec4; SPOTS],
    pub dry: [Vec4; DRY],
}

impl MaterialExtension for Dark {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(WATER_SHADER).into())
    }

    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(WATER_SHADER).into())
    }

    // It is moved in the vertex shader, which a prepass of Bevy's own would not know.
    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// What the other two shaders are told (each says what it reads of it).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
pub struct Depths {
    /// Where the middle is in the world, and the clock in seconds.
    pub foot: Vec4,
    /// How far the piece reaches and how tall it is, how high the water stands, and how many `spots` there
    /// are.
    pub size: Vec4,
    /// When the piece breaks out of the water (never, where it goes under), when the water starts to drain,
    /// how light the room is, and what is left of all of it.
    pub when: Vec4,
    /// The water's paint and the light from under it, linear.
    pub deep: Vec4,
    pub glow: Vec4,
    pub spots: [Vec4; SPOTS],
}

scene_material!(
    /// The column's.
    ColumnMaterial,
    depths: Depths,
    true,
    COLUMN_SHADER,
    4.0,
    None,
    false
);
scene_material!(
    /// The drops' and the mist's.
    SprayMaterial,
    depths: Depths,
    true,
    SPRAY_SHADER,
    6.0,
    None,
    false
);

/// How many drops the column throws up and out, how many clouds of mist there are, how many run off the
/// piece, and how many are thrown up where one goes under or lands.
const SPRAY: [u32; 4] = [520, 60, 220, 336];
/// The water's paint and the light from under it, where a look gives none.
const DEEP: [f32; 3] = [0.02, 0.10, 0.12];
const UNDER: [f32; 3] = [0.25, 0.95, 0.62];
/// How high the still water stands, against how tall the piece is; and at most, in metres, and against how
/// deep any place of the area is, or it would be steeper at the outline than water can stand.
const STANDS: f32 = 0.13;
const HIGHEST: f32 = 0.011;
const SLOPE: f32 = 0.4;
/// How bright its light is on what stands round it, against the environment's own light on the table.
const SHINES: f32 = 0.06;
/// Never, to a shader that asks when.
const NEVER: f32 = 1e6;

/// A part of the scene, under its `Rising`: the water over one polygon, the column, what flies, or the light
/// from under the water with its intensity at its brightest.
#[derive(Component, Debug, Clone)]
enum Part {
    Water(Handle<WaterMaterial>),
    Column(Handle<ColumnMaterial>),
    Spray(Handle<SprayMaterial>),
    Lamp(f32),
}

#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    waters: ResMut<'w, Assets<WaterMaterial>>,
    columns: ResMut<'w, Assets<ColumnMaterial>>,
    sprays: ResMut<'w, Assets<SprayMaterial>>,
    meshes: ResMut<'w, Assets<Mesh>>,
}

/// The column: a pipe of a grid, its first texture coordinates how far round (0 to 1) and how far up a point
/// is, which its shader places. Its last row round is its first again.
fn pipe() -> Mesh {
    const ROUND: u32 = 72;
    const UP: u32 = 22;
    let (mut at, mut uvs, mut indices) = (vec![], vec![], vec![]);
    for v in 0..=UP {
        for u in 0..=ROUND {
            let (u, v) = (u as f32 / ROUND as f32, v as f32 / UP as f32);
            let way = Vec2::from_angle(TAU * u);
            at.push([way.x, v, way.y]);
            uvs.push([u, v]);
        }
    }
    for v in 0..UP {
        for u in 0..ROUND {
            let a = v * (ROUND + 1) + u;
            let (b, c, d) = (a + 1, a + ROUND + 1, a + ROUND + 2);
            indices.extend([a, c, b, b, c, d]);
        }
    }
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; at.len()])
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices));
    about_its_foot(mesh)
}

/// Gives a scene that has just begun its parts, none of them to be seen yet.
fn gather(
    mut commands: Commands,
    (shared, makers): (Option<Res<Shared>>, Option<Makers>),
    mut plots: Plots,
    begun: Query<(Entity, &Rising, &Transform, &ChildOf), Added<Rising>>,
    (rooms, room): (Option<Res<Environments>>, Option<Res<Chosen>>),
) {
    let (Some(shared), Some(mut makers)) = (shared, makers) else {
        return;
    };
    for (entity, rising, foot, parent) in &begun {
        let Element::Depths(look, act) = &rising.element else {
            continue;
        };
        let plot = plots.of(rising, foot.translation, parent.0);
        let (reach, tall) = (rising.reach, rising.tall);
        let deep = linear(look.water.unwrap_or(DEEP)).extend(0.0);
        let glow = linear(look.glow.unwrap_or(UNDER)).extend(0.0);
        let unseen = (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        let stands = |deepest: f32| {
            (tall * STANDS)
                .min(deepest * SLOPE)
                .clamp(0.002, HIGHEST * rising.view.scale.max(1.0))
        };
        for polygon in &plot.polygons {
            let field = crate::ice::field(polygon);
            let material = makers.waters.add(WaterMaterial {
                base: StandardMaterial {
                    base_color: Color::WHITE,
                    alpha_mode: AlphaMode::Blend,
                    reflectance: 0.5,
                    ..default()
                },
                extension: Dark {
                    water: Water {
                        level: Vec4::ZERO,
                        size: Vec4::new(field.deepest, plot.keeps.y, reach, stands(field.deepest)),
                        moves: Vec4::ZERO,
                        gone: Vec4::ZERO,
                        shade: Vec4::ZERO,
                        deep,
                        glow,
                        spots: [Vec4::ZERO; SPOTS],
                        dry: [Vec4::ZERO; DRY],
                    },
                    field: plots.picture(&field),
                    noise: shared.noise.clone(),
                },
            });
            commands.spawn((
                Name::new(format!("Water over {}", rising.cell)),
                Part::Water(material.clone()),
                Mesh3d(makers.meshes.add(crate::sea::grid(&field))),
                MeshMaterial3d(material),
                Transform::default(),
                unseen.clone(),
                ChildOf(entity),
            ));
        }
        let bursts = match act {
            Act::Surges => BURSTS,
            Act::Sinks(_) => NEVER,
        };
        let depths = Depths {
            foot: Vec4::ZERO,
            size: Vec4::new(reach, tall, stands(plot.keeps.x), 0.0),
            when: Vec4::new(bursts, act.times().goes, 1.0, 1.0),
            deep,
            glow,
            spots: [Vec4::ZERO; SPOTS],
        };
        if *act == Act::Surges {
            let column = makers.columns.add(ColumnMaterial {
                depths,
                noise: shared.noise.clone(),
            });
            commands.spawn((
                Name::new("Column of water"),
                Part::Column(column.clone()),
                Mesh3d(makers.meshes.add(pipe())),
                MeshMaterial3d(column),
                Transform::default(),
                unseen.clone(),
                ChildOf(entity),
            ));
        }
        let spray = makers.sprays.add(SprayMaterial {
            depths,
            noise: shared.noise.clone(),
        });
        commands.spawn((
            Name::new("Spray"),
            Part::Spray(spray.clone()),
            Mesh3d(makers.meshes.add(quads(&SPRAY))),
            MeshMaterial3d(spray),
            Transform::default(),
            unseen,
            ChildOf(entity),
        ));
        // A lamp of so many lumens gives so many lux at a distance: 1 / 4π of them over its square.
        let lux = rooms
            .as_ref()
            .zip(room.as_ref())
            .and_then(|(all, one)| all.chosen(one))
            .map_or(0.0, |room| room.key_light().illuminance);
        let away = (reach * 1.6).max(tall * 0.6);
        let color = look.glow.unwrap_or(UNDER);
        commands.spawn((
            Name::new("The light from under it"),
            Part::Lamp(lux * SHINES * 4.0 * PI * away * away),
            PointLight {
                color: Color::srgb(color[0], color[1], color[2]),
                intensity: 0.0,
                range: away * 3.0,
                ..default()
            },
            Transform::from_xyz(0.0, tall * 0.3, 0.0),
            ChildOf(entity),
        ));
    }
}

/// Draws each scene as it is now.
fn draw(
    makers: Option<Makers>,
    weather: Option<Res<crate::scene::Weather>>,
    scenes: Query<(&Rising, Option<&Deep>, &GlobalTransform)>,
    mut parts: Query<(&Part, &ChildOf, &mut Transform, Option<&mut PointLight>)>,
) {
    let Some(mut makers) = makers else {
        return;
    };
    // What is drawn with no light of the room's is as dark as that is.
    let light = weather.map_or(1.0, |w| (1.0 - 0.55 * w.dimmed.max(w.dark)).clamp(0.0, 1.0));
    for (part, of, mut at, lamp) in &mut parts {
        let Ok((rising, deep, foot)) = scenes.get(of.0) else {
            continue;
        };
        let Some(act) = act_of(rising) else {
            continue;
        };
        let now = Now::at(act, rising.secs, rising.cut);
        let told = deep.map_or(&[][..], |d| &d.spots);
        let mut spots = [Vec4::ZERO; SPOTS];
        for (slot, spot) in spots.iter_mut().zip(told) {
            *slot = *spot;
            if *act == Act::Surges {
                // How long since it was struck, for the water; `Deep` says when it is.
                slot.w = rising.secs - BURSTS - spot.w;
            }
        }
        let tell = |d: &mut Depths| {
            d.foot = foot.translation().extend(rising.secs);
            d.size.w = told.len().min(SPOTS) as f32;
            d.when.y = act.times().goes;
            d.when.z = light;
            d.when.w = now.left;
            d.spots = spots;
        };
        match part {
            Part::Water(handle) => {
                if let Some(mut m) = makers.waters.get_mut(handle) {
                    let water = &mut m.extension.water;
                    let (reach, farthest) = (rising.reach, water.size.y);
                    water.level = Vec4::new(now.flood, now.wild, now.bulge, rising.secs);
                    let runs = now.runs * (farthest + 0.02);
                    water.moves = Vec4::new(now.turns, now.calm, runs, now.swell);
                    water.gone.x = deep.map_or(0.0, |d| d.gone);
                    let built = deep.into_iter().flat_map(|d| &d.dry);
                    for (slot, built) in water.dry.iter_mut().zip(built) {
                        *slot = (*built * rising.view.scale).extend(0.0);
                    }
                    // It comes from far off, over there, and grows as it comes up.
                    let far = (3.2 * reach).min(farthest) * (1.0 - now.comes);
                    let from = Vec2::new(-0.86, -0.50) * far;
                    let wide = reach * (2.6 - 0.5 * now.comes);
                    water.shade = from.extend(wide).extend(now.shadow);
                    water.deep.w = now.left;
                    water.glow.w = now.glow;
                    water.spots = spots;
                }
            }
            Part::Column(handle) => {
                if let Some(mut m) = makers.columns.get_mut(handle) {
                    tell(&mut m.depths);
                }
            }
            Part::Spray(handle) => {
                if let Some(mut m) = makers.sprays.get_mut(handle) {
                    tell(&mut m.depths);
                }
            }
            Part::Lamp(lumens) => {
                // Down with the piece, or up with it.
                let high = match act {
                    Act::Sinks(s) => {
                        let gone = sunk(rising.secs - s.last).map_or(1.0, |(down, _)| down);
                        0.45 - 0.40 * gone
                    }
                    Act::Surges => 0.10 + 0.45 * smooth(BURSTS, BURSTS + RAISE, rising.secs),
                };
                at.set_if_neq(Transform::from_xyz(0.0, rising.tall * high, 0.0));
                if let Some(mut lamp) = lamp {
                    // Never quite steady: it comes up through moving water.
                    let wavers = 1.0 + 0.10 * (rising.secs * 7.0).sin();
                    lamp.intensity = lumens * now.glow * wavers;
                }
            }
        }
    }
}

pub struct DepthsPlugin;

impl Plugin for DepthsPlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (WATER_SHADER, include_bytes!("depths/water.wesl").as_slice()),
            (
                COLUMN_SHADER,
                include_bytes!("depths/column.wesl").as_slice(),
            ),
            (SPRAY_SHADER, include_bytes!("depths/spray.wesl").as_slice()),
        ] {
            files.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                shader,
            );
        }
        app.add_plugins((
            MaterialPlugin::<WaterMaterial>::default(),
            MaterialPlugin::<ColumnMaterial>::default(),
            MaterialPlugin::<SprayMaterial>::default(),
        ))
        .add_systems(
            Update,
            (gather, draw)
                .chain()
                .after(mark_spots)
                .after(crate::board::Laid),
        );
    }
}

/// What moves the pieces, without the scene round them: what a test with no window adds (and the board
/// always does).
pub struct DepthsSystems;

impl Plugin for DepthsSystems {
    fn build(&self, app: &mut App) {
        app.init_resource::<Afloat>().add_systems(
            Update,
            ((take_down, bring_out, hold_back), mark_spots)
                .chain()
                .after(Hands),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(until: f32) -> impl Iterator<Item = f32> {
        (0..=(until * 100.0) as u32).map(|i| i as f32 / 100.0)
    }

    #[test]
    fn alone_it_is_soon_gone_and_with_many_not_much_later() {
        let alone = Act::Sinks(Sinking::of(0)).times();
        assert!((5.5..6.5).contains(&alone.length), "{alone:?}");
        for many in 1..40 {
            let sinking = Sinking::of(many);
            assert_eq!(sinking.with.len(), many);
            assert!(sinking.with.is_sorted() && sinking.with[0] >= 1.0);
            // The piece goes last, and all of them are gone before the water closes.
            assert!(sinking.with.iter().all(|at| *at < sinking.last), "{many}");
            assert!(sinking.with.iter().all(|at| at + GOES <= sinking.closes()));
            let when = Act::Sinks(sinking).times();
            assert!(when.length <= 9.1, "{many}: {when:?}");
        }
        for act in [
            Act::Sinks(Sinking::of(0)),
            Act::Sinks(Sinking::of(9)),
            Act::Surges,
        ] {
            let when = act.times();
            assert!(when.starts + when.takes < when.goes, "{act:?}");
            assert!(when.goes < when.plays && when.plays <= when.holds);
            assert!(when.holds < when.length, "{act:?}");
        }
        // It is out within two seconds.
        const { assert!(BURSTS + RAISE < 2.0) };
    }

    #[test]
    fn one_that_comes_late_goes_after_the_rest_and_the_piece_waits_if_it_can() {
        let mut sinking = Sinking::of(1);
        let first = sinking.clone();
        sinking.joined(0.0);
        assert_eq!(sinking, Sinking::of(2), "before any has gone, as if known");
        // The piece has not begun to: it waits.
        let mut late = first.clone();
        late.joined(first.last - 0.1);
        assert_eq!(late.with[1], first.last);
        assert!(late.last > late.with[1]);
        // It is on its way: that goes on, and the water closes after the late one.
        let mut later = first.clone();
        later.joined(first.last + 1.0);
        assert_eq!(later.last, first.last);
        assert!(later.with[1] > first.last + 1.0);
        assert!(later.closes() >= later.with[1] + GOES);
        assert!(later.closes() > first.closes());
    }

    /// Nothing in it comes or goes at once, as it is and cut short at any moment.
    #[test]
    fn nothing_in_it_flashes() {
        let light = |n: Now| [n.glow, n.wild * n.left, n.calm * n.left, n.shadow];
        for act in [
            Act::Sinks(Sinking::of(0)),
            Act::Sinks(Sinking::of(7)),
            Act::Surges,
        ] {
            let length = act.times().length;
            let cuts = [None, Some(0.6), Some(1.5), Some(2.4), Some(4.0)];
            for cut in cuts {
                for t in steps(length) {
                    let (a, b) = (Now::at(&act, t, cut), Now::at(&act, t + 0.01, cut));
                    for (a, b) in light(a).into_iter().zip(light(b)) {
                        assert!((a - b).abs() < 0.06, "{act:?} at {t}, cut {cut:?}");
                    }
                }
            }
            // The light comes up once.
            let mut falls = false;
            for t in steps(length) {
                let (a, b) = (
                    Now::at(&act, t, None).glow,
                    Now::at(&act, t + 0.01, None).glow,
                );
                falls |= b < a - 1e-6;
                assert!(!falls || b <= a + 1e-6, "{act:?} at {t}");
            }
            let (start, end) = (Now::at(&act, 0.0, None), Now::at(&act, length, None));
            for now in [start, end] {
                assert_eq!(
                    (now.flood, now.glow, now.shadow),
                    (0.0, 0.0, 0.0),
                    "{act:?}"
                );
            }
            let cut = Now::at(&act, 2.0 + CUT, Some(2.0));
            assert_eq!((cut.left, cut.glow, cut.swell), (0.0, 0.0, 0.0));
        }
    }

    #[test]
    fn one_that_comes_after_the_water_has_closed_stirs_it_again_and_nothing_jumps() {
        let mut sinking = Sinking::of(2);
        let closed = sinking.closes();
        // As it lies flat, and as it drains.
        for late in [closed + 0.8, closed + LIES + 0.3] {
            let before = Now::at(&Act::Sinks(sinking.clone()), late, None);
            let mut with = sinking.clone();
            with.joined(late);
            with.joined(late);
            assert_eq!(with.last, sinking.last, "the piece itself has gone");
            assert!(with.with[2] > late && with.with[3] > with.with[2]);
            assert_eq!(with.closes(), with.with[3] + GOES);
            let act = Act::Sinks(with.clone());
            let after = Now::at(&act, late, None);
            for (was, is) in [
                (before.flood, after.flood),
                (before.turns, after.turns),
                (before.calm, after.calm),
                (before.swell, after.swell),
            ] {
                assert!((was - is).abs() < 1e-3, "{before:?} {after:?}");
            }
            let turns = |t: f32| Now::at(&act, t, None).turns;
            let hardest = |from: f32, to: f32| {
                let at = steps(to).filter(move |t| *t >= from).map(turns);
                at.fold(0.0, f32::max)
            };
            assert!((0.2..0.6).contains(&hardest(late, with.closes())));
            assert!(hardest(0.0, closed) > 0.9);
            let mut was = Now::at(&act, 0.0, None);
            for t in steps(act.times().length) {
                let now = Now::at(&act, t, None);
                assert!((now.flood - was.flood).abs() < 0.1, "{t}");
                assert!((now.turns - was.turns).abs() < 0.1, "{t}");
                assert!((now.calm - was.calm).abs() < 0.1, "{t}");
                was = now;
            }
            assert!(was.flood < 0.01 && was.calm > 0.99);
        }
        sinking.joined(0.5);
        assert!(sinking.again.is_empty(), "the water has not closed yet");
    }

    #[test]
    fn the_swell_runs_out_once_the_water_has_closed_and_then_it_lies_flat() {
        let act = Act::Sinks(Sinking::of(3));
        let Act::Sinks(sinking) = &act else {
            unreachable!()
        };
        let closes = sinking.closes();
        assert_eq!(Now::at(&act, closes, None).swell, 0.0);
        assert!(Now::at(&act, closes + 0.2, None).swell > 0.5);
        let flat = Now::at(&act, closes + LIES - 0.1, None);
        assert!(flat.calm > 0.99 && flat.swell < 0.05, "{flat:?}");
        assert!(flat.flood > 0.99 && flat.glow == 0.0 && flat.turns < 0.01);
    }

    #[test]
    fn one_is_dragged_round_and_down_from_where_it_stood_until_it_is_gone() {
        let way = Drawn {
            from: Vec2::new(0.04, 0.01),
            round: ROUND,
            depth: 0.03,
            own: 0.4,
        };
        let (at, turned) = way.at(0.0).unwrap();
        assert!(at.length() < 1e-6 && turned.angle_between(Quat::IDENTITY) < 1e-3);
        assert_eq!(way.at(-1.0), way.at(0.0), "it stands until it goes");
        assert_eq!(way.at(GOES), None);
        let (last, _) = way.at(GOES - 0.001).unwrap();
        assert!(last.y < -0.98 * way.depth, "{last}");
        // Nearer the middle all the way, and never so far in a step that it jumps.
        let mut before = (Vec3::ZERO, way.from.length());
        for t in steps(GOES - 0.02) {
            let (at, _) = way.at(t).unwrap();
            let far = (way.from + at.xz()).length();
            assert!(far <= before.1 + 1e-6 && far > 0.5 * way.from.length());
            assert!(at.distance(before.0) < 0.004, "at {t}");
            before = (at, far);
        }
        // The piece itself goes straight down, all of it.
        assert_eq!(sunk(-1.0), sunk(0.0));
        assert!(sunk(0.0).unwrap().0 == 0.0 && sunk(SINKS - 0.001).unwrap().0 > 0.99);
        assert_eq!(sunk(SINKS), None);
    }

    #[test]
    fn it_is_dragged_no_farther_than_what_stays_there_or_the_water() {
        let (from, reach) = (Vec2::new(0.04, 0.0), 0.006);
        let anywhere = |_: Vec2| true;
        assert_eq!(round(from, reach, &[], anywhere), ROUND);
        // One stands on its way a quarter round.
        let stays = turned(from, 1.2) * 0.95;
        let far = round(from, reach, &[(stays, 0.008)], anywhere);
        assert!(far > 0.2 && far < 1.2, "{far}");
        let way = Drawn {
            from,
            round: far,
            depth: 0.03,
            own: 0.0,
        };
        for t in steps(GOES - 0.01) {
            let at = from + way.at(t).unwrap().0.xz();
            assert!(at.distance(stays) > 0.6 * (reach + 0.008), "at {t}");
        }
        // Behind it, or beside it already, one is not in its way.
        assert_eq!(
            round(from, reach, &[(turned(from, -0.2), 0.008)], anywhere),
            ROUND
        );
        // Nor does it leave the area.
        let edge = round(from, reach, &[], |p| p.y < 0.02);
        assert!(edge > 0.0 && edge < 0.8, "{edge}");
    }

    #[test]
    fn the_one_with_room_ahead_goes_first_and_then_those_behind_it() {
        let at = |angles: &[f32]| -> Vec<Vec2> {
            angles.iter().map(|a| Vec2::from_angle(*a) * 0.04).collect()
        };
        assert_eq!(order(&at(&[0.0, 0.5, 1.0])), [2, 1, 0]);
        assert_eq!(order(&at(&[5.8, 0.4, 3.0, 6.2])), [2, 1, 3, 0]);
        assert_eq!(order(&at(&[1.0])), [0]);
        assert!(order(&[]).is_empty());
        let mut all = order(&at(&[0.3, 0.3, 0.3, 2.0]));
        all.sort();
        assert_eq!(
            all,
            [0, 1, 2, 3],
            "each once, though some stand the same way"
        );
    }

    #[test]
    fn it_breaks_out_at_once_and_those_thrown_land_upright_where_they_stand() {
        assert_eq!(risen(-0.01), None);
        assert_eq!(risen(0.0), Some((-1.0, 0.0)));
        assert_eq!(risen(RAISE).unwrap().0, 0.0);
        assert!(risen(0.5).unwrap().1 > 0.1, "it leaps");
        assert_eq!(risen(1.0), Some((0.0, 0.0)));
        for own in [0.0, 0.5, 1.0] {
            let way = Flung {
                to: Vec2::new(-0.03, 0.03),
                high: 0.04,
                depth: 0.03,
                own,
            };
            assert_eq!(way.at(way.begins() - 0.01), None);
            let (start, _) = way.at(way.begins()).unwrap();
            assert!(start.y <= -way.depth + 1e-6, "from under it: {start}");
            assert!((start.xz() + way.to).length() < way.to.length());
            let high = steps(way.lands())
                .filter_map(|t| way.at(t))
                .map(|(at, _)| at.y)
                .fold(f32::MIN, f32::max);
            assert!((0.03..0.045).contains(&high), "{high}");
            let (end, turned) = way.at(way.lands()).unwrap();
            assert!(end.length() < 1e-6, "{end}");
            assert!(turned.angle_between(Quat::IDENTITY) < 1e-3);
            // Down before what is next may begin.
            assert!(BURSTS + way.lands() < Act::Surges.times().plays);
        }
    }

    #[test]
    fn its_sounds_are_in_order_and_one_that_goes_late_is_heard_as_it_does() {
        let name = |s: &str| Some(s.to_string());
        let look = crate::appearance::DepthsLook {
            sounds: crate::appearance::DepthsSounds {
                turns: name("turns"),
                drags: name("drags"),
                sinks: name("sinks"),
                closes: name("closes"),
                passes: name("passes"),
                bursts: name("bursts"),
                falls: name("falls"),
            },
            ..default()
        };
        let heard = |act: &Act| -> Vec<String> {
            let all = act.sounds(&look);
            assert!(all.is_sorted_by(|a, b| a.0 <= b.0));
            all.iter().filter_map(|(_, s)| s.cloned()).collect()
        };
        let mut sinking = Sinking::of(1);
        assert_eq!(
            heard(&Act::Sinks(sinking.clone())),
            ["turns", "drags", "sinks", "closes"]
        );
        sinking.joined(sinking.last + 0.5);
        assert_eq!(
            heard(&Act::Sinks(sinking)),
            ["turns", "drags", "sinks", "drags", "closes"]
        );
        assert_eq!(heard(&Act::Surges), ["passes", "bursts", "falls"]);
    }
}
