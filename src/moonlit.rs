//! A piece that comes down with the moon as it awakens, for a piece whose look says `moonlit` (format 101):
//! night falls and a moon comes up over where the piece is to stand, waxing from nothing to full, and the ground
//! under it turns to the moon's own dust; cats leap down out of it (`LEAPS`), out through its face as
//! out of water, and sit down in a ring to wait; the moon opens, and is an eye, slit as theirs are (`OPENS`),
//! which looks about and then down; it comes down ([`SINKS`]) and closes, and stands on the ground, the piece
//! raised within it unseen ([`RISE_AT`]); and it draws back ([`DRAWS`]), smaller and smaller, off the piece's
//! feet, its hands and last its face, until it is the moon the piece bears behind its head and nothing else. The
//! piece's eyes light, and the cats' with them, and a ring of light runs out over the dust ([`WAKES`]); the cats
//! bow; and they leap up over it, into that moon ([`LEAVES`]), and the dust goes, until nothing of it is left.
//! It is told, waited for and looked at as a piece raised out of a sea is (`sea::Rising`, whose `Element` this
//! is): a move played meanwhile cuts it short, the camera is carried to it where it follows what is played, and
//! a player who has turned the pieces' motion off sees none of it.
//!
//! **What lies on the board keeps to the area** (`plot.rs`), the cats sit in it, as many as have room there, and
//! what is in the air goes past it only where that is clear. The cats are a model of the look's (`cast.rs`) with
//! two clips made to the times here, one from [`LEAD`] before each springs and one from [`ATTENDS`]; where one is
//! on its way is worked out here ([`arc`]), and again in the shader of what trails after it. The rest is drawn by three
//! shaders of our own: the moon (`moonlit/moon.wesl`), a ball that is one from every side; the dust on the
//! ground (`moonlit/ground.wesl`); and what glitters, trails, is kicked up and shines (`moonlit/motes.wesl`).
//! The haze its light is seen in is air (`air.rs`).
//!
//! **Nothing in it flashes**: the moon waxes once, its eye opens and closes once, and the light of what wakes
//! comes up once and dies down.
//!
//! What is how strong when ([`Night`]), where the moon is ([`Orb`]), where the cats sit ([`places`]) and where
//! they are ([`Cat`]) have no systems in them.

use std::f32::consts::{PI, TAU};

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::air::{AirMaterial, Airs};
use crate::appearance::MoonlitLook;
use crate::cast::{Cast, Faces, Looker, UNSEEN};
use crate::environment::{Chosen, Environments};
use crate::masque::counted;
use crate::plot::{Plot, Plots};
use crate::sea::{CUT, Element, Rising, Shared, Swell, chance, linear, smooth};
use crate::umbra::scene_material;

const MOON_SHADER: &str = "shaders/moonlit_moon.wesl";
const GROUND_SHADER: &str = "shaders/moonlit_ground.wesl";
const MOTES_SHADER: &str = "shaders/moonlit_motes.wesl";

/// How many eyes a look may give it.
pub const EYES: usize = 2;

// --- When ------------------------------------------------------------------------------------

/// From when until when the moon waxes.
const WAXES: (f32, f32) = (0.25, 2.2);
/// When the first cat springs out of it and the last does, how long one is in the air, and how long before it
/// springs its first clip starts: unseen until that is faded into, it is inside the moon then.
pub const LEAPS: (f32, f32) = (1.55, 3.0);
pub const LEAP: f32 = 1.0;
pub const LEAD: f32 = 0.3;
/// When the moon opens.
pub const OPENS: f32 = 4.0;
/// When the cats' second clip starts, which does all the rest of what they do.
pub const ATTENDS: f32 = 4.9;
/// When the moon starts to come down, and is down.
pub const SINKS: f32 = 5.4;
const TOUCHES: f32 = 6.6;
/// When the piece starts to be raised within it, and how long that takes.
pub const RISE_AT: f32 = 6.6;
pub const RISE: f32 = 0.45;
/// When the moon starts to draw back off it, and is where the piece bears it.
pub const DRAWS: f32 = 7.15;
const DRAWN: f32 = 8.65;
/// When the piece is awake.
pub const WAKES: f32 = 8.85;
/// When the first cat bows, by its clip, that does so before the others.
#[cfg(test)]
const BOWS: f32 = 9.2;
/// When the first cat goes, how much later the last does, and how long one is on its way.
pub const LEAVES: f32 = 10.6;
const LATEST: f32 = 0.42;
const HOP: f32 = 0.8;
/// Until when the camera stays on it, how long whatever is next waits, and how long the whole lasts.
pub const PLAYS: f32 = LEAVES + 1.7;
pub const HOLDS: f32 = LEAVES + 1.5;
pub const LENGTH: f32 = LEAVES + 2.3;

const DARK: Swell = Swell(0.0, 1.7, LEAVES + 0.7, LENGTH - 0.4);
const MOON: Swell = Swell(0.1, 0.7, LEAVES + 1.4, LENGTH - 0.05);
const DUST: Swell = Swell(0.6, 2.7, LEAVES + 0.7, LENGTH - 0.2);
const LIDS: Swell = Swell(OPENS, OPENS + 0.45, TOUCHES - 0.62, TOUCHES - 0.16);
const BLAZE: Swell = Swell(WAKES, WAKES + 0.24, WAKES + 0.5, WAKES + 1.7);
const AWAKE: Swell = Swell(WAKES, WAKES + 0.3, LEAVES + 0.7, LEAVES + 1.8);
const HAZE: Swell = Swell(0.4, 2.4, LEAVES + 0.6, LENGTH - 0.2);

/// How strong each part of it is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Night {
    /// How far the room's light is let down.
    pub dark: f32,
    /// How much of the moon is there, and how far it has waxed.
    pub moon: f32,
    pub waxed: f32,
    /// How far the ground has turned to dust.
    pub dust: f32,
    /// How far its eye is open, and how wide the slit in it: 0 closed to a line, 1 round.
    pub lids: f32,
    pub wide: f32,
    /// The light as the piece wakes, and what of that goes on in its eyes.
    pub blaze: f32,
    pub awake: f32,
    pub haze: f32,
    /// What is left of all of it once it was cut short.
    pub left: f32,
}

