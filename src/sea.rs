//! A piece that rises out of a sea, under a storm (or awakens in a blizzard, out of the ice, out of
//! the dark, out of a mire, in a masque, out of an abyss, within a pyramid, through a gateway, from under
//! a heap of stone, out of the first slime, down with the moon, out of a star or up a burning shaft, which
//! `blizzard.rs`, `icebound.rs`,
//! `umbra.rs`, `mire.rs`, `masque.rs`, `abyss.rs`, `pyramid.rs`, `gateway.rs`, `slumber.rs`, `genesis.rs`,
//! `moonlit.rs`, `nova.rs` and `hellmouth.rs` draw and this module
//! tells the time of:
//! [`Element`]), for a piece whose look says `sea` (format 58),
//! in place of the portal the others its look says it `rises` by come out of (`portal.rs`):
//! a storm gathers over the area it is called up in, the room darkens and rain falls there; the area
//! floods from its middle out to its outline, and the water is wild; the piece is raised out
//! of it (`RISE_AT`, for `RISE` seconds) while its own `rises` clip plays, throwing up spray,
//! water running off it; it wakes (`WAKES`) under lightning; then the sea drains back, the rain
//! stops, the clouds thin and the light returns, and nothing of it is left (`LENGTH`).
//!
//! **A scene changes nothing of the board but the area it is in** (`plot.rs`), and shows no picture
//! stood up behind it: whoever looks may be anywhere, across the room or leaning over the table in a
//! headset. What there is round the piece is in the air (`air.rs`) or a model, and is the same thing
//! from every side; beyond that, a scene changes the room's light.
//!
//! The board says which piece, where and how large (`Rising`, which `board.rs` spawns on the
//! board's root where the piece stands); this module does the rest and takes it away again. The
//! next move waits until the storm has all but passed (`net::Paced::hold`), and so does whatever
//! would be laid over it (`moment.rs`);
//! one that comes sooner cuts it short (`Rising::cut`), and all of it fades at once, the piece to how it
//! stands (`rig::Ends`).
//!
//! Drawn by three shaders of our own: the water (`sea/sea.wesl`, a `StandardMaterial` extended,
//! so the room's light and the lightning's fall on it), on a grid over each polygon of the area
//! that is told how far each point is from the outline (`ice::field`); the clouds
//! (`sea/clouds.wesl`), marched through a box over the area, well above what stands on the board and
//! clear wherever they would hide the piece; and all that falls and flies (`sea/storm.wesl`), one
//! mesh. The mist on the water is air (`air.rs`). Their noise is one small
//! picture in three dimensions, made as the client starts. The room's light is `scene.rs`'s, told
//! how dark it is and how bright the lightning (`scene::Weather`).
//!
//! **The lightning never flashes more than three times in a second**, the most that is safe for
//! those whom flashes harm (`STRIKES`, tested), and a player who has turned the pieces' motion
//! off (`Graphics::still_pieces`) sees none of this: their piece comes by a portal.
//!
//! What is how strong when (`Levels`), the lightning's shape (`bolt`), the noise and the meshes
//! have no systems in them.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues};
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialPipeline, MaterialPipelineKey};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, Face, RenderPipelineDescriptor, ShaderType,
    SpecializedMeshPipelineError, TextureDimension, TextureFormat,
};
use bevy::shader::ShaderRef;

use crate::air::{AirMaterial, Airs};
use crate::appearance::{
    AbyssLook, BlizzardLook, BreachLook, DepthsLook, GatewayLook, GenesisLook, HellmouthLook,
    IceboundLook, MasqueLook, MireLook, MoonlitLook, NovaLook, PyramidLook, ScourgeLook, SeaLook,
    SlumberLook, UmbraLook,
};
use crate::awakening::{Awakening, Staged};
use crate::board::{BoardFloor, PieceAt};
use crate::camera::OrbitCamera;
use crate::cast::Looker;
use crate::environment::{Chosen, Environments};
use crate::loading::{Rehearsal, Rehearse, Stage};
use crate::map_zoom::View;
use crate::net::{MovePace, Paced, WatchStatus};
use crate::pace::Pace;
use crate::plot::{Plot, Plots};
use crate::rite::Rite;
use crate::scene::Weather;
use crate::sounds::{Hush, Own};
use crate::{
    abyss, blizzard, breach, depths, gateway, genesis, hellmouth, icebound, masque, mire, moonlit,
    nova, pyramid, rig, scourge, slumber, umbra,
};

/// Where the shaders are loaded from: compiled in, as every file the scene uses is.
const SEA_SHADER: &str = "shaders/sea.wesl";
const CLOUDS_SHADER: &str = "shaders/clouds.wesl";
const STORM_SHADER: &str = "shaders/storm.wesl";

// --- When ------------------------------------------------------------------------------------

/// When the piece starts to be raised, after the move is shown, and how long that takes: a
/// look's `rises` clip is made to it (the piece folded on itself until it is raised).
pub const RISE_AT: f32 = 2.4;
pub const RISE: f32 = 2.6;
/// When it wakes: a moment after it is raised.
pub const WAKES: f32 = RISE_AT + RISE + 0.3;
/// When the sea starts to drain.
const EBBS: f32 = WAKES + 1.5;
/// How long the whole lasts.
pub const LENGTH: f32 = 9.8;
/// How long the next move waits for it, and whatever would be laid over it (`moment.rs`): until
/// the last of the storm is on its way out.
const HOLDS: f32 = LENGTH - 0.8;
/// How long it takes to be gone when another move cuts it short.
pub const CUT: f32 = 1.1;

/// Something that comes, stays and goes: when it starts to come, is all there, starts to go and
/// is gone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swell(pub f32, pub f32, pub f32, pub f32);

pub fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let f = ((at - from) / (to - from)).clamp(0.0, 1.0);
    f * f * (3.0 - 2.0 * f)
}

impl Swell {
    pub fn at(self, secs: f32) -> f32 {
        smooth(self.0, self.1, secs) * (1.0 - smooth(self.2, self.3, secs))
    }
}

const CLOUDS: Swell = Swell(0.0, 1.9, EBBS + 0.5, LENGTH);
const DARK: Swell = Swell(0.1, 1.7, EBBS + 0.4, LENGTH - 0.2);
const RAIN: Swell = Swell(0.6, 2.0, EBBS + 0.2, LENGTH - 1.2);
const FLOOD: Swell = Swell(1.0, 2.5, EBBS, EBBS + 2.2);
const WILD: Swell = Swell(1.4, 2.7, WAKES + 0.6, EBBS + 1.6);
const DOME: Swell = Swell(
    RISE_AT - 0.7,
    RISE_AT + 0.35,
    RISE_AT + 1.1,
    RISE_AT + RISE + 0.6,
);
const GLOW: Swell = Swell(RISE_AT - 1.0, RISE_AT + 0.1, RISE_AT + 1.4, WAKES + 0.4);
const SHINE: Swell = Swell(RISE_AT - 0.6, RISE_AT + 0.8, EBBS + 0.1, EBBS + 1.7);
const MIST: Swell = Swell(1.6, 3.2, EBBS + 0.2, LENGTH - 0.8);

/// How strong each part of the scene is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Levels {
    pub clouds: f32,
    pub dark: f32,
    pub rain: f32,
    /// How far out the water has come.
    pub flood: f32,
    /// How wild it is, and how far it domes up over the piece coming.
    pub wild: f32,
    pub dome: f32,
    /// The light from under it, and what of that falls on the piece.
    pub glow: f32,
    pub shine: f32,
    pub mist: f32,
    /// The spray, all there until it is cut short.
    pub spray: f32,
    /// The lightning.
    pub flash: f32,
}

impl Levels {
    /// `secs` after the move was shown, having been cut short at `cut`, if it was.
    pub fn at(secs: f32, cut: Option<f32>) -> Levels {
        // Cut short, it stays as it was and fades.
        let (then, left) = match cut {
            Some(cut) => (cut, 1.0 - smooth(0.0, CUT, secs - cut)),
            None => (secs, 1.0),
        };
        let level = |swell: Swell| swell.at(then) * left;
        Levels {
            clouds: level(CLOUDS),
            dark: level(DARK),
            rain: level(RAIN),
            flood: level(FLOOD),
            wild: level(WILD),
            dome: level(DOME),
            glow: level(GLOW),
            shine: level(SHINE),
            mist: level(MIST),
            spray: left,
            flash: if cut.is_some_and(|cut| secs > cut) {
                0.0
            } else {
                strikes(secs).map_or(0.0, |(which, since)| STRIKES[which].power * flash(since))
            },
        }
    }
}

/// A stroke of lightning: when, which way from the piece (radians, 0 to its right, a quarter
/// turn behind it) and how far (in its own reaches, where the area goes so far), how bright, and
/// whether it comes down to the water or stays in the clouds.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Strike {
    at: f32,
    way: f32,
    far: f32,
    power: f32,
    lands: bool,
}

impl Strike {
    /// The way it is from the piece (x, z).
    fn toward(&self) -> Vec2 {
        Vec2::new(self.way.cos(), -self.way.sin())
    }
}

const STRIKES: [Strike; 4] = [
    Strike {
        at: 1.15,
        way: 2.5,
        far: 4.0,
        power: 0.4,
        lands: false,
    },
    Strike {
        at: RISE_AT + 0.25,
        way: 0.55,
        far: 2.3,
        power: 0.75,
        lands: true,
    },
    Strike {
        at: RISE_AT + 1.65,
        way: 2.7,
        far: 2.5,
        power: 0.6,
        lands: true,
    },
    // As it wakes, right behind it.
    Strike {
        at: WAKES,
        way: 1.45,
        far: 1.25,
        power: 1.0,
        lands: true,
    },
];

/// How long a stroke is seen, and when in that it flares again.
const STROKE: f32 = 0.5;
const AGAIN: f32 = 0.16;

/// How bright a stroke is `since` it struck: a flash, and a second as it strikes again.
fn flash(since: f32) -> f32 {
    if !(0.0..STROKE).contains(&since) {
        return 0.0;
    }
    let first = (-since * 26.0).exp();
    let second = if since < AGAIN {
        0.0
    } else {
        0.8 * (-(since - AGAIN) * 11.0).exp()
    };
    first.max(second) * (1.0 - smooth(STROKE - 0.12, STROKE, since))
}

