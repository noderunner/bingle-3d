//! Environments: where the table stands. The plain one is a felt-covered table in a dim room; the
//! others are places, modelled by the asset pipeline. Which one is this client's own choice, as
//! the board's wood is: the server knows nothing of it, the game is the same in any of them, and
//! each player at a table may be sitting somewhere else.
//!
//! An environment is a file, `assets/environments/<id>.toml` (data, never code), which may give:
//! - `model`: a glTF file, every node of which is drawn where it stands, each part in the
//!   material of `materials` its own is named for;
//! - `ground`: instead of a model or with one, a flat top at the table's height in a material;
//! - `sun`: the light that casts the shadows; `sky`: the light from all round, as the two
//!   cubemaps Bevy's `EnvironmentMapLight` reads, and what is seen behind everything (a cubemap,
//!   a sky with clouds made as it is seen (`clouds.rs`), or the plain `background`); `fog`; `exposure`;
//! - `camera`: how far back the orbit camera may go there, and how far about the free camera;
//! - `seating`: the node of the model that is a cushion, laid out once for each seat of the game;
//! - `pedestal`: the nodes that are a pedestal and a seat beside it, drawn in place of the table
//!   and the cushions for a game whose look asks for them (`[environment] pedestal`);
//! - `shadows.none`: materials whose parts cast no shadow; `drift`: materials whose texture
//!   moves; `sway`: materials that move in the wind (`leaves.rs`);
//! - `waters`: pools, each by the materials of its surface, of what is under it and of what swims in it,
//!   and `reflection`, the picture of the place they give back (`pond.rs`);
//! - `lamps`: lights beside the sun, each where it stands: a flame's, or a spot's pool of light
//!   (`aim`, `cone`), which may cast shadows and waver as a flame does (`flicker`); `flames`:
//!   materials whose glow wavers with them;
//! - `ambience`: a quiet loop of the place's own sound (an Ogg file of `assets/sounds/`), played
//!   under the game's own as long as the table stands there (`ambience.rs`). None, no sound.
//! - `music`: the place's music (an Ogg file of `assets/sounds/`), played over and over at the
//!   player's volume as long as the table stands there (`music.rs`). None, no music.
//!
//! A game's look may suggest one (`[environment] suggests`): the table stands there while the
//! game is watched by a player who has never chosen a place (`Own`), and nowhere else.
//!
//! `scene.rs` builds the one chosen. Whatever the environment, **the table top is at y = 0 with
//! its middle at the origin**, and a unit is a metre: boards and pieces never know where they are.

use std::collections::BTreeMap;
use std::f32::consts::TAU;

use bevy::prelude::*;
use serde::Deserialize;

use crate::assets;
use crate::clouds::CloudsLook;
use crate::leaves::FLUTTER_MOST;
use crate::limbs::Alive;
use crate::look::MaterialSpec;
use crate::pond::{Reflection, Water};

/// The environment the client starts in, by id: the plain table.
pub const DEFAULT: &str = "room";
/// Nowhere: the light of an environment with nothing of it to see (`Environment::bare`). It is
/// in no file and no list a player chooses from.
pub const BARE: &str = "bare";

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Environment {
    /// The file's name, which `config.toml` and `--environment` know it by. Not in the file.
    #[serde(skip)]
    pub id: String,
    /// What the player reads when choosing.
    pub name: String,
    pub model: Option<String>,
    pub ground: Option<Ground>,
    pub sun: Sun,
    pub sky: Sky,
    /// What is behind everything where the sky gives no picture (sRGB).
    #[serde(default)]
    pub background: [f32; 3],
    pub fog: Fog,
    /// The camera's exposure (EV100): 9.7, Bevy's own, suits a room; daylight needs more.
    pub exposure: Option<f32>,
    #[serde(default)]
    pub camera: CameraLimits,
    pub seating: Option<Seating>,
    pub pedestal: Option<Pedestal>,
    #[serde(default)]
    pub shadows: Shadows,
    /// How far a material's texture moves a second, in its texture coordinates.
    #[serde(default)]
    pub drift: BTreeMap<String, [f32; 2]>,
    /// Materials whose parts move in the wind, as their meshes say (`leaves.rs`), and how far a leaf's tip
    /// flutters, in metres.
    #[serde(default)]
    pub sway: BTreeMap<String, f32>,
    /// Its pools of water, by the materials of their parts (`pond.rs`), and what still water gives back.
    #[serde(default)]
    pub waters: Vec<Water>,
    pub reflection: Option<Reflection>,
    /// Lights beside the sun.
    #[serde(default)]
    pub lamps: Vec<Lamp>,
    /// Materials whose glow wavers as the lamps' flames do.
    #[serde(default)]
    pub flames: Vec<String>,
    /// A quiet loop of the place's own sound, under the game's (`ambience.rs`).
    pub ambience: Option<String>,
    /// The place's music (`music.rs`).
    pub music: Option<String>,
    #[serde(default)]
    pub materials: BTreeMap<String, MaterialSpec>,
}

/// A light beside the sun, where it stands: a flame, or with `aim` a spot that lights a pool.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lamp {
    /// Where it is: x to the right, y up, z towards the player.
    pub at: [f32; 3],
    /// What a spot points at, and how far from that line it is lit: in degrees, where its light
    /// starts to fade and where it is gone.
    pub aim: Option<[f32; 3]>,
    pub cone: Option<[f32; 2]>,
    /// Its power, as Bevy counts a light's (a spot's as if it shone all round).
    pub lumens: f32,
    /// sRGB; white when not given.
    pub color: Option<[f32; 3]>,
    /// How far its light reaches, in metres, and how big the light is.
    pub range: f32,
    #[serde(default)]
    pub radius: f32,
    /// Whether it casts shadows (when the player's *Graphics* has them).
    #[serde(default)]
    pub shadows: bool,
    /// How much it wavers, as a flame does: 0, steady, to 1.
    #[serde(default)]
    pub flicker: f32,
}

impl Lamp {
    /// How high over the table's middle a spot aimed at it hangs, and the angles, in radians, its light begins
    /// to fade at and is gone at; none for any other lamp.
    pub fn pool(&self) -> Option<[f32; 3]> {
        let [inner, outer] = self.cone.filter(|_| self.aim == Some([0.0; 3]))?;
        let high = self.at[1];
        (high > 0.0).then(|| [high, inner.to_radians(), outer.to_radians()])
    }

    /// What is wrong with it.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let sound = self.lumens >= 0.0 && self.range > 0.0 && self.radius >= 0.0;
        if !sound {
            out.push("its lumens, range and radius are none below 0, and its range above".into());
        }
        if !(0.0..=1.0).contains(&self.flicker) {
            out.push(format!("a flicker of {} is not from 0 to 1", self.flicker));
        }
        match (self.aim, self.cone) {
            (Some(aim), Some([inner, outer])) => {
                if !(0.0 <= inner && inner <= outer && outer < 90.0) {
                    out.push(format!("a cone of {inner}° to {outer}° is not one"));
                }
                if Vec3::from_array(aim).distance(Vec3::from_array(self.at)) < 1e-3 {
                    out.push("a spot aimed at itself".into());
                }
            }
            (None, None) => {}
            _ => out.push("a spot needs both an aim and a cone".into()),
        }
        out
    }

    /// How much of its light reaches a point in its way: all within a spot's cone, none
    /// beyond it or out of range, and between the two edges of the cone fading.
    pub fn reaches(&self, point: Vec3) -> f32 {
        let at = Vec3::from_array(self.at);
        let to = point - at;
        if to.length() > self.range {
            return 0.0;
        }
        let (Some(aim), Some([inner, outer])) = (self.aim, self.cone) else {
            return 1.0;
        };
        let angle = (Vec3::from_array(aim) - at).angle_between(to).to_degrees();
        if angle <= inner {
            1.0
        } else if angle >= outer {
            0.0
        } else {
            (outer - angle) / (outer - inner)
        }
    }
}

/// How a flame wavers at a time, in seconds: from -1 to 1, smooth, never the same twice in a
/// while, and each lamp (`seed`) its own way. Three waves of incommensurate frequencies.
pub fn flicker(t: f32, seed: f32) -> f32 {
    let wave = |hz: f32, part: f32| (TAU * hz * t + seed * part).sin();
    0.5 * wave(1.3, 1.0) + 0.3 * wave(3.7, 2.3) + 0.2 * wave(8.9, 3.1)
}

/// A flat top at the table's height, `size` metres square.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ground {
    pub material: String,
    pub size: f32,
}