/// Until when it goes on, and what is left of it, `secs` after the move was shown: cut short, it stays as it was
/// and fades.
fn then(secs: f32, cut: Option<f32>) -> (f32, f32) {
    match cut {
        Some(cut) => (cut, 1.0 - smooth(0.0, CUT, secs - cut)),
        None => (secs, 1.0),
    }
}

impl Night {
    /// `secs` after the move was shown, having been cut short at `cut`, if it was.
    pub fn at(secs: f32, cut: Option<f32>) -> Night {
        let (then, left) = then(secs, cut);
        // It opens to a slit, and sees what it is to come down to.
        let sees = smooth(SINKS - 0.45, SINKS + 0.05, then);
        Night {
            dark: DARK.at(then) * left,
            moon: MOON.at(then) * left,
            waxed: smooth(WAXES.0, WAXES.1, then),
            dust: DUST.at(then) * left,
            lids: LIDS.at(then),
            wide: 0.10 + 0.90 * sees,
            blaze: BLAZE.at(then) * left,
            awake: AWAKE.at(then) * left,
            haze: HAZE.at(then) * left,
            left,
        }
    }

    /// How much light the moon gives.
    fn shines(&self) -> f32 {
        self.moon * (0.10 + 0.90 * self.waxed)
    }
}

/// When something comes at `at`, as the shaders are told, whose clock goes on as the scene fades: what had not come
/// when that was cut short never does.
fn comes(at: f32, cut: Option<f32>) -> f32 {
    const NEVER: f32 = 1e6;
    match cut {
        Some(cut) if cut < at => NEVER,
        _ => at,
    }
}

/// The way its eye looks (1 long), `faces` being the way to whoever looks at it and `above` how steeply they look
/// down on it: at them, to the one side, to the other, and down before it, as far as they can still see it.
fn looks(secs: f32, faces: Vec2, above: f32) -> Vec3 {
    let to = |from: f32, by: f32| smooth(OPENS + from, OPENS + from + 0.16, secs) * by;
    let aside = to(0.42, -0.50) + to(0.80, 0.98) + to(1.16, -0.48);
    let down = 0.62 * smooth(SINKS - 0.35, SINKS - 0.10, secs) - above.clamp(-0.1, 1.2);
    let level = Vec2::from_angle(aside).rotate(faces) * down.cos();
    Vec3::new(level.x, -down.sin(), level.y)
}

/// The way the sun on it comes from (1 long): from behind it, round its side, to over the shoulder of whoever
/// looks.
fn sun(waxed: f32, faces: Vec2) -> Vec3 {
    let round = PI * 0.985 + (0.42 - PI * 0.985) * waxed;
    let level = Vec2::from_angle(round).rotate(faces);
    Vec3::new(level.x, 0.12 + 0.30 * waxed, level.y).normalize()
}

// --- Where -----------------------------------------------------------------------------------

/// How large the moon is as it hangs and how high its middle is then, against how tall the piece is; and the same
/// as it stands on the ground about that.
const HANGS: (f32, f32) = (0.42, 1.60);
const STANDS: (f32, f32) = (0.58, 0.50);
/// How thick it is against how wide once it is the one the piece bears.
const FLAT: f32 = 0.15;

/// Where the moon is.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Orb {
    /// Its middle, from the piece's foot, and how far it reaches from there, in metres.
    pub at: Vec3,
    pub round: f32,
    /// How thick it is against that, the way the piece looks.
    pub thick: f32,
}

impl Orb {
    /// Over a piece so tall, where the air over the board is clear from so high.
    fn hanging(tall: f32, clear: f32) -> Orb {
        let round = tall * HANGS.0;
        Orb {
            at: Vec3::Y * (tall * HANGS.1).max(clear + round * 1.05),
            round,
            thick: 1.0,
        }
    }

    /// `secs` after the move was shown, `hangs` being where it hung and `borne` the one the piece bears.
    fn at(secs: f32, tall: f32, hangs: Orb, borne: Orb) -> Orb {
        // Slowly, as things fall there, and more slowly at the last.
        let down = smooth(SINKS, TOUCHES, secs);
        let down = down * (0.55 + 0.45 * down);
        let back = smooth(DRAWS, DRAWN, secs);
        let stands = Vec3::Y * tall * STANDS.1;
        let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
        Orb {
            at: hangs.at.lerp(stands, down).lerp(borne.at, back),
            round: mix(mix(hangs.round, tall * STANDS.0, down), borne.round, back),
            thick: mix(1.0, borne.thick, smooth(0.62, 0.98, back)),
        }
    }
}

/// How tall a cat is as it sits, against the piece; and how much smaller all of them are in an area that goes no
/// further from the piece than that, and how far one goes that has room for them as they are (against how tall
/// the piece is).
const SITS: f32 = 0.33;
const SMALLER: f32 = 0.56;
const NARROW: (f32, f32) = (0.68, 1.15);
/// How far its springing out of the moon throws it up before it falls, and its springing back over the piece's
/// head, against how tall the piece is.
const UP: f32 = 0.24;
const OVER: f32 = 3.0;
/// How far into the moon it starts, against how far that reaches.
const WITHIN: f32 = 0.50;
/// How large it is as it is taken in by the moon the piece bears, against its own size.
const SMALL: f32 = 0.16;

/// Where something is that springs from one place to another, `k` of the way (0 to 1): level all the while, and
/// up by so much at first.
fn arc(from: Vec3, to: Vec3, up: f32, k: f32) -> Vec3 {
    let y = from.y + up * k - (from.y + up - to.y) * k * k;
    from.lerp(to, k).with_y(y)
}

/// The way that goes there, and how steeply (radians).
fn steep(from: Vec3, to: Vec3, up: f32, k: f32) -> f32 {
    let rises = up - 2.0 * (from.y + up - to.y) * k;
    rises.atan2((to - from).xz().length().max(1e-4))
}

