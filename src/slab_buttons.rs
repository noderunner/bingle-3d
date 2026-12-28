//! The action panel's icons as buttons lying on the board, for a player in a headset, who has no
//! window along whose bottom the panel could stand (`action_panel.rs`).
//!
//! - **Where**: in a row along the margin of the board's slab on the player's side ([`room`]), in the
//!   place of what lies there for the seats (their emblems, and what is laid beside those). **One or the
//!   other lies there** ([`ButtonsOnSlab`]): the buttons as the game comes to wait for the player, and what the
//!   seats have as it waits for another ([`Follows`]); and a controller's button changes between them at any
//!   time (`vr.rs`: the Steam Frame's right bumper), as does the headset's menu, until that next changes.
//! - **What**: what the panel shows (`action_panel::Now`), in its order, *Submit* and *End Turn* last
//!   ([`row`]). Where an icon opens a row of choices, the choices take the place of the icons, after a
//!   button that goes back to them. A press does what a click on the panel's own does
//!   (`action_panel::press`), and nothing here knows what an action means.
//! - **How it looks**: a block of dark stone with a band of metal in the seat's paint round a field
//!   (`models/slab_button.glb`, its shape Sculta's), and in the field the look's own picture, raised out of
//!   the stone where it is painted ([`relief`]): the picture is all that is needed for it. A choice with no
//!   picture has its words there, on a longer block ([`longer`]). What it costs is on a coin on its corner,
//!   and a stud along its front stands for each of its piece the seat has. One that cannot be pressed now
//!   lies deeper in the stone, its picture grey and its band iron.
//! - **How large**: as large to the player, and as near to them along the edge, whatever the size they have
//!   made the table (`table_size.rs`), so that all of them stay within reach: the row is laid as on a table of
//!   its own size, and drawn so much smaller on the board as the player's room is ([`rests`]).
//! - **Pointed at**, one that may be pressed comes up a little, is lit as a position of the board is
//!   (`highlight.rs`), lights its positions on the board (`action_panel::PointedElsewhere`), and is felt in
//!   the hand that points ([`Pulse`]). One chosen stays lit.
//!
//! - **One that brings a piece** (`Turn::brings`: a choice after which a click puts a new piece on the board, and
//!   nothing else) has it taken out of it by a hand's grip (`grasp::Brings`, [`bring`]).
//!
//! What it does is told on a slate over the row (`slab_tooltip.rs`), and a choice shown as wheels is made on
//! another in its place (`wheel_slate.rs`).
//!
//! `--vr-ui` has them in the window too, for the mouse, to look at them there.
//!
//! [`Follows`], [`room`], [`row`], [`lay`], [`rests`], [`relief`], [`over`] and [`longer`] have no Bevy systems in
//! them.

use std::collections::{HashMap, HashSet};

use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::picking::events::{PointerClick, PointerOut, PointerOver};
use bevy::picking::mesh_picking::ray_cast::SimplifiedMesh;
use bevy::picking::pointer::{PointerButton, PointerId};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::action_panel::{self, Key, Now, Opened, Pictures, PointedElsewhere, Press, Slot, bar};
use crate::appearance::Appearances;
use crate::board::{BOARD_HEIGHT, BoardOutline, BoardRoot};
use crate::emblems::Emblem;
use crate::grasp::{Brings, Hands};
use crate::hand::BoardEdge;
use crate::highlight::{Lit, Outline};
use crate::inscriptions::{Inscription, Inscriptions, WordsMaterial};
use crate::net::{Net, WatchStatus};
use crate::ray_pointer::{OfInterface, Pulse};
use crate::sounds::Cue;
use crate::table_size::{Fitted, TableSize};
use crate::track::{Space, Track};
use crate::vr_panels::InHeadset;

/// The block, its parts `body` and `trim`, and the coin on its corner.
pub const BUTTON: &str = "models/slab_button.glb";
pub const COIN: &str = "models/slab_coin.glb";

/// The model's sizes, in metres (`assets-src/sculta/slab_button.sculta`): its side, how far its corners
/// are cut, how high its block and its band stand, and its field: half its side, and how high its floor is.
const SIDE: f32 = 0.044;
const CUT: f32 = 0.005;
const BLOCK: f32 = 0.0064;
const BAND: f32 = 0.0074;
const FIELD: f32 = 0.0166;
pub const FLOOR: f32 = 0.005;

/// The room between two buttons, and before one that stands apart, in the model's metres.
const GAP: f32 = 0.006;
const APART: f32 = 0.016;

/// How large the buttons are drawn at the most, and how much of the margin's width they take there.
const LARGEST: f32 = 1.3;
const ACROSS: f32 = 0.84;
/// A margin narrower than this, or a side shorter, has no buttons.
const LEAST_DEEP: f32 = 0.02;
const LEAST_WIDE: f32 = 0.12;

/// How much of the board's side they may take, and how much stone is left before a track's space.
const ALONG: f32 = 0.97;
const CLEAR: f32 = 0.008;

/// How high the block's foot is over the slab: at rest, pointed at, pressed in, where it cannot be
/// pressed, and before it has come up out of the stone.
const RESTS: f32 = -0.0014;
const RAISED: f32 = 0.0;
const PRESSED: f32 = -0.0036;
const SUNK: f32 = -0.0038;
pub(crate) const UNDER: f32 = -0.0095;

/// How fast one goes to where it is to be (a share of the way a second), how long a press holds it down,
/// and how much later each of a new row comes up than the one before it, in seconds.
const QUICK: f32 = 18.0;
pub(crate) const DOWN: f32 = 0.12;
pub(crate) const AFTER: f32 = 0.022;

/// How hard and how long the hand feels a button come under the beam, and one pressed.
pub(crate) const FELT: (f32, f32) = (0.22, 0.012);
pub(crate) const FELT_PRESSED: (f32, f32) = (0.45, 0.022);

/// How high a picture's paint stands out of the field at the most, how far in from its outline it is that
/// high, as a share of the picture's side, and how many squares of a net its field is made of each way.
const RAISE: f32 = 0.0023;
const SHOULDER: f32 = 0.085;
const NET: usize = 60;
/// What the picture lies on: the field's own dark.
const GROUND: [u8; 3] = [20, 20, 27];

/// How wide a character of a button's words is, and how large the words are written at the most, in the
/// model's metres; and how many pixels a metre of them has.
const CHARACTER: f32 = 0.0037;
const WORDS: f32 = 0.0085;
const PIXELS: f32 = 9000.0;
/// How many characters are never broken into two lines.
const SHORT: usize = 6;
/// The longest a button is for its words.
const LONGEST: f32 = 0.1;
const BONE: Color = Color::srgb(0.93, 0.9, 0.82);
const FAINT_INK: Color = Color::srgb(0.36, 0.35, 0.34);
const COIN_INK: Color = Color::srgb(0.1, 0.06, 0.02);

/// Whether the action panel's buttons lie on the board's margin on the player's side, in place of what
/// the seats have there.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ButtonsOnSlab(pub bool);

/// How long the game must have waited for another seat before the player's buttons are put away, in
/// seconds: what another does at once, between two choices of the player's, leaves them where they are.
const LEAVES: f32 = 0.6;

/// Whose impulse what lies on the margin was last changed for: the player's or another's, in which watch, and
/// how long it has been the other way since.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Follows {
    of: Option<(u64, bool)>,
    since: f32,
}

impl Follows {
    /// Whether the buttons are to lie there from now on, or not, as the game of this `watch` comes to wait for
    /// the player (`yours`) or for another seat: at once for the player, and for another once it has for a
    /// moment. None while nothing changes, so what the player has put there meanwhile stays.
    pub fn step(&mut self, watch: u64, yours: bool, seconds: f32) -> Option<bool> {
        let was = self.of.filter(|(of, _)| *of == watch).map(|(_, was)| was);
        if was == Some(yours) {
            self.since = 0.0;
            return None;
        }
        self.since += seconds;
        if was == Some(true) && self.since < LEAVES {
            return None;
        }
        *self = Follows {
            of: Some((watch, yours)),
            since: 0.0,
        };
        Some(yours)
    }
}

/// Changes what lies on the margin with whose impulse it is.
fn follow_impulse(
    time: Res<Time>,
    watch: Option<Res<WatchStatus>>,
    (preview, headset): (Res<Preview>, Res<InHeadset>),
    mut on: ResMut<ButtonsOnSlab>,
    mut follows: Local<Follows>,
) {
    let Some(watch) = watch.filter(|_| preview.0 || headset.0) else {
        return;
    };
    let Some(table) = &watch.table else {
        return;
    };
    if let Some(buttons) = follows.step(watch.id(), table.to_play(), time.delta_secs()) {
        on.set_if_neq(ButtonsOnSlab(buttons));
    }
}

/// The systems that lay the buttons and say which is pointed at.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Lies;

/// The row of them, about the middle of the node it is on: how long it is, and how deep, on a table of its own
/// size.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Row {
    pub long: f32,
    pub deep: f32,
}

/// The button pointed at.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Pointed(pub Option<Entity>);

pub struct SlabButtonsPlugin {
    /// `--vr-ui`: in the window too, shown from the start.
    pub preview: bool,
}

/// Whether they are shown in the window (`--vr-ui`).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Preview(pub(crate) bool);

impl Plugin for SlabButtonsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Preview(self.preview))
            .insert_resource(ButtonsOnSlab(self.preview))
            .add_systems(Startup, load)
            .add_plugins((
                crate::slab_tooltip::SlabTooltipPlugin,
                crate::wheel_slate::WheelSlatePlugin,
            ));
        add_systems(app);
    }
}