/// The stroke seen at a moment, by which it is, and how long since it struck.
fn strikes(secs: f32) -> Option<(usize, f32)> {
    let since = STRIKES.iter().map(|s| secs - s.at).enumerate();
    since.into_iter().find(|(_, t)| (0.0..STROKE).contains(t))
}

// --- What ------------------------------------------------------------------------------------

/// What a piece awakens in, as its look says: a sea under a storm (this module's), a blizzard
/// (`blizzard.rs`), a glacier it breaks out of (`icebound.rs`), the dark (`umbra.rs`), a mire
/// (`mire.rs`), a masque (`masque.rs`), an abyss (`abyss.rs`), a pyramid of light (`pyramid.rs`), a
/// gateway (`gateway.rs`), the heap of stone it slept under (`slumber.rs`), the first slime (`genesis.rs`), the
/// light of the moon it comes down with (`moonlit.rs`), a star (`nova.rs`) or a burning shaft (`hellmouth.rs`); or, of
/// a piece that was there before, the ground it breaks up through where it goes (`breach.rs`), or the water it takes others down into and comes up out of
/// (`depths.rs`), which `Element::of` gives none; or of no piece at all, an area that a seat scourges
/// (`scourge.rs`).
#[derive(Debug, Clone)]
pub enum Element {
    Sea(SeaLook),
    Blizzard(BlizzardLook),
    Icebound(IceboundLook),
    Umbra(UmbraLook),
    Mire(MireLook),
    Masque(MasqueLook),
    Abyss(AbyssLook),
    Pyramid(PyramidLook),
    Gateway(GatewayLook),
    Slumber(SlumberLook),
    Genesis(GenesisLook),
    Moonlit(MoonlitLook),
    Nova(NovaLook),
    Hellmouth(HellmouthLook),
    Breach(BreachLook, breach::Act),
    Depths(DepthsLook, depths::Act),
    Scourge(ScourgeLook, scourge::Wrath),
}

impl Element {
    /// When the piece starts to be raised, and how long that takes.
    pub fn raises(&self) -> (f32, f32) {
        match self {
            Element::Sea(_) => (RISE_AT, RISE),
            Element::Blizzard(_) => (blizzard::RISE_AT, blizzard::RISE),
            Element::Icebound(_) => (icebound::RISE_AT, icebound::RISE),
            Element::Umbra(_) => (umbra::RISE_AT, umbra::RISE),
            Element::Mire(_) => (mire::RISE_AT, mire::RISE),
            Element::Masque(_) => (masque::RISE_AT, masque::RISE),
            Element::Abyss(_) => (abyss::RISE_AT, abyss::RISE),
            Element::Pyramid(_) => (pyramid::RISE_AT, pyramid::RISE),
            Element::Gateway(_) => (gateway::RISE_AT, gateway::RISE),
            Element::Slumber(_) => (slumber::RISE_AT, slumber::RISE),
            Element::Genesis(_) => (genesis::RISE_AT, genesis::RISE),
            Element::Moonlit(_) => (moonlit::RISE_AT, moonlit::RISE),
            Element::Nova(look) => (look.act.times().rise_at, look.act.times().rise),
            Element::Hellmouth(_) => (hellmouth::RISE_AT, hellmouth::RISE),
            Element::Breach(_, act) => (act.times().bursts, act.times().raise),
            Element::Depths(_, act) => (act.times().starts, act.times().takes),
            // Nothing is raised by it: this is when the tear is ripped open.
            Element::Scourge(..) => scourge::OPENS,
        }
    }

    /// When it starts to go, how long all but the last of it is waited for, and how long the
    /// whole lasts.
    fn passes(&self) -> (f32, f32, f32) {
        match self {
            Element::Sea(_) => (EBBS, HOLDS, LENGTH),
            Element::Blizzard(_) => (blizzard::CLEARS, blizzard::HOLDS, blizzard::LENGTH),
            Element::Icebound(_) => (icebound::THAWS, icebound::HOLDS, icebound::LENGTH),
            Element::Umbra(_) => (umbra::DRAINS, umbra::HOLDS, umbra::LENGTH),
            Element::Mire(_) => (mire::DRAINS, mire::HOLDS, mire::LENGTH),
            Element::Masque(_) => (masque::CLOSES, masque::HOLDS, masque::LENGTH),
            Element::Abyss(_) => (abyss::CLOSES, abyss::HOLDS, abyss::LENGTH),
            Element::Pyramid(_) => (pyramid::CLOSES, pyramid::HOLDS, pyramid::LENGTH),
            Element::Gateway(_) => (gateway::CLOSES, gateway::HOLDS, gateway::LENGTH),
            Element::Slumber(_) => (slumber::CLOSES, slumber::HOLDS, slumber::LENGTH),
            Element::Genesis(_) => (genesis::RETURNS, genesis::HOLDS, genesis::LENGTH),
            Element::Moonlit(_) => (moonlit::LEAVES, moonlit::HOLDS, moonlit::LENGTH),
            Element::Nova(look) => {
                let when = look.act.times();
                (when.closes, when.holds, when.length)
            }
            Element::Hellmouth(_) => (hellmouth::CLOSES, hellmouth::HOLDS, hellmouth::LENGTH),
            Element::Breach(_, act) => {
                let when = act.times();
                (when.mends, when.holds, when.length)
            }
            Element::Depths(_, act) => {
                let when = act.times();
                (when.goes, when.holds, when.length)
            }
            Element::Scourge(..) => (scourge::SEVERS, scourge::HOLDS, scourge::LENGTH),
        }
    }

    /// How long it is to be looked at: until the sea is well on its way out, or the piece has stood for a
    /// moment clear of the snow; and when nothing of it is left.
    pub fn lasts(&self) -> (f32, f32) {
        let plays = match self {
            Element::Sea(_) => EBBS + 0.9,
            Element::Blizzard(_) => blizzard::PLAYS,
            Element::Icebound(_) => icebound::PLAYS,
            Element::Umbra(_) => umbra::PLAYS,
            Element::Mire(_) => mire::PLAYS,
            Element::Masque(_) => masque::PLAYS,
            Element::Abyss(_) => abyss::PLAYS,
            Element::Pyramid(_) => pyramid::PLAYS,
            Element::Gateway(_) => gateway::PLAYS,
            Element::Slumber(_) => slumber::PLAYS,
            Element::Genesis(_) => genesis::PLAYS,
            Element::Moonlit(_) => moonlit::PLAYS,
            Element::Nova(look) => look.act.times().plays,
            Element::Hellmouth(_) => hellmouth::PLAYS,
            Element::Breach(_, act) => act.times().plays,
            Element::Depths(_, act) => act.times().plays,
            Element::Scourge(..) => scourge::PLAYS,
        };
        (plays, self.passes().2)
    }

    /// Its look's sounds, each when it is played, in that order: the next one is waited for (`Rising::due`).
    fn sounds(&self) -> Vec<(f32, Option<&String>)> {
        match self {
            Element::Sea(look) => {
                let s = &look.sounds;
                vec![
                    (0.0, s.gathers.as_ref()),
                    (RISE_AT, s.rises.as_ref()),
                    (WAKES, s.wakes.as_ref()),
                    (EBBS, s.ebbs.as_ref()),
                ]
            }
            Element::Blizzard(look) => vec![
                (0.0, look.sounds.gathers.as_ref()),
                (blizzard::LAUGHS, look.sounds.laughs.as_ref()),
            ],
            Element::Icebound(look) => {
                let s = &look.sounds;
                let cracks = icebound::CRACKS.map(|at| (at, s.cracks.as_ref()));
                let mut out = vec![(0.0, s.forms.as_ref())];
                out.extend(cracks);
                out.push((icebound::BURSTS, s.bursts.as_ref()));
                out.push((icebound::THAWS, s.thaws.as_ref()));
                out
            }
            Element::Umbra(look) => {
                let s = &look.sounds;
                vec![
                    (0.0, s.gathers.as_ref()),
                    (umbra::RISE_AT, s.rises.as_ref()),
                    (umbra::WAKES, s.wakes.as_ref()),
                    (umbra::DRAINS, s.drains.as_ref()),
                ]
            }
            Element::Mire(look) => {
                let s = &look.sounds;
                vec![
                    (0.0, s.gathers.as_ref()),
                    (mire::RISE_AT, s.rises.as_ref()),
                    (mire::WAKES, s.wakes.as_ref()),
                    (mire::DRAINS, s.drains.as_ref()),
                ]
            }
            Element::Masque(look) => {
                let s = &look.sounds;
                vec![
                    (0.0, s.gathers.as_ref()),
                    (masque::RISE_AT, s.rises.as_ref()),
                    (masque::WAKES, s.wakes.as_ref()),
                    (masque::CLOSES, s.closes.as_ref()),
                ]
            }
            Element::Abyss(look) => {
                let s = &look.sounds;
                vec![
                    (0.0, s.gathers.as_ref()),
                    (abyss::RISE_AT, s.rises.as_ref()),
                    (abyss::WAKES, s.wakes.as_ref()),
                    (abyss::CLOSES, s.closes.as_ref()),
                ]
            }
            Element::Pyramid(look) => {
                let s = &look.sounds;
                vec![
                    (0.0, s.gathers.as_ref()),
                    (pyramid::RISE_AT, s.rises.as_ref()),
                    (pyramid::OPENS, s.opens.as_ref()),
                    (pyramid::WAKES, s.bursts.as_ref()),
                ]
            }
            Element::Gateway(look) => {
                let s = &look.sounds;
                vec![
                    (0.0, s.gathers.as_ref()),
                    (gateway::TURNS, s.turns.as_ref()),
                    (gateway::OPENS, s.opens.as_ref()),
                    (gateway::WAKES, s.bursts.as_ref()),
                ]
            }
            Element::Slumber(look) => {
                let s = &look.sounds;
                vec![
                    (0.0, s.gathers.as_ref()),
                    (slumber::OPENS, s.opens.as_ref()),
                    (slumber::YAWNS, s.yawns.as_ref()),
                    (slumber::WAKES, s.wakes.as_ref()),
                ]
            }
            Element::Genesis(look) => {
                let s = &look.sounds;
                vec![
                    (0.0, s.wells.as_ref()),
                    (genesis::STONES_AT, s.stones.as_ref()),
                    (genesis::EGG.0, s.divides.as_ref()),
                    (genesis::WAKES, s.wakes.as_ref()),
                    (genesis::RETURNS, s.returns.as_ref()),
                ]
            }
            Element::Moonlit(look) => {
                let s = &look.sounds;
                vec![
                    (0.0, s.gathers.as_ref()),
                    (moonlit::LEAPS.0, s.leaps.as_ref()),
                    (moonlit::OPENS, s.opens.as_ref()),
                    (moonlit::WAKES, s.wakes.as_ref()),
                ]
            }
            Element::Nova(look) => {
                let (s, when) = (&look.sounds, look.act.times());
                let opens = when.opens.map_or(when.wakes, |(first, _)| first);
                let mut sounds = vec![
                    (0.0, s.gathers.as_ref()),
                    (when.meets, s.meets.as_ref()),
                    (when.bursts, s.bursts.as_ref()),
                    (opens, s.opens.as_ref()),
                    (when.closes, s.closes.as_ref()),
                ];
                // Two meet in one act alone: in the others that never comes, and nothing is to wait for it.
                sounds.sort_by(|a, b| a.0.total_cmp(&b.0));
                sounds
            }
            Element::Hellmouth(look) => {
                let s = &look.sounds;
                vec![
                    (0.0, s.kindles.as_ref()),
                    (hellmouth::FALLS, s.falls.as_ref()),
                    (hellmouth::RISE_AT, s.rises.as_ref()),
                    (hellmouth::WAKES, s.wakes.as_ref()),
                    (hellmouth::CLOSES, s.closes.as_ref()),
                ]
            }
            Element::Scourge(look, _) => vec![
                (0.0, look.sounds.tears.as_ref()),
                (scourge::STRIKES, look.sounds.burns.as_ref()),
                (scourge::SEVERS, look.sounds.shuts.as_ref()),
            ],
            Element::Depths(look, act) => act.sounds(look),
            Element::Breach(look, act) => {
                let (s, when) = (&look.sounds, act.times());
                match act {
                    breach::Act::Takes => vec![
                        (0.0, s.rumbles.as_ref()),
                        (when.bursts, s.bursts.as_ref()),
                        (breach::GULPS, s.swallows.as_ref()),
                        (when.mends, s.closes.as_ref()),
                    ],
                    // One for all of it until the ground closes, where the look has one.
                    breach::Act::Comes => vec![
                        (0.0, s.stirs.as_ref()),
                        (when.bursts, s.bursts.as_ref().filter(|_| s.stirs.is_none())),
                        (when.mends, s.closes.as_ref()),
                    ],
                    // One, from the first stir of the ground to its landing.
                    breach::Act::Springs => vec![(0.0, s.bursts.as_ref())],
                }
            }
        }
    }
}