/// How many cats there are at the most.
pub const MOST: usize = 12;

/// One of them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Cat {
    /// Where it sits (from the piece's foot), and where in the moon it springs from.
    at: Vec3,
    from: Vec3,
    /// When it springs, when it is out through the moon's face, and how much later than the first it goes.
    springs: f32,
    out: f32,
    late: f32,
    /// How tall it is as it sits.
    tall: f32,
    /// How far from looking right at the piece it sits (radians).
    askew: f32,
}

/// Where each sits: the way round from whoever looks (degrees), and how far off, against how tall the piece is.
/// None right before it.
const PLACES: [(f32, f32); MOST] = [
    (52.0, 0.78),
    (-58.0, 0.80),
    (92.0, 0.74),
    (-100.0, 0.75),
    (138.0, 0.78),
    (-142.0, 0.80),
    (180.0, 0.76),
    (34.0, 1.02),
    (-37.0, 1.04),
    (74.0, 1.08),
    (-79.0, 1.06),
    (117.0, 1.05),
];
/// Where else it may sit where there is no room for it there (degrees more), and how near the piece it may.
const MOVED: [f32; 7] = [0.0, 9.0, -9.0, 18.0, -18.0, 28.0, -28.0];
const NEAREST: f32 = 0.52;
/// How much of the way round before the piece is kept clear, to either side (degrees).
const BEFORE: f32 = 26.0;
/// How much room one has round it, against how tall it is, and how far apart two are.
const ROOM: f32 = 0.42;
const APART: f32 = 1.05;

/// How tall the cats of a piece so tall are as they sit in its area: smaller in a small one.
fn sits(tall: f32, plot: &Plot) -> f32 {
    let ways = (0..24).map(|i| Vec2::from_angle(TAU * i as f32 / 24.0));
    let far = ways.map(|way| plot.ends(way).min(tall * 1.5)).sum::<f32>() / 24.0;
    let wide = smooth(NARROW.0, NARROW.1, far / tall);
    tall * SITS * (SMALLER + (1.0 - SMALLER) * wide)
}

/// Where the cats of a piece so tall sit, in its area, seen from there.
fn places(tall: f32, faces: Vec2, plot: &Plot, hangs: Orb) -> Vec<Cat> {
    let mut all: Vec<Cat> = Vec::new();
    let sits = sits(tall, plot);
    for (i, (round, off)) in PLACES.into_iter().enumerate() {
        let own = |n: u32| chance(91_001 + 16 * i as u32 + n);
        let high = sits * (0.92 + 0.16 * own(0));
        let free = MOVED.iter().find_map(|moved| {
            let round = round + moved + 5.0 * (own(1) - 0.5);
            let way = Vec2::from_angle(round.to_radians()).rotate(faces);
            let away = (tall * off).min(plot.ends(way) - high * ROOM * 1.3);
            let at = way * away;
            let clear = away > tall * NEAREST
                && (BEFORE..=360.0 - BEFORE).contains(&round.rem_euclid(360.0))
                && plot.depth(at) > high * ROOM
                && all
                    .iter()
                    .all(|c| c.at.xz().distance(at) > (c.tall + high) * 0.5 * APART);
            clear.then_some(at)
        });
        let Some(at) = free else { continue };
        let at = Vec3::new(at.x, 0.0, at.y);
        let way = (at.normalize_or_zero() - Vec3::Y * 0.22).normalize();
        all.push(Cat {
            at,
            from: hangs.at + way * hangs.round * WITHIN,
            tall: high,
            askew: (own(2) - 0.5) * 0.5,
            ..default()
        });
    }
    // Not one after another round it, neither as they come nor as they go.
    let many = all.len().max(2);
    for (i, cat) in all.iter_mut().enumerate() {
        let one = |step: usize| ((i * step) % many) as f32 / (many - 1) as f32;
        cat.springs = LEAPS.0 + (LEAPS.1 - LEAPS.0) * i as f32 / (many - 1) as f32;
        cat.late = LATEST * one(5).min(1.0);
        // It is through the moon's face where it is as far from its middle as that reaches.
        let out = |k: f32| arc(cat.from, cat.at, tall * UP, k).distance(hangs.at) > hangs.round;
        let k = (0..200).map(|n| n as f32 / 200.0).find(|k| out(*k));
        cat.out = cat.springs + LEAP * k.unwrap_or(0.2);
    }
    all
}

impl Cat {
    /// Where it is and how it is turned, `secs` after the move was shown, for a piece so tall that bears its moon
    /// there; its size is against its own. Nothing once it is gone.
    fn at(&self, secs: f32, tall: f32, borne: Vec3) -> Option<Transform> {
        let goes = secs - LEAVES - self.late;
        // A model looks along its -z.
        let turned = |way: Vec2, up: f32| {
            Quat::from_rotation_y((-way.x).atan2(-way.y)) * Quat::from_rotation_x(up)
        };
        let inward = Vec2::from_angle(self.askew).rotate(-self.at.xz().normalize_or(Vec2::Y));
        if goes < 0.0 {
            let k = ((secs - self.springs) / LEAP).clamp(0.0, 1.0);
            // Out from the moon, and round to it once it is down.
            let round = PI * smooth(LEAP + 0.16, LEAP + 0.72, secs - self.springs);
            let outward = self.at.xz().normalize_or(Vec2::Y);
            let way = Vec2::from_angle(round).rotate(outward);
            let way = Vec2::from_angle(self.askew * round / PI).rotate(way);
            let at = arc(self.from, self.at, tall * UP, k);
            return Some(Transform::from_translation(at).with_rotation(turned(way, 0.0)));
        }
        let k = goes / HOP;
        if k >= 1.0 {
            return None;
        }
        let at = arc(self.at, borne, tall * OVER, k);
        // Its clip has it stretched upward; over the top it comes level.
        let up = steep(self.at, borne, tall * OVER, k);
        let to = (borne - self.at).xz().normalize_or(inward);
        let way = inward.lerp(to, smooth(0.0, 0.25, k)).normalize_or(to);
        let tilted = (up - SPRINGS).clamp(-1.5, 0.45) * smooth(0.0, 0.3, k);
        let small = 1.0 + (SMALL - 1.0) * smooth(0.12, 0.95, k);
        Some(
            Transform::from_translation(at)
                .with_rotation(turned(way, tilted))
                .with_scale(Vec3::splat(small)),
        )
    }
}