/// The light that casts the shadows.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sun {
    /// Where it shines from: x to the right, y up, z towards the player.
    pub from: [f32; 3],
    /// In lux.
    pub illuminance: f32,
    /// sRGB; white when not given. Files written before 2026-11-27 call it `colour`.
    #[serde(alias = "colour")]
    pub color: Option<[f32; 3]>,
    /// How far from the camera shadows are drawn, in metres.
    pub shadows_to: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sky {
    pub diffuse: String,
    pub specular: String,
    /// cd/m² for a value of 1 in the cubemaps.
    pub intensity: f32,
    /// Where most of the cubemaps' light comes from, when that is not where the sun is: they are
    /// turned about the vertical to bring it to the sun's side.
    pub window: Option<[f32; 3]>,
    /// A cubemap seen behind everything, and its brightness (cd/m² for a value of 1).
    pub backdrop: Option<String>,
    #[serde(default)]
    pub backdrop_brightness: f32,
    /// Instead of that cubemap, a sky that is made as it is seen, as bright (`clouds.rs`).
    pub clouds: Option<CloudsLook>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fog {
    /// sRGB. Files written before 2026-11-27 call it `colour`.
    #[serde(alias = "colour")]
    pub color: [f32; 3],
    /// Where it starts and where nothing is seen through it, in metres from the eye.
    pub start: f32,
    pub end: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraLimits {
    /// How far from what it looks at the orbit camera may go, in metres.
    #[serde(default = "CameraLimits::default_radius")]
    pub max_radius: f32,
    /// The lens's aperture: a larger number keeps more than the board sharp.
    pub f_stops: Option<f32>,
    /// Where the free camera may fly (`free_camera.rs`).
    #[serde(default)]
    pub roam: Roam,
}

/// The room a free camera has in a place: a box, from its corner lowest, furthest to the left
/// and furthest from the player to the one across it, in metres, the table's top at 0. Within
/// the walls and over the floor; what stands there is flown through.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Roam {
    pub from: [f32; 3],
    pub to: [f32; 3],
}

impl Default for Roam {
    /// Over a table that goes on as far as there is anything to see.
    fn default() -> Self {
        Roam {
            from: [-2.5, 0.02, -2.5],
            to: [2.5, 2.5, 2.5],
        }
    }
}

impl Roam {
    /// The nearest place to `at` within it.
    pub fn within(&self, at: Vec3) -> Vec3 {
        let (from, to) = (Vec3::from_array(self.from), Vec3::from_array(self.to));
        at.clamp(from.min(to), from.max(to))
    }

    /// As it is in a place drawn so.
    pub fn drawn(&self, room: DrawnAt) -> Roam {
        let at = |corner: [f32; 3]| room.at(Vec3::from_array(corner)).to_array();
        Roam {
            from: at(self.from),
            to: at(self.to),
        }
    }
}

impl CameraLimits {
    fn default_radius() -> f32 {
        crate::camera::OrbitCamera::MAX_RADIUS
    }
}

impl Default for CameraLimits {
    fn default() -> Self {
        CameraLimits {
            max_radius: Self::default_radius(),
            f_stops: None,
            roam: Roam::default(),
        }
    }
}

/// A cushion for each seat of the game, on the floor round the table.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seating {
    /// The node of the model that is one, standing on y = 0 about the origin.
    pub node: String,
    /// How far from the table's middle each lies, and the floor's height (the table top is 0).
    pub distance: f32,
    pub floor: f32,
    pub table: TableTop,
}

/// The place's own table, which its cushions lie round, for a board that is made larger on it in a headset
/// (`table_size.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableTop {
    /// The nodes of the model that are it.
    pub nodes: Vec<String>,
    /// How far from its middle its top reaches, whichever way: half a square one's side, or a round one's radius.
    pub reach: f32,
    #[serde(default)]
    pub round: bool,
    /// How far from its middle a cushion may lie: the floor there is for them.
    pub within: f32,
    /// A table that is as wide as what lies on it needs: how far from its middle it reaches at the least. None: it is
    /// never narrower than it is made, and wider only once what lies on it no longer fits.
    pub least: Option<f32>,
}

/// How much of a table made wider there is round what lies on it, in metres; and of one that is as wide as that needs.
const TABLE_RIM: f32 = 0.03;
const TABLE_ROOM: f32 = 0.1;
/// How far from the table's middle someone sits at a board on it, where the place has no cushions; and no nearer, at a
/// table that is narrower than it is made.
pub const SEAT_DISTANCE: f32 = 0.85;

impl TableTop {
    /// How far from the middle what lies on it reaches, as far as its own shape goes.
    fn taken(&self, lies: &[Vec2]) -> f32 {
        let far = |p: &Vec2| match self.round {
            true => p.length(),
            false => p.abs().max_element(),
        };
        lies.iter().map(far).fold(0.0, f32::max)
    }

    /// How many times wider than it is made it is, for what `lies` on it (places x, z) made `size` times as
    /// large: as wide as that needs, or, where the place does not say how small it may be, as it was until that no
    /// longer fits.
    pub fn wide(&self, lies: &[Vec2], size: f32) -> f32 {
        let taken = self.taken(lies);
        if let Some(least) = self.least {
            return (taken * size + TABLE_ROOM).max(least) / self.reach.max(1e-3);
        }
        let needs = |size: f32| ((taken * size + TABLE_RIM) / self.reach.max(1e-3)).max(1.0);
        needs(size) / needs(1.0)
    }
}

impl Seating {
    /// How far from the table's middle the cushions lie round a table so many times wider: as far from its edge as they
    /// are made, and never nearer the middle than somebody sits.
    pub fn out(&self, wide: f32) -> f32 {
        (self.distance + (wide - 1.0) * self.table.reach).max(self.distance.min(SEAT_DISTANCE))
    }

    /// How far from its middle that is with this on the table, at the table's own size, where the table is as wide as
    /// that needs.
    pub fn seat(&self, lies: &[Vec2]) -> Option<f32> {
        (self.table.least).map(|_| self.out(self.table.wide(lies, 1.0)))
    }

    /// Where the cushions of so many seats lie round a table made `size` times as large, and so many times wider:
    /// as large to the player as they were.
    pub fn cushions(&self, seats: usize, size: f32, wide: f32) -> Vec<Transform> {
        let room = DrawnAt::about(size);
        (seat_places(seats, self.out(wide)).into_iter())
            .map(|(at, turn)| {
                Transform::from_translation(room.at(Vec3::new(at.x, self.floor, at.y)))
                    .with_rotation(Quat::from_rotation_y(turn))
                    .with_scale(Vec3::splat(room.by))
            })
            .collect()
    }

    /// How many times larger what `lies` on the table may be made, for the cushions to have room round it.
    pub fn largest(&self, lies: &[Vec2]) -> f32 {
        sizes()
            .take_while(|size| self.out(self.table.wide(lies, *size)) <= self.table.within)
            .last()
            .unwrap_or(1.0)
    }
}

/// The sizes a table may have in a headset, from as large as it is made.
fn sizes() -> impl Iterator<Item = f32> {
    let steps = ((MOST_SIZE - 1.0) / LARGER_BY).round() as u32;
    (0..=steps).map(|i| 1.0 + i as f32 * LARGER_BY)
}

/// What a board stands on in place of the table, for a game whose look asks for it: a pedestal
/// as large as the board's slab, so there is no table round it, and a seat for each player at
/// their side of it (`scene.rs`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pedestal {
    /// The node of the model that is the pedestal, its top at the table's height about the
    /// origin, and how large that top is modelled (x, z): it is drawn as large as the board.
    pub node: String,
    pub size: [f32; 2],
    /// The nodes that are not drawn while it is: the table.
    pub replaces: Vec<String>,
    /// The node that is a seat, standing on y = 0 about the origin, its sitter looking along
    /// -z; how far its middle stands from the board's edge, and the floor's height.
    pub seat: String,
    pub beside: f32,
    pub floor: f32,
    /// How much floor a seat takes: half its width, and how far it reaches from its middle
    /// towards the board and away from it. Where the seats at a board would stand in one
    /// another, the room is drawn so much smaller about the table that they do not
    /// (`Stand::larger`).
    pub footprint: [f32; 3],
    /// The floor there is for the pedestal and the seats round it, and what else stands on it: boxes, each by
    /// two corners across from each other (x, z, x, z). A table made larger in a headset moves its seats out,
    /// as far as these let it (`Stand::largest`).
    pub within: [f32; 4],
    #[serde(default)]
    pub round: Vec<[f32; 4]>,
    /// Where in a seat, from its origin, whoever sits there sits: the middle of the stone's top.
    pub sits: [f32; 3],
    /// The materials that take the paint of the player whose seat it is, and how much of it
    /// (1 all of it, 0 none).
    #[serde(default)]
    pub paint: BTreeMap<String, f32>,
    /// What of a seat lives: moves, and is wet (`limbs.rs`).
    pub alive: Option<Alive>,
    /// Where a game's own piece may be laid in the floor (`EnvironmentLook::inlay`).
    pub inlay: Option<Inlay>,
    /// The box of a seat's high back, from its origin, two corners across from each other: the
    /// seat is not drawn while that stands between a camera and the board (`in_the_way`).
    pub back: [[f32; 3]; 2],
}

/// What a game's piece laid in the floor takes the place of: the nodes not drawn while it is
/// there and those drawn only then, the height of the floor it brings, and how far it reaches from
/// the table's middle. The room is drawn so much higher about the table meanwhile, so that its own floor
/// is the piece's, which is built into it, and the seats may stand anywhere on the two.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Inlay {
    pub replaces: Vec<String>,
    #[serde(default)]
    pub brings: Vec<String>,
    pub floor: f32,
    pub reach: f32,
    #[serde(default)]
    pub raises: f32,
}

/// How a room is drawn about a table: `by` times its size about the middle of the table's top, and `raised`
/// so much first, in its own metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawnAt {
    pub by: f32,
    pub raised: f32,
}

impl Default for DrawnAt {
    fn default() -> Self {
        DrawnAt {
            by: 1.0,
            raised: 0.0,
        }
    }
}

impl DrawnAt {
    /// As it is about the place's own table made so many times as large.
    pub fn about(size: f32) -> Self {
        DrawnAt {
            by: 1.0 / size,
            raised: 0.0,
        }
    }

    /// Where a place of the room is on the table's terms.
    pub fn at(&self, place: Vec3) -> Vec3 {
        (place + Vec3::Y * self.raised) * self.by
    }
}

/// How large a table on a pedestal is, for what stands round it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measure {
    /// How many times as large as it is made the table is.
    pub size: f32,
    /// Whether the room, its seats and who sits in them are to be as large as life to whoever is at the table:
    /// a player in a headset is among them, and sees how large they are against themself.
    pub to_life: bool,
}

