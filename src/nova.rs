//! A piece that awakens out of a star, for a piece whose look says `nova` (format 102), in one of three acts
//! ([`Act`]), of which the third is the first two at once:
//!
//! - **`burst`**: a spark in the dark over the ground is a star, which swells with each of three beats, the
//!   ground breaking open under it; the piece is raised within it, unseen, and the star is torn apart from
//!   within and flung out over everything ([`Times::bursts`]).
//! - **`collapse`**: the same the other way about. All there is runs inward, to a black place over the ground with a
//!   ring of light round it, which grows until it hides the piece raised within it; and that falls in on itself,
//!   down into the piece's own heart (`heart`), which it lights.
//! - **`union`**: a sky of stars opens, a star is lit at the one side and a black one at the other, and they wheel
//!   about one another ([`wheel`]), nearer and faster, each drawing its light after it and the dark one feeding on
//!   the bright, until they meet ([`Times::meets`]) and are one, half of each, whirling; the piece is raised
//!   within that. It stops, and for a moment nothing moves. Then it opens as a fern does, along its own
//!   spiral, and is a galaxy about the piece, whose eyes light one after another ([`Times::opens`]); it wakes
//!   ([`Times::wakes`]), and all of it is wound up again, into its heart ([`Times::closes`]).
//!
//! It is told, waited for and looked at as a piece raised out of a sea is (`sea::Rising`, whose `Element` this
//! is): a move played meanwhile cuts it short, the camera is carried to it where it follows what is played, and
//! a player who has turned the pieces' motion off sees none of it.
//!
//! **What lies on the board keeps to the area** (`plot.rs`), and what is in the air goes past it only where that
//! is clear. Drawn by three shaders of our own: the star, the dark one and the one they become, each a ball that
//! is one from every side (`nova/orb.wesl`); the ground (`nova/ground.wesl`); and all that is in the air
//! (`nova/motes.wesl`). The haze that their light falls in is `air.rs`'s.
//!
//! **Nothing in it flashes**: each light comes up once, in no less than a fifth of a second, and dies down slowly.
//!
//! What is how strong when ([`Now`]) and where each is ([`Lay`]) have no systems in them.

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
use serde::Deserialize;

use crate::air::{AirMaterial, Airs};
use crate::appearance::NovaLook;
use crate::cast::{Faces, Looker};
use crate::environment::{Chosen, Environments};
use crate::masque::counted;
use crate::plot::{Plot, Plots};
use crate::sea::{CUT, Element, Rising, Shared, Swell, linear, smooth};
use crate::umbra::scene_material;

const ORB_SHADER: &str = "shaders/nova_orb.wesl";
const GROUND_SHADER: &str = "shaders/nova_ground.wesl";
const MOTES_SHADER: &str = "shaders/nova_motes.wesl";

/// How many eyes a look may give it.
pub const EYES: usize = 18;

// --- When ------------------------------------------------------------------------------------

/// Which of the three it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Act {
    #[default]
    Burst,
    Collapse,
    Union,
}

/// When each thing of an act happens, in seconds from the move being shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Times {
    /// How far the room's light is let down, how much haze there is, and how much of the sky.
    dark: Swell,
    haze: Swell,
    heaven: Swell,
    /// From when until when the star is lit and the dark one opens (never, both the same).
    star: (f32, f32),
    hole: (f32, f32),
    /// When the two meet, from when until when what they become grows, and when that stops.
    pub meets: f32,
    grows: (f32, f32),
    hush: f32,
    /// When the piece starts to be raised, hidden, and how long that takes.
    pub rise_at: f32,
    pub rise: f32,
    /// When what hides it is torn apart, or falls in; and how long that takes.
    pub bursts: f32,
    torn: f32,
    /// When the first of its eyes lights and the last does (never: only all at once), when it wakes, and when all of
    /// its eyes blaze, once it is still again.
    pub opens: Option<(f32, f32)>,
    pub wakes: f32,
    pub glares: f32,
    /// When what is left of it starts to go.
    pub closes: f32,
    /// Until when the camera stays on it, how long whatever is next waits, and how long the whole lasts.
    pub plays: f32,
    pub holds: f32,
    pub length: f32,
}

const NONE: Swell = Swell(1e6, 1e6 + 1.0, 2e6, 2e6 + 1.0);
const NEVER: f32 = 1e6;

const BURST: Times = Times {
    dark: Swell(0.0, 0.9, 3.2, 4.6),
    haze: Swell(0.2, 1.3, 3.0, 4.6),
    heaven: NONE,
    star: (0.12, 1.35),
    hole: (NEVER, NEVER + 1.0),
    meets: NEVER,
    grows: (NEVER, NEVER + 1.0),
    hush: NEVER,
    rise_at: 1.4,
    rise: 0.25,
    bursts: 1.7,
    torn: 0.85,
    opens: None,
    wakes: 2.05,
    glares: 2.95,
    closes: 3.3,
    plays: 4.2,
    holds: 3.9,
    length: 4.8,
};

const COLLAPSE: Times = Times {
    dark: Swell(0.0, 0.9, 3.4, 4.8),
    haze: Swell(0.1, 1.1, 2.6, 4.4),
    heaven: NONE,
    star: (NEVER, NEVER + 1.0),
    hole: (0.25, 1.4),
    rise_at: 1.45,
    bursts: 1.8,
    torn: 0.8,
    wakes: 2.55,
    glares: 3.35,
    closes: 3.6,
    plays: 4.4,
    holds: 4.1,
    length: 5.0,
    ..BURST
};