/// How steeply its second clip has it stretched as it springs (radians).
const SPRINGS: f32 = 0.95;

// --- Materials -------------------------------------------------------------------------------

/// What every one of the shaders is told (each says what it reads of it).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Moonlit {
    /// Where the piece's foot is in the world, and the clock in seconds.
    pub foot: Vec4,
    /// How far the piece reaches and how tall it is, how far off the area's farthest corner is, and how tall a
    /// cat is as it sits.
    pub size: Vec4,
    /// The clock of what moves, which stops where the scene is cut short; what is left of all of it; how far the
    /// ground has turned to dust; and how much light the moon gives.
    pub now: Vec4,
    /// Where the moon is from the foot, and how far it reaches.
    pub orb: Vec4,
    /// The way it is flattened (1 long), and how thick it is that way against how wide.
    pub flat: Vec4,
    /// The way the sun on it comes from (1 long), and how much of the moon is there.
    pub sun: Vec4,
    /// The way its eye looks (1 long), and how far that is open.
    pub eye: Vec4,
    /// How wide the slit in it is, the light as the piece wakes, that of its eyes, and when it wakes.
    pub goes: Vec4,
    /// Where the moon it bears is from the foot, and how far that reaches.
    pub borne: Vec4,
    /// Where the moon hung, and when it is down.
    pub hung: Vec4,
    /// The moon's light and that of the eyes, linear.
    pub pale: Vec4,
    pub gaze: Vec4,
    /// Where the piece's eyes are from the foot (0 for the fourth: none).
    pub eyes: [Vec4; EYES],
    /// Where the area it is in lies, and what it keeps clear of (`Plot`).
    pub lies: Vec4,
    pub keeps: Vec4,
    /// Of each cat: where it sits (x, z), when it springs out of the moon (nought: no cat), and when it goes.
    pub cats: [Vec4; MOST],
    /// And where in the moon it springs from, and when it is out through its face.
    pub outs: [Vec4; MOST],
}

scene_material!(
    /// The moon's: solid, so drawn before what glitters about it and into the depth buffer.
    MoonMaterial,
    moonlit: Moonlit,
    true,
    MOON_SHADER,
    2.0,
    Some(Face::Back),
    true,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// The dust's on the ground.
    GroundMaterial,
    moonlit: Moonlit,
    false,
    GROUND_SHADER,
    1.0,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// That of what glitters, of what is kicked up and of the light about the moon and in the eyes.
    MotesMaterial,
    moonlit: Moonlit,
    true,
    MOTES_SHADER,
    5.0,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);

// --- The scene -------------------------------------------------------------------------------

/// How many motes hang in its light, trail after the cats as they come and as they go, are kicked up as one
/// lands, roll out as the moon comes down, fly up as the piece wakes, and shine.
const MOTES: [u32; 7] = [360, 600, 480, 108, 130, 150, 16];
/// Those of them that are told which they are.
const COUNTED: [usize; 4] = [1, 2, 3, 6];
/// The moon's light, and that of the eyes, where a look gives none.
const PALE: [f32; 3] = [0.76, 0.86, 1.0];
const GAZE: [f32; 3] = [0.62, 0.98, 0.16];
/// How bright the moon's light is on the piece, against the environment's own light on the table: where the moon is,
/// and from before the piece as it is looked at; and that of its eyes.
const MOONLIT: f32 = 1.05;
const FILL: f32 = 0.80;
const BRIGHT: f32 = 0.34;
/// The haze: how thick it is (how much of the light through as much of it as it reaches is lost, as a power of
/// e), and its color.
const THICK: f32 = 1.35;
const HAZY: Vec3 = Vec3::new(0.0046, 0.0060, 0.0100);

/// A part of it, under its `Rising`.
#[derive(Component, Debug, Clone)]
enum Part {
    Haze(Handle<AirMaterial>),
    Moon(Handle<MoonMaterial>),
    Ground(Handle<GroundMaterial>),
    Motes(Handle<MotesMaterial>),
    /// A cat, how large its model is drawn, and whether each of its clips has begun.
    Cat(Cat, f32, bool, bool),
    /// The moon's light, that from before the piece, and that of its eyes, each with its intensity at its
    /// brightest.
    Shine(f32),
    Fill(f32),
    Gaze(f32),
}

/// What the parts are made with, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    moons: ResMut<'w, Assets<MoonMaterial>>,
    grounds: ResMut<'w, Assets<GroundMaterial>>,
    motes: ResMut<'w, Assets<MotesMaterial>>,
}

/// The piece's eyes, from its foot, and the moon it bears: the look's, or one behind where most have their head.
fn features(rising: &Rising, look: &MoonlitLook) -> ([Vec4; EYES], Orb) {
    let mut of = [Vec4::ZERO; EYES];
    let many = look.eyes.len();
    for (to, at) in of.iter_mut().zip(rising.eyes.iter().take(many)) {
        *to = at.extend(1.0);
    }
    // Its middle, and a place on its rim.
    let borne = match rising.eyes.get(many..) {
        Some([middle, rim, ..]) => (*middle, middle.distance(*rim)),
        _ => (Vec3::new(0.0, rising.tall * 0.84, 0.0), rising.tall * 0.12),
    };
    let borne = Orb {
        at: borne.0,
        round: borne.1,
        thick: FLAT,
    };
    (of, borne)
}

/// The way the piece looks: from the moon it bears to its eyes.
fn ahead(eyes: &[Vec4; EYES], borne: Orb, faces: Vec2) -> Vec3 {
    let there = eyes.iter().filter(|e| e.w > 0.0);
    let way: Vec2 = there.map(|e| e.xz() - borne.at.xz()).sum();
    let way = way.normalize_or(faces);
    Vec3::new(way.x, 0.0, way.y)
}