impl Default for Measure {
    fn default() -> Self {
        Measure {
            size: 1.0,
            to_life: false,
        }
    }
}

/// What the board being shown stands on, for a look that asks for a pedestal: the box of its
/// slab on the table (x, z), and where each seat's side of it is, in the order they sit
/// (`Side`); and what the look puts in the room (`EnvironmentLook`). None for any other game,
/// or with no board.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct BoardStand(pub Option<Stand>);

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stand {
    pub slab: Rect,
    pub sides: Vec<Side>,
    /// The piece laid in the floor, and for each seat the look of its parts after the first
    /// while that seat is to play.
    pub inlay: Option<(Laid, BTreeMap<u32, Laid>)>,
}

/// A piece laid in the floor: as its look draws it, and the height in its model of what it
/// brings level with the floor.
#[derive(Debug, Clone, PartialEq)]
pub struct Laid {
    pub shown: crate::showcase::Shown,
    pub rests: f32,
}

/// A seat's side of the slab: a point on its edge, the turn about the vertical of the way out
/// from it, the paint its player is shown in, and who sits there, if anybody is drawn.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Side {
    pub at: Vec2,
    pub turn: f32,
    pub seat: u32,
    pub paint: Color,
    pub sitter: Option<Sitter>,
}

/// Who sits in a seat: a figure as its look draws it, how many times larger than its model, the
/// height in it of what it sits on, and what it does now and then.
#[derive(Debug, Clone, PartialEq)]
pub struct Sitter {
    pub shown: crate::showcase::Shown,
    pub scale: f32,
    pub sits_at: f32,
    pub gestures: Vec<String>,
}

/// The floor left between two seats, and how much larger than the room is made a board may be
/// drawn for its seats to have it, and by what steps that is looked for.
const BETWEEN_SEATS: f32 = 0.06;
pub const MOST_LARGER: f32 = 2.4;
const LARGER_BY: f32 = 0.02;
/// How much larger than that a player in a headset may make it at the most (`table_size.rs`).
pub const MOST_SIZE: f32 = 2.5;

impl Stand {
    /// How many times larger against the room this board and its pedestal are than they are
    /// made: 1, or as much as it takes for its seats to stand round it clear of each other. The
    /// board is what everything on the table is measured by, so in a window it is the room, with the
    /// seats in it, that is drawn so much smaller, about the middle of the table's top. Not in a headset,
    /// where the player would be a giant in it: there the seats are drawn up closer ([`Stand::drawn_up`]).
    pub fn larger(&self, said: &Pedestal) -> f32 {
        let steps = ((MOST_LARGER - 1.0) / LARGER_BY).round() as u32;
        (0..=steps)
            .map(|i| 1.0 + i as f32 * LARGER_BY)
            .find(|by| apart(said, &self.beside(said, *by)))
            .unwrap_or(MOST_LARGER)
    }

    /// How many times larger than it is made the table may be in this place, for its seats, which keep their
    /// size and move out with its edge, to stand clear of what else is there: 1 for one with no more room.
    pub fn largest(&self, said: &Pedestal) -> f32 {
        let [x, z, x1, z1] = said.within;
        let floor = Rect::new(x, z, x1, z1);
        let round = said.round.iter().map(|[x, z, x1, z1]| {
            [(x, z), (x1, z), (x1, z1), (x, z1)].map(|(x, z)| Vec2::new(*x, *z))
        });
        let round: Vec<[Vec2; 4]> = round.collect();
        let fits = |size: f32| {
            self.drawn_up(said, size).iter().all(|place| {
                let foot = place.floor(said);
                foot.iter().all(|corner| floor.contains(*corner))
                    && round.iter().all(|thing| clear(&foot, thing))
            })
        };
        sizes().take_while(|size| fits(*size)).last().unwrap_or(1.0)
    }

    /// Where the seats stand beside a board drawn `by` times larger against the room: each straight before its
    /// player's side of it.
    fn beside(&self, said: &Pedestal, by: f32) -> Vec<Stands> {
        let stands = |side: &Side| Stands {
            at: side.at * by + way(side.turn) * said.beside,
            turn: side.turn,
        };
        self.sides.iter().map(stands).collect()
    }

    /// Where the seats stand round a table `size` times as large as it is made, all as large as life: beside it,
    /// and where they would be in each other's way there, as people draw up their chairs to a table that is
    /// small for them. They are spread round its corners, each no further from its own side of it than it must
    /// be, and once that is not enough they all sit further back.
    fn drawn_up(&self, said: &Pedestal, size: f32) -> Vec<Stands> {
        let beside = self.beside(said, size);
        if apart(said, &beside) {
            return beside;
        }
        let slab = Rect::from_corners(self.slab.min * size, self.slab.max * size);
        let spread = |far: f32| {
            let round = Round {
                slab,
                off: said.beside - said.footprint[1] + (far - 1.0).max(0.0),
            };
            round.seats(&self.sides, size, far.min(1.0), said.footprint[1])
        };
        let steps = (SPREADS / SPREAD_BY).round() as u32;
        let Some(first) = (1..=steps)
            .map(|i| i as f32 * SPREAD_BY)
            .find(|far| apart(said, &spread(*far)))
        else {
            return spread(SPREADS);
        };
        // As little as is enough, or they would jump from step to step as the table is made larger.
        let (mut less, mut enough) = (first - SPREAD_BY, first);
        for _ in 0..8 {
            let middle = (less + enough) / 2.0;
            match apart(said, &spread(middle)) {
                true => enough = middle,
                false => less = middle,
            }
        }
        spread(enough)
    }

    /// How the room is drawn about this board.
    pub fn room(&self, said: &Pedestal, table: Measure) -> DrawnAt {
        let floor = said.inlay.as_ref().filter(|_| self.inlay.is_some());
        DrawnAt {
            by: match table.to_life {
                true => 1.0 / table.size,
                false => 1.0 / (self.larger(said) * table.size),
            },
            raised: floor.map_or(0.0, |f| f.raises),
        }
    }

    /// Where the pedestal stands, and how much larger than modelled: its top is the slab's box. A larger
    /// table is wider, and no higher.
    pub fn pedestal(&self, said: &Pedestal, table: Measure) -> Transform {
        let (middle, wide) = (self.slab.center(), self.slab.size());
        Transform::from_xyz(middle.x, 0.0, middle.y).with_scale(Vec3::new(
            wide.x / said.size[0],
            self.room(said, table).by,
            wide.y / said.size[1],
        ))
    }

    /// Where a piece laid in the floor lies: under the board's middle, as wide as the place
    /// says, what rests on it level with the floor.
    pub fn inlay(&self, said: &Pedestal, laid: &Laid, table: Measure) -> Option<Transform> {
        let inlay = said.inlay.as_ref()?;
        let (low, high) = crate::assets::model_bounds(&laid.shown.model)?;
        let room = self.room(said, table).by;
        let by = inlay.reach / high.x.max(-low.x).max(1e-6) * room;
        let middle = self.slab.center();
        let y = inlay.floor * room - laid.rests * by;
        Some(Transform::from_xyz(middle.x, y, middle.y).with_scale(Vec3::splat(by)))
    }

    /// Where each seat stands: beside the slab at its player's side, or as near that as the others leave room
    /// for, looking at the board.
    pub fn seats(&self, said: &Pedestal, table: Measure) -> Vec<Transform> {
        let room = self.room(said, table).by;
        let stands = match table.to_life {
            true => self.drawn_up(said, table.size),
            false => self.beside(said, 1.0 / room),
        };
        (stands.into_iter())
            .map(|Stands { at, turn }| {
                Transform::from_xyz(at.x * room, said.floor * room, at.y * room)
                    .with_rotation(Quat::from_rotation_y(turn))
                    .with_scale(Vec3::splat(room))
            })
            .collect()
    }

    /// Whether the back of a seat standing at `seat` hides any of the board from an eye at `eye`,
    /// or the eye is in it; or whoever sits there, if it is `taken`: they fill it from the back
    /// to the stone's front.
    pub fn in_the_way(&self, said: &Pedestal, seat: &Transform, taken: bool, eye: Vec3) -> bool {
        let [a, b] = said.back.map(Vec3::from_array);
        let (mut low, high) = (a.min(b), a.max(b));
        if taken {
            low.z = low.z.min(-said.footprint[1]);
        }
        let room = seat.scale.x.max(1e-6);
        let local = |p: Vec3| seat.rotation.inverse() * (p - seat.translation) / room;
        let from = local(eye);
        (0..=4).any(|i| {
            (0..=2).any(|k| {
                let share = Vec2::new(i as f32 / 4.0, k as f32 / 2.0);
                let on = self.slab.min + self.slab.size() * share;
                crosses(from, local(Vec3::new(on.x, 0.0, on.y)), low, high)
            })
        })
    }
}

/// How far seats drawn up to a table go from beside it: 1 is spread evenly round it, and beyond that they are so
/// many metres further back. How far at the most, and by what steps that is looked for.
const SPREADS: f32 = 2.5;
const SPREAD_BY: f32 = 0.05;

/// The way that is turned so far about the vertical (x, z).
fn way(turn: f32) -> Vec2 {
    Vec2::new(turn.sin(), turn.cos())
}

/// Where a seat stands on the floor, in the room's measure, and the turn of its back.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stands {
    at: Vec2,
    turn: f32,
}