/// The buttons' resources and systems, without what loads their models (which a test's app has not).
fn add_systems(app: &mut App) {
    app.init_resource::<Preview>()
        .init_resource::<ButtonsOnSlab>()
        .init_resource::<Pointed>()
        .init_resource::<Made>()
        .init_resource::<Felt>()
        .init_resource::<InHeadset>()
        .init_resource::<BoardEdge>()
        .init_resource::<BoardOutline>()
        .init_resource::<Inscriptions>()
        .init_resource::<Pictures>()
        .init_resource::<PointedElsewhere>()
        .init_resource::<Opened>()
        .init_resource::<Now>()
        .init_resource::<TableSize>()
        .add_message::<Cue>()
        .add_message::<Pulse>()
        .add_systems(
            Update,
            (
                follow_impulse,
                sync,
                keep_size,
                carve,
                dress,
                point,
                make_way,
                step,
                bring.run_if(resource_exists::<Hands>),
            )
                .chain()
                .in_set(Lies)
                .after(Fitted)
                .after(action_panel::Shows),
        );
}

/// The stretch of the slab's margin on the player's side that is free for a row: from where to where (x),
/// how deep the margin is, and where it begins (z).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    pub from: f32,
    pub to: f32,
    pub deep: f32,
    pub begins: f32,
}

/// The room on the player's side (+z) of a slab whose outline is `slab` round a playing area `playing`,
/// the longest stretch of the margin that `holes` (each its middle and its radius: a track's spaces) leave
/// free. None where the board has no side there, or a margin too narrow to lay a button on.
pub fn room(playing: &[Vec2], slab: &[Vec2], holes: &[(Vec2, f32)]) -> Option<Room> {
    let furthest = |points: &[Vec2]| points.iter().map(|p| p.y).reduce(f32::max);
    let (begins, ends) = (furthest(playing)?, furthest(slab)?);
    let deep = ends - begins;
    if deep.is_nan() || deep < LEAST_DEEP {
        return None;
    }
    let side = playing.iter().filter(|p| begins - p.y < deep * 0.1);
    let (from, to) = side.fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), p| {
        (a.min(p.x), b.max(p.x))
    });
    let spare = (to - from) * (1.0 - ALONG) / 2.0;
    let mut free = vec![(from + spare, to - spare)];
    for (at, radius) in holes {
        if at.y + radius <= begins {
            continue;
        }
        let (a, b) = (at.x - radius - CLEAR, at.x + radius + CLEAR);
        free = free
            .into_iter()
            .flat_map(|(from, to)| [(from, to.min(a)), (from.max(b), to)])
            .filter(|(from, to)| to > from)
            .collect();
    }
    let (from, to) = free
        .into_iter()
        .reduce(|best, one| {
            if one.1 - one.0 > best.1 - best.0 {
                one
            } else {
                best
            }
        })
        .filter(|(from, to)| to - from >= LEAST_WIDE)?;
    Some(Room {
        from,
        to,
        deep,
        begins,
    })
}

/// A button of the row: what it stands for, and whether it stands apart from the one before it.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub slot: Slot,
    pub apart: bool,
}

/// What the row shows of the panel: its icons and tiles, then its seals; or, while the icon in place
/// `open` of the look's list has its choices out, a button that puts them away and the choices.
pub fn row(showing: &action_panel::Showing, open: Option<usize>) -> Vec<Placed> {
    let slots = bar::bar_slots(showing);
    let Some(open) = open.filter(|_| !showing.shown.row.is_empty()) else {
        return (0..slots.len())
            .map(|i| Placed {
                slot: slots[i].clone(),
                apart: i > 0 && bar::apart(&slots, i),
            })
            .collect();
    };
    let out = Slot {
        key: Key::Back,
        // The look's own picture for going back, where it has one.
        picture: slots
            .iter()
            .find(|s| s.key == Key::Back)
            .and_then(|s| s.picture.clone()),
        portrait: false,
        label: "Back".into(),
        hint: "Back to the actions.".into(),
        // As a click on the icon that opened them.
        press: Press::Open(open),
        on: false,
        aims: Default::default(),
        piece: None,
        cost: None,
        note: String::new(),
        paint: None,
        pips: None,
        order: Vec::new(),
    };
    let choices = showing
        .shown
        .row
        .iter()
        .enumerate()
        .map(|(i, slot)| Placed {
            slot: slot.clone(),
            apart: i == 0,
        });
    std::iter::once(Placed {
        slot: out,
        apart: false,
    })
    .chain(choices)
    .collect()
}

/// How long a button is, in the model's metres: square, or longer for the words in its field. `mark` is
/// whether a picture stands beside its words.
pub fn length(slot: &Slot, mark: bool) -> f32 {
    if slot.picture.is_some() {
        return SIDE;
    }
    let line = lines(&slot.label)
        .split('\n')
        .map(|l| l.chars().count())
        .max()
        .unwrap_or_default();
    let words = (line as f32 * CHARACTER).max(2.0 * FIELD);
    let beside = match (mark, slot.paint) {
        (true, _) => 2.0 * FIELD + 0.002,
        (_, Some(_)) => 0.009,
        _ => 0.0,
    };
    (words + beside + SIDE - 2.0 * FIELD).min(LONGEST + if mark { 2.0 * FIELD } else { 0.0 })
}

/// A button's words in one line, or in the two that are nearest as long as each other where there is a
/// space to break them at and they are more than a short word.
pub fn lines(label: &str) -> String {
    let long = |s: &str| s.chars().count();
    if long(label) <= SHORT {
        return label.to_string();
    }
    label
        .match_indices(' ')
        .map(|(at, _)| (&label[..at], &label[at + 1..]))
        .min_by_key(|(a, b)| long(a).max(long(b)))
        .map_or_else(|| label.to_string(), |(a, b)| format!("{a}\n{b}"))
}

/// A row of buttons of these lengths (and whether each stands apart) that is to lie in the room: how much
/// larger than the model they are drawn, how long it is, and the middle of each (x) from its own.
pub fn lay(buttons: &[(f32, bool)], room: &Room) -> (f32, f32, Vec<f32>) {
    let gap = |i: usize| match (i, buttons[i].1) {
        (0, _) => 0.0,
        (_, true) => APART,
        _ => GAP,
    };
    let long: f32 = (0..buttons.len()).map(|i| gap(i) + buttons[i].0).sum();
    let scale = LARGEST
        .min(room.deep * ACROSS / SIDE)
        .min((room.to - room.from) / long.max(1e-6));
    let long = long * scale;
    let mut at = -long / 2.0;
    let places = (0..buttons.len())
        .map(|i| {
            at += gap(i) * scale;
            let here = at + buttons[i].0 * scale / 2.0;
            at += buttons[i].0 * scale;
            here
        })
        .collect();
    (scale, long, places)
}

/// Where a row this `long` lies in the room, on the board of a table made `size` times as large as its own:
/// so much smaller there, which to the player is as large as ever. About the table's middle, or as near as the
/// room lets it be; and as far from the slab's edge to them as where the margin is as deep as it is made, which
/// is in its middle.
pub fn rests(long: f32, room: &Room, size: f32) -> Transform {
    let half = long / size / 2.0;
    let x = 0.0_f32.max(room.from + half).min(room.to - half);
    let z = room.begins + room.deep - room.deep / size / 2.0;
    Transform::from_xyz(x, BOARD_HEIGHT, z).with_scale(Vec3::splat(1.0 / size))
}

/// How high each of `across` × `high` pixels of a picture stands, 0 to 1, from its opacity and how light
/// it is (`rgba`): where it is painted it rises from its outline to a rounded shoulder, a dark line in it
/// lower than what it parts. Nothing at its edge, so the field closes flush.
pub fn relief(rgba: &[u8], across: usize, high: usize) -> Vec<f32> {
    let painted = |x: usize, y: usize| rgba[(y * across + x) * 4 + 3] > 90;
    // How far from a pixel not painted (the picture's edge is one), by two sweeps: near enough round.
    let far = (across + high) as f32;
    let mut away = vec![0.0_f32; across * high];
    let at = |x: usize, y: usize| y * across + x;
    for y in 0..high {
        for x in 0..across {
            if !painted(x, y) || x == 0 || y == 0 || x + 1 == across || y + 1 == high {
                continue;
            }
            let near = [
                (at(x - 1, y), 1.0),
                (at(x, y - 1), 1.0),
                (at(x - 1, y - 1), std::f32::consts::SQRT_2),
                (at(x + 1, y - 1), std::f32::consts::SQRT_2),
            ];
            away[at(x, y)] = near.iter().map(|(i, d)| away[*i] + d).fold(far, f32::min);
        }
    }
    for y in (0..high.saturating_sub(1)).rev() {
        for x in (0..across.saturating_sub(1)).rev() {
            if x == 0 || y == 0 || away[at(x, y)] == 0.0 {
                continue;
            }
            let near = [
                (at(x + 1, y), 1.0),
                (at(x, y + 1), 1.0),
                (at(x + 1, y + 1), std::f32::consts::SQRT_2),
                (at(x - 1, y + 1), std::f32::consts::SQRT_2),
            ];
            let here = away[at(x, y)];
            away[at(x, y)] = near.iter().map(|(i, d)| away[*i] + d).fold(here, f32::min);
        }
    }
    let shoulder = SHOULDER * across.min(high) as f32;
    (0..across * high)
        .map(|i| {
            let t = (away[i] / shoulder).min(1.0);
            let round = (1.0 - (1.0 - t) * (1.0 - t)).sqrt();
            let [r, g, b] = [0, 1, 2].map(|c| f32::from(rgba[i * 4 + c]) / 255.0);
            let light = 0.3 * r + 0.59 * g + 0.11 * b;
            round * (0.68 + 0.32 * light.sqrt())
        })
        .collect()
}

/// A picture laid over the field's own dark: what the raised field is painted with, opaque.
pub fn over(rgba: &[u8], ground: [u8; 3]) -> Vec<u8> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            let a = u32::from(p[3]);
            let mix = |c: usize| {
                ((u32::from(p[c]) * a + u32::from(ground[c]) * (255 - a) + 127) / 255) as u8
            };
            [mix(0), mix(1), mix(2), 255]
        })
        .collect()
}