/// Gives the scene that has just begun its parts, nothing of them to be seen yet.
#[allow(clippy::too_many_arguments)]
fn gather(
    mut commands: Commands,
    shared: Option<Res<Shared>>,
    (makers, meshes): (Option<Makers>, Option<ResMut<Assets<Mesh>>>),
    cast: Res<Cast>,
    (mut plots, airs): (Plots, Option<Airs>),
    begun: Query<(Entity, &Rising, &Transform, &ChildOf), Added<Rising>>,
    boards: Query<&GlobalTransform, Without<crate::map_zoom::Zooms>>,
    looker: Looker,
    (rooms, room): (Option<Res<Environments>>, Option<Res<Chosen>>),
) {
    let (Some(shared), Some(mut makers), Some(mut meshes)) = (shared, makers, meshes) else {
        return;
    };
    let Some(mut airs) = airs else { return };
    for (entity, rising, foot, on) in &begun {
        let Element::Moonlit(look) = &rising.element else {
            continue;
        };
        let world = boards
            .get(on.0)
            .map_or(rising.on_table(foot.translation), |b| {
                b.transform_point(foot.translation)
            });
        let plot = plots.of(rising, foot.translation, on.0);
        let faces = looker.faces(world);
        let (reach, tall) = (rising.reach, rising.tall);
        let hangs = Orb::hanging(tall, plot.clear());
        let actor = look.cats.as_ref().and_then(|asked| cast.of(asked));
        let actor = actor.filter(|a| a.tall > 0.0);
        let cats = match actor {
            Some(_) => places(tall, faces.0, &plot, hangs),
            None => Vec::new(),
        };
        let (eyes, borne) = features(rising, look);
        let mut moonlit = Moonlit {
            size: Vec4::new(reach, tall, plot.keeps.y, sits(tall, &plot)),
            flat: ahead(&eyes, borne, faces.0).extend(1.0),
            borne: borne.at.extend(borne.round),
            hung: hangs.at.extend(hangs.round),
            pale: linear(look.pale.unwrap_or(PALE)).extend(0.0),
            gaze: linear(look.gaze.unwrap_or(GAZE)).extend(0.0),
            eyes,
            lies: plot.lies,
            keeps: plot.keeps,
            ..default()
        };
        for (i, cat) in cats.iter().enumerate() {
            moonlit.cats[i] = Vec4::new(cat.at.x, cat.at.z, cat.springs, LEAVES + cat.late);
            moonlit.outs[i] = cat.from.extend(cat.out);
        }
        commands
            .entity(entity)
            .insert((faces, Seen(looker.above(world, rising), plot.clear())));
        let noise = || shared.noise.clone();
        let inside = || plot.inside.clone();
        let unseen = || (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        let (haze, air) = airs.make(&mut meshes, &shared, (rising, &plot));
        commands.spawn((Name::new("Haze"), Part::Haze(haze), air, ChildOf(entity)));
        let (middle, sheet) = plot.sheet();
        let ground = makers.grounds.add(GroundMaterial {
            moonlit,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("The moon's dust"),
            Part::Ground(ground.clone()),
            Mesh3d(meshes.add(Plane3d::new(Vec3::Y, sheet))),
            MeshMaterial3d(ground),
            Transform::from_xyz(middle.x, 0.0008, middle.y),
            unseen(),
            ChildOf(entity),
        ));
        let moon = makers.moons.add(MoonMaterial {
            moonlit,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("The moon"),
            Part::Moon(moon.clone()),
            Mesh3d(meshes.add(Sphere::new(1.0).mesh().uv(96, 64))),
            MeshMaterial3d(moon),
            Transform::default(),
            unseen(),
            ChildOf(entity),
        ));
        let motes = makers.motes.add(MotesMaterial {
            moonlit,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("What glitters in its light"),
            Part::Motes(motes.clone()),
            Mesh3d(meshes.add(counted(&MOTES, &COUNTED))),
            MeshMaterial3d(motes),
            Transform::default(),
            unseen(),
            ChildOf(entity),
        ));
        for (actor, cat) in actor.iter().flat_map(|a| cats.iter().map(move |c| (a, *c))) {
            actor.spawn(
                &mut commands,
                "A cat of the moon's",
                Part::Cat(cat, cat.tall / actor.tall, false, false),
                Transform::from_scale(Vec3::splat(UNSEEN)),
                entity,
            );
        }
        // A lamp of so many lumens gives so many lux at a distance: 1 / 4π of them over its square.
        let lux = rooms
            .as_ref()
            .zip(room.as_ref())
            .and_then(|(all, one)| all.chosen(one))
            .map_or(0.0, |room| room.key_light().illuminance);
        let away = reach.max(tall * 0.6);
        let lumens = lux * 2.0 * TAU * away * away;
        let mut lamp = |name: &'static str, part: Part, color: [f32; 3]| {
            commands.spawn((
                Name::new(name),
                part,
                PointLight {
                    color: Color::srgb(color[0], color[1], color[2]),
                    intensity: 0.0,
                    range: away * 8.0,
                    ..default()
                },
                Transform::from_xyz(0.0, tall, 0.0),
                ChildOf(entity),
            ));
        };
        let pale = look.pale.unwrap_or(PALE);
        lamp("The moon's light", Part::Shine(lumens * MOONLIT), pale);
        lamp(
            "The moon's light from before it",
            Part::Fill(lumens * FILL * 4.0),
            pale,
        );
        lamp(
            "The light of its eyes",
            Part::Gaze(lumens * BRIGHT),
            look.gaze.unwrap_or(GAZE),
        );
    }
}

/// How steeply the scene is looked down on (radians), and from how high over the foot the air is over all that
/// stands beside it.
#[derive(Component, Debug, Clone, Copy)]
struct Seen(f32, f32);