impl Stands {
    /// The corners of the floor it takes.
    fn floor(&self, said: &Pedestal) -> [Vec2; 4] {
        let [half, towards, away] = said.footprint;
        let (at, out) = (self.at, way(self.turn));
        let across = out.perp();
        let half = half + BETWEEN_SEATS / 2.0;
        [
            at + across * half - out * towards,
            at - across * half - out * towards,
            at - across * half + out * away,
            at + across * half + out * away,
        ]
    }
}

/// Whether seats standing there are clear of each other.
fn apart(said: &Pedestal, seats: &[Stands]) -> bool {
    let floor: Vec<[Vec2; 4]> = seats.iter().map(|s| s.floor(said)).collect();
    (floor.iter().enumerate()).all(|(i, a)| floor[..i].iter().all(|b| clear(a, b)))
}

/// The line round a slab that is so far off it everywhere, and so goes round its corners: where the fronts of
/// seats drawn up to it are. A place on it is how far along it is from the middle of the player's side, the way the
/// turns go.
struct Round {
    slab: Rect,
    off: f32,
}

impl Round {
    /// Half the slab's side that looks out by so many quarter turns.
    fn half(&self, quarter: usize) -> f32 {
        let half = self.slab.half_size();
        if quarter.is_multiple_of(2) {
            half.x
        } else {
            half.y
        }
    }

    /// How long a corner is.
    fn corner(&self) -> f32 {
        self.off * TAU / 4.0
    }

    fn long(&self) -> f32 {
        4.0 * (self.half(0) + self.half(1) + self.corner())
    }

    /// Where the middle of that side is.
    fn middle(&self, quarter: usize) -> f32 {
        self.long() * (quarter / 2) as f32 / 2.0
            + if quarter.is_multiple_of(2) {
                0.0
            } else {
                self.long() / 4.0
            }
    }

    /// The place before this side of a slab `size` times as large as it is made.
    fn before(&self, side: &Side, size: f32) -> f32 {
        let quarters = side.turn.rem_euclid(TAU) / (TAU / 4.0) + 1e-3;
        let (quarter, turned) = (quarters as usize % 4, quarters.fract() - 1e-3);
        let along = match turned.abs() < 2e-3 {
            true => (side.at * size - self.slab.center()).dot(-way(side.turn).perp()),
            false => self.half(quarter) + turned * self.corner(),
        };
        self.middle(quarter) + along
    }

    /// Where a place on it is, and its way out there.
    fn at(&self, along: f32) -> Stands {
        // From where the side of the player's begins.
        let mut left = (along + self.half(0)).rem_euclid(self.long());
        let mut quarter = 0;
        while quarter < 3 && left >= 2.0 * self.half(quarter) + self.corner() {
            left -= 2.0 * self.half(quarter) + self.corner();
            quarter += 1;
        }
        let half = self.half(quarter);
        let out = way(quarter as f32 * TAU / 4.0);
        let on = left.min(2.0 * half) - half;
        let turn = quarter as f32 * TAU / 4.0 + (left - 2.0 * half).max(0.0) / self.off;
        let edge = self.slab.center() + out * self.half(quarter + 1) - out.perp() * on;
        Stands {
            at: edge + way(turn) * self.off,
            turn,
        }
    }

    /// Where the seats of a slab's `sides` stand, `share` of the way from before their own to as far from each other
    /// along it as there is room for, their fronts on it and `towards` before them.
    fn seats(&self, sides: &[Side], size: f32, share: f32, towards: f32) -> Vec<Stands> {
        let mut before: Vec<(usize, f32)> = sides
            .iter()
            .map(|side| self.before(side, size).rem_euclid(self.long()))
            .enumerate()
            .collect();
        before.sort_by(|a, b| a.1.total_cmp(&b.1));
        let each = self.long() / sides.len() as f32;
        let off = before
            .iter()
            .enumerate()
            .map(|(i, (_, at))| at - i as f32 * each);
        let first = off.sum::<f32>() / sides.len() as f32;
        let mut seats: Vec<(usize, Stands)> = (before.iter().enumerate())
            .map(|(i, (side, at))| {
                let along = at + (first + i as f32 * each - at) * share;
                let front = self.at(along);
                let at = front.at + way(front.turn) * towards;
                (*side, Stands { at, ..front })
            })
            .collect();
        seats.sort_by_key(|(side, _)| *side);
        seats.into_iter().map(|(_, stands)| stands).collect()
    }
}

/// Whether two rectangles, by their corners in order, have a line between them.
fn clear(a: &[Vec2; 4], b: &[Vec2; 4]) -> bool {
    let ways = [a[1] - a[0], a[2] - a[1], b[1] - b[0], b[2] - b[1]];
    ways.iter().any(|way| {
        let span = |corners: &[Vec2; 4]| {
            let along = corners.iter().map(|c| c.dot(*way));
            along.fold((f32::MAX, f32::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)))
        };
        let ((a0, a1), (b0, b1)) = (span(a), span(b));
        a1 <= b0 || b1 <= a0
    })
}

/// Whether the line from `a` to `b` passes through the box from `low` to `high`, or begins in it.
fn crosses(a: Vec3, b: Vec3, low: Vec3, high: Vec3) -> bool {
    let (mut first, mut last) = (0.0f32, 1.0f32);
    for axis in 0..3 {
        let (from, way) = (a[axis], b[axis] - a[axis]);
        if way.abs() < 1e-6 {
            if from < low[axis] || from > high[axis] {
                return false;
            }
            continue;
        }
        let (s, t) = ((low[axis] - from) / way, (high[axis] - from) / way);
        first = first.max(s.min(t));
        last = last.min(s.max(t));
    }
    first <= last
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shadows {
    #[serde(default)]
    pub none: Vec<String>,
}

impl Environment {
    /// This one's light and nothing of it to see: its sun and its sky as they are, no ground,
    /// no model, no seats, and black behind everything. For a picture of models alone
    /// (`model_view.rs`).
    pub fn bare(&self) -> Self {
        Environment {
            id: BARE.into(),
            name: "Nothing".into(),
            model: None,
            ground: None,
            background: [0.0; 3],
            fog: Fog {
                color: [0.0; 3],
                ..self.fog.clone()
            },
            sky: Sky {
                backdrop: None,
                clouds: None,
                ..self.sky.clone()
            },
            seating: None,
            pedestal: None,
            shadows: Shadows::default(),
            drift: BTreeMap::new(),
            sway: BTreeMap::new(),
            waters: Vec::new(),
            reflection: None,
            flames: Vec::new(),
            materials: BTreeMap::new(),
            ..self.clone()
        }
    }

    pub fn parse(id: &str, text: &str) -> Result<Self, String> {
        let mut parsed: Environment = toml::from_str(text).map_err(|e| e.to_string())?;
        parsed.id = id.to_string();
        Ok(parsed)
    }

    /// What is wrong with it: files the client does not have, and names it does not define.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let files = [
            self.model.as_ref(),
            Some(&self.sky.diffuse),
            Some(&self.sky.specular),
            self.sky.backdrop.as_ref(),
            self.ambience.as_ref(),
            self.music.as_ref(),
        ];
        for file in files.into_iter().flatten() {
            if !assets::exists(file) {
                out.push(format!("no file {file}"));
            }
        }
        for (name, material) in &self.materials {
            out.extend(
                material
                    .problems()
                    .into_iter()
                    .map(|p| format!("{name}: {p}")),
            );
        }
        if let Some(ground) = &self.ground
            && !self.materials.contains_key(&ground.material)
        {
            out.push(format!("the ground: no material {}", ground.material));
        }
        for name in self
            .shadows
            .none
            .iter()
            .chain(self.drift.keys())
            .chain(self.sway.keys())
            .chain(&self.flames)
        {
            if !self.materials.contains_key(name) {
                out.push(format!("no material {name}"));
            }
        }
        for (name, flutters) in &self.sway {
            if !(0.0..=FLUTTER_MOST).contains(flutters) {
                out.push(format!(
                    "{name}: its leaves flutter {flutters} m, not 0 to {FLUTTER_MOST}"
                ));
            }
        }
        out.extend(self.sky.clouds.iter().flat_map(CloudsLook::problems));
        out.extend(self.reflection.iter().flat_map(Reflection::problems));
        if self.reflection.is_none() && !self.waters.is_empty() {
            out.push("water, and nothing for it to give back".into());
        }
        for water in &self.waters {
            out.extend(water.problems());
            for (name, _) in water.parts() {
                if !self.materials.contains_key(name) {
                    out.push(format!("water: no material {name}"));
                }
            }
        }
        if let Some(p) = &self.pedestal
            && !p.size.iter().all(|v| v.is_finite() && *v > 0.0)
        {
            out.push("the pedestal: a size that is no length".into());
        }
        if let Some(p) = &self.pedestal {
            if !p.footprint.iter().all(|v| v.is_finite() && *v > 0.0) {
                out.push("the pedestal: a footprint that is no length".into());
            }
            for (name, share) in &p.paint {
                if !self.materials.contains_key(name) || !(0.0..=1.0).contains(share) {
                    out.push(format!(
                        "the pedestal: no material {name} to paint by 0 to 1"
                    ));
                }
            }
            if let Some(alive) = &p.alive {
                out.extend(alive.problems().iter().map(|p| format!("the seat: {p}")));
                for name in alive.materials() {
                    if !self.materials.contains_key(name) {
                        out.push(format!("the seat: no material {name}"));
                    }
                }
            }
            if p.inlay.as_ref().is_some_and(|i| i.reach <= 0.0) {
                out.push("the pedestal: an inlay that reaches nowhere".into());
            }
        }
        if self.model.is_none() && self.ground.is_none() {
            out.push("neither a model nor a ground".into());
        }
        if self.seating.is_some() && self.model.is_none() {
            out.push("seating, with no model to take a cushion from".into());
        }
        if let Some(seating) = &self.seating {
            let table = &seating.table;
            if table.nodes.is_empty() || table.reach <= 0.0 || table.within < seating.distance {
                out.push("seating: a table that is nowhere, or no floor for the cushions".into());
            }
        }
        if Vec3::from_array(self.sun.from).length() < 1e-3 {
            out.push("the sun shines from nowhere".into());
        }
        for (i, lamp) in self.lamps.iter().enumerate() {
            out.extend(
                lamp.problems()
                    .into_iter()
                    .map(|p| format!("lamp {}: {p}", i + 1)),
            );
        }
        out
    }

    /// The light the table's middle has most of, as a sun: the sun itself, or a lamp over the
    /// table when it gives the table more, from where it hangs and as strong as it is there.
    /// What lies apart from the table is lit by it (a card's picture, pieces drawn over the
    /// interface: `scene::light_picture`), so it is lit as what lies on the table is.
    pub fn key_light(&self) -> Sun {
        let on_table = self.sun.illuminance * self.sun_from().y.max(0.0);
        let mut best = (on_table, self.sun.clone());
        for lamp in &self.lamps {
            let at = Vec3::from_array(lamp.at);
            let far = at.length();
            if far < 1e-3 || at.y <= 0.0 {
                continue;
            }
            // Across its light, and on the table, which it lights at a slant.
            let across = lamp.lumens / (2.0 * TAU * far * far) * lamp.reaches(Vec3::ZERO);
            let on_table = across * at.y / far;
            if on_table > best.0 {
                best = (
                    on_table,
                    Sun {
                        from: lamp.at,
                        illuminance: across,
                        color: lamp.color,
                        shadows_to: self.sun.shadows_to,
                    },
                );
            }
        }
        best.1
    }

    /// Where the sun shines from, as a direction.
    pub fn sun_from(&self) -> Vec3 {
        Vec3::from_array(self.sun.from).normalize_or(Vec3::Y)
    }

    /// How the sky's cubemaps are turned: about the vertical, so that their `window` is on the
    /// sun's side. Bevy looks a cubemap up in the direction this gives a world direction.
    pub fn sky_rotation(&self) -> Quat {
        let Some(window) = self.sky.window else {
            return Quat::IDENTITY;
        };
        let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z).normalize_or(Vec3::X);
        Quat::from_rotation_arc(flat(self.sun_from()), flat(Vec3::from_array(window)))
    }
}