const UNION: Times = Times {
    dark: Swell(0.0, 1.4, 12.5, 13.9),
    haze: Swell(0.4, 2.4, 12.2, 13.8),
    heaven: Swell(0.1, 2.2, 12.4, 13.8),
    star: (0.4, 1.5),
    hole: (0.9, 2.0),
    meets: MEETS,
    grows: (5.75, 6.85),
    hush: 7.4,
    rise_at: 6.95,
    rise: 0.4,
    bursts: 7.8,
    torn: 1.35,
    opens: Some((9.5, 10.4)),
    wakes: 11.0,
    glares: 12.05,
    closes: 12.2,
    plays: 13.6,
    holds: 13.3,
    length: 14.2,
};

impl Act {
    pub const fn times(self) -> Times {
        match self {
            Act::Burst => BURST,
            Act::Collapse => COLLAPSE,
            Act::Union => UNION,
        }
    }

    /// As its shaders are told it.
    fn told(self) -> f32 {
        match self {
            Act::Burst => 0.0,
            Act::Collapse => 1.0,
            Act::Union => 2.0,
        }
    }
}

/// When the star of a burst beats, each time larger; and how long a beat takes to come and to go.
const BEATS: [f32; 3] = [0.42, 0.86, 1.22];
const BEAT: (f32, f32) = (0.10, 0.34);

/// How strong each part of it is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Now {
    /// How far the room's light is let down.
    pub dark: f32,
    haze: f32,
    /// How much of the sky is there.
    heaven: f32,
    /// How far the star and the dark one have grown, and what they become.
    star: f32,
    hole: f32,
    one: f32,
    /// How far what hides the piece is torn, or has fallen in.
    torn: f32,
    /// The light of that, what burns in the piece, that of its eyes, and that which runs through all of it as it
    /// wakes.
    blaze: f32,
    awake: f32,
    glare: f32,
    flare: f32,
    /// How far all of it has gone.
    closed: f32,
    /// What is left of it once it was cut short.
    left: f32,
}

/// Until when it goes on, and what is left of it, `secs` after the move was shown: cut short, it stays as it was
/// and fades.
fn then(secs: f32, cut: Option<f32>) -> (f32, f32) {
    match cut {
        Some(cut) => (cut, 1.0 - smooth(0.0, CUT, secs - cut)),
        None => (secs, 1.0),
    }
}

impl Now {
    /// `secs` after the move was shown, having been cut short at `cut`, if it was.
    pub fn at(act: Act, secs: f32, cut: Option<f32>) -> Now {
        let (then, left) = then(secs, cut);
        let of = act.times();
        let grown = |(starts, ends): (f32, f32)| smooth(starts, ends, then);
        let gone = smooth(of.meets - 0.35, of.meets + 0.12, then);
        let last = of.length - 0.15;
        let (blaze, flare) = match act {
            Act::Union => (
                Swell(of.bursts, of.bursts + 0.4, of.bursts + 0.8, of.bursts + 2.6),
                Swell(of.wakes, of.wakes + 0.35, of.wakes + 0.6, of.closes + 0.8),
            ),
            _ => (
                Swell(
                    of.bursts,
                    of.bursts + 0.35,
                    of.bursts + 0.6,
                    of.closes + 0.4,
                ),
                NONE,
            ),
        };
        Now {
            dark: of.dark.at(then) * left,
            haze: of.haze.at(then) * left,
            heaven: of.heaven.at(then) * left,
            star: grown(of.star) * (1.0 - gone),
            hole: grown(of.hole) * (1.0 - gone),
            one: grown(of.grows),
            torn: ((then - of.bursts) / of.torn).clamp(0.0, 1.0),
            blaze: blaze.at(then) * left,
            awake: Swell(of.wakes, of.wakes + 0.3, of.closes + 0.2, last).at(then) * left,
            glare: Swell(of.glares, of.glares + 0.3, of.closes + 0.7, last).at(then) * left,
            flare: flare.at(then) * left,
            closed: smooth(of.closes, last, then),
            left,
        }
    }
}

/// How far a star beats at a moment (0 to 1).
fn beats(secs: f32) -> f32 {
    let one = |at: f32| {
        smooth(at, at + BEAT.0, secs) * (1.0 - smooth(at + BEAT.0, at + BEAT.0 + BEAT.1, secs))
    };
    BEATS.into_iter().map(one).fold(0.0, f32::max)
}

/// When something comes at `at`, as the shaders are told, whose clock goes on as the scene fades: what had not come
/// when that was cut short never does.
fn comes(at: f32, cut: Option<f32>) -> f32 {
    match cut {
        Some(cut) if cut < at => NEVER,
        _ => at,
    }
}

/// How brightly the `which`th of so many eyes shines (0 to 1): each as it lights, and then a part of that until the
/// piece moves to wake; and all of them once it is still again, for each is lit where it is at rest.
fn gleams(act: Act, which: usize, many: usize, secs: f32, now: &Now) -> f32 {
    let of = act.times();
    let Some((first, last)) = of.opens else {
        return now.glare;
    };
    let at = first + (last - first) * which as f32 / (many.max(2) - 1) as f32;
    let lit = smooth(at, at + 0.22, secs) * (1.0 - 0.55 * smooth(at + 0.22, at + 0.75, secs));
    let still = 1.0 - smooth(of.wakes - 0.40, of.wakes - 0.12, secs);
    (lit * still * now.left).max(now.glare)
}

// --- Where -----------------------------------------------------------------------------------

/// When the two start to wheel, and meet.
const WHEELS: f32 = 0.4;
const MEETS: f32 = 6.2;
/// How often they go round: evenly, and the more the nearer they are.
const SLOW: f32 = 0.40;
const FAST: f32 = 2.85;
/// How far the ring they go in leans, against how tall the piece is, and which way (radians).
const LEANS: f32 = 0.15;
const LEANT: f32 = 0.6;