/// Beside a scene's [`Rising`]: the piece it raises.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Raises(pub Entity);

/// A piece awakening, in any [`Element`]: spawned on the board's root where the piece is to stand
/// (its `Transform`, on the surface), and gone once the storm has passed.
#[derive(Component, Debug, Clone)]
pub struct Rising {
    /// The position it rises on, whose polygons flood; a round patch where the board draws
    /// none.
    pub cell: String,
    /// How far the piece reaches from its middle, and how tall it is, as drawn (metres).
    pub reach: f32,
    pub tall: f32,
    pub element: Element,
    /// Where its eyes are, from its foot, for a blizzard that shows them first, and the dark's great
    /// eye that sinks into one, for a masque and for an abyss; or its maw, for a mire; or its eyes and
    /// then its mouth, for a heap it slept under; or its torch, for a burning shaft.
    pub eyes: Vec<Vec3>,
    /// The moves played when it began: another cuts it short.
    pub seq: u64,
    pub secs: f32,
    pub cut: Option<f32>,
    /// How large it is drawn at first, against its own size: as large as the stage it stands on is, in a
    /// masque, until it grows (`sized`).
    pub small: f32,
    /// How the map is seen while it plays (`Rising::on`).
    pub view: View,
    /// How far from where its foot lies on the board it is seen, where that is a globe's flat place (`globe.rs`).
    off: Vec3,
    /// How many of its sounds have been played (`Rising::sounds`).
    told: usize,
    /// One laid out behind the loading screen, for its shaders (`loading.rs`): it stays at its beginning, and
    /// nothing waits for it, looks at it or hears of it.
    rehearsed: bool,
}

impl Element {
    /// What a piece of this look awakens in, if in anything.
    pub fn of(look: &crate::appearance::PieceLook) -> Option<Element> {
        let sea = look.sea.clone().map(Element::Sea);
        sea.or_else(|| look.blizzard.clone().map(Element::Blizzard))
            .or_else(|| look.icebound.clone().map(Element::Icebound))
            .or_else(|| look.umbra.clone().map(Element::Umbra))
            .or_else(|| look.mire.clone().map(Element::Mire))
            .or_else(|| look.masque.clone().map(Element::Masque))
            .or_else(|| look.abyss.clone().map(Element::Abyss))
            .or_else(|| look.pyramid.clone().map(Element::Pyramid))
            .or_else(|| look.gateway.clone().map(Element::Gateway))
            .or_else(|| look.slumber.clone().map(Element::Slumber))
            .or_else(|| look.genesis.clone().map(Element::Genesis))
            .or_else(|| look.moonlit.clone().map(Element::Moonlit))
            .or_else(|| look.nova.clone().map(Element::Nova))
            .or_else(|| look.hellmouth.clone().map(Element::Hellmouth))
    }
}

impl Rising {
    pub fn new(cell: String, reach: f32, tall: f32, element: Element, seq: u64) -> Rising {
        Rising {
            cell,
            reach,
            tall,
            element,
            eyes: Vec::new(),
            seq,
            secs: 0.0,
            cut: None,
            small: 1.0,
            view: View::WHOLE,
            off: Vec3::ZERO,
            told: 0,
            rehearsed: false,
        }
    }

    /// One laid out behind the loading screen, on no position.
    fn rehearsal(element: Element) -> Rising {
        Rising {
            rehearsed: true,
            ..Rising::new(String::new(), 0.03, 0.08, element, 0)
        }
    }

    /// On the stage that is set for it (`awakening.rs`): once that is there, and as large as the piece is on
    /// the map as it is then seen. All it is made of works in the table's metres, so on its own entity it is
    /// at their size, whatever the map's ([`Rising::lies`]).
    pub fn on(self, staged: Staged) -> Rising {
        let by = staged.view.scale;
        Rising {
            secs: -staged.lead,
            reach: self.reach * by,
            tall: self.tall * by,
            eyes: self.eyes.iter().map(|e| *e * by).collect(),
            view: staged.view,
            off: staged.off,
            ..self
        }
    }

    /// Where it is on the board's root, its foot at this place of the board.
    pub fn lies(&self, foot: Vec3) -> Transform {
        Transform::from_translation(foot).with_scale(Vec3::splat(self.view.scale.recip()))
    }

    /// Where on the table a place of a board that is a map is while it plays: how far along it, that is; as
    /// high as it was, but for one on a globe over the board.
    pub fn on_table(&self, at: Vec3) -> Vec3 {
        let to = self.view.on_table(at.xz());
        Vec3::new(to.x, at.y, to.y) + self.off
    }

    /// With its eyes there, from its foot.
    pub fn with_eyes(self, eyes: impl Iterator<Item = Vec3>) -> Rising {
        Rising {
            eyes: eyes.collect(),
            ..self
        }
    }

    fn levels(&self) -> Levels {
        Levels::at(self.secs, self.cut)
    }

    /// The sounds whose moments have come since this was last asked.
    fn due(&mut self) -> Vec<String> {
        let sounds = self.element.sounds();
        let come: Vec<_> = (sounds.iter().skip(self.told))
            .take_while(|(at, _)| *at <= self.secs)
            .map(|(_, file)| file.cloned())
            .collect();
        self.told += come.len();
        come.into_iter().flatten().collect()
    }

    /// How large it is drawn now, against its own size.
    pub fn sized(&self) -> f32 {
        match self.element {
            Element::Masque(_) => masque::Play::at(self.secs, self.cut).sized(self.small),
            _ => 1.0,
        }
    }

    /// How far down the piece is raised from, against how tall it is: from just under the ground, or out of a
    /// shaft.
    pub fn deep(&self) -> f32 {
        match self.element {
            Element::Hellmouth(_) => hellmouth::DEEP,
            _ => 1.0,
        }
    }

    /// How long after the piece starts to be raised its own `rises` clip starts: with it, or once it is where
    /// that is seen.
    pub fn stirs(&self) -> f32 {
        match self.element {
            Element::Hellmouth(_) => hellmouth::STIRS,
            _ => 0.0,
        }
    }

    /// Whether the scene is still to be waited for.
    pub fn sleeps(&self) -> bool {
        self.cut.is_none() && self.secs < self.element.passes().1
    }

    /// Whether the scene is still to be looked at.
    pub fn plays(&self) -> bool {
        !self.rehearsed && self.cut.is_none() && self.secs < self.element.lasts().0
    }