/// Where each seat's cushion lies, and which way it is turned (about the vertical): the first
/// place on the player's side of the table (+z), the others evenly round it, so two face each
/// other and four have a side each. Which seat sits at each place is `seating.rs`'s.
pub fn seat_places(seats: usize, distance: f32) -> Vec<(Vec2, f32)> {
    (0..seats)
        .map(|i| {
            let turn = TAU * i as f32 / seats as f32;
            (Vec2::new(turn.sin(), turn.cos()) * distance, turn)
        })
        .collect()
}

/// Every environment the client has, the plain table first.
#[derive(Resource, Debug)]
pub struct Environments(pub Vec<Environment>);

impl Default for Environments {
    fn default() -> Self {
        Self::built_in()
    }
}

impl Environments {
    /// The files compiled into the client. One that cannot be read is left out, and logged.
    pub fn built_in() -> Self {
        let mut out = Vec::new();
        for (file, _) in assets::FILES {
            let Some(id) = file
                .strip_prefix("environments/")
                .and_then(|f| f.strip_suffix(".toml"))
            else {
                continue;
            };
            let parsed = assets::text(file)
                .ok_or_else(|| "not UTF-8".to_string())
                .and_then(|text| Environment::parse(id, text));
            match parsed {
                Ok(e) => {
                    for problem in e.problems() {
                        warn!("{file}: {problem}");
                    }
                    out.push(e);
                }
                Err(e) => error!("{file}: {e}"),
            }
        }
        out.sort_by_key(|e| (e.id != DEFAULT, e.name.clone()));
        Environments(out)
    }

    pub fn get(&self, id: &str) -> Option<&Environment> {
        self.0.iter().find(|e| e.id == id)
    }

    /// The one chosen, or the plain table if there is none of that name.
    pub fn chosen(&self, chosen: &Chosen) -> Option<&Environment> {
        self.get(&chosen.0).or_else(|| self.get(DEFAULT))
    }
}

/// The environment the player has chosen, by id.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct Chosen(pub String);

impl Default for Chosen {
    fn default() -> Self {
        Chosen(DEFAULT.into())
    }
}

/// The environment `config.toml` remembers, read before the first frame.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct Kept(pub Option<String>);

/// The place the player has chosen: for this run (`--environment`), kept from an earlier one, or
/// by a button since. None while they never have, when a game's look may suggest one.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct Own(pub Option<String>);

impl Own {
    /// The player chooses a place: it is theirs from now on.
    pub fn choose(&mut self, chosen: &mut Chosen, id: &str) {
        self.0 = Some(id.to_string());
        if chosen.0 != id {
            chosen.0 = id.to_string();
        }
    }
}

/// Whether what a board stands on is still to be found out: a game is being opened, or its board,
/// which is to have a pedestal, is not built yet. A place draws no table meanwhile, as it would
/// only be taken away again.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NoTableYet(pub bool);

/// Where the table stands: the player's own choice, else what the watched game's look suggests
/// when this client has it, else the plain table.
pub fn place_for(own: Option<&str>, suggested: Option<&str>, all: &Environments) -> String {
    own.or(suggested.filter(|id| all.get(id).is_some()))
        .unwrap_or(DEFAULT)
        .to_string()
}

pub struct EnvironmentPlugin {
    /// One for this run (`--environment`), in place of the one remembered.
    pub chosen: Option<String>,
}

impl Plugin for EnvironmentPlugin {
    fn build(&self, app: &mut App) {
        let all = Environments::built_in();
        let kept = app.world().get_resource::<Kept>().and_then(|k| k.0.clone());
        let wanted = self.chosen.clone().or(kept);
        let own = match wanted {
            Some(id) if all.get(&id).is_some() => Some(id),
            Some(id) => {
                warn!("no environment {id:?}: the table it is");
                None
            }
            None => None,
        };
        let chosen = Chosen(own.clone().unwrap_or_else(|| DEFAULT.into()));
        app.insert_resource(all)
            .insert_resource(chosen)
            .insert_resource(Own(own));
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};

    use bevy::math::{DVec2, DVec3};

    use super::*;

    #[test]
    fn a_bare_environment_keeps_the_light_and_shows_nothing() {
        let all = Environments::built_in();
        for e in &all.0 {
            let bare = e.bare();
            assert_eq!(bare.id, BARE);
            assert!(all.get(BARE).is_none(), "no file is called so");
            assert_eq!((&bare.sun, bare.exposure), (&e.sun, e.exposure));
            assert_eq!(
                (&bare.sky.diffuse, &bare.sky.specular, bare.sky.intensity),
                (&e.sky.diffuse, &e.sky.specular, e.sky.intensity)
            );
            assert_eq!(bare.sky_rotation(), e.sky_rotation());
            assert!(bare.model.is_none() && bare.ground.is_none() && bare.seating.is_none());
            assert!(bare.sky.backdrop.is_none() && bare.materials.is_empty());
            assert!(bare.sky.clouds.is_none() && bare.waters.is_empty());
            assert_eq!((bare.background, bare.fog.color), ([0.0; 3], [0.0; 3]));
            // Nothing of it names what it no longer has. (A file's must have a ground or a
            // model: this is no file's.)
            assert_eq!(bare.problems(), ["neither a model nor a ground"]);
        }
    }

    #[test]
    fn every_built_in_environment_reads_and_names_only_what_it_has() {
        let mut count = 0;
        for (file, _) in assets::FILES {
            let Some(id) = file
                .strip_prefix("environments/")
                .and_then(|f| f.strip_suffix(".toml"))
            else {
                continue;
            };
            let e = Environment::parse(id, assets::text(file).unwrap())
                .unwrap_or_else(|e| panic!("{file}: {e}"));
            assert!(e.problems().is_empty(), "{file}: {:?}", e.problems());
            assert_eq!(e.id, id);
            count += 1;
        }
        let all = Environments::built_in();
        assert_eq!(all.0.len(), count);
        assert!(count >= 2, "the table, and somewhere else");
        assert_eq!(all.0[0].id, DEFAULT, "the plain table is first");
    }

    #[test]
    fn an_unknown_choice_is_the_plain_table() {
        let all = Environments::built_in();
        assert_eq!(all.chosen(&Chosen("garden".into())).unwrap().id, "garden");
        assert_eq!(all.chosen(&Chosen("the moon".into())).unwrap().id, DEFAULT);
    }