/// The field `half` to each side of its middle, raised as `heights` (`across` × `high`, 0 to 1) say by up
/// to `raise`: a net of `NET` squares each way, the picture's top away from the player.
fn field(heights: &[f32], across: usize, high: usize, half: f32, raise: f32) -> Mesh {
    let n = NET + 1;
    // The mean of the pixels about a corner of the net, so that no line of the picture is lost or
    // doubled by falling between two corners.
    let reach = (across.max(high) as f32 / NET as f32 / 2.0).max(0.5);
    let height = |i: usize, j: usize| -> f32 {
        if i == 0 || j == 0 || i == NET || j == NET {
            return 0.0;
        }
        let span = |k: usize, size: usize| {
            let c = k as f32 / NET as f32 * size as f32;
            let a = (c - reach).floor().max(0.0) as usize;
            let b = ((c + reach).ceil() as usize).min(size);
            a..b.max(a + 1)
        };
        let (xs, ys) = (span(i, across), span(j, high));
        let count = (xs.len() * ys.len()) as f32;
        ys.flat_map(|y| xs.clone().map(move |x| heights[y * across + x]))
            .sum::<f32>()
            / count
            * raise
    };
    let all: Vec<f32> = (0..n * n).map(|k| height(k % n, k / n)).collect();
    let step = 2.0 * half / NET as f32;
    let mut positions = Vec::with_capacity(n * n);
    let mut normals = Vec::with_capacity(n * n);
    let mut uvs = Vec::with_capacity(n * n);
    for j in 0..n {
        for i in 0..n {
            let y = |i: usize, j: usize| all[j.min(NET) * n + i.min(NET)];
            positions.push([i as f32 * step - half, y(i, j), j as f32 * step - half]);
            let along = y(i + 1, j) - y(i.saturating_sub(1), j);
            let down = y(i, j + 1) - y(i, j.saturating_sub(1));
            normals.push(Vec3::new(-along, 2.0 * step, -down).normalize().to_array());
            uvs.push([i as f32 / NET as f32, j as f32 / NET as f32]);
        }
    }
    let mut indices = Vec::with_capacity(NET * NET * 6);
    for j in 0..NET as u32 {
        for i in 0..NET as u32 {
            let a = j * n as u32 + i;
            let b = a + n as u32;
            indices.extend([a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

/// The same mesh `by` longer along x: its two halves moved apart from its middle, so that its corners
/// and its edges stay as they were made.
pub fn longer(mesh: &Mesh, by: f32) -> Mesh {
    let mut mesh = mesh.clone();
    if let Some(VertexAttributeValues::Float32x3(points)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for p in points {
            p[0] += by / 2.0 * p[0].signum();
        }
    }
    mesh
}

/// The outline of a button `long` along x, its corners cut, as its light traces it.
fn outline(long: f32) -> Vec<Vec2> {
    let (x, z) = (long / 2.0, SIDE / 2.0);
    [
        (x, CUT - z),
        (x, z - CUT),
        (x - CUT, z),
        (CUT - x, z),
        (-x, z - CUT),
        (-x, CUT - z),
        (CUT - x, -z),
        (x - CUT, -z),
    ]
    .map(|(x, z)| Vec2::new(x, z))
    .to_vec()
}

/// What the row hangs from, and what it was laid as: it is laid again when any of that changes.
#[derive(Component, Debug, Clone, PartialEq)]
struct Laid {
    parent: Entity,
    room: Room,
    paint: Color,
    drawn: Vec<Drawn>,
}

/// What a button looks like, but for whether it may be pressed or is chosen.
#[derive(Debug, Clone, PartialEq)]
struct Drawn {
    key: Key,
    picture: Option<String>,
    mark: Option<String>,
    label: String,
    long: f32,
    apart: bool,
    cost: Option<i64>,
    paint: Option<Color>,
    pips: Option<crate::status_board::card_sheet::Pips>,
}

/// A button lying on the slab: what it stands for now.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct SlabButton {
    pub slot: Slot,
    /// Which pointers are on it: a hand's, or the mouse.
    over: HashSet<PointerId>,
}

impl SlabButton {
    #[cfg(test)]
    pub fn for_test(slot: Slot) -> Self {
        SlabButton {
            slot,
            over: HashSet::new(),
        }
    }

    /// Whether a press on it does something.
    pub fn live(&self) -> bool {
        self.slot.press != Press::Nothing
    }
}

/// How a button moves: how high it stands now, how long it still waits before it comes up, and how long
/// it is still held down.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Motion {
    pub(crate) height: f32,
    pub(crate) waits: f32,
    pub(crate) down: f32,
}

/// The parts of a button whose material says whether it may be pressed: its button, and which they are.
#[derive(Component, Debug, Clone, PartialEq)]
struct PartOf(Entity, Part);

#[derive(Debug, Clone, PartialEq)]
enum Part {
    /// The band and the studs, in the seat's paint.
    Band(Color),
    /// The field, with this picture.
    Field(String),
    /// Its words, written so.
    Words(Box<[Inscription; 2]>),
}

/// The button's and the coin's models, as they load.
#[derive(Resource, Debug, Clone)]
struct Models {
    body: Handle<Mesh>,
    trim: Handle<Mesh>,
    coin: Handle<Mesh>,
}

fn load(mut commands: Commands, server: Res<AssetServer>) {
    let part = |file, name| crate::assets::load_part(&server, file, name);
    commands.insert_resource(Models {
        body: part(BUTTON, "body"),
        trim: part(BUTTON, "trim"),
        coin: part(COIN, ""),
    });
}

/// What the buttons are drawn with, made once and kept.
#[derive(Resource, Default)]
struct Made {
    /// The block and the band as long as this (in micrometres), and the box a pointer meets.
    blocks: HashMap<i32, [Handle<Mesh>; 3]>,
    fields: HashMap<String, (Handle<Mesh>, Handle<Image>)>,
    paints: HashMap<([u8; 4], bool), Handle<StandardMaterial>>,
    pictures: HashMap<(String, bool), Handle<StandardMaterial>>,
    words: HashMap<[i32; 2], Handle<Mesh>>,
    stone: Option<Handle<StandardMaterial>>,
    gold: Option<Handle<StandardMaterial>>,
    stud: Option<Handle<Mesh>>,
}

/// A metal in a seat's `paint`, as the band round a button is.
pub fn metal(paint: Color) -> StandardMaterial {
    let light = crate::panel_art::made_light(paint);
    StandardMaterial {
        base_color: light.into(),
        metallic: 0.75,
        perceptual_roughness: 0.32,
        // Its paint is told in a dim room too.
        emissive: light * 0.16,
        ..default()
    }
}

fn micrometres(v: f32) -> i32 {
    (v * 1e6).round() as i32
}

impl Made {
    fn block(
        &mut self,
        long: f32,
        models: &Models,
        meshes: &mut Assets<Mesh>,
    ) -> Option<[Handle<Mesh>; 3]> {
        let key = micrometres(long);
        if let Some(made) = self.blocks.get(&key) {
            return Some(made.clone());
        }
        let by = long - SIDE;
        let [body, trim] =
            [&models.body, &models.trim].map(|part| meshes.get(part).map(|mesh| longer(mesh, by)));
        // What a pointer meets goes on down into the stone, so that a button that comes up under the
        // beam does not leave it.
        let deep = 0.012;
        let hit = Cuboid::new(long, BAND + deep, SIDE)
            .mesh()
            .build()
            .translated_by(Vec3::Y * (BAND - deep) / 2.0);
        let made = [meshes.add(body?), meshes.add(trim?), meshes.add(hit)];
        self.blocks.insert(key, made.clone());
        Some(made)
    }

    /// A metal in `paint`, or the same gone to iron where it is not `live`.
    fn paint(
        &mut self,
        paint: Color,
        live: bool,
        materials: &mut Assets<StandardMaterial>,
    ) -> Handle<StandardMaterial> {
        let key = (paint.to_srgba().to_u8_array(), live);
        self.paints
            .entry(key)
            .or_insert_with(|| {
                materials.add(if live {
                    metal(paint)
                } else {
                    StandardMaterial {
                        base_color: Color::srgb(0.17, 0.17, 0.18),
                        metallic: 0.7,
                        perceptual_roughness: 0.6,
                        ..default()
                    }
                })
            })
            .clone()
    }

    fn picture(
        &mut self,
        file: &str,
        live: bool,
        materials: &mut Assets<StandardMaterial>,
    ) -> Option<Handle<StandardMaterial>> {
        let image = self.fields.get(file)?.1.clone();
        let made = self
            .pictures
            .entry((file.to_string(), live))
            .or_insert_with(|| {
                let (base, glow) = if live {
                    (Color::WHITE, LinearRgba::gray(0.3))
                } else {
                    (Color::srgb(0.3, 0.3, 0.32), LinearRgba::BLACK)
                };
                materials.add(StandardMaterial {
                    base_color: base,
                    base_color_texture: Some(image.clone()),
                    // The picture is read in a dim room too.
                    emissive: glow,
                    emissive_texture: Some(image),
                    // Painted, matt: the room's light on it would grey its dark.
                    perceptual_roughness: 0.75,
                    reflectance: 0.12,
                    ..default()
                })
            });
        Some(made.clone())
    }

    fn stone(&mut self, materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
        self.stone
            .get_or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: Color::srgb(0.11, 0.115, 0.145),
                    perceptual_roughness: 0.6,
                    reflectance: 0.25,
                    ..default()
                })
            })
            .clone()
    }

    fn gold(&mut self, materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
        self.gold
            .get_or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: Color::srgb(0.95, 0.76, 0.36),
                    metallic: 0.55,
                    perceptual_roughness: 0.4,
                    emissive: LinearRgba::rgb(0.1, 0.06, 0.015),
                    ..default()
                })
            })
            .clone()
    }

    /// A flat rectangle lying face up, `wide` by `deep`, its top away from the player.
    fn lying(&mut self, wide: f32, deep: f32, meshes: &mut Assets<Mesh>) -> Handle<Mesh> {
        self.words
            .entry([micrometres(wide), micrometres(deep)])
            .or_insert_with(|| {
                meshes.add(
                    Plane3d::new(Vec3::Y, Vec2::new(wide, deep) / 2.0)
                        .mesh()
                        .build(),
                )
            })
            .clone()
    }
}