    /// Where the scene is best seen from, for a camera carried to what others play
    /// (`follow.rs`): low, so that what rises stands against the storm, from the side `yaw`
    /// looks from, `foot` being where it stands.
    pub fn seen_from(&self, foot: Vec3, yaw: f32) -> OrbitCamera {
        // How far up it, and from how far off: nearer in a blizzard, for its eyes, and farther in
        // the dark, for the great one over it, and in a mire, for what stands round it. How far down: farther into an abyss, or it is only its edge.
        let (up, tall, reach, least, pitch) = match self.element {
            Element::Sea(_) => (0.95, 3.1, 4.6, 0.06, 0.21),
            Element::Blizzard(_) => (0.72, 2.1, 2.9, 0.05, 0.21),
            Element::Icebound(_) => (0.45, 3.0, 5.2, 0.05, 0.21),
            Element::Umbra(_) => (0.90, 2.6, 3.5, 0.06, 0.21),
            Element::Mire(_) => (0.55, 2.35, 3.2, 0.06, 0.21),
            Element::Masque(_) => (0.62, 2.6, 3.4, 0.06, 0.19),
            Element::Abyss(_) => (0.24, 2.8, 4.0, 0.06, 0.50),
            // From farther off, for all of it is higher than the piece.
            Element::Pyramid(_) => (0.80, 3.3, 5.0, 0.06, 0.24),
            // And looking down on the lock enough to see its rings turn.
            Element::Gateway(_) => (0.62, 3.4, 5.0, 0.06, 0.34),
            // From near enough to look it in the mouth, over the stones before it.
            Element::Slumber(_) => (0.50, 3.2, 4.6, 0.06, 0.32),
            // From above enough to see what creeps away over the slime, and the stones behind it.
            Element::Genesis(_) => (0.48, 2.9, 3.7, 0.06, 0.27),
            // From farther off, for the moon hangs over it.
            Element::Moonlit(_) => (0.88, 3.7, 5.4, 0.06, 0.20),
            // From nearer for one star than for two, and from above enough to see the ground under them.
            Element::Nova(ref look) => match look.act {
                nova::Act::Burst => (0.55, 3.5, 4.9, 0.06, 0.30),
                nova::Act::Collapse => (0.50, 3.2, 5.0, 0.06, 0.30),
                nova::Act::Union => (0.52, 3.5, 5.4, 0.06, 0.30),
            },
            // From above enough to look down the shaft it comes up.
            Element::Hellmouth(_) => (0.36, 3.3, 4.8, 0.06, 0.58),
            // From farther off for small ones, of which several may come at once.
            Element::Breach(_, breach::Act::Springs) => (0.55, 5.6, 9.5, 0.10, 0.42),
            Element::Breach(..) => (0.52, 2.9, 5.2, 0.06, 0.40),
            // From above enough to see the water turn, and those that are dragged round it.
            Element::Depths(_, depths::Act::Sinks(_)) => (0.34, 3.5, 5.6, 0.06, 0.52),
            Element::Depths(_, depths::Act::Surges) => (0.50, 3.4, 5.6, 0.06, 0.34),
            // From far enough off for the tear, and from above enough to see what is drawn on the ground.
            Element::Scourge(..) => (0.88, 4.9, 6.5, 0.10, 0.36),
        };
        OrbitCamera {
            focus: foot + Vec3::Y * self.tall * up,
            radius: (self.tall * tall).max(self.reach * reach).clamp(least, 1.2),
            yaw,
            pitch,
        }
    }

    fn over(&self) -> bool {
        self.secs >= self.ends()
    }

    /// When nothing of it is left: at its end, or soon after it is cut short.
    pub fn ends(&self) -> f32 {
        let length = self.element.passes().2;
        self.cut.map_or(length, |cut| (cut + CUT).min(length))
    }
}

/// How high the still water stands for a piece so tall in an area so deep (`Field::deepest`): to
/// its ankles, and no steeper at the outline than water can stand.
fn stands(tall: f32, deepest: f32) -> f32 {
    (tall * 0.11).min(deepest * 0.4).clamp(0.002, 0.012)
}

// --- Materials -------------------------------------------------------------------------------

/// The water's material.
pub type SeaMaterial = ExtendedMaterial<StandardMaterial, Sea>;

/// What it adds to a `StandardMaterial` (`sea.wesl` says what each means).
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Sea {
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
    pub deep: Vec4,
    pub glow: Vec4,
}

impl MaterialExtension for Sea {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SEA_SHADER).into())
    }

    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SEA_SHADER).into())
    }

    // It is moved in the vertex shader, which a prepass of Bevy's own would not know.
    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// The clouds' material.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct CloudsMaterial {
    #[uniform(0)]
    pub clouds: Clouds,
    #[texture(1, dimension = "3d")]
    #[sampler(2)]
    pub noise: Handle<Image>,
}

#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
pub struct Clouds {
    pub foot: Vec4,
    pub deck: Vec4,
    pub keeps: Vec4,
    pub flash: Vec4,
    pub light: Vec4,
}

impl Material for CloudsMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(CLOUDS_SHADER).into())
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn depth_bias(&self) -> f32 {
        // Before all there is under them where they are looked up at, and over it all from above.
        if self.clouds.light.w > 0.5 { 7.0 } else { -1.0 }
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // The box's far sides, which are seen from inside it too.
        descriptor.primitive.cull_mode = Some(Face::Front);
        Ok(())
    }
}

/// The material of the rain, the spray and the mist.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct StormMaterial {
    #[uniform(0)]
    pub storm: Storm,
    #[texture(1)]
    #[sampler(2)]
    pub inside: Handle<Image>,
}

#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
pub struct Storm {
    pub now: Vec4,
    pub falls: Vec4,
    pub middle: Vec4,
    pub rises: Vec4,
    pub light: Vec4,
    pub lies: Vec4,
    pub keeps: Vec4,
}