/// Draws the scene round each piece as it is now.
#[allow(clippy::type_complexity)]
fn draw(
    mut commands: Commands,
    makers: Option<Makers>,
    (cast, clips): (Res<Cast>, Option<Res<Assets<AnimationClip>>>),
    airs: Option<Airs>,
    scenes: Query<(&Rising, &GlobalTransform, &Faces, &Seen)>,
    mut parts: Query<(
        Entity,
        &mut Part,
        &ChildOf,
        &mut Transform,
        Option<&mut PointLight>,
    )>,
) {
    let (Some(mut makers), Some(mut airs)) = (makers, airs) else {
        return;
    };
    for (entity, mut part, of, mut at, lamp) in &mut parts {
        let Ok((rising, foot, faces, Seen(above, clear))) = scenes.get(of.0) else {
            continue;
        };
        let Element::Moonlit(look) = &rising.element else {
            continue;
        };
        let (secs, cut) = (rising.secs, rising.cut);
        let night = Night::at(secs, cut);
        let (then, left) = then(secs, cut);
        let foot = foot.translation();
        let toward = faces.0;
        let (reach, tall) = (rising.reach, rising.tall);
        let (eyes, borne) = features(rising, look);
        let hangs = Orb::hanging(tall, *clear);
        let orb = Orb::at(then, tall, hangs, borne);
        // Once the piece stands out of it, it is lit from before, and its moon behind it.
        let out = smooth(DRAWS, DRAWN, then);
        let now = |m: &mut Moonlit| {
            m.foot = foot.extend(secs);
            m.now = Vec4::new(then, left, night.dust, night.shines());
            m.orb = orb.at.extend(orb.round);
            m.flat.w = orb.thick;
            m.sun = sun(night.waxed, toward).extend(night.moon);
            m.eye = looks(then, toward, *above).extend(night.lids);
            m.goes = Vec4::new(night.wide, night.blaze, night.awake, comes(WAKES, cut));
            m.borne = borne.at.extend(borne.round);
            m.eyes = eyes;
            m.hung.w = hangs.round;
            m.gaze.w = comes(TOUCHES, cut);
        };
        let (bright, to) = match &mut *part {
            Part::Haze(h) => {
                let pale = linear(look.pale.unwrap_or(PALE));
                let gaze = linear(look.gaze.unwrap_or(GAZE));
                airs.now(h, foot, secs, |air| {
                    let wide = air.fills(reach);
                    let top = hangs.at.y + hangs.round * 1.5;
                    air.shape = Vec4::new(wide, wide * 0.85, 0.0, top);
                    air.body = HAZY.extend(THICK * night.haze / wide);
                    air.moves = Vec4::new(0.05 * then, 0.02 * tall * then, 0.9 / wide, 0.55);
                    air.grain.y = 2.0;
                    air.grain.w = 0.5;
                    air.lays.x = 0.45;
                    let shines = night.shines();
                    let near = pale * shines * (0.075 - 0.045 * out);
                    air.lit(0, orb.at, orb.round * 2.4, near);
                    let front = Vec3::Y * tall * 0.4;
                    air.lit(1, front, reach * 2.4, gaze * 0.055 * night.blaze);
                    let shaft = pale.lerp(gaze, 0.5 * night.lids) * shines * 0.085 * (1.0 - out);
                    air.shaft = [orb.at.extend(orb.round * 1.1), shaft.extend(0.0)];
                });
                continue;
            }
            Part::Ground(h) => {
                if let Some(mut m) = makers.grounds.get_mut(&*h) {
                    now(&mut m.moonlit);
                }
                continue;
            }
            Part::Moon(h) => {
                if let Some(mut m) = makers.moons.get_mut(&*h) {
                    now(&mut m.moonlit);
                }
                continue;
            }
            Part::Motes(h) => {
                if let Some(mut m) = makers.motes.get_mut(&*h) {
                    now(&mut m.moonlit);
                }
                continue;
            }
            Part::Cat(cat, size, leaps, attends) => {
                let actor = look.cats.as_ref().and_then(|asked| cast.of(asked));
                let clips = clips.as_deref();
                let seen = actor.is_some_and(|actor| {
                    let since = then - cat.springs + LEAD;
                    let seen = actor.plays(&mut commands, clips, entity, leaps, since);
                    let since = then - ATTENDS - cat.late;
                    actor.goes_on(&mut commands, clips, entity, attends, since) || seen
                });
                *at = match cat.at(then, tall, borne.at).filter(|_| seen) {
                    Some(there) => there.with_scale(there.scale * (*size * left).max(UNSEEN)),
                    None => Transform::from_translation(hangs.at)
                        .with_scale(Vec3::splat(UNSEEN * *size)),
                };
                continue;
            }
            Part::Shine(lumens) => {
                // The moon's, as far off as it hangs. About the piece it is unseen; borne, it is behind it.
                let near = 1.0 - 0.72 * smooth(SINKS, TOUCHES, then);
                let behind = Vec3::new(toward.x, 0.0, toward.y) * reach * 1.3 * out;
                let up = Vec3::Y * tall * 0.45 * out;
                (*lumens * night.shines() * near, orb.at - behind + up)
            }
            Part::Fill(lumens) => {
                let aside = Vec2::new(toward.y, -toward.x);
                let level = (toward * 1.5 - aside * 0.9) * reach.max(tall * 0.6);
                let there = 0.42 + 0.58 * out;
                let at = Vec3::new(level.x, tall * 1.5, level.y);
                (*lumens * night.shines() * there, at)
            }
            Part::Gaze(lumens) => {
                let out = Vec3::new(toward.x, 0.0, toward.y) * reach * 1.7;
                let bright = night.blaze.max(0.22 * night.awake);
                (*lumens * bright, out + Vec3::Y * tall * 0.75)
            }
        };
        at.translation = to;
        if let Some(mut lamp) = lamp {
            lamp.intensity = bright;
            if let Part::Shine(_) = &*part {
                // Through its eye, while that is open.
                let [pale, gaze] = [look.pale.unwrap_or(PALE), look.gaze.unwrap_or(GAZE)];
                let color = Vec3::from(pale).lerp(Vec3::from(gaze), 0.55 * night.lids);
                lamp.color = Color::srgb(color.x, color.y, color.z);
            }
        }
    }
}

pub struct MoonlitPlugin;