/// What the buttons are made with.
#[derive(bevy::ecs::system::SystemParam)]
struct Making<'w> {
    models: Option<Res<'w, Models>>,
    made: ResMut<'w, Made>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    server: Option<Res<'w, AssetServer>>,
    pictures: ResMut<'w, Pictures>,
}

/// The board the row lies on: what hangs from it that is not on its map, and its outlines.
#[derive(bevy::ecs::system::SystemParam)]
struct Board<'w, 's> {
    root: Query<'w, 's, Entity, With<BoardRoot>>,
    beside: Query<'w, 's, (Entity, &'static ChildOf), With<crate::map_zoom::Beside>>,
    edge: Res<'w, BoardEdge>,
    slab: Res<'w, BoardOutline>,
    tracks: Query<'w, 's, &'static Track>,
    spaces: Query<'w, 's, (&'static Transform, &'static ChildOf), With<Space>>,
}

impl Board<'_, '_> {
    fn room(&self) -> Option<Room> {
        let holes: Vec<(Vec2, f32)> = self
            .spaces
            .iter()
            .filter_map(|(at, of)| {
                let radius = self.tracks.get(of.parent()).ok()?.radius;
                Some((at.translation.xz(), radius))
            })
            .collect();
        room(&self.edge.0, &self.slab.0, &holes)
    }

    fn parent(&self) -> Option<Entity> {
        let root = self.root.iter().next()?;
        let beside = self.beside.iter().find(|(_, of)| of.parent() == root);
        Some(beside.map_or(root, |(beside, _)| beside))
    }
}

/// Where what hovers over the action buttons does: over the row of them, or over the middle of the margin
/// they would lie on.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Under<'w, 's> {
    rows: Query<'w, 's, (&'static Row, &'static GlobalTransform)>,
    edge: Option<Res<'w, BoardEdge>>,
    slab: Option<Res<'w, BoardOutline>>,
    size: Option<Res<'w, TableSize>>,
}

/// What is hovered over: its middle on the slab, how deep it is, and how many times its own size the table is
/// (which is how much smaller all that is to stay as large to the player is drawn).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ground {
    pub middle: Vec3,
    pub deep: f32,
    pub size: f32,
}

impl Under<'_, '_> {
    /// The row; none where there is none.
    pub fn row(&self) -> Option<Ground> {
        let (row, at) = self.rows.iter().next()?;
        let size = self.size();
        Some(Ground {
            middle: at.translation(),
            deep: row.deep / size,
            size,
        })
    }

    fn size(&self) -> f32 {
        self.size.as_ref().map_or(1.0, |size| size.now)
    }

    fn sunk(&self) -> f32 {
        self.size.as_ref().map_or(0.0, |size| size.sunk)
    }

    /// The same, or else where a row would lie in the slab's margin on the player's side, however narrow that
    /// is.
    pub fn row_or_margin(&self) -> Option<Ground> {
        self.row().or_else(|| {
            let nearest = |points: &[Vec2]| points.iter().map(|p| p.y).reduce(f32::max);
            let (begins, ends) = (
                nearest(&self.edge.as_ref()?.0)?,
                nearest(&self.slab.as_ref()?.0)?,
            );
            let size = self.size();
            let deep = (ends - begins).max(0.0) / size;
            Some(Ground {
                middle: Vec3::new(0.0, BOARD_HEIGHT - self.sunk(), ends - deep / 2.0),
                deep,
                size,
            })
        })
    }
}

/// Lays the row, takes it away, and tells each button what it stands for now.
fn sync(
    mut commands: Commands,
    (on, preview, headset): (Res<ButtonsOnSlab>, Res<Preview>, Res<InHeadset>),
    (now, opened): (Res<Now>, Res<Opened>),
    board: Board,
    laid: Query<(Entity, &Laid, &Children)>,
    mut buttons: Query<&mut SlabButton>,
    mut making: Making,
) {
    let wanted = (on.0 && (preview.0 || headset.0))
        .then(|| {
            let showing = now.0.as_ref()?;
            let (parent, room) = (board.parent()?, board.room()?);
            let row = row(showing, opened.icon());
            let drawn = row
                .iter()
                .map(|p| {
                    let mark = bar::mark_of(&p.slot, &showing.marks).map(str::to_string);
                    Drawn {
                        key: p.slot.key.clone(),
                        picture: p.slot.picture.clone(),
                        long: length(&p.slot, mark.is_some()),
                        mark,
                        label: p.slot.label.clone(),
                        apart: p.apart,
                        cost: p.slot.badge(),
                        paint: p.slot.paint,
                        pips: p.slot.pips,
                    }
                })
                .collect();
            let laid = Laid {
                parent,
                room,
                paint: showing.paint,
                drawn,
            };
            Some((laid, row)).filter(|(_, row)| !row.is_empty())
        })
        .flatten();
    let old = laid.iter().next();
    if let (Some((_, was, children)), Some((want, row))) = (old, &wanted)
        && was == want
    {
        for (child, placed) in children.iter().zip(row) {
            if let Ok(mut button) = buttons.get_mut(child)
                && button.slot != placed.slot
            {
                button.slot = placed.slot.clone();
            }
        }
        return;
    }
    // The same buttons with something else on one are there at once; others come up out of the stone.
    let same = old
        .zip(wanted.as_ref())
        .is_some_and(|((_, was, _), (want, _))| {
            was.parent == want.parent
                && was.drawn.len() == want.drawn.len()
                && (was.drawn.iter().zip(&want.drawn)).all(|(a, b)| a.key == b.key)
        });
    // Nothing goes before what takes its place can be drawn.
    let ready = making.models.as_ref().is_some_and(|m| {
        [&m.body, &m.trim, &m.coin]
            .iter()
            .all(|h| making.meshes.contains(*h))
    });
    if wanted.is_some() && !ready {
        return;
    }
    for (entity, ..) in &laid {
        commands.entity(entity).despawn();
    }
    if let Some((laid, row)) = wanted {
        spawn_row(&mut commands, &mut making, laid, row, same);
    }
}

/// Keeps the row as large to the player, and as near, whatever the size of the table.
fn keep_size(size: Res<TableSize>, mut rows: Query<(&Row, &Laid, &mut Transform)>) {
    for (row, laid, mut at) in &mut rows {
        at.set_if_neq(rests(row.long, &laid.room, size.now));
    }
}

fn spawn_row(
    commands: &mut Commands,
    making: &mut Making,
    laid: Laid,
    row: Vec<Placed>,
    at_once: bool,
) {
    let lengths: Vec<(f32, bool)> = laid.drawn.iter().map(|d| (d.long, d.apart)).collect();
    let (scale, long, places) = lay(&lengths, &laid.room);
    let node = commands
        .spawn((
            Name::new("The action buttons"),
            OfInterface,
            Row {
                long,
                deep: SIDE * scale,
            },
            rests(long, &laid.room, 1.0),
            Visibility::default(),
            ChildOf(laid.parent),
        ))
        .id();
    for (i, ((placed, drawn), x)) in row.into_iter().zip(&laid.drawn).zip(places).enumerate() {
        let live = placed.slot.press != Press::Nothing;
        let height = match (at_once, live) {
            (false, _) => UNDER,
            (_, true) => RESTS,
            _ => SUNK,
        };
        let motion = Motion {
            height,
            waits: if at_once { 0.0 } else { i as f32 * AFTER },
            down: 0.0,
        };
        let button = commands
            .spawn((
                Name::new(format!("Button {}", placed.slot.label)),
                Transform::from_xyz(x, height * scale, 0.0).with_scale(Vec3::splat(scale)),
                Visibility::default(),
                Outline::area(outline(drawn.long), BLOCK),
                Pickable::default(),
                motion,
                ChildOf(node),
            ))
            .observe(on_over)
            .observe(on_out)
            .observe(on_click)
            .id();
        make_button(commands, making, button, drawn, laid.paint);
        commands.entity(button).insert(SlabButton {
            slot: placed.slot,
            over: HashSet::new(),
        });
    }
    commands.entity(node).insert(laid);
}