/// How far round they have gone (radians) and how far apart they still are (1 to 0), at a moment.
fn wheel(secs: f32) -> (f32, f32, f32) {
    let u = ((secs - WHEELS) / (MEETS - WHEELS)).clamp(0.0, 1.0);
    let more = u * u * u;
    (TAU * (SLOW * u + FAST * more), 1.0 - more, u)
}

/// A ball: its middle, from the piece's foot, and how far it reaches from there, in metres.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Orb {
    at: Vec3,
    round: f32,
}

/// Where a scene is laid out, on its `Rising`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
struct Lay {
    act: Act,
    tall: f32,
    /// What hides the piece while it is raised.
    covers: Orb,
    /// How far from the middle the two start, how high, and which way round the star does (radians).
    apart: f32,
    low: f32,
    round: f32,
    /// How far out the galaxy goes.
    wide: f32,
    /// Where the piece's own heart is.
    heart: Vec3,
}

/// How high the middle of what hides the piece is, against how tall that is.
const MIDDLE: f32 = 0.46;
/// How large the star and the dark one are as they wheel, against how tall the piece is.
const SMALL: (f32, f32) = (0.185, 0.155);
/// How far the galaxy goes, the same.
const GALAXY: f32 = 1.75;

impl Lay {
    /// For a piece that reaches so far and is so tall, looked at from that way.
    fn of(act: Act, (reach, tall): (f32, f32), heart: Vec3, faces: Vec2, plot: &Plot) -> Lay {
        let middle = Vec2::new(0.0, tall * MIDDLE);
        // Its feet, its flanks and its head are within it.
        let holds = [(1.0, 0.03), (1.0, 0.45), (0.55, 1.0)];
        let round = holds.map(|(out, up)| Vec2::new(reach * out, tall * up).distance(middle));
        let covers = Orb {
            at: Vec3::new(0.0, middle.y, 0.0),
            round: round.into_iter().fold(0.0, f32::max) * 1.05,
        };
        // As far as the area goes to either side, within bounds.
        let side = Vec2::new(faces.y, -faces.x);
        let ends = plot.ends(side).min(plot.ends(-side)) * 0.80;
        let apart = ends.clamp(tall * 0.62, tall * 1.05);
        let over = plot.clear() + tall * (SMALL.0 + LEANS);
        Lay {
            act,
            tall,
            covers,
            apart,
            // Over what stands beside the area, where it is not too high to be seen with the ground.
            low: over.clamp(tall * 0.52, tall * 0.85),
            round: side.to_angle(),
            wide: tall * GALAXY,
            heart,
        }
    }

    /// Where the star (`side` 0) or the dark one (1) is as they wheel.
    fn wheeling(&self, side: f32, secs: f32) -> Vec3 {
        let (round, out, u) = wheel(secs);
        let a = self.round + round + PI * side;
        let lean = LEANS * self.tall * (a - self.round + LEANT).sin() * (1.0 - u);
        let y = self.low + (self.covers.at.y - self.low) * u * u + lean;
        let r = self.apart * out;
        Vec3::new(a.cos() * r, y, a.sin() * r)
    }

    /// The star, the dark one, and what they become, and how much of each is there (0 to 1).
    fn orbs(&self, secs: f32, now: &Now) -> [(Orb, f32); 3] {
        let Orb { at, round } = self.covers;
        let none = (self.covers, 0.0);
        match self.act {
            Act::Burst => {
                // Comes down as it grows, a little more with each beat, and is flung out as it is torn.
                let grown = 0.10 + 0.90 * now.star;
                let beat = 1.0 + 0.12 * beats(secs) * (1.0 - 0.5 * now.star);
                let flung = 1.0 + 0.75 * (1.0 - (1.0 - now.torn) * (1.0 - now.torn));
                let up = Vec3::Y * self.tall * 0.30 * (1.0 - now.star);
                let there = smooth(0.0, 0.06, now.star) * (1.0 - smooth(0.8, 1.0, now.torn));
                let star = Orb {
                    at: at + up,
                    round: round * grown * beat * flung,
                };
                [(star, there * now.left), none, none]
            }
            Act::Collapse => {
                // Slowly at first, and then not.
                let fell = now.torn * now.torn * (3.0 - 2.0 * now.torn);
                let hole = Orb {
                    at: at.lerp(self.heart, smooth(0.15, 0.9, now.torn)),
                    round: round * now.hole * (1.0 - fell),
                };
                let there = smooth(0.0, 0.04, now.hole) * (1.0 - smooth(0.96, 1.0, now.torn));
                [none, (hole, there * now.left), none]
            }
            Act::Union => {
                let two = [(0.0, now.star, SMALL.0), (1.0, now.hole, SMALL.1)];
                let [star, hole] = two.map(|(side, grown, size)| {
                    let orb = Orb {
                        at: self.wheeling(side, secs),
                        round: self.tall * size * grown,
                    };
                    (orb, smooth(0.0, 0.05, grown) * now.left)
                });
                // It draws in as everything stops, and is flung out as it opens.
                let of = self.act.times();
                let held = 1.0 - 0.07 * smooth(of.hush - 0.25, of.bursts - 0.05, secs);
                let flung = held + 0.55 * now.torn;
                let one = Orb {
                    at,
                    round: round * (0.12 + 0.88 * now.one) * flung,
                };
                let there = smooth(0.0, 0.05, now.one) * (1.0 - smooth(0.9, 1.0, now.torn));
                [star, hole, (one, there * now.left)]
            }
        }
    }