    #[test]
    fn a_rooms_windows_are_turned_to_the_suns_side() {
        let all = Environments::built_in();
        let room = all.get(DEFAULT).unwrap();
        let r = room.sky_rotation();
        let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z).normalize();
        let sun = flat(room.sun_from());
        let window = flat(Vec3::from_array(room.sky.window.unwrap()));
        // Looking towards the sun, Bevy reads the room where its windows are.
        assert!((r * sun).distance(window) < 1e-5);
        assert!((r * Vec3::Y).distance(Vec3::Y) < 1e-5, "up stays up");
        // A sky made for its sun is not turned.
        assert_eq!(all.get("garden").unwrap().sky_rotation(), Quat::IDENTITY);
    }

    #[test]
    fn the_sanctum_lights_its_table_with_a_spot_and_its_room_with_flames() {
        let all = Environments::built_in();
        let sanctum = all.get("sanctum").expect("the sanctum is built in");
        let (pool, flames): (Vec<&Lamp>, Vec<&Lamp>) =
            sanctum.lamps.iter().partition(|l| l.shadows);
        assert_eq!(pool.len(), 1, "one pool the board's pieces cast shadows in");
        assert!(pool[0].aim.is_some() && pool[0].reaches(Vec3::ZERO) == 1.0);
        assert!(
            flames.iter().all(|l| l.flicker > 0.0),
            "the flames round the room waver, and cast no shadows: they cost too much"
        );
        // The hearth is in the wall across the table, its fire no color of wood's, and its light
        // comes from under the table's top: none falls on the board.
        let hearth: Vec<&&Lamp> = flames.iter().filter(|l| l.at[2] < -4.0).collect();
        assert!(!hearth.is_empty());
        for lamp in hearth {
            let [red, green, _] = lamp.color.unwrap();
            assert!(lamp.at[1] < 0.0 && green > 2.0 * red, "{lamp:?}");
        }
        // What lies apart from the table is lit as the board is: by the spot, not the moon.
        let key = sanctum.key_light();
        assert_eq!(key.from, pool[0].at);
        assert!(key.illuminance > sanctum.sun.illuminance);
        // The plain table and the garden have no lamps: their sun is their key light.
        for id in [DEFAULT, "garden"] {
            let e = all.get(id).unwrap();
            assert!(e.lamps.is_empty());
            assert_eq!(e.key_light(), e.sun);
        }
    }

    /// Its shader is told how high water stands, and does not read it from the mesh: the two must agree, or
    /// what is under it is drawn over it.
    #[test]
    fn water_stands_as_high_as_its_file_says() {
        let all = Environments::built_in();
        let mut pools = 0;
        for env in &all.0 {
            for water in &env.waters {
                let mut seen = false;
                for (_, material, corners) in assets::model_faces(env.model.as_ref().unwrap()) {
                    if material == water.surface {
                        seen = true;
                        for c in corners {
                            assert!((c.y - water.level).abs() < 0.002, "{material} at {}", c.y);
                        }
                    }
                }
                assert!(seen, "{}: no {} in the model", env.id, water.surface);
                pools += 1;
            }
        }
        assert_eq!(pools, 2, "the garden's pond and its basin");
    }

    #[test]
    fn water_of_no_material_or_with_nothing_to_give_back_is_told_so() {
        let all = Environments::built_in();
        let mut garden = all.get("garden").unwrap().clone();
        assert!(garden.problems().is_empty());
        garden.waters[0].fish = Some("trout".into());
        assert_eq!(garden.problems(), ["water: no material trout"]);
        garden.waters[0].fish = None;
        garden.reflection = None;
        assert_eq!(garden.problems().len(), 1);
    }

    /// The candles on the tomb light what lies among them: each group has its lamp at a wick, near the
    /// open book, and none of that light falls on the table.
    #[test]
    fn the_candles_on_the_tomb_light_its_books_and_not_the_table() {
        let all = Environments::built_in();
        let sanctum = all.get("sanctum").unwrap();
        let of = |name: &str| -> Vec<Vec3> {
            let mut all = Vec::new();
            for (node, _, corners) in assets::model_faces(sanctum.model.as_ref().unwrap()) {
                if node.starts_with(name) {
                    all.extend(corners);
                }
            }
            assert!(!all.is_empty(), "{name}");
            all
        };
        let (flames, pages) = (of("Tomb flames"), of("Old books tome_script"));
        let page = pages.iter().sum::<Vec3>() / pages.len() as f32;
        let lamps: Vec<&Lamp> = sanctum.lamps.iter().filter(|l| l.at[0] < -3.5).collect();
        assert!(lamps.len() >= 2, "a group on either side of the open book");
        let table = 1.0;
        for lamp in &lamps {
            let at = Vec3::from_array(lamp.at);
            let wick = flames.iter().map(|f| f.distance(at)).fold(9.0, f32::min);
            assert!(wick < 0.05, "no flame at {at}: {wick}");
            assert!(at.y > page.y + 0.1 && at.distance(page) < lamp.range / 2.0);
            assert!(
                at.xz().length() - lamp.range > table,
                "{at} lights the table"
            );
        }
        // The pages are read by them: more light than the moon gives the floor where it falls.
        let lit: f32 = lamps
            .iter()
            .map(|l| {
                let to = Vec3::from_array(l.at) - page;
                l.lumens / (4.0 * std::f32::consts::PI * to.length_squared()) * to.normalize().y
            })
            .sum();
        let moon = sanctum.sun.illuminance * sanctum.sun_from().normalize().y;
        assert!(lit > moon, "{lit}, and the moon {moon}");
    }

    /// How much of two flat triangles lies over each other, seen along `n`, in square metres.
    fn overlap(n: DVec3, a: &[DVec3; 3], b: &[DVec3; 3]) -> f64 {
        let (u, v) = n.any_orthonormal_pair();
        let flat = |t: &[DVec3; 3]| {
            let mut t = t.map(|p| DVec2::new(p.dot(u), p.dot(v)));
            if (t[1] - t[0]).perp_dot(t[2] - t[0]) < 0.0 {
                t.swap(1, 2);
            }
            t
        };
        let (mut left, b) = (flat(a).to_vec(), flat(b));
        // What is left of the one after cutting it along each side of the other.
        for i in 0..3 {
            let (from, side) = (b[i], b[(i + 1) % 3] - b[i]);
            let within = |p: DVec2| side.perp_dot(p - from);
            let mut cut = Vec::new();
            for (k, &p) in left.iter().enumerate() {
                let q = left[(k + 1) % left.len()];
                let (dp, dq) = (within(p), within(q));
                if dp >= 0.0 {
                    cut.push(p);
                }
                if (dp >= 0.0) != (dq >= 0.0) {
                    cut.push(p.lerp(q, dp / (dp - dq)));
                }
            }
            left = cut;
        }
        let around = left.iter().zip(left.iter().cycle().skip(1));
        around.map(|(p, q)| p.perp_dot(*q)).sum::<f64>().abs() / 2.0
    }

    /// Two faces that lie in one plane over each other and look the same way are drawn as far
    /// away as each other, so which of them is seen changes from pixel to pixel and from frame to
    /// frame: they flicker. The books did, a leaning one standing in the one it leaned on and
    /// the ones of a pile lying in each other, all their spines in the shelf's one plane.
    #[test]
    fn nothing_in_the_sanctum_flickers() {
        // As near as this is the same plane (metres), and less than this over each other is only
        // how exactly the file says where an edge is (square metres).
        const NEAR: f64 = 0.0002;
        const LEAST: f64 = 1e-5;
        let all = Environments::built_in();
        let sanctum = all.get("sanctum").unwrap();
        let stone = sanctum.pedestal.as_ref().unwrap();
        // Patterns the client lays out elsewhere, or in place of something else.
        let patterns = [
            &sanctum.seating.as_ref().unwrap().node,
            &stone.node,
            &stone.seat,
        ];
        // Within the walls, where an eye may be: a face with all of that behind it is not seen.
        let (middle, reach) = (DVec3::new(0.0, 1.4, 0.0), DVec3::new(4.55, 2.315, 4.55));
        struct Flat {
            of: String,
            corners: [DVec3; 3],
            n: DVec3,
            d: f64,
        }
        let mut near: HashMap<[i64; 4], Vec<usize>> = HashMap::new();
        let mut faces: Vec<Flat> = Vec::new();
        for (node, material, corners) in assets::model_faces(sanctum.model.as_ref().unwrap()) {
            let corners = corners.map(|p| p.as_dvec3());
            let across = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
            if patterns.contains(&&node) || across.length() < LEAST {
                continue;
            }
            let n = across.normalize();
            let d = n.dot(corners[0]);
            if n.dot(middle) + n.abs().dot(reach) <= d {
                continue;
            }
            // Kept by its plane, roughly; one near the edge of two such, by both.
            let mut keys = vec![[0; 4]];
            for (i, (value, step, slack)) in [
                (n.x, 0.05, 0.002),
                (n.y, 0.05, 0.002),
                (n.z, 0.05, 0.002),
                (d, 0.02, 0.001),
            ]
            .into_iter()
            .enumerate()
            {
                let (low, high) = (
                    ((value - slack) / step).floor() as i64,
                    ((value + slack) / step).floor() as i64,
                );
                keys = (low..=high)
                    .flat_map(|k| {
                        keys.iter().map(move |key| {
                            let mut key = *key;
                            key[i] = k;
                            key
                        })
                    })
                    .collect();
            }
            for key in keys {
                near.entry(key).or_default().push(faces.len());
            }
            faces.push(Flat {
                of: format!("{node} ({material})"),
                corners,
                n,
                d,
            });
        }
        assert!(faces.len() > 20_000, "the whole room: {}", faces.len());
        let within =
            |a: &Flat, b: &Flat| b.corners.iter().all(|p| (a.n.dot(*p) - a.d).abs() < NEAR);
        let brought = |of: &str| of.starts_with("Floor round ");
        let floor = |of: &str| of.starts_with("Floor ");
        let mut flicker: BTreeMap<String, f64> = BTreeMap::new();
        let mut counted: HashSet<(usize, usize)> = HashSet::new();
        for together in near.values() {
            for (k, i) in together.iter().enumerate() {
                for j in &together[k + 1..] {
                    let (a, b) = (&faces[*i], &faces[*j]);
                    // One of the two floors is drawn at a time (`[pedestal.inlay]`).
                    let either = brought(&a.of) != brought(&b.of) && floor(&a.of) && floor(&b.of);
                    if !either && a.n.dot(b.n) > 0.999 && (within(a, b) || within(b, a)) {
                        let over = overlap(a.n, &a.corners, &b.corners);
                        if over > LEAST && counted.insert((*i, *j)) {
                            *flicker.entry(format!("{} and {}", a.of, b.of)).or_default() += over;
                        }
                    }
                }
            }
        }
        assert!(
            flicker.is_empty(),
            "faces in one plane over each other, and how much (m²): {flicker:#?}"
        );
    }

    #[test]
    fn a_spot_lights_within_its_cone_and_range() {
        let spot = Lamp {
            at: [0.0, 2.0, 0.0],
            aim: Some([0.0, 0.0, 0.0]),
            cone: Some([20.0, 40.0]),
            lumens: 1000.0,
            range: 5.0,
            ..default()
        };
        assert!(spot.problems().is_empty(), "{:?}", spot.problems());
        assert_eq!(spot.reaches(Vec3::ZERO), 1.0);
        // 30° off its aim: half way between the cone's edges.
        let half = Vec3::new(2.0 * 30f32.to_radians().tan(), 0.0, 0.0);
        assert!((spot.reaches(half) - 0.5).abs() < 1e-3);
        assert_eq!(
            spot.reaches(Vec3::new(3.0, 0.0, 0.0)),
            0.0,
            "beyond the cone"
        );
        let point = Lamp {
            aim: None,
            cone: None,
            ..spot.clone()
        };
        assert_eq!(point.reaches(Vec3::new(3.0, 0.0, 0.0)), 1.0, "all round");
        assert_eq!(point.reaches(Vec3::new(9.0, 0.0, 0.0)), 0.0, "out of range");

        let wrong = Lamp {
            cone: Some([50.0, 30.0]),
            flicker: 2.0,
            range: 0.0,
            ..spot.clone()
        };
        assert_eq!(wrong.problems().len(), 3, "{:?}", wrong.problems());
        let half_a_spot = Lamp { cone: None, ..spot };
        assert_eq!(half_a_spot.problems().len(), 1);
    }

    #[test]
    fn a_flame_wavers_within_bounds_and_each_its_own_way() {
        let mut moved = 0;
        for i in 0..2000 {
            let t = i as f32 * 0.013;
            let f = flicker(t, 0.0);
            assert!((-1.0..=1.0).contains(&f));
            if (f - flicker(t, 1.618)).abs() > 0.05 {
                moved += 1;
            }
        }
        assert!(moved > 1000, "two lamps waver apart");
        assert!(
            (flicker(0.5, 0.0) - flicker(0.51, 0.0)).abs() < 0.2,
            "smoothly"
        );
    }

    #[test]
    fn a_looks_suggestion_is_taken_only_while_the_player_has_not_chosen() {
        let all = Environments::built_in();
        assert_eq!(place_for(None, Some("sanctum"), &all), "sanctum");
        assert_eq!(place_for(Some("garden"), Some("sanctum"), &all), "garden");
        assert_eq!(place_for(Some(DEFAULT), Some("sanctum"), &all), DEFAULT);
        assert_eq!(
            place_for(None, Some("the moon"), &all),
            DEFAULT,
            "one we lack"
        );
        assert_eq!(place_for(None, None, &all), DEFAULT);

        let (mut own, mut chosen) = (Own::default(), Chosen("sanctum".into()));
        own.choose(&mut chosen, "garden");
        assert_eq!(
            (own.0.as_deref(), chosen.0.as_str()),
            (Some("garden"), "garden")
        );
    }

    #[test]
    fn seats_go_round_the_table_from_the_players_side() {
        let two = seat_places(2, 0.8);
        assert!(
            two[0].0.distance(Vec2::new(0.0, 0.8)) < 1e-5,
            "{:?}",
            two[0]
        );
        assert!(two[1].0.distance(Vec2::new(0.0, -0.8)) < 1e-5, "facing");
        let four = seat_places(4, 1.0);
        assert!(four[1].0.distance(Vec2::new(1.0, 0.0)) < 1e-5);
        assert!(four[3].0.distance(Vec2::new(-1.0, 0.0)) < 1e-5);
        assert!(four.iter().all(|(p, _)| (p.length() - 1.0).abs() < 1e-5));
        assert!(seat_places(0, 1.0).is_empty());
    }

    #[test]
    fn a_pedestal_is_as_large_as_the_board_with_a_seat_at_each_players_side() {
        let all = Environments::built_in();
        let said = all.get("sanctum").unwrap().pedestal.clone().unwrap();
        let stand = Stand {
            slab: Rect::from_corners(Vec2::new(-0.6, -0.4), Vec2::new(0.6, 0.2)),
            sides: vec![
                side(Vec2::new(0.1, 0.2), 0.0),
                side(Vec2::new(0.6, -0.1), TAU / 4.0),
            ],
            ..default()
        };
        assert_eq!(stand.larger(&said), 1.0, "room for two");
        let top = stand.pedestal(&said, default());
        let corner = Vec3::new(said.size[0] / 2.0, 0.0, said.size[1] / 2.0);
        assert!((top * corner).distance(Vec3::new(0.6, 0.0, 0.2)) < 1e-5);
        assert!((top * -corner).distance(Vec3::new(-0.6, 0.0, -0.4)) < 1e-5);
        assert_eq!(top.scale.y, 1.0);

        let seats = stand.seats(&said, default());
        let front = Vec3::new(0.1, said.floor, 0.2 + said.beside);
        assert!(seats[0].translation.distance(front) < 1e-5);
        let right = Vec3::new(0.6 + said.beside, said.floor, -0.1);
        assert!(seats[1].translation.distance(right) < 1e-5);
        // Each looks at the board.
        assert!((seats[1].rotation * Vec3::NEG_Z).distance(Vec3::NEG_X) < 1e-5);

        // From high over the player's side nothing hides the board; from low behind the front
        // seat it does, and the other does not.
        let way = |eye: Vec3| -> Vec<bool> {
            let of = |s: &Transform| stand.in_the_way(&said, s, false, eye);
            seats.iter().map(of).collect()
        };
        assert_eq!(way(Vec3::new(0.0, 1.3, 1.0)), [false, false]);
        assert_eq!(way(Vec3::new(0.1, 0.4, 2.2)), [true, false]);
        assert_eq!(way(Vec3::new(2.4, 0.4, 0.0)), [false, true]);
        let within = seats[0].translation + Vec3::new(0.0, 0.5, 0.3);
        assert_eq!(way(within), [true, false], "an eye in the seat");
    }

    fn side(at: Vec2, turn: f32) -> Side {
        Side {
            at,
            turn,
            ..default()
        }
    }

    #[test]
    fn a_board_with_no_room_for_its_seats_is_larger_against_the_room_till_there_is() {
        let all = Environments::built_in();
        let said = all.get("sanctum").unwrap().pedestal.clone().unwrap();
        let slab = Rect::from_center_size(Vec2::ZERO, Vec2::new(1.05, 0.6));
        // Three along each long side, and one at each end.
        let mut sides = Vec::new();
        for (y, turn) in [(0.3, 0.0), (-0.3, TAU / 2.0)] {
            sides.extend([-0.35, 0.0, 0.35].map(|x| side(Vec2::new(x, y), turn)));
        }
        let ends = [(0.525, 0.25), (-0.525, 0.75)];
        sides.extend(ends.map(|(x, turn)| side(Vec2::new(x, 0.0), TAU * turn)));
        let stand = Stand {
            slab,
            sides,
            ..default()
        };
        let by = stand.larger(&said);
        let wide = 2.0 * said.footprint[0];
        assert!(
            (wide / 0.35..1.05 * (wide + 0.2) / 0.35).contains(&by),
            "{by}"
        );
        // The seats, as they stand, clear of each other, and of the board as they were made.
        let seats = stand.seats(&said, default());
        for (i, a) in seats.iter().enumerate() {
            assert!((a.scale.x - 1.0 / by).abs() < 1e-5);
            assert!((a.translation.y - said.floor / by).abs() < 1e-5);
            for b in &seats[..i] {
                let far = a.translation.distance(b.translation);
                assert!(far >= wide / by, "{far}");
            }
        }
        // The pedestal's top is the board's still, and its foot on the floor, where the seats are.
        let foot = stand.pedestal(&said, default()) * Vec3::new(0.0, said.floor, 0.0);
        assert!((foot.y - seats[0].translation.y).abs() < 1e-5);
        // An eye behind a seat so much smaller is behind it still.
        let eye = seats[1].translation + Vec3::new(0.0, 0.7, 0.9) / by;
        assert!(stand.in_the_way(&said, &seats[1], false, eye));
    }

    /// However many sit round it, to a player in a headset each of them is as large as life, and the room too.
    #[test]
    fn a_player_in_a_headset_is_no_giant_among_many_seats() {
        let all = Environments::built_in();
        let said = all.get("sanctum").unwrap().pedestal.clone().unwrap();
        let life = |size: f32| Measure {
            size,
            to_life: true,
        };
        for count in 1..=8 {
            let stand = round_a_board(count);
            let clear_of_all = |size: f32| apart(&said, &stand.drawn_up(&said, size));
            for size in [1.0, 1.2, 1.7, 2.2] {
                let seats = stand.seats(&said, life(size));
                // The player's own room is drawn so much smaller, the larger the table.
                assert!((stand.room(&said, life(size)).by * size - 1.0).abs() < 1e-5);
                assert!(clear_of_all(size), "{count}: {size}");
                for (seat, side) in seats.iter().zip(&stand.sides) {
                    assert!((seat.scale.x * size - 1.0).abs() < 1e-5, "{count}: {size}");
                    assert!((seat.translation.y * size - said.floor).abs() < 1e-5);
                    // By the table's edge, not far from their own side of it, and looking over the board.
                    let at = seat.translation.xz() * size;
                    let edge = at.clamp(stand.slab.min * size, stand.slab.max * size);
                    let off = at.distance(edge);
                    assert!(
                        (said.beside - 1e-4..0.8).contains(&off),
                        "{count}: {size}: {off}"
                    );
                    let looks = (seat.rotation * Vec3::NEG_Z).xz();
                    assert!(looks.distance((edge - at) / off) < 1e-3, "{count}: {size}");
                    assert!(at.distance(side.at * size) < 1.1, "{count}: {size}: {at}");
                }
                let board = stand.pedestal(&said, life(size));
                assert!((board.scale.x * said.size[0] - stand.slab.width()).abs() < 1e-5);
            }
            // As the table is made larger they move with it, and never jump.
            let mut before = stand.drawn_up(&said, 1.0);
            for step in 1..=300 {
                let now = stand.drawn_up(&said, 1.0 + step as f32 / 200.0);
                for (a, b) in before.iter().zip(&now) {
                    assert!(a.at.distance(b.at) < 0.03, "{count}: {step}: {a:?} {b:?}");
                }
                before = now;
            }
        }
        // With room for them all it is as in a window.
        let two = round_a_board(2);
        assert_eq!(two.seats(&said, life(1.0)), two.seats(&said, default()));
        // And with too little room there, the window's seats are drawn smaller.
        let eight = round_a_board(8);
        assert!(eight.larger(&said) > 1.3);
        assert!(eight.seats(&said, default())[0].scale.x < 0.8);
    }

    /// This many seats round a board about as large as the largest there are, as `board::stand_of` has them:
    /// along its sides, in their order.
    fn round_a_board(seats: usize) -> Stand {
        let half = Vec2::new(0.525, 0.3);
        let at = |i: usize| {
            let a = TAU * i as f32 / seats as f32;
            let way = Vec2::new(a.sin(), a.cos());
            let by = (half.x / way.x.abs().max(1e-6)).min(half.y / way.y.abs().max(1e-6));
            let at = way * by;
            let turn = if (at.x.abs() - half.x).abs() < 1e-4 {
                TAU / 4.0 * at.x.signum()
            } else if at.y > 0.0 {
                0.0
            } else {
                TAU / 2.0
            };
            side(at, turn)
        };
        Stand {
            slab: Rect::from_center_half_size(Vec2::ZERO, half),
            sides: (0..seats).map(at).collect(),
            ..default()
        }
    }

    #[test]
    fn a_table_is_made_as_large_as_the_place_has_room_for_with_its_seats_round_it() {
        let all = Environments::built_in();
        let said = all.get("sanctum").unwrap().pedestal.clone().unwrap();
        for count in 1..=8 {
            let stand = round_a_board(count);
            let most = stand.largest(&said);
            assert!((1.3..=MOST_SIZE).contains(&most), "{count} seats: {most}");
            // At every size on the way there each seat is on the floor, clear of the others and of what
            // else stands there, and as large to the player, whose room is drawn so much smaller.
            for step in 0..=10 {
                let size = 1.0 + (most - 1.0) * step as f32 / 10.0;
                let feet: Vec<_> = (stand.drawn_up(&said, size).iter())
                    .map(|s| s.floor(&said))
                    .collect();
                for (i, foot) in feet.iter().enumerate() {
                    assert!(foot.iter().all(|p| p.abs().max_element() <= 4.1));
                    assert!(feet[..i].iter().all(|b| clear(foot, b)), "{count}: {size}");
                    for [x, z, x1, z1] in &said.round {
                        let thing = [(x, z), (x1, z), (x1, z1), (x, z1)];
                        let thing = thing.map(|(x, z)| Vec2::new(*x, *z));
                        assert!(clear(foot, &thing), "{count}: {size}");
                    }
                }
                let table = Measure {
                    size,
                    to_life: true,
                };
                for seat in stand.seats(&said, table) {
                    assert!((seat.scale.x * size - 1.0).abs() < 1e-5);
                    let floor = seat.translation.y * size;
                    assert!((floor - said.floor).abs() < 1e-5, "on the floor still");
                }
            }
        }
        // One round which there is no room to spare is as large as it is made.
        let crowded = Pedestal {
            within: [-0.9, -0.9, 0.9, 0.9],
            ..said
        };
        assert_eq!(round_a_board(2).largest(&crowded), 1.0);
    }

    /// The room's own floor is level with a piece built into it, just under it, and is one with an opening
    /// that the piece covers; without such a piece it is where it was.
    #[test]
    fn a_piece_is_built_into_the_floor() {
        let all = Environments::built_in();
        let sanctum = all.get("sanctum").unwrap();
        let said = sanctum.pedestal.as_ref().unwrap();
        let inlay = said.inlay.as_ref().unwrap();
        let stand = Stand {
            inlay: Some((
                Laid {
                    shown: crate::showcase::Shown {
                        model: "models/disc.glb".into(),
                        material: default(),
                        stands: default(),
                        size: 1.0,
                        sides: None,
                        parts: default(),
                        clips: default(),
                        outline: default(),
                    },
                    rests: 0.003,
                },
                default(),
            )),
            ..round_a_board(3)
        };
        let made = |node: &str| {
            let faces = crate::assets::model_faces(sanctum.model.as_ref().unwrap());
            let of = faces.into_iter().filter(|(name, ..)| name == node);
            of.flat_map(|(_, _, corners)| corners).collect::<Vec<_>>()
        };
        let (floor, opened) = (made("Floor"), made("Floor round"));
        assert!(!floor.is_empty() && !opened.is_empty());
        let high = |at: &Vec3, stand: &Stand| {
            let table = Measure {
                size: 1.4,
                to_life: true,
            };
            let room = stand.room(said, table);
            room.at(*at).y / room.by
        };
        let under = inlay.floor - high(&opened[0], &stand);
        assert!((0.001..0.005).contains(&under), "{under}");
        assert!((high(&floor[0], &round_a_board(3)) + 0.92).abs() < 1e-4);
        let nearest = opened.iter().map(|p| p.xz().length()).fold(9.0, f32::min);
        assert!((2.3..inlay.reach - 0.05).contains(&nearest), "{nearest}");
        assert!(inlay.replaces.contains(&"Floor".into()));
        assert_eq!(inlay.brings, ["Floor round"]);
    }

    #[test]
    fn a_seat_that_is_taken_hides_the_board_behind_whoever_sits_there() {
        let all = Environments::built_in();
        let said = all.get("sanctum").unwrap().pedestal.clone().unwrap();
        let stand = Stand {
            slab: Rect::from_center_size(Vec2::ZERO, Vec2::new(1.05, 0.6)),
            sides: vec![side(Vec2::new(0.0, 0.3), 0.0)],
            ..default()
        };
        let seat = stand.seats(&said, default())[0];
        // Beside the back, over the lap.
        let eye = seat.translation + Vec3::new(0.8, 1.0, -0.12);
        assert!(!stand.in_the_way(&said, &seat, false, eye));
        assert!(stand.in_the_way(
            &said,
            &seat,
            true,
            seat.translation + Vec3::new(0.1, 0.9, -0.2)
        ));
    }

    #[test]
    fn mistakes_are_found() {
        let e = Environment::parse(
            "x",
            r#"
            name = "X"
            model = "environments/none.glb"
            [ground]
            material = "missing"
            size = 1.0
            [sun]
            from = [0.0, 0.0, 0.0]
            illuminance = 1.0
            shadows_to = 1.0
            [sky]
            diffuse = "environment/room_diffuse.ktx2"
            specular = "environment/none.ktx2"
            intensity = 1.0
            [fog]
            color = [0.0, 0.0, 0.0]
            start = 1.0
            end = 2.0
            [shadows]
            none = ["nothing"]
            "#,
        )
        .unwrap();
        assert_eq!(e.problems().len(), 5, "{:?}", e.problems());
        assert!(
            Environment::parse("x", "name = \"X\"\nweather = 1").is_err(),
            "unknown keys are refused, so a misspelling is not ignored"
        );
    }
    /// An environment file written before the word was spelled `color` still says `colour` for
    /// the sun's and the fog's, and is read the same; both spellings at once are refused.
    #[test]
    fn the_suns_and_fogs_color_is_read_from_the_old_spelling_too() {
        let text = |sun: &str, fog: &str| {
            format!(
                "name = \"X\"\n[sun]\nfrom = [0, 1, 0]\nilluminance = 1\nshadows_to = 1\n{sun}\n\
                 [sky]\ndiffuse = \"d\"\nspecular = \"s\"\nintensity = 1\n\
                 [fog]\n{fog}\nstart = 1\nend = 2\n"
            )
        };
        let new = Environment::parse("x", &text("color = [1, 0.5, 0.25]", "color = [0, 0.5, 1]"));
        let old = Environment::parse(
            "x",
            &text("colour = [1, 0.5, 0.25]", "colour = [0, 0.5, 1]"),
        );
        let (new, old) = (new.unwrap(), old.unwrap());
        assert_eq!(old, new);
        assert_eq!(new.sun.color, Some([1.0, 0.5, 0.25]));
        assert_eq!(new.fog.color, [0.0, 0.5, 1.0]);
        assert!(
            Environment::parse(
                "x",
                &text("color = [1, 0, 0]\ncolour = [0, 1, 0]", "color = [0, 0, 0]")
            )
            .is_err()
        );
    }
}