/// Everything of one button.
fn make_button(
    commands: &mut Commands,
    making: &mut Making,
    button: Entity,
    drawn: &Drawn,
    paint: Color,
) {
    let Making {
        models,
        made,
        meshes,
        materials,
        server,
        pictures,
    } = making;
    let Some(models) = models.as_deref() else {
        return;
    };
    let Some([body, trim, hit]) = made.block(drawn.long, models, meshes) else {
        return;
    };
    commands.entity(button).insert((
        Mesh3d(body),
        MeshMaterial3d(made.stone(materials)),
        SimplifiedMesh(hit),
    ));
    let part = |name: &str, at: Vec3| {
        (
            Name::new(name.to_string()),
            Transform::from_translation(at),
            Pickable::IGNORE,
            ChildOf(button),
        )
    };
    commands.spawn((
        part("Its band", Vec3::ZERO),
        Mesh3d(trim),
        PartOf(button, Part::Band(paint)),
    ));
    let inside = drawn.long / 2.0 - (SIDE / 2.0 - FIELD);
    let mut from = -inside;
    // The picture, in the middle; or beside the words, at their left.
    if let Some(file) = drawn.picture.as_ref().or(drawn.mark.as_ref()) {
        let x = if drawn.picture.is_some() {
            0.0
        } else {
            from += 2.0 * FIELD + 0.002;
            -inside + FIELD
        };
        commands.spawn((
            part("Its picture", Vec3::new(x, FLOOR + 0.0001, 0.0)),
            Picture(pictures.get(server.as_deref(), file)),
            PartOf(button, Part::Field(file.clone())),
        ));
    }
    let stud = made
        .stud
        .get_or_insert_with(|| meshes.add(Sphere::new(0.5).mesh().ico(3).expect("a small ball")))
        .clone();
    if drawn.picture.is_none() {
        if let Some(dot) = drawn.paint {
            commands.spawn((
                Name::new("Its color"),
                Transform::from_xyz(from + 0.0055, FLOOR, 0.0)
                    .with_scale(Vec3::new(0.0065, 0.003, 0.0065)),
                Mesh3d(stud.clone()),
                PartOf(button, Part::Band(dot)),
                Pickable::IGNORE,
                ChildOf(button),
            ));
            from += 0.009;
        }
        let wide = inside - from;
        let written = |ink| {
            let room = [wide, (4.0 * WORDS).min(2.0 * FIELD)];
            Inscription::new("", &lines(&drawn.label), room, (wide * PIXELS) as u32, ink)
        };
        let mesh = made.lying(wide, (4.0 * WORDS).min(2.0 * FIELD), meshes);
        commands.spawn((
            part(
                "Its words",
                Vec3::new((from + inside) / 2.0, FLOOR + 0.0004, 0.0),
            ),
            Mesh3d(mesh),
            PartOf(
                button,
                Part::Words(Box::new([written(BONE), written(FAINT_INK)])),
            ),
            NotShadowCaster,
        ));
    }
    if let Some(cost) = drawn.cost {
        let at = Vec3::new(
            drawn.long / 2.0 - 0.0045,
            BAND - 0.0012,
            0.0045 - SIDE / 2.0,
        );
        commands.spawn((
            part("What it costs", at),
            Mesh3d(models.coin.clone()),
            MeshMaterial3d(made.gold(materials)),
        ));
        // Four times as tall as its figures, as words are written (`inscriptions::fit`).
        let side = 0.034;
        let figures = Inscription::new("", &cost.to_string(), [side, side], 256, COIN_INK);
        let mesh = made.lying(side, side, meshes);
        commands.spawn((
            part("What it costs, in figures", at + Vec3::Y * 0.0019),
            Mesh3d(mesh),
            Figures(figures),
            NotShadowCaster,
        ));
    }
    if let Some(pips) = drawn.pips {
        let of = [
            (pips.out, crate::panel_art::made_light_color(paint), true),
            (pips.lost, Color::srgb(0.85, 0.12, 0.08), true),
            (pips.left, Color::BLACK, false),
        ];
        let all: Vec<(Color, bool)> = of
            .into_iter()
            .flat_map(|(n, paint, lit)| std::iter::repeat_n((paint, lit), n.min(12) as usize))
            .collect();
        let step = 0.0036_f32.min((drawn.long - 0.012) / all.len().max(1) as f32);
        for (k, (paint, lit)) in all.iter().enumerate() {
            let x = (k as f32 - (all.len() as f32 - 1.0) / 2.0) * step;
            commands.spawn((
                Name::new("One of its pieces"),
                Transform::from_xyz(x, BLOCK, SIDE / 2.0 - 0.0021)
                    .with_scale(Vec3::new(1.0, 0.7, 1.0) * step * 0.78),
                Mesh3d(stud.clone()),
                MeshMaterial3d(made.paint(*paint, *lit, materials)),
                Pickable::IGNORE,
                ChildOf(button),
            ));
        }
    }
}

/// A picture on its way to a button's field.
#[derive(Component, Debug, Clone)]
struct Picture(Handle<Image>);

/// Figures on their way to a coin.
#[derive(Component, Debug, Clone)]
struct Figures(Inscription);

/// Makes the raised field of each picture once it has been read, once for each picture.
fn carve(
    mut commands: Commands,
    waiting: Query<(Entity, &Picture, &PartOf), Without<Mesh3d>>,
    mut made: ResMut<Made>,
    mut meshes: ResMut<Assets<Mesh>>,
    images: Option<ResMut<Assets<Image>>>,
) {
    let Some(mut images) = images else {
        return;
    };
    for (entity, picture, PartOf(_, part)) in &waiting {
        let Part::Field(file) = part else {
            continue;
        };
        if !made.fields.contains_key(file) {
            let Some(raised) = images.get(&picture.0).and_then(|image| {
                let size = image.texture_descriptor.size;
                let rgba = pixels(image)?;
                Some((rgba, size.width, size.height))
            }) else {
                continue;
            };
            let (rgba, across, high) = raised;
            let heights = relief(&rgba, across as usize, high as usize);
            let mesh = field(&heights, across as usize, high as usize, FIELD, RAISE);
            let painted = painted(over(&rgba, GROUND), across, high);
            made.fields
                .insert(file.clone(), (meshes.add(mesh), images.add(painted)));
        }
        commands
            .entity(entity)
            .insert(Mesh3d(made.fields[file].0.clone()));
    }
}

/// The pixels of an image of eight bits a color, its first level alone; none of any other.
fn pixels(image: &Image) -> Option<Vec<u8>> {
    let d = &image.texture_descriptor;
    let whole = d.size.width as usize * d.size.height as usize * 4;
    matches!(
        d.format,
        TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm
    )
    .then(|| image.data.as_ref()?.get(..whole).map(<[u8]>::to_vec))
    .flatten()
}

/// The field's picture, with every smaller one of it, so that it is still when seen from far off.
fn painted(rgba: Vec<u8>, across: u32, high: u32) -> Image {
    let (data, levels) = crate::textures::mip_chain(&rgba, across, high, true);
    let mut image = Image::new_uninit(
        Extent3d {
            width: across,
            height: high,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..default()
    });
    image
}

/// What a part of a button is looked up by, as its button changes.
type Dressed<'a> = (
    Entity,
    &'a PartOf,
    Option<&'a MeshMaterial3d<StandardMaterial>>,
    Option<&'a MeshMaterial3d<WordsMaterial>>,
);

/// Gives each part the material of what its button is now: one that may be pressed, or not.
#[allow(clippy::too_many_arguments)]
fn dress(
    mut commands: Commands,
    buttons: Query<&SlabButton>,
    parts: Query<Dressed, With<Mesh3d>>,
    figures: Query<(Entity, &Figures), Without<MeshMaterial3d<WordsMaterial>>>,
    mut made: ResMut<Made>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    words: Option<ResMut<Assets<WordsMaterial>>>,
    images: Option<ResMut<Assets<Image>>>,
    mut inscriptions: ResMut<Inscriptions>,
) {
    let mut writing = words.zip(images);
    for (entity, PartOf(of, part), wears, written) in &parts {
        let Ok(button) = buttons.get(*of) else {
            continue;
        };
        let live = button.live();
        let material = match part {
            Part::Band(paint) => made.paint(*paint, live, &mut materials),
            Part::Field(file) => match made.picture(file, live, &mut materials) {
                Some(material) => material,
                None => continue,
            },
            Part::Words(two) => {
                if let Some((words, images)) = writing.as_mut() {
                    let ink = inscriptions.material(&two[usize::from(!live)], images, words);
                    if written.is_none_or(|w| w.0 != ink) {
                        commands.entity(entity).insert(MeshMaterial3d(ink));
                    }
                }
                continue;
            }
        };
        if wears.is_none_or(|w| w.0 != material) {
            commands.entity(entity).insert(MeshMaterial3d(material));
        }
    }
    for (entity, Figures(said)) in &figures {
        if let Some((words, images)) = writing.as_mut() {
            let ink = inscriptions.material(said, images, words);
            commands.entity(entity).insert(MeshMaterial3d(ink));
        }
    }
}

/// Which button is pointed at, where its action goes on the board, and which are lit.
fn point(
    mut commands: Commands,
    buttons: Query<(Entity, &SlabButton, Has<Lit>)>,
    mut pointed: ResMut<Pointed>,
    mut elsewhere: ResMut<PointedElsewhere>,
) {
    // The one that was, while a pointer is still on it: of two hands, the first to point.
    let on = |e: Entity| buttons.get(e).is_ok_and(|(_, b, _)| !b.over.is_empty());
    let now = pointed.0.filter(|e| on(*e)).or_else(|| {
        buttons
            .iter()
            .find(|(_, b, _)| !b.over.is_empty())
            .map(|(e, ..)| e)
    });
    if pointed.0 != now {
        pointed.0 = now;
    }
    let aims = now
        .and_then(|e| buttons.get(e).ok())
        .filter(|(_, b, _)| b.live())
        .map(|(_, b, _)| b.slot.aims.clone());
    if elsewhere.0 != aims {
        elsewhere.0 = aims;
    }
    for (entity, button, lit) in &buttons {
        let wanted = button.live() && (button.slot.on || !button.over.is_empty());
        match (wanted, lit) {
            (true, false) => {
                commands.entity(entity).insert(Lit);
            }
            (false, true) => {
                commands.entity(entity).remove::<Lit>();
            }
            _ => {}
        }
    }
}

/// Says of each button whether a hand's grip takes a piece out of it: that of a choice with a new piece to put on
/// the board, and the one lit once that is chosen.
fn bring(
    mut commands: Commands,
    (watch, appearances): (Option<Res<WatchStatus>>, Option<Res<Appearances>>),
    buttons: Query<(Entity, Ref<SlabButton>, Option<&Brings>)>,
) {
    let Some(watch) = watch else { return };
    let icons = (watch.table.as_ref().zip(appearances.as_ref()))
        .and_then(|(table, looks)| looks.for_game(&table.info.id)?.action_panel.as_ref())
        .map_or(&[][..], |panel| &panel.icons);
    for (entity, button, was) in &buttons {
        if !watch.is_changed() && !button.is_changed() {
            continue;
        }
        let turn = watch.turn.as_ref();
        let choice = turn.and_then(|turn| match &button.slot.press {
            Press::Make(choice) => Some(choice),
            Press::Nothing if button.slot.on => turn.in_hand_choice(),
            _ => None,
        });
        let brings = turn.zip(choice).filter(|(turn, choice)| {
            let named = icons.iter().find_map(|i| i.pieces.get(&choice.value));
            turn.brings(choice, named.map(String::as_str)).is_some()
        });
        match brings.map(|(_, choice)| Brings(choice.clone())) {
            Some(brings) if was != Some(&brings) => {
                commands.entity(entity).insert(brings);
            }
            None if was.is_some() => {
                commands.entity(entity).remove::<Brings>();
            }
            _ => {}
        }
    }
}