    /// How far round what they become has whirled, and the galaxy after it (radians): it stops before it opens.
    fn whirled(&self, secs: f32) -> f32 {
        let of = self.act.times();
        let after = (secs - of.bursts).max(0.0);
        // Fast as it is flung out, and slower and slower.
        11.0 * smooth(of.grows.0 - 0.3, of.hush, secs) + 0.42 * after + 1.5 * (1.0 - (-after).exp())
    }
}

// --- Materials -------------------------------------------------------------------------------

/// What every one of the shaders is told (each says what it reads of it).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Nova {
    /// Where the piece's foot is in the world, and the clock in seconds.
    pub foot: Vec4,
    /// How far the piece reaches and how tall it is, how far off the area's farthest corner is, and how far out the
    /// galaxy goes.
    pub size: Vec4,
    /// The clock of what moves, which stops where the scene is cut short; what is left of all of it; which act it
    /// is; and how much of the sky is there.
    pub now: Vec4,
    /// The light as the piece is laid bare, what burns in it, how far all of it has gone, and the light as it wakes.
    pub goes: Vec4,
    /// When it is laid bare, when it wakes, when all of it starts to go, and how far round it has whirled.
    pub when: Vec4,
    /// The star, the dark one and what they become: where each is from the foot, and how far it reaches.
    pub orbs: [Vec4; 3],
    /// Of each: how much of it is there, and how far it is torn.
    pub states: [Vec4; 3],
    /// How the two wheel: how far apart, from how high to how high, and which way round the star starts.
    pub orbit: Vec4,
    /// The way to whoever looks, from above them (1 long), and which of the three a ball is.
    pub axis: Vec4,
    /// Where the piece's heart is from the foot.
    pub heart: Vec4,
    /// The two lights, linear.
    pub hot: Vec4,
    pub cold: Vec4,
    /// Where the piece's eyes are from the foot, and how brightly each shines.
    pub eyes: [Vec4; EYES],
    /// Where the area it is in lies, and what it keeps clear of (`Plot`).
    pub lies: Vec4,
    pub keeps: Vec4,
}

scene_material!(
    /// That of the star, of the dark one and of what they become: solid, so drawn before what glitters about them
    /// and into the depth buffer.
    OrbMaterial,
    nova: Nova,
    true,
    ORB_SHADER,
    2.0,
    Some(Face::Back),
    true,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// The ground's.
    GroundMaterial,
    nova: Nova,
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
    /// That of all that is in the air.
    MotesMaterial,
    nova: Nova,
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

/// How many motes there are of each kind, by act: stars in the sky, what is drawn in, what is flung out, the
/// galaxy's, gas (the smoke of a star that burst, and the sheets the galaxy is laid of), the two trails', and lights.
const fn motes(act: Act) -> [u32; 7] {
    match act {
        Act::Burst => [0, 0, 620, 0, 26, 0, LIGHTS],
        Act::Collapse => [0, 720, 130, 0, 0, 0, LIGHTS],
        Act::Union => [420, 320, 420, 1900, SHEETS, 2 * TRAIL, LIGHTS],
    }
}
/// How many pieces each trail is made of, and how many lights there are: the eyes, and six more.
const TRAIL: u32 = 56;
const SHEETS: u32 = 11;
const LIGHTS: u32 = EYES as u32 + 6;
/// Those of them that are told which they are.
const COUNTED: [usize; 3] = [4, 5, 6];
/// The two lights, where a look gives none.
const HOT: [f32; 3] = [1.0, 0.52, 0.16];
const COLD: [f32; 3] = [0.42, 0.40, 1.0];
/// How bright each lamp is on the piece at its brightest, against the environment's own light on the table: the
/// star's, the dark one's, and what falls on it from before.
const HOTLY: f32 = 1.10;
const COLDLY: f32 = 0.80;
const FILL: f32 = 0.95;
/// The haze: how thick it is (how much of the light through as much of it as it reaches is lost, as a power of
/// e), and its color.
const THICK: f32 = 1.25;
const HAZY: Vec3 = Vec3::new(0.0062, 0.0046, 0.0092);

/// A part of it, under its `Rising`.
#[derive(Component, Debug, Clone)]
enum Part {
    Haze(Handle<AirMaterial>),
    Orb(Handle<OrbMaterial>),
    Ground(Handle<GroundMaterial>),
    Motes(Handle<MotesMaterial>),
    /// The star's light, the dark one's and that from before the piece, each with its intensity at its brightest.
    Hot(f32),
    Cold(f32),
    Fill(f32),
}

/// What the parts are made with, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    orbs: ResMut<'w, Assets<OrbMaterial>>,
    grounds: ResMut<'w, Assets<GroundMaterial>>,
    motes: ResMut<'w, Assets<MotesMaterial>>,
}

/// How far over whoever looks what the two become shows its spiral (radians): so that it is seen from above, too.
const ABOVE: f32 = 0.50;