impl Plugin for MoonlitPlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (MOON_SHADER, include_bytes!("moonlit/moon.wesl").as_slice()),
            (
                GROUND_SHADER,
                include_bytes!("moonlit/ground.wesl").as_slice(),
            ),
            (
                MOTES_SHADER,
                include_bytes!("moonlit/motes.wesl").as_slice(),
            ),
        ] {
            files.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                shader,
            );
        }
        app.add_plugins((
            MaterialPlugin::<MoonMaterial>::default(),
            MaterialPlugin::<GroundMaterial>::default(),
            MaterialPlugin::<MotesMaterial>::default(),
        ))
        .add_systems(Update, (gather, draw).chain().after(crate::cast::Ready));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TALL: f32 = 0.074;

    fn moments() -> impl Iterator<Item = f32> {
        (0..=(LENGTH * 100.0) as u32).map(|i| i as f32 / 100.0)
    }

    /// A round area so far across, about a foot off its middle.
    fn round(far: f32) -> Plot {
        let off = Vec2::new(0.12, -0.08) * far;
        let on = (0..48).map(|i| Vec2::from_angle(TAU * i as f32 / 48.0) * far + off);
        Plot {
            polygons: vec![on.collect()],
            keeps: Vec4::new(far, far, 0.03, 0.0),
            ..default()
        }
    }

    fn hangs() -> Orb {
        Orb::hanging(TALL, 0.03)
    }

    fn borne() -> Orb {
        Orb {
            at: Vec3::new(0.0, 0.064, -0.012),
            round: 0.0094,
            thick: FLAT,
        }
    }

    fn cats(far: f32) -> Vec<Cat> {
        places(TALL, Vec2::Y, &round(far), hangs())
    }

    #[test]
    fn night_falls_the_moon_wanes_to_what_it_bears_and_nothing_of_it_is_left() {
        let start = Night::at(0.0, None);
        assert_eq!((start.dark, start.moon, start.dust), (0.0, 0.0, 0.0));
        assert_eq!((start.lids, start.blaze, start.haze), (0.0, 0.0, 0.0));
        // In this order: it is up before a cat springs, they are all down before it opens, it has closed before it is
        // down, and the piece is raised within it before it draws back.
        const { assert!(WAXES.0 < LEAPS.0 && LEAPS.1 + LEAP < OPENS + 0.05 && OPENS < SINKS) };
        const { assert!(LEAPS.1 + LEAP + 0.8 < ATTENDS + 0.05 && ATTENDS < SINKS) };
        const { assert!(TOUCHES <= RISE_AT && RISE_AT + RISE < DRAWS && DRAWN < WAKES) };
        const { assert!(WAKES < BOWS && BOWS + 1.0 < LEAVES) };
        const { assert!(LEAVES + LATEST + HOP < HOLDS && HOLDS < PLAYS && PLAYS < LENGTH) };
        let open = Night::at(SINKS - 0.1, None);
        assert_eq!(open.lids, 1.0);
        assert!(open.wide > 0.5 && Night::at(OPENS + 0.4, None).wide < 0.15);
        assert_eq!(Night::at(TOUCHES, None).lids, 0.0);
        let awake = Night::at(WAKES + 0.4, None);
        assert_eq!((awake.dark, awake.blaze, awake.awake), (1.0, 1.0, 1.0));
        let end = Night::at(LENGTH, None);
        assert_eq!((end.dark, end.moon, end.dust), (0.0, 0.0, 0.0));
        assert_eq!((end.blaze, end.awake, end.haze), (0.0, 0.0, 0.0));
    }

    #[test]
    fn the_scene_cut_short_fades_from_where_it_was() {
        let cut = SINKS + 0.5;
        let mut last = Night::at(cut, Some(cut));
        assert_eq!(last, Night::at(cut, None));
        for i in 1..=20 {
            let now = Night::at(cut + CUT * i as f32 / 20.0, Some(cut));
            assert!(now.dark <= last.dark && now.moon <= last.moon && now.dust <= last.dust);
            assert_eq!((now.waxed, now.blaze), (last.waxed, 0.0));
            last = now;
        }
        assert_eq!((last.dark, last.moon, last.left), (0.0, 0.0, 0.0));
        // What had not come by then never does.
        assert!(comes(WAKES, Some(cut)) > LENGTH + CUT);
        assert_eq!((comes(WAKES, None), comes(1.0, Some(cut))), (WAKES, 1.0));
    }

    #[test]
    fn nothing_in_it_flashes() {
        for t in moments() {
            let (a, b) = (Night::at(t, None), Night::at(t + 0.01, None));
            for (was, is) in [(a.dark, b.dark), (a.shines(), b.shines())] {
                assert!((is - was).abs() < 0.06, "at {t}");
            }
            assert!((a.blaze - b.blaze).abs() < 0.07 && (a.lids - b.lids).abs() < 0.06);
        }
        // Each comes up once.
        for of in [
            (|t| Night::at(t, None).blaze) as fn(f32) -> f32,
            |t| Night::at(t, None).lids,
            |t| Night::at(t, None).moon,
        ] {
            let ups = moments().filter(|t| of(*t) == 0.0 && of(t + 0.01) > 0.0);
            assert_eq!(ups.count(), 1);
        }
    }

    #[test]
    fn the_moon_stands_about_the_piece_as_that_is_raised_and_ends_as_the_one_it_bears() {
        let at = |t: f32| Orb::at(t, TALL, hangs(), borne());
        // Clear of what stands beside the area until it comes down.
        assert_eq!(at(SINKS), hangs());
        assert!(hangs().at.y - hangs().round > 0.03);
        assert!(Orb::hanging(TALL, 0.2).at.y - hangs().round > 0.2);
        // All of a piece as wide as most are is within it.
        for t in [RISE_AT, RISE_AT + RISE, DRAWS] {
            let orb = at(t);
            for (off, up) in [(0.018, 0.0), (0.018, 0.5), (0.012, 1.0)] {
                let p = Vec3::new(off, up * TALL, 0.0);
                assert!(p.distance(orb.at) < orb.round, "at {t}: {p}");
            }
        }
        // Off its feet first, and off its face last.
        let covers = |t: f32, p: Vec3| p.distance(at(t).at) < at(t).round;
        let (feet, face) = (Vec3::new(0.0, 0.004, 0.0), Vec3::new(0.0, 0.054, 0.013));
        let bared = |p: Vec3| moments().find(|t| *t > DRAWS && !covers(*t, p)).unwrap();
        assert!(bared(feet) + 0.2 < bared(face) && bared(face) < DRAWN);
        for t in [DRAWN, LENGTH] {
            let (orb, ends) = (at(t), borne());
            assert!(orb.at.distance(ends.at) < 1e-6 && (orb.round - ends.round).abs() < 1e-6);
            assert!((orb.thick - ends.thick).abs() < 1e-5);
        }
        for t in moments() {
            assert!(at(t).at.distance(at(t + 0.01).at) < 0.004, "at {t}");
        }
    }

    #[test]
    fn it_waxes_from_nothing_and_its_eye_looks_about_and_down() {
        let faces = Vec2::new(0.6, 0.8);
        let to = Vec3::new(faces.x, 0.0, faces.y);
        assert!(sun(0.0, faces).dot(to) < -0.98 && sun(1.0, faces).dot(to) > 0.7);
        let half = sun(0.55, faces);
        assert!(half.dot(to).abs() < 0.5);
        for above in [0.0_f32, 0.3, 0.8, 1.2] {
            let eye = to * above.cos() + Vec3::Y * above.sin();
            // Seen all the while by whoever looks, and at them as it opens.
            for t in moments() {
                let way = looks(t, faces, above);
                assert!(
                    (way.length() - 1.0).abs() < 1e-3 && way.dot(eye) > 0.6,
                    "at {t}"
                );
            }
            assert!(looks(OPENS + 0.3, faces, above).dot(eye) > 0.999);
            let aside = |t: f32| looks(t, faces, above).xz().normalize().perp_dot(faces);
            assert!(aside(OPENS + 0.7) * aside(OPENS + 1.05) < -0.1, "both ways");
            assert!(aside(SINKS).abs() < 1e-3, "and before it");
            assert!(looks(SINKS, faces, above).y < looks(OPENS + 0.3, faces, above).y - 0.3);
        }
    }

    #[test]
    fn the_cats_sit_in_the_area_apart_and_not_before_the_piece() {
        for (far, least) in [(0.13, MOST), (0.085, 8), (0.065, 6), (0.054, 5)] {
            let (plot, all) = (round(far), cats(far));
            assert!(all.len() >= least, "{far}: {}", all.len());
            for (i, cat) in all.iter().enumerate() {
                let at = cat.at.xz();
                assert!(plot.depth(at) > cat.tall * ROOM * 0.99, "{far}: {i}");
                assert!(at.length() > TALL * NEAREST && at.angle_to(Vec2::Y).abs() > 0.4);
                for other in &all[i + 1..] {
                    assert!(at.distance(other.at.xz()) > cat.tall * 0.9);
                }
            }
        }
        // And none at all where there is no room for one.
        assert!(cats(0.04).is_empty());
    }

    #[test]
    fn a_cat_comes_out_of_the_moon_sits_and_is_taken_in_by_the_one_the_piece_bears() {
        for cat in cats(0.13) {
            let at = |t: f32| cat.at(t, TALL, borne().at);
            // Within the moon until it springs, and out through its face a little after.
            let first = at(cat.springs).unwrap().translation;
            assert!(first.distance(hangs().at) < hangs().round * 0.6);
            assert!(cat.out > cat.springs + 0.05 && cat.out < cat.springs + 0.5 * LEAP);
            // Down on its place, its back to where it came from, then looking at the piece.
            let looks = |t: f32| (at(t).unwrap().rotation * Vec3::NEG_Z).xz();
            let out = cat.at.xz().normalize();
            let lands = cat.springs + LEAP;
            assert!(at(lands).unwrap().translation.distance(cat.at) < 1e-5);
            assert!(looks(lands).dot(out) > 0.99 && looks(lands + 1.0).dot(out) < -0.95);
            // Up over the piece's head, and in, small.
            let goes = LEAVES + cat.late;
            let way: Vec<_> = moments().filter(|t| *t > goes).filter_map(at).collect();
            assert!(way.iter().any(|w| w.translation.y > TALL));
            let last = way.last().unwrap();
            assert!(last.translation.distance(borne().at) < 0.006 && last.scale.x < 0.25);
            assert_eq!(at(goes + HOP + 0.001), None);
            for t in moments().filter(|t| *t > cat.springs && t + 0.01 < goes + HOP) {
                let (a, b) = (at(t).unwrap(), at(t + 0.01).unwrap());
                assert!(a.translation.distance(b.translation) < 0.004, "at {t}");
                assert!(a.rotation.angle_between(b.rotation) < 0.16, "at {t}");
            }
        }
    }

    #[test]
    fn its_shaders_have_its_numbers() {
        let motes = include_str!("moonlit/motes.wesl");
        let ground = include_str!("moonlit/ground.wesl");
        let moon = include_str!("moonlit/moon.wesl");
        let one = |name: &str, a: f32| format!("const {name}: f32 = {a:?};");
        for said in [
            one("LEAP", LEAP),
            one("HOP", HOP),
            one("UP", UP),
            one("OVER", OVER),
            one("LEAVES", LEAVES),
            one("BOWS", BOWS),
        ] {
            assert!(motes.contains(&said), "{said}");
        }
        assert!(ground.contains(&one("LEAP", LEAP)));
        for shader in [motes, ground, moon] {
            assert!(shader.contains(&format!("cats: array<vec4<f32>, {MOST}>")));
        }
        // How many of what trails there are to a cat, and of what it kicks up.
        for (name, kind) in [("COMING", 1), ("GOING", 2), ("KICKED", 3)] {
            let each = MOTES[kind] as usize / MOST;
            assert_eq!(each * MOST, MOTES[kind] as usize);
            assert!(motes.contains(&one(name, each as f32)), "{name}: {each}");
        }
    }
}