/// What the seats have on the margin the row lies on is put away while it does.
fn make_way(laid: Query<&Laid>, mut emblems: Query<(&Transform, &mut Visibility), With<Emblem>>) {
    let begins = laid.iter().next().map(|l| l.room.begins);
    for (at, mut shown) in &mut emblems {
        let wanted = match begins {
            Some(begins) if at.translation.z > begins => Visibility::Hidden,
            _ => Visibility::Inherited,
        };
        if *shown != wanted {
            *shown = wanted;
        }
    }
}

/// Moves each button towards where it is to stand.
fn step(time: Res<Time>, mut buttons: Query<(&SlabButton, &mut Motion, &mut Transform)>) {
    let passed = time.delta_secs();
    for (button, mut motion, mut at) in &mut buttons {
        let next = moved(
            *motion,
            button.live(),
            !button.over.is_empty() || button.slot.on,
            passed,
        );
        if *motion != next {
            *motion = next;
            at.translation.y = next.height * at.scale.y;
        }
    }
}

/// A button's motion `passed` seconds on.
pub(crate) fn moved(was: Motion, live: bool, up: bool, passed: f32) -> Motion {
    if was.waits > 0.0 {
        return Motion {
            waits: (was.waits - passed).max(0.0),
            ..was
        };
    }
    let to = match (was.down > 0.0, live, up) {
        (true, ..) => PRESSED,
        (_, false, _) => SUNK,
        (_, _, true) => RAISED,
        _ => RESTS,
    };
    let near = to + (was.height - to) * (-QUICK * passed).exp();
    Motion {
        height: if (near - to).abs() < 1e-5 { to } else { near },
        down: (was.down - passed).max(0.0),
        ..was
    }
}

/// The last a hand felt, so that the same button laid again under a beam is not felt twice.
#[derive(Resource, Debug, Default, Clone, PartialEq)]
struct Felt(Option<(PointerId, Key)>);

fn on_over(
    over: On<PointerOver>,
    mut buttons: Query<&mut SlabButton>,
    mut felt: ResMut<Felt>,
    mut pulses: MessageWriter<Pulse>,
    mut cues: MessageWriter<Cue>,
) {
    let Ok(mut button) = buttons.get_mut(over.entity) else {
        return;
    };
    let pointer = over.pointer.id;
    button.over.insert(pointer);
    let this = Some((pointer, button.slot.key.clone()));
    if button.live() && felt.0 != this {
        let (strength, seconds) = FELT;
        pulses.write(Pulse {
            pointer,
            strength,
            seconds,
        });
        cues.write(Cue::Point);
    }
    felt.0 = this;
}

fn on_out(out: On<PointerOut>, mut buttons: Query<&mut SlabButton>, mut felt: ResMut<Felt>) {
    if let Ok(mut button) = buttons.get_mut(out.entity) {
        button.over.remove(&out.pointer.id);
        felt.0 = None;
    }
}