impl Material for StormMaterial {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(STORM_SHADER).into())
    }

    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(STORM_SHADER).into())
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn depth_bias(&self) -> f32 {
        5.0
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

// --- Shapes ----------------------------------------------------------------------------------

/// A number from 0 to 1 of a whole number's own, the same every time.
pub fn chance(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    x ^= x >> 15;
    x = x.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 16;
    (x & 0x00FF_FFFF) as f32 / 0x0100_0000 as f32
}

/// How many texels the noise has each way.
const NOISE: usize = 48;

/// Clouds of noise in a cube that goes on into itself on every side: four octaves, from four
/// blobs across, stretched to go from 0 to 255.
fn noise(side: usize) -> Vec<u8> {
    let mut sum = vec![0.0f32; side * side * side];
    let mut strength = 1.0;
    for octave in 0..4u32 {
        let cells = 4usize << octave;
        let corner = |x: usize, y: usize, z: usize| {
            let n = (x % cells) + cells * ((y % cells) + cells * (z % cells));
            chance(n as u32 + 100_003 * octave)
        };
        // Where each texel lies among the cells, the same each way.
        let along: Vec<(usize, f32)> = (0..side)
            .map(|i| {
                let at = (i as f32 + 0.5) * cells as f32 / side as f32;
                let f = at.fract();
                (at as usize, f * f * (3.0 - 2.0 * f))
            })
            .collect();
        for (iz, &(z, fz)) in along.iter().enumerate() {
            for (iy, &(y, fy)) in along.iter().enumerate() {
                for (ix, &(x, fx)) in along.iter().enumerate() {
                    let row = |y: usize, z: usize| {
                        corner(x, y, z) * (1.0 - fx) + corner(x + 1, y, z) * fx
                    };
                    let sheet = |z: usize| row(y, z) * (1.0 - fy) + row(y + 1, z) * fy;
                    sum[ix + side * (iy + side * iz)] +=
                        strength * (sheet(z) * (1.0 - fz) + sheet(z + 1) * fz);
                }
            }
        }
        strength *= 0.5;
    }
    let (lo, hi) = sum
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
    sum.iter()
        .map(|v| ((v - lo) / (hi - lo) * 255.0).round() as u8)
        .collect()
}

fn noise_image() -> Image {
    let mut image = Image::new(
        Extent3d {
            width: NOISE as u32,
            height: NOISE as u32,
            depth_or_array_layers: NOISE as u32,
        },
        TextureDimension::D3,
        noise(NOISE),
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

/// How far apart the water's grid's points are, and the most of them either way.
const GRID: f32 = 0.0022;
const MOST_GRID: u32 = 140;

/// The water's grid over a polygon (x, z from the piece's middle), facing up: its first texture
/// coordinates where each point is, its second where that is on the polygon's field. Squares
/// wholly outside the polygon are left out.
pub fn grid(field: &crate::ice::Field) -> Mesh {
    let span = Vec2::new(field.size[0] as f32, field.size[1] as f32) * field.texel;
    let step = GRID.max(span.max_element() / MOST_GRID as f32);
    let across = [
        (span.x / step).ceil() as usize + 1,
        (span.y / step).ceil() as usize + 1,
    ];
    let mut positions = Vec::with_capacity(across[0] * across[1]);
    let mut fields = Vec::with_capacity(across[0] * across[1]);
    for z in 0..across[1] {
        for x in 0..across[0] {
            let p = field.origin + (Vec2::new(x as f32, z as f32) * step).min(span);
            positions.push(p);
            fields.push(field.uv(p));
        }
    }
    // Whether any of a square of the field is inside the polygon.
    let wet = |x: usize, z: usize| {
        let texel = |i: usize, n: u32| ((i as f32 * step / field.texel) as usize).min(n as usize);
        let (x0, x1) = (texel(x, field.size[0]), texel(x + 1, field.size[0] - 1));
        let (z0, z1) = (texel(z, field.size[1]), texel(z + 1, field.size[1] - 1));
        (z0..=z1).any(|row| {
            (x0..=x1).any(|col| {
                field
                    .texels
                    .get(row * field.size[0] as usize + col)
                    .is_some_and(|d| *d > 0)
            })
        })
    };
    let mut indices = Vec::new();
    for z in 0..across[1] - 1 {
        for x in 0..across[0] - 1 {
            if wet(x, z) {
                let a = (z * across[0] + x) as u32;
                let (b, c, d) = (a + 1, a + across[0] as u32, a + across[0] as u32 + 1);
                indices.extend([a, c, b, b, c, d]);
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        positions
            .iter()
            .map(|p| [p.x, 0.0, p.y])
            .collect::<Vec<_>>(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_NORMAL,
        vec![[0.0, 1.0, 0.0]; positions.len()],
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_UV_0,
        positions.iter().map(|p| p.to_array()).collect::<Vec<_>>(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, fields)
    .with_inserted_indices(Indices::U32(indices))
}

/// How many quads there are of each kind of thing that falls and flies, in the order of
/// `storm.wesl`'s kinds: rain, where it lands, spray, water running off, drops flung.
const DROPS: [u32; 5] = [900, 260, 620, 260, 420];

/// Their mesh: each quad's four corners alike but for which corner each is, with four numbers of
/// the quad's own, from which the shader places it.
fn drops() -> Mesh {
    quads(&DROPS)
}

/// A mesh whose positions are numbers that its shader places it by, and no places, with its box about
/// nothing: two corners more, which no triangle has, say so. Bevy draws what is seen through in the order
/// of the middles of the meshes' boxes, each material's bias added, and such a box's middle, which is
/// nowhere, would have it drawn before or after the rest of its scene by which way the camera looks.
pub fn about_its_foot(mut mesh: Mesh) -> Mesh {
    let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return mesh;
    };
    let far = at
        .iter()
        .fold(Vec3::ZERO, |far, p| far.max(Vec3::from_array(*p).abs()));
    for (attribute, values) in mesh.attributes_mut() {
        match values {
            VertexAttributeValues::Float32x3(all)
                if attribute.id == Mesh::ATTRIBUTE_POSITION.id =>
            {
                all.extend([far.to_array(), (-far).to_array()]);
            }
            VertexAttributeValues::Float32x2(all) => all.extend([[0.0; 2]; 2]),
            VertexAttributeValues::Float32x3(all) => all.extend([[0.0; 3]; 2]),
            VertexAttributeValues::Float32x4(all) => all.extend([[0.0; 4]; 2]),
            other => unreachable!("no scene's mesh has {other:?}"),
        }
    }
    mesh
}

/// Where a mesh is for the order things are drawn in: the middle of its box.
#[cfg(test)]
pub fn middle(mesh: &Mesh) -> Vec3 {
    let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        panic!("positions");
    };
    let at = || at.iter().map(|p| Vec3::from_array(*p));
    let (low, high) = (at().reduce(Vec3::min), at().reduce(Vec3::max));
    (low.unwrap() + high.unwrap()) / 2.0
}

/// How many corners a mesh is drawn by: all but those that say how far it reaches ([`about_its_foot`]).
#[cfg(test)]
pub fn drawn(mesh: &Mesh) -> usize {
    mesh.indices().unwrap().iter().max().unwrap() + 1
}

/// So many quads of each kind, as `drops` has them.
pub fn quads(kinds_of: &[u32]) -> Mesh {
    let count: u32 = kinds_of.iter().sum();
    let mut own = Vec::with_capacity(4 * count as usize);
    let mut corners = Vec::with_capacity(own.capacity());
    let mut kinds = Vec::with_capacity(own.capacity());
    let mut indices = Vec::with_capacity(6 * count as usize);
    let mut n = 0;
    for (kind, many) in kinds_of.iter().enumerate() {
        for _ in 0..*many {
            let numbers = [0, 1, 2].map(|i| chance(4 * n + i));
            let first = 4 * n;
            for corner in [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]] {
                own.push(numbers);
                corners.push(corner);
                kinds.push([kind as f32, chance(4 * n + 3)]);
            }
            indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
            n += 1;
        }
    }
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, own)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, kinds)
    .with_inserted_indices(Indices::U32(indices));
    about_its_foot(mesh)
}

/// The crooked line a stroke of lightning takes from `from` down to `to`, halved `HALVINGS`
/// times, each middle thrown aside by a share of what it halves.
fn crooked(from: Vec3, to: Vec3, seed: u32) -> Vec<Vec3> {
    const HALVINGS: u32 = 5;
    let mut line = vec![from, to];
    for turn in 0..HALVINGS {
        let mut finer = Vec::with_capacity(line.len() * 2);
        for (i, pair) in line.windows(2).enumerate() {
            let aside = pair[0].distance(pair[1]) * 0.24;
            let n = seed.wrapping_mul(1009) + 97 * turn + 3 * i as u32;
            let by = Vec3::new(
                chance(n) - 0.5,
                (chance(n + 1) - 0.5) * 0.4,
                chance(n + 2) - 0.5,
            );
            finer.push(pair[0]);
            finer.push((pair[0] + pair[1]) / 2.0 + by * 2.0 * aside);
        }
        finer.push(to);
        line = finer;
    }
    line
}

/// A stroke of lightning from `from` down to `to` as a mesh: its channel, and three that fork
/// off it and end in the air, each a thread of three sides that thins to its end.
fn bolt(from: Vec3, to: Vec3, thick: f32, seed: u32) -> Mesh {
    let main = crooked(from, to, seed);
    let mut threads = vec![(main.clone(), thick, thick * 0.55)];
    for fork in 0..3u32 {
        let n = seed.wrapping_mul(31) + 7 * fork;
        let at = main[(main.len() as f32 * (0.2 + 0.2 * fork as f32 + 0.1 * chance(n))) as usize];
        let turn = chance(n + 1) * TAU;
        let long = from.distance(to) * (0.22 + 0.16 * chance(n + 2));
        let end = at + Vec3::new(turn.cos() * 0.7, -0.75, turn.sin() * 0.7) * long;
        threads.push((crooked(at, end, n + 3), thick * 0.5, 0.0));
    }
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for (line, first, last) in threads {
        let start = positions.len() as u32;
        for (i, p) in line.iter().enumerate() {
            let r = first + (last - first) * i as f32 / (line.len() - 1) as f32;
            positions.extend((0..3).map(|side| {
                let a = side as f32 * TAU / 3.0;
                (*p + Vec3::new(a.cos(), 0.0, a.sin()) * r).to_array()
            }));
        }
        for i in 0..line.len() as u32 - 1 {
            for side in 0..3 {
                let next = (side + 1) % 3;
                let [a, b] = [side, next].map(|s| start + 3 * i + s);
                indices.extend([a, b, a + 3, b, b + 3, a + 3]);
            }
        }
    }
    let up = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
    .with_inserted_indices(Indices::U32(indices))
}

// --- The scene ---------------------------------------------------------------------------------

/// How far the storm reaches about the piece at least and at most, in how tall that is; how high over it
/// the clouds hang: well over the piece and whatever stands beside it, and never lower than this; and how
/// thick they are, against how far they reach.
const WIDE: (f32, f32) = (1.7, 2.5);
const DECK_LEAST: f32 = 0.11;
const DECK_THICK: f32 = 0.62;
/// How much of the board the clouds may hide at most, from above.
const VEIL: f32 = 0.74;
/// The mist on the water: how thick it is (how much of the light through as much of it as it reaches is
/// lost, as a power of e), its color where only the room lights it, and how bright in it are the light from
/// under the water and the lightning.
const THICK: f32 = 2.6;
const MISTY: Vec3 = Vec3::new(0.030, 0.042, 0.048);
const IN_MIST: (f32, f32) = (0.22, 0.30);
/// The clouds' color where light falls on them, the rain's, the water's where a look gives none
/// and the light from under it (linear).
const CLOUD: Vec3 = Vec3::new(0.115, 0.13, 0.15);
const RAIN_LIGHT: Vec3 = Vec3::new(0.62, 0.72, 0.80);
const DEEP: [f32; 3] = [0.03, 0.23, 0.26];
const UNDER: [f32; 3] = [0.25, 0.95, 0.62];
/// The lightning's own light, brighter than white: it blooms where the camera blooms.
const BOLT: LinearRgba = LinearRgba::new(5.0, 6.6, 9.0, 1.0);
/// How bright the sea's own light is on the piece at its brightest, from each of so many places
/// round it, against the environment's own light on the table.
const SHINES: f32 = 0.10;
const SHINE_FROM: usize = 3;
/// A stroke of lightning's size while it is not seen: too small to be, but drawn, so that what it
/// is drawn with is ready as it strikes.
const UNSEEN: f32 = 1e-4;

/// What every storm is drawn with, made as the client starts.
#[derive(Resource)]
pub struct Shared {
    pub noise: Handle<Image>,
    drops: Handle<Mesh>,
}

/// A part of a storm, under its `Rising`: the water over one polygon (how deep the still water
/// stands there), the mist on it, the clouds, all that falls and flies, a stroke of lightning, or one of the lamps that are the sea's light on the piece, with its
/// intensity at its brightest.
#[derive(Component, Debug, Clone)]
enum Part {
    Water(Handle<SeaMaterial>),
    Mist(Handle<AirMaterial>),
    Clouds(Handle<CloudsMaterial>),
    Drops(Handle<StormMaterial>),
    Bolt(usize),
    Lamp(f32),
}

/// The storm over the area a piece rises in, on its `Rising`: how far it reaches about the piece's foot,
/// how high over that its underside and its top are, and how far off each stroke of lightning is.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
struct Cell {
    wide: f32,
    deck: (f32, f32),
    far: [f32; STRIKES.len()],
}

/// How far inside the border round the board's floor a scene ends, so that where it is cut is not
/// drawn in the same place as the border.
const CLEAR: f32 = 0.0004;
/// The floor where a piece stands on none: there is nothing to go through.
const OPEN: f32 = 100.0;

/// Where a scene's floor lies: its middle (x, z) from the piece's foot, and half its size.
pub fn floor_from(floor: Option<Rect>, foot: Vec2) -> Vec4 {
    match floor.map(|f| f.inflate(-CLEAR)) {
        Some(f) if f.contains(foot) => (f.center() - foot)
            .extend(f.half_size().x)
            .extend(f.half_size().y),
        _ => Vec4::new(0.0, 0.0, OPEN, OPEN),
    }
}

impl Cell {
    /// Over this ground, for a piece that reaches so far and is so tall.
    fn over(plot: &Plot, reach: f32, tall: f32) -> Cell {
        let wide = (plot.keeps.y * 1.1).clamp(tall * WIDE.0, tall * WIDE.1);
        let base = DECK_LEAST.max(tall * 1.5).max(plot.clear() + 0.02);
        Cell {
            wide,
            deck: (base, base + wide * DECK_THICK),
            // Down to the water, or among the clouds.
            far: STRIKES.map(|s| {
                let most = if s.lands {
                    plot.ends(s.toward()) * 0.85
                } else {
                    wide * 0.6
                };
                most.min(reach * s.far)
            }),
        }
    }

    /// Where a stroke comes down from and to, from the piece's foot.
    fn stroke(&self, which: usize, water: f32) -> (Vec3, Vec3) {
        let strike = &STRIKES[which];
        let far = strike.toward() * self.far[which];
        let to = Vec3::new(far.x, water, far.y);
        let from = Vec3::new(far.x * 1.12, self.deck.0 + 0.03, far.y * 1.12 - 0.02);
        (from, if strike.lands { to } else { from })
    }
}

fn make_shared(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    commands.insert_resource(Shared {
        noise: images.add(noise_image()),
        drops: meshes.add(drops()),
    });
}

pub fn linear(srgb: [f32; 3]) -> Vec3 {
    let c = Color::srgb(srgb[0], srgb[1], srgb[2]).to_linear();
    Vec3::new(c.red, c.green, c.blue)
}

/// What the storm's parts are made with, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    plain: ResMut<'w, Assets<StandardMaterial>>,
    seas: ResMut<'w, Assets<SeaMaterial>>,
    clouds: ResMut<'w, Assets<CloudsMaterial>>,
    storms: ResMut<'w, Assets<StormMaterial>>,
}

/// Gives a storm just begun its parts, nothing of them to be seen yet, so that what they are
/// drawn with is ready when they are.
fn gather(
    mut commands: Commands,
    shared: Option<Res<Shared>>,
    makers: Option<Makers>,
    (mut plots, airs): (Plots, Option<Airs>),
    begun: Query<(Entity, &Rising, &Transform, &ChildOf), Added<Rising>>,
    (rooms, room): (Option<Res<Environments>>, Option<Res<Chosen>>),
) {
    let (Some(shared), Some(mut makers), Some(mut airs)) = (shared, makers, airs) else {
        return;
    };
    for (entity, rising, foot, parent) in &begun {
        let Element::Sea(look) = &rising.element else {
            continue;
        };
        let plot = plots.of(rising, foot.translation, parent.0);
        let cell = Cell::over(&plot, rising.reach, rising.tall);
        commands.entity(entity).insert(cell);
        let unseen = (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        let mut water = 0.0f32;
        for polygon in &plot.polygons {
            let field = crate::ice::field(polygon);
            let still = stands(rising.tall, field.deepest);
            water = water.max(still);
            let farthest = polygon.iter().map(|p| p.length()).fold(0.0, f32::max);
            let deep = linear(look.water.unwrap_or(DEEP));
            let glow = linear(look.glow.unwrap_or(UNDER));
            let material = makers.seas.add(SeaMaterial {
                base: StandardMaterial {
                    base_color: Color::WHITE,
                    alpha_mode: AlphaMode::Blend,
                    reflectance: 0.5,
                    ..default()
                },
                extension: Sea {
                    water: Water {
                        level: Vec4::ZERO,
                        size: Vec4::new(field.deepest, farthest, rising.reach, still),
                        deep: deep.extend(0.0),
                        glow: glow.extend(0.0),
                    },
                    field: plots.picture(&field),
                    noise: shared.noise.clone(),
                },
            });
            commands.spawn((
                Name::new(format!("Sea {}", rising.cell)),
                Part::Water(material.clone()),
                Mesh3d(makers.meshes.add(grid(&field))),
                MeshMaterial3d(material),
                Transform::default(),
                unseen.clone(),
                ChildOf(entity),
            ));
        }
        let (misty, air) = airs.make(&mut makers.meshes, &shared, (rising, &plot));
        commands.spawn((Name::new("Mist"), Part::Mist(misty), air, ChildOf(entity)));
        // In the map's own metres, as its shader has it.
        let large = rising.view.scale;
        let clouds = makers.clouds.add(CloudsMaterial {
            clouds: Clouds {
                foot: Vec4::ZERO,
                deck: Vec4::new(cell.deck.0 / large, cell.deck.1 / large, 0.0, VEIL),
                keeps: (Vec3::new(rising.reach, rising.tall, cell.wide) / large).extend(large),
                flash: Vec4::ZERO,
                light: CLOUD.extend(0.0),
            },
            noise: shared.noise.clone(),
        });
        let (base, top) = cell.deck;
        let across = 2.0 * cell.wide;
        commands.spawn((
            Name::new("Storm clouds"),
            Part::Clouds(clouds.clone()),
            Mesh3d(makers.meshes.add(Cuboid::new(across, top - base, across))),
            MeshMaterial3d(clouds),
            Transform::from_xyz(0.0, (base + top) / 2.0, 0.0),
            unseen.clone(),
            ChildOf(entity),
        ));
        let (middle, half) = plot.sheet();
        let storm = makers.storms.add(StormMaterial {
            storm: Storm {
                now: Vec4::ZERO,
                falls: Vec4::new(half.x, half.y, base + 0.03, 0.03),
                middle: Vec4::new(middle.x, middle.y, rising.reach, rising.tall),
                rises: Vec4::new(water, RISE_AT, RISE_AT + RISE, WAKES),
                light: RAIN_LIGHT.extend(1.0),
                lies: plot.lies,
                keeps: plot.keeps,
            },
            inside: plot.inside.clone(),
        });
        commands.spawn((
            Name::new("Rain"),
            Part::Drops(storm.clone()),
            Mesh3d(shared.drops.clone()),
            MeshMaterial3d(storm),
            Transform::default(),
            unseen.clone(),
            ChildOf(entity),
        ));
        let bright = makers.plain.add(StandardMaterial {
            base_color: BOLT.into(),
            unlit: true,
            fog_enabled: false,
            cull_mode: None,
            alpha_mode: AlphaMode::Add,
            ..default()
        });
        for (i, strike) in STRIKES.iter().enumerate().filter(|(_, s)| s.lands) {
            let (from, to) = cell.stroke(i, water);
            let thick = 0.0007 + 0.0006 * strike.power;
            commands.spawn((
                Name::new("Lightning"),
                Part::Bolt(i),
                Mesh3d(makers.meshes.add(bolt(from, to, thick, i as u32 + 1))),
                MeshMaterial3d(bright.clone()),
                Transform::from_scale(Vec3::splat(UNSEEN)),
                unseen.clone(),
                ChildOf(entity),
            ));
        }
        // The sea's light, from low round the piece. A lamp of so many lumens gives so many
        // lux at a distance: 1 / 4π of them over its square.
        let lux = rooms
            .as_ref()
            .zip(room.as_ref())
            .and_then(|(all, one)| all.chosen(one))
            .map_or(0.0, |room| room.key_light().illuminance);
        let away = (rising.reach * 2.0).max(rising.tall * 0.6);
        let color = look.glow.unwrap_or(UNDER);
        for i in 0..SHINE_FROM {
            let way = TAU * (i as f32 + 0.75) / SHINE_FROM as f32;
            commands.spawn((
                Name::new("The sea's light"),
                Part::Lamp(lux * SHINES * 2.0 * TAU * away * away),
                PointLight {
                    color: Color::srgb(color[0], color[1], color[2]),
                    intensity: 0.0,
                    range: away * 3.0,
                    ..default()
                },
                Transform::from_xyz(
                    way.cos() * away,
                    water + rising.tall * 0.06,
                    -way.sin() * away,
                ),
                ChildOf(entity),
            ));
        }
    }
}

/// Goes on with each storm: how far it is, its sounds as they fall due, the room's light, and the
/// next move held back until it has all but passed; and takes it away once it is over.
#[allow(clippy::too_many_arguments)]
fn pass(
    mut commands: Commands,
    time: Res<Time>,
    watch: Res<WatchStatus>,
    (pace, paced): (Option<Res<MovePace>>, Option<ResMut<Paced>>),
    (weather, awakening): (Option<ResMut<Weather>>, Option<Res<Awakening>>),
    rites: Query<&Rite>,
    mut storms: Query<(Entity, &mut Rising, Option<&Cell>, Option<&breach::Struck>)>,
    pieces: Query<(Entity, &PieceAt)>,
    (mut sounds, mut hushed): (MessageWriter<Own>, MessageWriter<Hush>),
) {
    let seq = watch.table.as_ref().map(|t| t.state.move_seq);
    let tick = watch.table.as_ref().and_then(|t| t.tick());
    let mut now = Weather::default();
    let mut left: f32 = 0.0;
    for (entity, mut rising, cell, struck) in &mut storms {
        if rising.rehearsed {
            continue;
        }
        rising.secs += time.delta_secs();
        // One of a stage is over with the stage, until the table has gone on from it.
        let left_behind = Some(rising.seq) != seq
            || struck.is_some_and(|s| tick != Some(s.tick))
                && match breach::act_of(&rising) {
                    Some(breach::Act::Takes) => rising.secs < breach::BURSTS,
                    _ => true,
                };
        if rising.cut.is_none() && left_behind && rising.secs < rising.element.passes().0 {
            rising.cut = Some(rising.secs);
            for (_, file) in rising.element.sounds() {
                if let Some(file) = file {
                    hushed.write(Hush(file.clone()));
                }
            }
            // What the piece does is made to the scene, and is over with it: it would stand there for seconds
            // as it was to be while something hid it.
            for (piece, at) in &pieces {
                if at.cell == rising.cell {
                    commands
                        .entity(piece)
                        .try_insert(rig::Ends(rig::RISES.into()));
                }
            }
        }
        if rising.over() {
            commands.entity(entity).despawn();
            continue;
        }
        if rising.cut.is_none() {
            sounds.write_batch(rising.due().into_iter().map(Own));
            left = left.max(rising.element.passes().1 - rising.secs);
        }
        let dark = match rising.element {
            Element::Sea(_) => None,
            Element::Blizzard(_) => Some(blizzard::Snow::at(rising.secs, rising.cut).dark),
            // Dimmed, for the light in the ice, and no darker than the ice can be seen in.
            Element::Icebound(_) => Some(0.6 * icebound::Frost::at(rising.secs, rising.cut).dark),
            Element::Umbra(_) => Some(umbra::Gloom::at(rising.secs, rising.cut).dark),
            Element::Mire(_) => Some(mire::Night::at(rising.secs, rising.cut).dark),
            Element::Masque(_) => Some(masque::Play::at(rising.secs, rising.cut).dark),
            // Dimmed: what is in the well is a light of its own.
            Element::Abyss(_) => Some(0.65 * abyss::Fall::at(rising.secs, rising.cut).dark),
            Element::Pyramid(_) => Some(0.9 * pyramid::Vigil::at(rising.secs, rising.cut).dark),
            Element::Gateway(_) => Some(0.9 * gateway::Hinge::at(rising.secs, rising.cut).dark),
            // Darker than any storm, at the most: it draws in the light itself.
            Element::Slumber(_) => Some(1.4 * slumber::Sleep::at(rising.secs, rising.cut).dark),
            Element::Genesis(_) => Some(genesis::Dawn::at(rising.secs, rising.cut).dark),
            Element::Moonlit(_) => Some(moonlit::Night::at(rising.secs, rising.cut).dark),
            Element::Nova(ref look) => Some(nova::Now::at(look.act, rising.secs, rising.cut).dark),
            Element::Hellmouth(_) => Some(hellmouth::Burning::at(rising.secs, rising.cut).dark),
            // The stage's light alone, if one is set for it.
            Element::Breach(..) | Element::Depths(..) => Some(0.0),
            Element::Scourge(..) => Some(1.15 * scourge::Now::at(rising.secs, rising.cut).dark),
        };
        if let Some(dark) = dark {
            now.dark = now.dark.max(dark);
            continue;
        }
        let levels = rising.levels();
        now.dark = now.dark.max(levels.dark);
        if levels.flash > now.flash
            && let Some((which, _)) = strikes(rising.secs)
        {
            now.flash = levels.flash;
            if let Some(cell) = cell {
                now.from = cell.stroke(which, 0.0).0;
            }
        }
    }
    if let Some(awakening) = awakening {
        (now.dimmed, now.paint) = awakening.light();
    }
    for (down, paint) in rites.iter().map(Rite::light) {
        if down > now.dimmed {
            (now.dimmed, now.paint) = (down, paint);
        }
    }
    if let Some(mut weather) = weather {
        weather.set_if_neq(now);
    }
    // Moves shown at once wait for nothing.
    if left > 0.0
        && pace.map_or(Pace::Normal, |p| p.0) != Pace::Off
        && let Some(mut paced) = paced
    {
        paced.hold(left);
    }
}

/// Draws each storm as it is now.
#[allow(clippy::type_complexity)]
fn draw(
    (makers, airs): (Option<Makers>, Option<Airs>),
    looker: Looker,
    storms: Query<(&Rising, &Cell, &GlobalTransform)>,
    mut parts: Query<(&Part, &ChildOf, &mut Transform, Option<&mut PointLight>)>,
) {
    let (Some(mut makers), Some(mut airs)) = (makers, airs) else {
        return;
    };
    let eye = looker.eye();
    for (part, of, mut at, lamp) in &mut parts {
        let Ok((rising, cell, foot)) = storms.get(of.0) else {
            continue;
        };
        let levels = rising.levels();
        let stroke = strikes(rising.secs).filter(|_| levels.flash > 0.0);
        match part {
            Part::Water(handle) => {
                if let Some(mut m) = makers.seas.get_mut(handle) {
                    let water = &mut m.extension.water;
                    water.level = Vec4::new(levels.flood, levels.wild, levels.dome, rising.secs);
                    water.deep.w = levels.glow;
                    water.glow.w = levels.flash;
                }
            }
            Part::Mist(handle) => {
                airs.now(handle, foot.translation(), rising.secs, |air| {
                    let tall = rising.tall;
                    let wide = air.fills(rising.reach) * 1.15;
                    air.shape = Vec4::new(wide, wide * 0.8, 0.0, tall * 0.85);
                    air.piece = Vec4::new(tall, rising.reach * 1.2, 0.8, 0.0);
                    air.body = MISTY.extend(THICK * levels.mist / wide);
                    let (wheels, lifts) = (0.35 * rising.secs, 0.03 * tall * rising.secs);
                    air.moves = Vec4::new(wheels, lifts, 1.1 / wide, 0.6);
                    air.lays.x = 0.8;
                    let look = match &rising.element {
                        Element::Sea(look) => look.glow,
                        _ => None,
                    };
                    let under = linear(look.unwrap_or(UNDER)) * IN_MIST.0 * levels.shine;
                    air.lit(0, Vec3::ZERO, rising.reach * 1.8, under);
                    if let Some((which, _)) = stroke {
                        let struck = cell.stroke(which, tall * 0.4).1;
                        let light = BOLT.to_vec3().normalize() * IN_MIST.1 * levels.flash;
                        air.lit(1, struck, tall * 0.9, light);
                    } else {
                        air.lit(1, Vec3::ZERO, tall, Vec3::ZERO);
                    }
                });
            }
            Part::Clouds(handle) => {
                if let Some(mut m) = makers.clouds.get_mut(handle) {
                    let clouds = &mut m.clouds;
                    clouds.foot = foot.translation().extend(rising.secs);
                    clouds.deck.z = levels.clouds;
                    let above = eye.is_some_and(|eye| eye.y > clouds.foot.y + cell.deck.0);
                    clouds.light.w = if above { 1.0 } else { 0.0 };
                    clouds.flash = stroke.map_or(Vec4::ZERO, |(which, _)| {
                        let from = cell.stroke(which, 0.0).0 / rising.view.scale;
                        from.extend(levels.flash * 2.4)
                    });
                }
            }
            Part::Drops(handle) => {
                if let Some(mut m) = makers.storms.get_mut(handle) {
                    let storm = &mut m.storm;
                    storm.now = Vec4::new(rising.secs, levels.rain, 0.0, levels.flash);
                    storm.light.w = levels.spray;
                }
            }
            Part::Bolt(i) => {
                let struck = stroke.is_some_and(|(which, _)| which == *i);
                let size = if struck && levels.flash > 0.12 {
                    1.0
                } else {
                    UNSEEN
                };
                at.set_if_neq(Transform::from_scale(Vec3::splat(size)));
            }
            Part::Lamp(lumens) => {
                if let Some(mut lamp) = lamp {
                    // Never quite steady: it comes up through moving water.
                    let wavers = 1.0 + 0.12 * (rising.secs * 9.0).sin();
                    lamp.intensity = lumens * levels.shine * wavers;
                }
            }
        }
    }
}

/// Lays out one of each scene the look's pieces may come in, and what its areas are scourged with.
fn rehearse(mut commands: Commands, stage: Stage) {
    let (Some(look), Some((root, middle))) = (stage.look(), stage.board()) else {
        return;
    };
    let mut springs = false;
    let mut scenes: Vec<Element> = Vec::new();
    for piece in look.pieces.values() {
        scenes.extend(Element::of(piece));
        let breaks_up = piece.breach.clone();
        scenes.extend(breaks_up.map(|b| Element::Breach(b, breach::Act::Takes)));
        // All that is drawn as one goes under is as it comes up.
        let depths = piece.depths.clone();
        scenes.extend(depths.map(|d| Element::Depths(d, depths::Act::Surges)));
        // They differ in their paint alone.
        if let Some(spring) = piece.spring.as_ref().filter(|_| !springs) {
            springs = true;
            scenes.push(Element::Breach(spring.breach(), breach::Act::Springs));
        }
    }
    let wrath = scourge::Wrath {
        paint: Vec3::ONE,
        might: 1.0,
    };
    let scourge = look.scourge.clone();
    scenes.extend(scourge.map(|s| Element::Scourge(s, wrath)));
    for element in scenes {
        let breaks_up = matches!(element, Element::Breach(..));
        let scene = Rising::rehearsal(element);
        let foot = middle + Vec3::Y * crate::portal::LIFT;
        let mut scene = commands.spawn((
            Name::new("A scene rehearsed"),
            Rehearsal,
            scene.lies(foot),
            scene,
            Visibility::default(),
            ChildOf(root),
        ));
        if breaks_up {
            scene.insert(breach::Struck {
                tick: default(),
                built: Some(Transform::from_translation(foot)),
                room: None,
                edge: Vec::new(),
            });
        }
    }
}

pub struct SeaPlugin;

impl Plugin for SeaPlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (SEA_SHADER, include_bytes!("sea/sea.wesl").as_slice()),
            (CLOUDS_SHADER, include_bytes!("sea/clouds.wesl").as_slice()),
            (STORM_SHADER, include_bytes!("sea/storm.wesl").as_slice()),
        ] {
            files.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                shader,
            );
        }
        app.add_plugins((
            MaterialPlugin::<SeaMaterial>::default(),
            MaterialPlugin::<CloudsMaterial>::default(),
            MaterialPlugin::<StormMaterial>::default(),
        ))
        .add_systems(Startup, make_shared)
        .add_plugins(SeaSystems);
    }
}