/// Gives the scene that has just begun its parts, nothing of them to be seen yet.
#[allow(clippy::too_many_arguments)]
fn gather(
    mut commands: Commands,
    shared: Option<Res<Shared>>,
    (makers, meshes): (Option<Makers>, Option<ResMut<Assets<Mesh>>>),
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
        let Element::Nova(look) = &rising.element else {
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
        let lay = Lay::of(look.act, (reach, tall), heart(rising, look), faces.0, &plot);
        let nova = Nova {
            size: Vec4::new(reach, tall, plot.keeps.y.max(reach), lay.wide),
            now: Vec4::new(0.0, 1.0, look.act.told(), 0.0),
            orbit: Vec4::new(lay.apart, lay.low, lay.covers.at.y, lay.round),
            axis: axis(faces.0).extend(0.0),
            heart: lay.heart.extend(1.0),
            hot: linear(look.hot.unwrap_or(HOT)).extend(0.0),
            cold: linear(look.cold.unwrap_or(COLD)).extend(0.0),
            lies: plot.lies,
            keeps: plot.keeps,
            ..default()
        };
        commands.entity(entity).insert((faces, lay));
        let noise = || shared.noise.clone();
        let inside = || plot.inside.clone();
        let unseen = || (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        let (haze, air) = airs.make(&mut meshes, &shared, (rising, &plot));
        commands.spawn((Name::new("Haze"), Part::Haze(haze), air, ChildOf(entity)));
        let (middle, sheet) = plot.sheet();
        let ground = makers.grounds.add(GroundMaterial {
            nova,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("The ground"),
            Part::Ground(ground.clone()),
            Mesh3d(meshes.add(Plane3d::new(Vec3::Y, sheet))),
            MeshMaterial3d(ground),
            Transform::from_xyz(middle.x, 0.0008, middle.y),
            unseen(),
            ChildOf(entity),
        ));
        let (balls, named): (&[usize], _) = match look.act {
            Act::Burst => (&[0], "A star"),
            Act::Collapse => (&[1], "A dark star"),
            Act::Union => (&[0, 1, 2], "A star of two"),
        };
        let ball = meshes.add(Sphere::new(1.0).mesh().uv(96, 64));
        for which in balls {
            let mut nova = nova;
            nova.axis.w = *which as f32;
            let orb = makers.orbs.add(OrbMaterial {
                nova,
                noise: noise(),
                inside: inside(),
            });
            commands.spawn((
                Name::new(named),
                Part::Orb(orb.clone()),
                Mesh3d(ball.clone()),
                MeshMaterial3d(orb),
                Transform::default(),
                unseen(),
                ChildOf(entity),
            ));
        }
        let all = makers.motes.add(MotesMaterial {
            nova,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("What is in the air"),
            Part::Motes(all.clone()),
            Mesh3d(meshes.add(counted(&motes(look.act), &COUNTED))),
            MeshMaterial3d(all),
            Transform::default(),
            unseen(),
            ChildOf(entity),
        ));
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
        let (hot, cold) = (look.hot.unwrap_or(HOT), look.cold.unwrap_or(COLD));
        let part = |a: f32, b: f32| 0.55 * a + 0.45 * b;
        let (fills, last) = match look.act {
            Act::Burst => (hot.map(|c| part(c, 1.0)), FILL),
            Act::Collapse => (cold.map(|c| part(c, 1.0)), FILL),
            Act::Union => ([0, 1, 2].map(|i| part(hot[i], part(cold[i], 1.0))), FILL),
        };
        lamp("The star's light", Part::Hot(lumens * HOTLY), hot);
        lamp("The dark one's light", Part::Cold(lumens * COLDLY), cold);
        lamp(
            "Light from before it",
            Part::Fill(lumens * last * 4.0),
            fills,
        );
    }
}

/// The way whoever looks from there sees most of the spiral of what the two become.
fn axis(faces: Vec2) -> Vec3 {
    let level = faces.normalize_or(Vec2::Y) * ABOVE.cos();
    Vec3::new(level.x, ABOVE.sin(), level.y)
}

/// Where the piece's heart is from its foot: the look's, after its eyes, or where most have theirs.
fn heart(rising: &Rising, look: &NovaLook) -> Vec3 {
    let given = look
        .heart
        .and_then(|_| rising.eyes.get(look.eyes.len()).copied());
    given.unwrap_or(Vec3::Y * rising.tall * 0.55)
}

/// Draws the scene round each piece as it is now.
#[allow(clippy::type_complexity)]
fn draw(
    makers: Option<Makers>,
    airs: Option<Airs>,
    scenes: Query<(&Rising, &GlobalTransform, &Faces, &Lay)>,
    mut parts: Query<(&Part, &ChildOf, &mut Transform, Option<&mut PointLight>)>,
) {
    let (Some(mut makers), Some(mut airs)) = (makers, airs) else {
        return;
    };
    for (part, of, mut at, lamp) in &mut parts {
        let Ok((rising, foot, faces, lay)) = scenes.get(of.0) else {
            continue;
        };
        let Element::Nova(look) = &rising.element else {
            continue;
        };
        let (secs, cut) = (rising.secs, rising.cut);
        let now = Now::at(look.act, secs, cut);
        let (then, left) = then(secs, cut);
        let (foot, toward) = (foot.translation(), faces.0);
        let (reach, tall) = (rising.reach, rising.tall);
        let orbs = lay.orbs(then, &now);
        let times = look.act.times();
        let tell = |m: &mut Nova| {
            m.foot = foot.extend(secs);
            m.now = Vec4::new(then, left, look.act.told(), now.heaven);
            m.goes = Vec4::new(now.blaze, now.awake, now.closed, now.flare);
            let [bursts, wakes, closes] =
                [times.bursts, times.wakes, times.closes].map(|t| comes(t, cut));
            m.when = Vec4::new(bursts, wakes, closes, lay.whirled(then));
            for (i, (orb, there)) in orbs.iter().enumerate() {
                m.orbs[i] = orb.at.extend(orb.round);
                // The two that become one are not torn themselves.
                let whole = look.act == Act::Union && i < 2;
                let torn = if whole { 0.0 } else { now.torn };
                m.states[i] = Vec4::new(*there, torn, 0.0, 0.0);
            }
            let many = look.eyes.len().min(EYES);
            for (i, eye) in rising.eyes.iter().take(many).enumerate() {
                m.eyes[i] = eye.extend(gleams(look.act, i, many, then, &now));
            }
        };
        let ahead = Vec3::new(toward.x, 0.0, toward.y);
        let [(star, starry), (hole, holed), (one, whole)] = orbs;
        let (bright, to) = match part {
            Part::Haze(h) => {
                let hot = linear(look.hot.unwrap_or(HOT));
                let cold = linear(look.cold.unwrap_or(COLD));
                airs.now(h, foot, secs, |air| {
                    let wide = air.fills(reach);
                    let top = tall * 1.9;
                    air.shape = Vec4::new(wide, wide * 0.9, 0.0, top);
                    air.body = HAZY.extend(THICK * now.haze / wide);
                    // What falls in winds the air up, and what bursts lets it go.
                    let turns = match look.act {
                        Act::Burst => 0.06 * then,
                        Act::Collapse => 0.35 * then,
                        Act::Union => 0.12 * then + 0.16 * wheel(then).0,
                    };
                    air.moves = Vec4::new(turns, 0.02 * tall * then, 0.95 / wide, 0.60);
                    air.grain.y = 1.8;
                    air.grain.w = 0.35;
                    air.lays = Vec4::new(0.40, 0.0, 0.0, 0.9);
                    let burst = Vec3::Y * tall * MIDDLE;
                    let (a, b) = match look.act {
                        Act::Burst => {
                            let glows = 0.10 * now.star * (1.0 - now.torn) + 0.15 * now.blaze;
                            ((star.at, tall * 1.2, glows), (burst, tall, 0.0))
                        }
                        Act::Collapse => {
                            let glows = 0.10 * now.hole * (1.0 - now.torn);
                            let lit = (lay.heart, tall * 0.8, 0.10 * now.awake);
                            (lit, (hole.at, tall * 1.1, glows))
                        }
                        Act::Union => {
                            let open = 0.09 * now.blaze + 0.07 * now.flare;
                            let near = |orb: Orb, there: f32| {
                                if there > 0.05 {
                                    (orb.at, tall * 0.62, 0.085 * there)
                                } else {
                                    (one.at, tall * 1.35, 0.045 * whole + open)
                                }
                            };
                            (near(star, starry * now.star), near(hole, holed * now.hole))
                        }
                    };
                    air.lit(0, a.0, a.1, hot * a.2 * left);
                    air.lit(1, b.0, b.1, cold * b.2 * left);
                });
                continue;
            }
            Part::Ground(h) => {
                if let Some(mut m) = makers.grounds.get_mut(h) {
                    tell(&mut m.nova);
                }
                continue;
            }
            Part::Orb(h) => {
                if let Some(mut m) = makers.orbs.get_mut(h) {
                    tell(&mut m.nova);
                }
                continue;
            }
            Part::Motes(h) => {
                if let Some(mut m) = makers.motes.get_mut(h) {
                    tell(&mut m.nova);
                }
                continue;
            }
            Part::Hot(lumens) => match look.act {
                // Behind the piece once that is bare, for it to stand before.
                Act::Burst => {
                    let bright = now.star * (1.0 - now.torn) * 0.7 + now.blaze;
                    let behind = -ahead * reach * 1.5 * smooth(0.0, 0.5, now.torn);
                    let up = Vec3::Y * tall * 0.35;
                    (lumens * bright * left, star.at + behind + up)
                }
                // What it has swallowed burns in it.
                Act::Collapse => (
                    lumens * 0.42 * now.awake,
                    lay.heart + Vec3::Y * tall * 0.35 + ahead * reach * 0.4,
                ),
                Act::Union => {
                    let side = Vec3::new(-toward.y, 0.0, toward.x) * reach * 1.7;
                    let open = now.blaze.max(now.flare).max(0.5 * now.torn) * (1.0 - now.closed);
                    let after = one.at + side - ahead * reach * 0.7 + Vec3::Y * tall * 0.25;
                    (
                        lumens * (0.40 * starry * now.star + 0.95 * open * left),
                        star.at.lerp(after, smooth(0.0, 0.3, now.torn)),
                    )
                }
            },
            Part::Cold(lumens) => match look.act {
                Act::Burst => (0.0, Vec3::Y * tall),
                Act::Collapse => {
                    let bright = 0.75 * now.hole * (1.0 - now.torn) + 0.55 * now.blaze;
                    (
                        lumens * bright * left,
                        Vec3::Y * tall * 1.15 - ahead * reach * 1.2,
                    )
                }
                Act::Union => {
                    let side = Vec3::new(toward.y, 0.0, -toward.x) * reach * 1.7;
                    let open = now.blaze.max(now.flare).max(0.5 * now.torn) * (1.0 - now.closed);
                    let after = one.at + side - ahead * reach * 0.7 + Vec3::Y * tall * 0.25;
                    (
                        lumens * (0.40 * holed * now.hole + 1.10 * open * left),
                        hole.at.lerp(after, smooth(0.0, 0.3, now.torn)),
                    )
                }
            },
            Part::Fill(lumens) => {
                let aside = Vec2::new(toward.y, -toward.x);
                let level = (toward * 1.6 - aside * 0.8) * reach.max(tall * 0.6);
                let bare = smooth(0.1, 0.7, now.torn) * (1.0 - now.closed);
                let bright = 0.40 * bare + 0.60 * now.blaze.max(now.flare) * bare;
                (
                    lumens * bright * left,
                    Vec3::new(level.x, tall * 1.5, level.y),
                )
            }
        };
        at.translation = to;
        if let Some(mut lamp) = lamp {
            lamp.intensity = bright;
        }
    }
}

pub struct NovaPlugin;

impl Plugin for NovaPlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (ORB_SHADER, include_bytes!("nova/orb.wesl").as_slice()),
            (GROUND_SHADER, include_bytes!("nova/ground.wesl").as_slice()),
            (MOTES_SHADER, include_bytes!("nova/motes.wesl").as_slice()),
        ] {
            files.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                shader,
            );
        }
        app.add_plugins((
            MaterialPlugin::<OrbMaterial>::default(),
            MaterialPlugin::<GroundMaterial>::default(),
            MaterialPlugin::<MotesMaterial>::default(),
        ))
        .add_systems(Update, (gather, draw).chain().after(crate::cast::Ready));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACTS: [Act; 3] = [Act::Burst, Act::Collapse, Act::Union];
    /// How far a piece reaches and how tall it is.
    const PIECE: (f32, f32) = (0.026, 0.062);

    fn moments(act: Act) -> impl Iterator<Item = f32> {
        (0..=(act.times().length * 100.0) as u32).map(|i| i as f32 / 100.0)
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

    fn lay(act: Act, far: f32) -> Lay {
        let heart = Vec3::new(0.0, 0.034, 0.006);
        Lay::of(act, PIECE, heart, Vec2::Y, &round(far))
    }

    #[test]
    fn each_goes_through_its_times_in_order_and_nothing_of_it_is_left() {
        for act in ACTS {
            let of = act.times();
            // Raised within what hides it, which only then opens; it wakes, its eyes blaze, and all of it goes.
            let hidden = match act {
                Act::Burst => of.star.1,
                Act::Collapse => of.hole.1,
                Act::Union => of.grows.1,
            };
            let order = [
                hidden,
                of.rise_at,
                of.rise_at + of.rise,
                of.bursts,
                of.wakes,
                of.glares,
                of.closes,
                of.holds,
                of.plays,
                of.length,
            ];
            assert!(order.is_sorted(), "{act:?}: {order:?}");
            for t in [0.0, of.length] {
                let now = Now::at(act, t, None);
                let lights = [now.dark, now.haze, now.heaven, now.blaze, now.awake];
                assert_eq!(lights, [0.0; 5], "{act:?} at {t}");
                assert_eq!((now.glare, now.flare), (0.0, 0.0), "{act:?} at {t}");
                let there = lay(act, 0.12).orbs(t, &now).map(|(_, there)| there);
                assert_eq!(there, [0.0; 3], "{act:?} at {t}");
            }
        }
        // The third is the longest by far, and its parts come one after another.
        let [burst, collapse, of] = ACTS.map(Act::times);
        assert!(of.length > 2.5 * burst.length.max(collapse.length));
        let (first, last) = of.opens.unwrap();
        let order = [of.star.1, of.hole.1, of.meets, of.hush, of.bursts, first];
        assert!(order.is_sorted() && last < of.wakes, "{order:?}");
    }

    #[test]
    fn a_scene_cut_short_fades_from_where_it_was() {
        for (act, cut) in [
            (Act::Burst, 1.9),
            (Act::Collapse, 2.7),
            (Act::Union, 5.0),
            (Act::Union, 11.2),
        ] {
            let mut last = Now::at(act, cut, Some(cut));
            assert_eq!(last, Now::at(act, cut, None));
            for i in 1..=20 {
                let now = Now::at(act, cut + CUT * i as f32 / 20.0, Some(cut));
                assert!(now.dark <= last.dark && now.blaze <= last.blaze);
                assert!(now.awake <= last.awake && now.heaven <= last.heaven);
                // Nothing goes on meanwhile.
                assert_eq!((now.star, now.hole), (last.star, last.hole));
                assert_eq!((now.one, now.torn), (last.one, last.torn));
                last = now;
            }
            assert_eq!((last.dark, last.haze, last.left), (0.0, 0.0, 0.0));
            let there = lay(act, 0.12).orbs(cut, &last).map(|(_, there)| there);
            assert_eq!(there, [0.0; 3]);
        }
        // What had not come by then never does.
        assert!(comes(11.0, Some(5.0)) > UNION.length + CUT);
        assert_eq!((comes(11.0, None), comes(1.0, Some(5.0))), (11.0, 1.0));
    }

    #[test]
    fn nothing_in_it_flashes() {
        let lights = |act: Act, t: f32| {
            let now = Now::at(act, t, None);
            let mut all = vec![now.dark, now.haze, now.heaven, now.star, now.hole, now.one];
            all.extend([now.blaze, now.awake, now.glare, now.flare]);
            all.extend((0..EYES).map(|i| gleams(act, i, EYES, t, &now)));
            all
        };
        for act in ACTS {
            let many = lights(act, 0.0).len();
            // How often each has come up, and whether it is doing so.
            let mut came = vec![(0, false); many];
            for t in moments(act) {
                let (was, is) = (lights(act, t), lights(act, t + 0.01));
                for (which, (a, b)) in was.into_iter().zip(is).enumerate() {
                    assert!((b - a).abs() < 0.07, "{act:?}: {which} at {t}");
                    let (times, up) = &mut came[which];
                    if b > a + 1e-5 {
                        *times += u32::from(!*up);
                        *up = true;
                    } else if b < a - 1e-5 {
                        *up = false;
                    }
                }
            }
            for (which, (times, _)) in came.into_iter().enumerate() {
                // An eye lights in its turn, and with all the others.
                let most = if which < 10 { 1 } else { 2 };
                assert!(times <= most, "{act:?}: {which} came up {times} times");
            }
        }
        // A beat is a swelling, no more.
        for i in 0..200 {
            let t = i as f32 / 100.0;
            assert!(0.12 * (beats(t + 0.01) - beats(t)).abs() < 0.02, "at {t}");
        }
    }

    #[test]
    fn what_is_raised_is_hidden_until_it_is_laid_bare() {
        let (reach, tall) = PIECE;
        for act in ACTS {
            let (of, lay) = (act.times(), lay(act, 0.12));
            for t in moments(act).filter(|t| (of.rise_at..=of.bursts).contains(t)) {
                let now = Now::at(act, t, None);
                let (ball, there) = lay.orbs(t, &now)[act.told() as usize];
                assert_eq!((there, now.torn), (1.0, 0.0), "{act:?} at {t}");
                for (out, up) in [(1.0, 0.03), (1.0, 0.45), (0.55, 1.0)] {
                    let at = Vec3::new(reach * out, tall * up, 0.0);
                    let off = at.distance(ball.at) / ball.round;
                    assert!(off < 1.03, "{act:?} at {t}: {off}");
                }
            }
            // And bare when it wakes: a ball that is nearly gone, or torn to rags.
            let now = Now::at(act, of.wakes, None);
            assert!(now.torn > 0.4, "{act:?}: {}", now.torn);
        }
        // What fell in did so into the piece's own heart.
        let of = COLLAPSE;
        let lay = lay(Act::Collapse, 0.12);
        let t = of.bursts + of.torn * 0.95;
        let (hole, _) = lay.orbs(t, &Now::at(Act::Collapse, t, None))[1];
        assert!(hole.at.distance(lay.heart) < 1e-5 && hole.round < 0.05 * lay.covers.round);
    }

    #[test]
    fn the_two_wheel_nearer_and_faster_until_they_meet() {
        for far in [0.05, 0.12, 0.4] {
            let lay = lay(Act::Union, far);
            let apart = |t: f32| lay.wheeling(0.0, t).distance(lay.wheeling(1.0, t));
            // Always over against one another, and no farther from the piece than it lets them.
            assert!(lay.apart <= PIECE.1 * 1.05 && lay.low >= PIECE.1 * 0.52);
            let mut last = (wheel(WHEELS).0, 0.0);
            for i in 0..=100 {
                let t = WHEELS + (MEETS - WHEELS) * i as f32 / 100.0;
                let (round, out, _) = wheel(t);
                assert!(round - last.0 >= last.1 - 1e-4, "slower at {t}");
                last = (round, round - last.0);
                let level = lay
                    .wheeling(0.0, t)
                    .xz()
                    .distance(lay.wheeling(1.0, t).xz());
                assert!((level - 2.0 * lay.apart * out).abs() < 1e-4, "at {t}");
                // Above the ground.
                for side in [0.0, 1.0] {
                    assert!(lay.wheeling(side, t).y > PIECE.1 * SMALL.0, "at {t}");
                }
            }
            assert!(apart(MEETS) < 1e-5 && apart(WHEELS) > 1.9 * lay.apart);
            assert!(lay.wheeling(0.0, MEETS).distance(lay.covers.at) < 1e-5);
        }
        // Where there is room beside the piece they go farther out.
        assert!(lay(Act::Union, 0.4).apart > lay(Act::Union, 0.05).apart);
    }

    #[test]
    fn its_eyes_light_one_after_another_and_all_blaze_once_it_is_still() {
        let of = UNION;
        let (first, last) = of.opens.unwrap();
        let shine = |which: usize, t: f32| {
            let now = Now::at(Act::Union, t, None);
            gleams(Act::Union, which, EYES, t, &now)
        };
        assert!((0..EYES).all(|i| shine(i, first - 0.01) == 0.0));
        let half = first + (last - first) * 0.5;
        assert!(shine(0, half) > 0.4 && shine(EYES - 1, half) == 0.0);
        assert!((0..EYES).all(|i| shine(i, last + 0.24) > 0.4));
        // Out while it moves: each is lit where it is at rest.
        for t in [of.wakes + 0.1, of.wakes + 0.5, of.glares - 0.05] {
            assert!((0..EYES).all(|i| shine(i, t) == 0.0), "at {t}");
        }
        assert!((0..EYES).all(|i| shine(i, of.glares + 0.31) == 1.0));
        // Those of the other two only blaze.
        for act in [Act::Burst, Act::Collapse] {
            let of = act.times();
            let before = Now::at(act, of.glares - 0.01, None);
            assert_eq!(gleams(act, 0, 5, of.glares - 0.01, &before), 0.0);
            let now = Now::at(act, of.glares + 0.31, None);
            assert_eq!(gleams(act, 4, 5, of.glares + 0.31, &now), 1.0);
        }
    }

    #[test]
    fn its_shaders_have_its_numbers() {
        let motes_ = include_str!("nova/motes.wesl");
        let ground = include_str!("nova/ground.wesl");
        let orb = include_str!("nova/orb.wesl");
        let one = |name: &str, a: f32| format!("const {name}: f32 = {a:?};");
        for said in [
            one("TRAIL", TRAIL as f32),
            one("LIGHTS", LIGHTS as f32),
            one("WHEELS", WHEELS),
            one("MEETS", MEETS),
            one("SLOW", SLOW),
            one("FAST", FAST),
            one("LEANS", LEANS),
            one("LEANT", LEANT),
            format!("const EYES: i32 = {EYES};"),
            format!("const BLAZE: i32 = {};", LIGHTS - 1),
        ] {
            assert!(motes_.contains(&said), "{said}");
        }
        assert!(ground.contains(&one("MEETS", MEETS)));
        for shader in [motes_, ground, orb] {
            assert!(shader.contains(&format!("eyes: array<vec4<f32>, {EYES}>")));
            assert!(shader.contains(&one("COLLAPSE", Act::Collapse.told())));
            assert!(shader.contains(&one("BOTH", Act::Union.told())));
        }
    }
}