fn on_click(
    mut click: On<PointerClick>,
    mut buttons: Query<(&SlabButton, &mut Motion)>,
    net: Option<Res<Net>>,
    mut watching: ResMut<WatchStatus>,
    mut opened: ResMut<Opened>,
    mut pulses: MessageWriter<Pulse>,
    mut cues: MessageWriter<Cue>,
) {
    if click.button != PointerButton::Primary {
        return;
    }
    let Ok((button, mut motion)) = buttons.get_mut(click.entity) else {
        return;
    };
    click.propagate(false);
    if !button.live() {
        return;
    }
    motion.down = DOWN;
    let (strength, seconds) = FELT_PRESSED;
    pulses.write(Pulse {
        pointer: click.pointer.id,
        strength,
        seconds,
    });
    if let Some(net) = net {
        action_panel::press(
            &button.slot.press,
            &net,
            &mut watching,
            &mut opened,
            &mut cues,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action_panel::{Showing, Shown};
    use crate::map_zoom::Beside;
    use crate::net::Request;
    use crate::net::api::Gesture;
    use bevy::camera::NormalizedRenderTarget;
    use bevy::picking::backend::HitData;
    use bevy::picking::events::Pointer;
    use bevy::picking::pointer::Location;
    use std::sync::mpsc::Receiver;
    use std::time::Duration;

    fn rect(x: f32, z: f32) -> Vec<Vec2> {
        [(x, z), (-x, z), (-x, -z), (x, -z)]
            .map(|(x, z)| Vec2::new(x, z))
            .to_vec()
    }

    fn slot(key: Key, label: &str, press: Press) -> Slot {
        Slot {
            key,
            picture: None,
            portrait: false,
            label: label.into(),
            hint: String::new(),
            press,
            on: false,
            aims: Default::default(),
            piece: None,
            cost: None,
            note: String::new(),
            paint: None,
            pips: None,
            order: Vec::new(),
        }
    }

    fn act(value: &str) -> Press {
        Press::Make(Gesture {
            kind: "action".into(),
            value: value.into(),
        })
    }

    /// The button of a choice that puts a new piece on the board brings it to a hand, and so does the one lit once
    /// it is chosen; none that moves a piece, builds what the look has no piece for, or opens a row of choices.
    #[test]
    fn a_button_brings_what_its_choice_puts_on_the_board() {
        use crate::net::api::{LegalSelection, Selections};
        use crate::play::Turn;
        let option = |choice: &str, piece: Option<&str>, from: Option<&str>| LegalSelection {
            notation: choice.into(),
            action: choice.into(),
            piece: piece.map(String::from),
            from: from.map(String::from),
            to: Some("a2".into()),
            gestures: vec![
                Gesture {
                    kind: "action".into(),
                    value: choice.into(),
                },
                Gesture::pos("a2"),
            ],
            ..Default::default()
        };
        let mut turn = Turn::new(1);
        turn.answered(Selections {
            seat: 1,
            ply: 4,
            made: vec![],
            options: vec![
                option("hail-imp", Some("imp"), None),
                option("raise", None, None),
                option("push", Some("imp"), Some("a1")),
            ],
            complete: false,
            may_end: false,
            state: None,
        });
        let mut app = App::new();
        app.init_resource::<WatchStatus>();
        app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
        app.add_systems(Update, bring);
        let mut call = slot(Key::Icon(4), "Call", Press::Open(4));
        call.on = true;
        let spawned = [
            slot(Key::Choice("hail-imp".into()), "Imp", act("hail-imp")),
            slot(Key::Icon(1), "Raise", act("raise")),
            slot(Key::Icon(2), "Push", act("push")),
            call,
        ]
        .map(|slot| app.world_mut().spawn(SlabButton::for_test(slot)).id());
        app.update();
        let hail = Gesture {
            kind: "action".into(),
            value: "hail-imp".into(),
        };
        let brings = |app: &App| spawned.map(|e| app.world().get::<Brings>(e).map(|b| b.0.clone()));
        assert_eq!(brings(&app), [Some(hail.clone()), None, None, None]);
        // Chosen by a click, the choice is its lit icon's.
        let turn = &mut app.world_mut().resource_mut::<WatchStatus>().turn;
        turn.as_mut().unwrap().gesture(&hail);
        for (entity, on) in [(spawned[0], false), (spawned[3], true)] {
            let mut button = app.world_mut().get_mut::<SlabButton>(entity).unwrap();
            (button.slot.press, button.slot.on) = (Press::Nothing, on);
        }
        app.update();
        assert_eq!(brings(&app), [None, None, None, Some(hail)]);
        // With no name for what a choice stands for but the look's.
        let mut raises = Turn::new(1);
        let raise = |to: &str| LegalSelection {
            to: Some(to.into()),
            gestures: vec![
                option("raise", None, None).gestures[0].clone(),
                Gesture::pos(to),
            ],
            ..option("raise", None, None)
        };
        raises.answered(Selections {
            seat: 1,
            ply: 4,
            made: vec![],
            options: vec![
                raise("a2"),
                raise("a3"),
                option("hail-imp", Some("imp"), None),
            ],
            complete: false,
            may_end: false,
            state: None,
        });
        let choice = raise("a2").gestures[0].clone();
        assert_eq!(raises.brings(&choice, None), None);
        assert_eq!(
            raises.brings(&choice, Some("tower")).as_deref(),
            Some("tower")
        );
    }

    fn showing(slots: Vec<Slot>, row: Vec<Slot>) -> Showing {
        Showing {
            shown: Shown { slots, row },
            paint: Color::srgb(0.2, 0.7, 0.3),
            bar: None,
            marks: Default::default(),
            playing: true,
            seal: ("Submit".into(), String::new()),
            end: None,
        }
    }

    fn actions() -> Vec<Slot> {
        let mut back = slot(Key::Back, "Back", Press::Nothing);
        back.picture = Some("back.png".into());
        let mut call = slot(Key::Icon(4), "Call", Press::Open(4));
        call.aims.insert("den".into());
        vec![slot(Key::Icon(1), "Build", act("build")), call, back]
    }

    #[test]
    fn the_row_has_the_margin_on_the_player_s_side_that_a_track_leaves_free() {
        let (playing, slab) = (rect(0.5, 0.3), rect(0.56, 0.36));
        let all = room(&playing, &slab, &[]).unwrap();
        assert!((all.deep - 0.06).abs() < 1e-6);
        assert_eq!(all.begins, 0.3);
        assert!(all.from > -0.5 && all.to < 0.5 && (all.from + all.to).abs() < 1e-6);
        // Spaces at its right end shorten it there; those of the other sides do nothing.
        let holes = [
            (Vec2::new(0.4, 0.33), 0.02),
            (Vec2::new(0.45, 0.33), 0.02),
            (Vec2::new(0.0, -0.33), 0.02),
        ];
        let some = room(&playing, &slab, &holes).unwrap();
        assert_eq!(some.from, all.from);
        assert!((some.to - (0.4 - 0.02 - CLEAR)).abs() < 1e-6);
        // The longer of the two sides of one in the middle.
        let middle = room(&playing, &slab, &[(Vec2::new(-0.1, 0.33), 0.02)]).unwrap();
        assert!(middle.from > -0.1 && middle.to == all.to);
        // No board, and one with next to no margin.
        assert_eq!(room(&[], &[], &[]), None);
        assert_eq!(room(&playing, &rect(0.51, 0.31), &[]), None);
    }

    #[test]
    fn an_icon_s_choices_take_the_row_s_place_after_a_way_back() {
        let plain = showing(actions(), vec![]);
        let keys = |row: &[Placed]| row.iter().map(|p| p.slot.key.clone()).collect::<Vec<_>>();
        let shown = row(&plain, None);
        assert_eq!(
            keys(&shown),
            [Key::Icon(1), Key::Icon(4), Key::Back, Key::Submit]
        );
        assert_eq!(
            shown.iter().map(|p| p.apart).collect::<Vec<_>>(),
            [false, false, true, false]
        );
        let imp = slot(Key::Choice("imp".into()), "Imp", act("imp"));
        let open = row(&showing(actions(), vec![imp]), Some(4));
        assert_eq!(keys(&open), [Key::Back, Key::Choice("imp".into())]);
        // It puts the choices away, whatever may be taken back, in the look's own picture for it.
        assert_eq!(open[0].slot.press, Press::Open(4));
        assert_eq!(open[0].slot.picture.as_deref(), Some("back.png"));
        // One opened that has no choices of its own (its positions are lit) leaves the icons there.
        assert_eq!(keys(&row(&plain, Some(4))), keys(&shown));
    }

    #[test]
    fn a_row_is_laid_in_the_middle_as_large_as_it_fits() {
        let room = Room {
            from: -0.5,
            to: 0.3,
            deep: 0.06,
            begins: 0.3,
        };
        let few = [(SIDE, false), (SIDE, false), (SIDE, true)];
        let (scale, long, xs) = lay(&few, &room);
        assert!((scale - (0.06 * ACROSS / SIDE).min(LARGEST)).abs() < 1e-6);
        assert!(((xs[1] - xs[0]) - (SIDE + GAP) * scale).abs() < 1e-6);
        assert!(((xs[2] - xs[1]) - (SIDE + APART) * scale).abs() < 1e-6);
        assert!((xs[0] + xs[2]).abs() < 1e-6, "about its own middle");
        assert!((xs[2] - xs[0] + SIDE * scale - long).abs() < 1e-6);
        let at = rests(long, &room, 1.0);
        assert_eq!(at.scale, Vec3::ONE);
        assert!(at.translation.x == 0.0, "and the table's");
        assert!((at.translation.z - 0.33).abs() < 1e-6, "and the margin's");
        // More than fit there are moved over, then smaller, and never out of the room.
        for many in [13, 40] {
            let (scale, long, xs) = lay(&vec![(SIDE, false); many], &room);
            let half = SIDE * scale / 2.0;
            let x = rests(long, &room, 1.0).translation.x;
            assert!(x + xs[0] - half >= room.from - 1e-5, "{many}");
            assert!(x + xs[many - 1] + half <= room.to + 1e-5, "{many}");
        }
        assert_eq!(lay(&[], &room).2, Vec::<f32>::new());
    }

    /// The player's own metres are the board's times the table's size (`table_size::measured`).
    #[test]
    fn a_row_is_as_large_and_as_near_to_the_player_on_a_larger_table() {
        let room = Room {
            from: -0.5,
            to: 0.5,
            deep: 0.06,
            begins: 0.3,
        };
        let (_, long, _) = lay(&[(SIDE, false); 6], &room);
        let edge = room.begins + room.deep;
        for size in [1.0, 1.4, 2.5] {
            let at = rests(long, &room, size);
            assert!((at.scale * size - Vec3::ONE).length() < 1e-6, "{size}");
            assert_eq!(at.translation.x, 0.0);
            // On the slab, and as far in from its edge.
            assert_eq!(at.translation.y, BOARD_HEIGHT);
            assert!(((edge - at.translation.z) * size - 0.03).abs() < 1e-6);
        }
        // Beside a track's spaces, it is moved over no further than it has to be.
        let beside = Room { from: 0.1, ..room };
        for size in [1.0, 2.0] {
            let x = rests(long, &beside, size).translation.x;
            assert!((x - long / size / 2.0 - 0.1).abs() < 1e-6, "{size}");
        }
    }

    #[test]
    fn a_picture_is_raised_where_it_is_painted_and_flush_at_its_edge() {
        // A light square with a dark half, in the middle of nothing.
        let (n, mut rgba) = (32, vec![0u8; 32 * 32 * 4]);
        for y in 4..28 {
            for x in 4..28 {
                let v = if x < 16 { 230 } else { 20 };
                rgba[(y * n + x) * 4..][..4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        let heights = relief(&rgba, n, n);
        let at = |x: usize, y: usize| heights[y * n + x];
        assert!(heights.iter().all(|h| (0.0..=1.0).contains(h)));
        assert_eq!(at(1, 1), 0.0);
        assert!(at(4, 16) < at(6, 16), "it rises from its outline");
        assert!(at(8, 16) > at(23, 16), "what is dark lies lower");
        // As high at one side as at the other, whichever way it is swept.
        let round = relief(&[255; 32 * 32 * 4], n, n);
        for i in 1..31 {
            assert!((round[16 * n + i] - round[16 * n + 31 - i]).abs() < 1e-6);
            assert!((round[i * n + 16] - round[(31 - i) * n + 16]).abs() < 1e-6);
        }
        assert_eq!(round[16 * n], 0.0, "flush with the field at the edge");
        // The field made of it lies between its floor and as high as it is raised.
        let mesh = field(&heights, n, n, FIELD, RAISE);
        let Some(VertexAttributeValues::Float32x3(points)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("a field with no corners")
        };
        let top = points.iter().map(|p| p[1]).fold(0.0, f32::max);
        assert!(top > RAISE * 0.8 && top <= RAISE);
        assert!(points.iter().all(|p| p[0].abs() <= FIELD + 1e-6));
    }

    #[test]
    fn a_picture_is_laid_over_the_field_s_dark() {
        let rgba = [200, 100, 50, 255, 200, 100, 50, 0, 200, 100, 50, 128];
        let laid = over(&rgba, [20, 20, 20]);
        assert_eq!(laid[..8], [200, 100, 50, 255, 20, 20, 20, 255]);
        assert_eq!(laid[8..], [110, 60, 35, 255]);
    }

    #[test]
    fn words_make_a_button_longer_and_its_corners_stay() {
        assert_eq!(lines("End Turn"), "End\nTurn");
        assert_eq!(lines("Go on"), "Go on");
        assert_eq!(lines("Unbroken"), "Unbroken");
        assert_eq!(lines("Take one of them"), "Take one\nof them");
        let mut pictured = slot(Key::Icon(0), "A very long name for it", act("a"));
        assert!(length(&pictured, false) > SIDE);
        assert!(length(&pictured, true) > length(&pictured, false));
        pictured.picture = Some("a.png".into());
        assert_eq!(length(&pictured, false), SIDE);
        let short = length(&slot(Key::Submit, "Go", act("a")), false);
        assert!((short - SIDE).abs() < 1e-6);
        let box_ = Cuboid::new(SIDE, BLOCK, SIDE).mesh().build();
        let long = longer(&box_, 0.03);
        let reach = |m: &Mesh| match m.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(VertexAttributeValues::Float32x3(p)) => {
                p.iter().fold(Vec3::ZERO, |a, p| a.max(Vec3::from(*p)))
            }
            _ => Vec3::ZERO,
        };
        let (was, is) = (reach(&box_), reach(&long));
        assert!((is.x - was.x - 0.015).abs() < 1e-6 && is.yz() == was.yz());
        assert_eq!(outline(SIDE + 0.03).len(), 8);
    }

    #[test]
    fn a_button_rises_under_the_beam_and_sinks_as_it_is_pressed() {
        let settle = |mut m: Motion, live, up| {
            for _ in 0..200 {
                m = moved(m, live, up, 0.01);
            }
            m.height
        };
        let new = Motion {
            height: UNDER,
            waits: 0.05,
            down: 0.0,
        };
        assert_eq!(moved(new, true, false, 0.03).height, UNDER, "its turn");
        assert_eq!(settle(new, true, false), RESTS);
        assert_eq!(settle(new, true, true), RAISED);
        assert_eq!(settle(new, false, true), SUNK);
        let pressed = Motion {
            height: RAISED,
            waits: 0.0,
            down: DOWN,
        };
        assert!(moved(pressed, true, true, 0.05).height < RESTS);
        assert_eq!(settle(pressed, true, true), RAISED, "and comes up again");
    }

    /// A board with a margin all round, an emblem on each long side of it, and a turn to play.
    fn app() -> (App, Receiver<Request>) {
        let (net, requests) = Net::for_test();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(20),
            ))
            .insert_resource(net)
            .init_resource::<WatchStatus>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<WordsMaterial>>();
        add_systems(&mut app);
        let world = app.world_mut();
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let [body, trim, coin] =
            [SIDE, SIDE, 0.014].map(|side| meshes.add(Cuboid::new(side, BLOCK, side)));
        world.insert_resource(Models { body, trim, coin });
        world.insert_resource(BoardEdge(rect(0.5, 0.3)));
        world.insert_resource(BoardOutline(rect(0.56, 0.36)));
        world.insert_resource(Now(Some(showing(actions(), vec![]))));
        let root = world
            .spawn((BoardRoot::default(), Transform::default()))
            .id();
        let beside = world
            .spawn((Beside, Transform::default(), ChildOf(root)))
            .id();
        for z in [0.33, -0.33] {
            world.spawn((
                Emblem {
                    seat: 1,
                    paint: Color::WHITE,
                    radius: 0.02,
                    top: 0.0,
                },
                Transform::from_xyz(0.0, 0.0, z),
                Visibility::default(),
                ChildOf(beside),
            ));
        }
        world.resource_mut::<InHeadset>().0 = true;
        app.update();
        (app, requests)
    }

    /// The buttons by their labels, from the left.
    fn buttons(app: &mut App) -> Vec<(String, Entity)> {
        let mut all: Vec<_> = app
            .world_mut()
            .query::<(Entity, &SlabButton, &Transform)>()
            .iter(app.world())
            .map(|(e, b, at)| (at.translation.x, b.slot.label.clone(), e))
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all.into_iter().map(|(_, label, e)| (label, e)).collect()
    }

    fn labels(app: &mut App) -> Vec<String> {
        buttons(app).into_iter().map(|(label, _)| label).collect()
    }

    fn find(app: &mut App, label: &str) -> Entity {
        let all = buttons(app);
        all.iter().find(|(l, _)| l == label).unwrap().1
    }

    /// The emblems hidden, by the side they are on: the player's, the other.
    fn hidden(app: &mut App) -> [bool; 2] {
        let mut hidden = [false; 2];
        for (at, shown) in app
            .world_mut()
            .query_filtered::<(&Transform, &Visibility), With<Emblem>>()
            .iter(app.world())
        {
            hidden[usize::from(at.translation.z < 0.0)] = *shown == Visibility::Hidden;
        }
        hidden
    }

    fn hand() -> Pointer {
        let location = Location {
            target: NormalizedRenderTarget::None {
                width: 1,
                height: 1,
            },
            position: Vec2::ZERO,
        };
        Pointer::new(PointerId::Mouse, location)
    }

    fn point_at(app: &mut App, entity: Entity) {
        let hit = HitData::new(entity, 0.0, None, None);
        app.world_mut().trigger(PointerOver {
            entity,
            pointer: hand(),
            hit,
        });
        app.update();
    }

    fn out(app: &mut App, entity: Entity) {
        let hit = HitData::new(entity, 0.0, None, None);
        app.world_mut().trigger(PointerOut {
            entity,
            pointer: hand(),
            hit,
        });
        app.update();
    }

    fn click(app: &mut App, entity: Entity) {
        app.world_mut().trigger(PointerClick {
            entity,
            pointer: hand(),
            button: PointerButton::Primary,
            hit: HitData::new(entity, 0.0, None, None),
            duration: Duration::ZERO,
            count: 1,
        });
        app.update();
    }

    fn pulses(app: &mut App) -> usize {
        app.world_mut()
            .resource_mut::<Messages<Pulse>>()
            .drain()
            .count()
    }

    #[test]
    fn the_buttons_and_what_the_seat_has_there_take_turns_on_the_margin() {
        let (mut app, _requests) = app();
        assert!(labels(&mut app).is_empty(), "not until they are asked for");
        assert_eq!(hidden(&mut app), [false, false]);
        app.world_mut().resource_mut::<ButtonsOnSlab>().0 = true;
        app.update();
        app.update();
        assert_eq!(labels(&mut app), ["Build", "Call", "Back", "Submit"]);
        assert_eq!(hidden(&mut app), [true, false], "the other side's stays");
        // With nothing to show there, what the seat has is there again.
        app.world_mut().resource_mut::<Now>().0 = None;
        app.update();
        app.update();
        assert!(labels(&mut app).is_empty());
        assert_eq!(hidden(&mut app), [false, false]);
        app.world_mut().resource_mut::<Now>().0 = Some(showing(actions(), vec![]));
        app.update();
        assert_eq!(labels(&mut app).len(), 4);
        app.world_mut().resource_mut::<ButtonsOnSlab>().0 = false;
        app.update();
        app.update();
        assert!(labels(&mut app).is_empty());
        assert_eq!(hidden(&mut app), [false, false]);
        // Never in the window, but for `--vr-ui`.
        app.world_mut().resource_mut::<ButtonsOnSlab>().0 = true;
        app.world_mut().resource_mut::<InHeadset>().0 = false;
        app.update();
        assert!(labels(&mut app).is_empty());
        app.world_mut().resource_mut::<Preview>().0 = true;
        app.update();
        assert_eq!(labels(&mut app).len(), 4);
    }

    #[test]
    fn the_buttons_stay_as_they_are_to_the_player_as_the_table_grows() {
        let (mut app, _requests) = app();
        app.world_mut().resource_mut::<ButtonsOnSlab>().0 = true;
        app.update();
        // Each button as the player has it: where it is from the row's middle, and how large.
        let seen = |app: &mut App, size: f32| -> Vec<(Entity, Vec3, f32)> {
            app.insert_resource(TableSize::for_test(size));
            app.update();
            app.world_mut().run_schedule(PostUpdate);
            let world = app.world_mut();
            let mut rows = world.query_filtered::<&Transform, With<Row>>();
            let row = *rows.single(world).unwrap();
            let mut buttons = world.query::<(Entity, &SlabButton, &Transform)>();
            (buttons.iter(world))
                .map(|(e, _, at)| {
                    let at = row.mul_transform(*at);
                    let from = Vec3::new(at.translation.x, 0.0, 0.0);
                    (e, from * size, at.scale.x * size)
                })
                .collect()
        };
        let own = seen(&mut app, 1.0);
        assert_eq!(own.len(), 4);
        for (was, now) in own.iter().zip(seen(&mut app, 2.0)) {
            assert_eq!(was.0, now.0, "the same button, not laid anew");
            assert!((was.1 - now.1).length() < 1e-5 && (was.2 - now.2).abs() < 1e-5);
        }
    }

    #[test]
    fn the_buttons_come_as_the_game_waits_for_the_player_and_go_as_it_waits_for_another() {
        let mut follows = Follows::default();
        assert_eq!(follows.step(1, false, 0.1), Some(false), "a game opened");
        assert_eq!(follows.step(1, false, 9.0), None);
        assert_eq!(follows.step(1, true, 0.01), Some(true), "at once");
        // The player may have changed it by hand since: it stays so.
        assert_eq!(follows.step(1, true, 60.0), None);
        // What another seat does in passing leaves them.
        assert_eq!(follows.step(1, false, LEAVES * 0.8), None);
        assert_eq!(follows.step(1, true, 0.01), None);
        assert_eq!(follows.step(1, false, LEAVES * 0.8), None);
        assert_eq!(follows.step(1, false, LEAVES * 0.3), Some(false));
        assert_eq!(follows.step(1, true, 0.01), Some(true));
        // Another game is looked at anew, whoever's impulse it is there.
        assert_eq!(follows.step(2, true, 0.01), Some(true));
        assert_eq!(follows.step(3, false, 0.01), Some(false));
    }

    #[test]
    fn a_button_under_the_beam_is_lit_and_felt_once() {
        let (mut app, _requests) = app();
        app.world_mut().resource_mut::<ButtonsOnSlab>().0 = true;
        app.update();
        let call = find(&mut app, "Call");
        point_at(&mut app, call);
        assert!(app.world().get::<Lit>(call).is_some());
        assert_eq!(pulses(&mut app), 1);
        assert_eq!(app.world().resource::<Pointed>().0, Some(call));
        let aims = app.world().resource::<PointedElsewhere>().0.clone();
        assert_eq!(aims, Some(["den".to_string()].into()), "lit on the board");
        out(&mut app, call);
        assert!(app.world().get::<Lit>(call).is_none());
        assert_eq!(app.world().resource::<Pointed>().0, None);
        assert_eq!(app.world().resource::<PointedElsewhere>().0, None);
        // One that cannot be pressed is pointed at, for whoever tells of it, and no more.
        let back = find(&mut app, "Back");
        point_at(&mut app, back);
        assert!(app.world().get::<Lit>(back).is_none());
        assert_eq!(app.world().resource::<Pointed>().0, Some(back));
        assert_eq!(pulses(&mut app), 0);
    }

    #[test]
    fn a_press_opens_an_icon_s_choices_and_back_puts_them_away() {
        let (mut app, _requests) = app();
        app.world_mut().resource_mut::<ButtonsOnSlab>().0 = true;
        app.update();
        let call = find(&mut app, "Call");
        click(&mut app, call);
        assert_eq!(app.world().resource::<Opened>().icon(), Some(4));
        assert_eq!(pulses(&mut app), 1);
        // The panel then shows them.
        let imp = slot(Key::Choice("imp".into()), "Imp", act("imp"));
        app.world_mut().resource_mut::<Now>().0 = Some(showing(actions(), vec![imp]));
        app.update();
        assert_eq!(labels(&mut app), ["Back", "Imp"]);
        let back = find(&mut app, "Back");
        click(&mut app, back);
        assert_eq!(app.world().resource::<Opened>().icon(), None);
        app.world_mut().resource_mut::<Now>().0 = Some(showing(actions(), vec![]));
        app.update();
        assert_eq!(labels(&mut app), ["Build", "Call", "Back", "Submit"]);
        // One that cannot be pressed does nothing.
        pulses(&mut app);
        let submit = find(&mut app, "Submit");
        click(&mut app, submit);
        assert_eq!(pulses(&mut app), 0);
    }

    #[test]
    fn a_button_that_only_changes_stays_where_it_is() {
        let (mut app, _requests) = app();
        app.world_mut().resource_mut::<ButtonsOnSlab>().0 = true;
        app.update();
        let build = find(&mut app, "Build");
        let mut slots = actions();
        slots[0].on = true;
        slots[1].press = Press::Nothing;
        app.world_mut().resource_mut::<Now>().0 = Some(showing(slots, vec![]));
        app.update();
        assert_eq!(find(&mut app, "Build"), build, "the same one");
        app.update();
        assert!(app.world().get::<Lit>(build).is_some(), "chosen, it is lit");
        let call = find(&mut app, "Call");
        assert!(!app.world().get::<SlabButton>(call).unwrap().live());
    }
}