/// The systems alone, without the shaders and their materials' renderer: what a test with no
/// window adds.
pub struct SeaSystems;

impl Plugin for SeaSystems {
    fn build(&self, app: &mut App) {
        app.init_resource::<Weather>()
            .init_resource::<BoardFloor>()
            .add_message::<Own>()
            .add_message::<Hush>()
            .add_systems(Rehearse, rehearse)
            // A scene's time goes on from the frame the board lays it in, as its piece's does.
            .add_systems(
                Update,
                (gather, pass, draw).chain().after(crate::board::Laid),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::{Appearance, Appearances};
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    /// Every moment of a storm, a hundredth of a second apart.
    fn moments() -> impl Iterator<Item = f32> {
        (0..=(LENGTH * 100.0) as u32).map(|i| i as f32 / 100.0)
    }

    /// Bevy orders what is seen through by the middles of the meshes' boxes: one whose positions are only
    /// numbers is to be where its scene stands, and every corner it is drawn by as it was.
    #[test]
    fn a_mesh_of_numbers_is_ordered_by_where_its_scene_stands() {
        let corners = |mesh: &Mesh| match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(VertexAttributeValues::Float32x3(at)) => at.clone(),
            _ => panic!("positions"),
        };
        let (mesh, drawn) = (quads(&[5, 9]), 4 * 14);
        assert_eq!(super::drawn(&mesh), drawn);
        assert_eq!(middle(&mesh), Vec3::ZERO);
        assert_eq!(corners(&mesh).len(), drawn + 2);
        assert!(mesh.indices().unwrap().iter().all(|i| i < drawn));
        for (attribute, values) in mesh.attributes() {
            assert_eq!(values.len(), drawn + 2, "{}", attribute.name);
        }
        let before = corners(&mesh);
        let again = about_its_foot(mesh);
        assert_eq!(corners(&again)[..drawn], before[..drawn]);
    }

    #[test]
    fn a_storm_gathers_floods_wakes_what_rises_and_leaves_nothing() {
        assert_eq!(
            Levels::at(0.0, None),
            Levels {
                spray: 1.0,
                ..default()
            }
        );
        assert_eq!(
            Levels::at(LENGTH, None),
            Levels {
                spray: 1.0,
                ..default()
            }
        );
        // The storm comes before the sea, and the sea covers the area before the piece breaks
        // it.
        let first = |of: fn(&Levels) -> f32| {
            moments()
                .find(|t| of(&Levels::at(*t, None)) > 0.05)
                .unwrap()
        };
        assert!(first(|l| l.clouds) < first(|l| l.rain));
        assert!(first(|l| l.rain) < first(|l| l.flood));
        assert!(first(|l| l.flood) < RISE_AT);
        assert!(Levels::at(RISE_AT + 0.1, None).flood > 0.99);
        // All of it is there as the piece wakes.
        let woken = Levels::at(WAKES, None);
        assert!(woken.clouds == 1.0 && woken.dark == 1.0 && woken.rain == 1.0);
        assert!(woken.flood == 1.0 && woken.flash == 1.0);
        // The sea is gone before the light is back.
        let gone = moments()
            .filter(|t| *t > WAKES)
            .find(|t| Levels::at(*t, None).flood == 0.0)
            .unwrap();
        assert!(Levels::at(gone, None).dark > 0.0, "{gone}");
    }

    #[test]
    fn a_storm_cut_short_fades_from_where_it_was() {
        let cut = 3.0;
        let (before, at) = (Levels::at(cut, None), Levels::at(cut, Some(cut)));
        assert_eq!((before.flood, before.dark), (at.flood, at.dark));
        let mut last = at;
        for i in 1..=20 {
            let now = Levels::at(cut + CUT * i as f32 / 20.0, Some(cut));
            assert!(now.flood <= last.flood && now.dark <= last.dark && now.flash == 0.0);
            last = now;
        }
        assert_eq!(last, Levels::default());
    }

    #[test]
    fn lightning_never_flashes_more_than_three_times_in_a_second() {
        // Each time it grows brighter again is a flash.
        let mut flashes = Vec::new();
        let mut last = 0.0;
        let mut rising = false;
        for i in 0..(LENGTH * 1000.0) as u32 {
            let t = i as f32 / 1000.0;
            let now = Levels::at(t, None).flash;
            if now > last && !rising {
                flashes.push(t);
            }
            rising = now > last;
            last = now;
        }
        assert_eq!(flashes.len(), 2 * STRIKES.len(), "{flashes:?}");
        for from in &flashes {
            let within = flashes
                .iter()
                .filter(|t| (*from..*from + 1.0).contains(*t))
                .count();
            assert!(within <= 3, "{within} from {from}");
        }
    }

    #[test]
    fn the_noise_goes_on_into_itself_and_uses_all_its_range() {
        let side = 16;
        let n = noise(side);
        assert_eq!(n.len(), side * side * side);
        assert_eq!((n.iter().min(), n.iter().max()), (Some(&0), Some(&255)));
        // Across the seam texels differ no more than they do inside.
        let at = |x: usize, y: usize, z: usize| n[x + side * (y + side * z)] as i32;
        let (mut inside, mut seam) = (0, 0);
        for y in 0..side {
            for z in 0..side {
                inside = inside.max((at(7, y, z) - at(8, y, z)).abs());
                seam = seam.max((at(side - 1, y, z) - at(0, y, z)).abs());
            }
        }
        assert!(seam <= inside * 2, "{seam} against {inside}");
    }

    #[test]
    fn the_waters_grid_covers_its_area_and_little_else() {
        // An L: its box is half empty.
        let l = [
            Vec2::new(0.0, 0.0),
            Vec2::new(0.1, 0.0),
            Vec2::new(0.1, 0.03),
            Vec2::new(0.03, 0.03),
            Vec2::new(0.03, 0.1),
            Vec2::new(0.0, 0.1),
        ];
        let field = crate::ice::field(&l);
        let mesh = grid(&field);
        let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("no positions");
        };
        let mut area = 0.0;
        for t in mesh.indices().unwrap().iter().collect::<Vec<_>>().chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from_array(at[i]));
            let n = (b - a).cross(c - a);
            assert!(n.y >= 0.0, "it faces up");
            area += n.length() / 2.0;
        }
        let whole = 0.1 * 0.03 + 0.03 * 0.07;
        assert!((whole..whole * 1.35).contains(&area), "{area} of {whole}");
    }

    #[test]
    fn a_stroke_of_lightning_goes_from_the_clouds_to_the_water() {
        let (from, to) = (Vec3::new(0.01, 0.3, -0.02), Vec3::new(0.0, 0.005, 0.0));
        let line = crooked(from, to, 4);
        assert_eq!((line[0], *line.last().unwrap()), (from, to));
        assert_eq!(line.len(), 33);
        assert!(
            line.iter().any(|p| p.xz().distance(from.xz()) > 0.02),
            "it is crooked"
        );
        assert_eq!(line, crooked(from, to, 4), "the same every time");
        assert!(bolt(from, to, 0.001, 4).count_vertices() > 3 * line.len());
    }

    #[test]
    fn what_a_scene_puts_on_the_board_ends_inside_the_border_round_it() {
        let hollow = Rect::new(-0.45, -0.22, 0.45, 0.22);
        for foot in [Vec2::ZERO, Vec2::new(0.44, 0.21), Vec2::new(-0.3, 0.2)] {
            let floor = floor_from(Some(hollow), foot);
            let (middle, half) = (foot + floor.xy(), floor.zw());
            let cut = Rect::from_center_half_size(middle, half);
            assert!(
                hollow.contains(cut.min) && hollow.contains(cut.max),
                "{cut:?}"
            );
            assert!(
                half.x > 0.449 && half.y > 0.219,
                "all of it but a hair: {half}"
            );
        }
        // One that stands beside the board has no border about it.
        let beside = floor_from(Some(hollow), Vec2::new(0.6, 0.0));
        assert_eq!(beside.zw(), Vec2::splat(OPEN));
    }

    #[test]
    fn the_storm_hangs_over_its_area_and_clear_of_what_stands_there() {
        let corners = [(-0.03, -0.02), (0.05, -0.02), (0.05, 0.06), (-0.03, 0.06)];
        let plot = Plot {
            polygons: vec![corners.map(|(x, z)| Vec2::new(x, z)).into()],
            keeps: Vec4::new(0.03, 0.08, 0.02, 0.0),
            ..default()
        };
        let (reach, tall) = (0.02, 0.07);
        let cell = Cell::over(&plot, reach, tall);
        assert!(cell.deck.0 > tall * 1.4 && cell.deck.1 > cell.deck.0);
        assert!((tall * WIDE.0..=tall * WIDE.1).contains(&cell.wide));
        for (which, strike) in STRIKES.iter().enumerate() {
            let (from, to) = cell.stroke(which, 0.004);
            assert!(from.y > cell.deck.0 && from.xz().length() < cell.wide);
            if strike.lands {
                // On the area, and nowhere else.
                assert!(crate::areas::holds(&plot.polygons, to.xz()), "{to}");
                assert_eq!(to.y, 0.004);
            }
        }
        // Whatever tall thing stands beside it is under the clouds.
        let keeps = Vec4::new(0.03, 0.08, 0.3, 0.0);
        let beside = Cell::over(&Plot { keeps, ..plot }, reach, tall);
        assert!(beside.deck.0 > 0.3);
        // Water no deeper than an area takes, nor than the piece's ankles.
        assert!(stands(0.12, 0.03) <= 0.012 && stands(0.12, 0.006) < 0.003);
    }

    #[test]
    fn each_sound_of_a_star_is_heard_in_its_turn_whichever_act_it_is() {
        use crate::appearance::NovaSounds;
        use nova::Act;
        let named = |name: &str| Some(name.to_string());
        let heard = |act, sounds| {
            let look = crate::appearance::NovaLook {
                act,
                sounds,
                ..default()
            };
            let mut rising = Rising::new("a".into(), 0.03, 0.08, Element::Nova(look), 0);
            let mut heard = Vec::new();
            for tenth in 0..=150 {
                rising.secs = tenth as f32 / 10.0;
                heard.extend(rising.due());
            }
            heard
        };
        let all = NovaSounds {
            gathers: named("gathers"),
            meets: named("meets"),
            bursts: named("bursts"),
            opens: named("opens"),
            closes: named("closes"),
        };
        // There is no other for a star alone to meet.
        for act in [Act::Burst, Act::Collapse] {
            let two = NovaSounds {
                gathers: named("gathers"),
                bursts: named("bursts"),
                ..default()
            };
            assert_eq!(heard(act, two), ["gathers", "bursts"], "{act:?}");
            assert_eq!(
                heard(act, all.clone()),
                ["gathers", "bursts", "opens", "closes"],
                "{act:?}"
            );
        }
        assert_eq!(
            heard(Act::Union, all),
            ["gathers", "meets", "bursts", "opens", "closes"]
        );
    }

    #[test]
    fn a_scene_rehearsed_stays_at_its_beginning_and_nobody_hears_of_it() {
        const LOOK: &str = "format = 103\ngames = [\"made-up\"]\n\
            [pieces.whale]\nmodel = \"models/whale.glb\"\nrises = [\"call\"]\nsea = {}\nbreach = {}\n\
            [pieces.ant]\nmodel = \"models/ant.glb\"\nspring = {}\n\
            [pieces.bee]\nmodel = \"models/bee.glb\"\nspring = {}\n";
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(9)))
            .init_resource::<WatchStatus>()
            .insert_resource(Appearances(vec![Appearance::parse(LOOK).unwrap()]))
            .add_plugins(SeaSystems);
        let board = (crate::board::BoardRoot::default(), Transform::default());
        app.world_mut().spawn(board);
        crate::loading::rehearse_for_test(&mut app, "made-up");
        for _ in 0..5 {
            app.update();
        }
        let world = app.world_mut();
        assert!(
            world
                .resource_mut::<Messages<Own>>()
                .drain()
                .next()
                .is_none()
        );
        assert_eq!(*world.resource::<Weather>(), Weather::default());
        let mut scenes = world.query_filtered::<&Rising, With<Rehearsal>>();
        let scenes: Vec<&Rising> = scenes.iter(world).collect();
        // Out of the sea, up through the ground, and one of those that spring up.
        assert_eq!(scenes.len(), 3);
        for scene in scenes {
            assert!(scene.secs == 0.0 && scene.cut.is_none() && !scene.plays());
        }
    }
}
