//! The HUD in a headset: a few gadgets drawn round the edge of the player's view, carried with
//! their head as a helmet's display would be, in place of panels standing still in the world. It
//! is a trial (docs/plan.md, VR, step 8): whether gadgets at the edge of the view read better than
//! panels hung beside the table.
//!
//! - **Below the middle of the view, the action tray** (`action_tray.rs`): the turn's choices of
//!   the look's `[action_tray]`, each a button with its label and as many dots as its count, in
//!   the paint of the seat being played (rings, for a choice shown as another piece than most
//!   are: no models are drawn here). The beam's trigger on one makes the choice, as a click in
//!   the window's tray does; nothing is spread meanwhile ([`action_tray::InHud`]).
//! - **Above it, the phase and the round**, as the game's view says them (`phase`, `round`; else
//!   the ply, or the move, as Bingle's page counts them).
//! - **Left and right, placeholders**: frames with a title and grey lines, which do nothing yet.
//!   They show where more could go.
//!
//! Everything is drawn of flat shapes and words (the words set into small pictures by
//! `inscriptions.rs`), unlit, over everything, on a render layer of its own ([`LAYER`]) that only
//! the headset's eyes draw. A button and a grip take the beam before whatever is nearer
//! (`ray_pointer::Target`, `ray_pointer::OnTop`): the HUD may lie behind the table, and is still
//! what the player sees there. It is hidden while a menu or something spread stands in front of
//! the player, and outside a game.
//!
//! **Shown or hidden** by a controller's button (`vr.rs`: the Steam Frame's right Y), and kept in
//! `config.toml` (`hud`). **How far out each gadget is** ([`HudReach`], in degrees from the middle
//! of the view; `hud_reach`) is set with *Adjust HUD* in *Settings*: the HUD is shown with a grip
//! beside each gadget, which the beam's trigger takes hold of and carries in towards the middle or
//! out towards the edge, and *Done* in the middle keeps it.
//!
//! `--hud` shows it in the window as well, carried with the window's camera, to look at it there
//! (its buttons take the mouse's clicks); grips and *Adjust HUD* are the headset's.
//!
//! [`direction`], [`angle`], [`dragged`], [`showing`] and [`phase_line`] have no Bevy systems in
//! them.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::RenderLayers;
use bevy::ecs::system::SystemParam;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::picking::events::{PointerClick, PointerOut, PointerOver};
use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, CompareFunction, Extent3d, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    TextureDimension, TextureFormat,
};
use bevy::shader::ShaderRef;
use serde::{Deserialize, Serialize};

use crate::action_tray::{self, InHud};
use crate::appearance::Appearances;
use crate::browser::colors;
use crate::camera::OrbitCamera;
use crate::escape_menu::EscapeMenu;
use crate::inscriptions::{Inscription, Inscriptions};
use crate::net::{Net, Request, WatchStatus};
use crate::ray_pointer::{Grip, OnTop, RayPointer, Target};
use crate::sounds::Cue;
use crate::spread::Open;
use crate::table::Table;
use crate::vr_panels::{InHeadset, VrMenu};

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/hud.wesl";

/// The render layer the HUD is drawn on: the headset's eyes draw it (`vr.rs`), and with `--hud`
/// the window's camera.
pub const LAYER: usize = 9;

/// How far from the eyes the gadgets are, in metres: at arm's length, nearer than most of the
/// table looked at, so that what is drawn over it is not much further than what it covers.
const DISTANCE: f32 = 0.7;

/// How near the middle of the view a gadget may be brought, and how far out it may go, in
/// degrees.
pub const NEAREST: f32 = 6.0;
pub const FURTHEST: f32 = 50.0;

/// The HUD's place in the world: where the eyes are, turned as the head is. Put here each frame,
/// before the world's places are worked out, by `vr.rs` from the headset (or, with `--hud`, from
/// the window's camera).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct HudHead(pub Option<Transform>);

/// Whether the HUD is shown: the controller's button turns it on and off.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct HudShown(pub bool);

impl Default for HudShown {
    fn default() -> Self {
        Self(true)
    }
}

/// Whether the HUD is being adjusted (*Adjust HUD*): shown, with its grips and *Done*.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct HudAdjust(pub bool);

/// What `config.toml` keeps (`hud`, `hud_reach`), put here by the network's plugin, which reads
/// it.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct Kept {
    pub shown: Option<bool>,
    pub reach: Option<HudReach>,
}

/// A place round the middle of the view a gadget stands in.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    Top,
    Bottom,
    Left,
    Right,
}

impl Slot {
    pub const ALL: [Slot; 4] = [Slot::Top, Slot::Bottom, Slot::Left, Slot::Right];
}

/// How far from the middle of the view each slot's gadget is, in degrees: up, down, to the left
/// and to the right.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HudReach {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
}

impl Default for HudReach {
    fn default() -> Self {
        Self {
            top: 18.0,
            bottom: 22.0,
            left: 30.0,
            right: 30.0,
        }
    }
}

impl HudReach {
    pub fn get(&self, slot: Slot) -> f32 {
        match slot {
            Slot::Top => self.top,
            Slot::Bottom => self.bottom,
            Slot::Left => self.left,
            Slot::Right => self.right,
        }
    }

    /// Sets a slot's reach, kept between [`NEAREST`] and [`FURTHEST`].
    pub fn set(&mut self, slot: Slot, degrees: f32) {
        let degrees = within(degrees);
        match slot {
            Slot::Top => self.top = degrees,
            Slot::Bottom => self.bottom = degrees,
            Slot::Left => self.left = degrees,
            Slot::Right => self.right = degrees,
        }
    }

    /// Each slot's reach kept between [`NEAREST`] and [`FURTHEST`]: what `config.toml` says may
    /// be anything.
    pub fn within(self) -> Self {
        let mut reach = self;
        for slot in Slot::ALL {
            reach.set(slot, self.get(slot));
        }
        reach
    }
}

fn within(degrees: f32) -> f32 {
    if degrees.is_finite() {
        degrees.clamp(NEAREST, FURTHEST)
    } else {
        NEAREST
    }
}

/// The way from the eyes to the middle of the gadget in `slot`, `degrees` from the middle of the
/// view, in the head's own space: ahead is −z, up +y and right +x.
pub fn direction(slot: Slot, degrees: f32) -> Vec3 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    match slot {
        Slot::Top => Vec3::new(0.0, sin, -cos),
        Slot::Bottom => Vec3::new(0.0, -sin, -cos),
        Slot::Left => Vec3::new(-sin, 0.0, -cos),
        Slot::Right => Vec3::new(sin, 0.0, -cos),
    }
}

/// How far out towards `slot` the way `towards` (in the head's space) is, in degrees from the
/// middle of the view, along that slot's line alone: [`direction`]'s inverse.
pub fn angle(slot: Slot, towards: Vec3) -> f32 {
    let ahead = -towards.z;
    match slot {
        Slot::Top => towards.y.atan2(ahead),
        Slot::Bottom => (-towards.y).atan2(ahead),
        Slot::Left => (-towards.x).atan2(ahead),
        Slot::Right => towards.x.atan2(ahead),
    }
    .to_degrees()
}

/// Where a slot's gadget stands, in the head's space: [`DISTANCE`] from the eyes, facing them
/// (its +z towards them), its up as near the head's up as that allows.
pub fn gadget_place(slot: Slot, degrees: f32) -> Transform {
    let way = direction(slot, degrees);
    Transform::from_translation(way * DISTANCE).looking_to(way, Vec3::Y)
}

/// How far along a ray from `origin` (`along` of length 1) it leaves the sphere of `radius`
/// about the origin, if it is inside it or meets it.
pub fn leaves_sphere(origin: Vec3, along: Vec3, radius: f32) -> Option<f32> {
    let b = origin.dot(along);
    let c = origin.length_squared() - radius * radius;
    let room = b * b - c;
    if room < 0.0 {
        return None;
    }
    let t = -b + room.sqrt();
    (t > 0.0).then_some(t)
}

/// A gadget's reach while its grip is carried by a beam: where the beam meets the sphere the
/// gadgets stand on, as far out towards `slot` as that is, less `offset` (how far out of the
/// gadget's middle the grip was taken), kept between [`NEAREST`] and [`FURTHEST`]; and how far
/// along the beam that is. `head` is the HUD's place in the world.
pub fn dragged(slot: Slot, offset: f32, head: Transform, ray: Ray3d) -> Option<(f32, f32)> {
    pointed(slot, head, ray).map(|(degrees, t)| (within(degrees - offset), t))
}

/// Where a beam meets the sphere the gadgets stand on: how far out towards `slot` that is, in
/// degrees, and how far along the beam.
fn pointed(slot: Slot, head: Transform, ray: Ray3d) -> Option<(f32, f32)> {
    let to_head = head.compute_affine().inverse();
    let origin = to_head.transform_point3(ray.origin);
    let along = to_head.transform_vector3(*ray.direction).try_normalize()?;
    let t = leaves_sphere(origin, along, DISTANCE)?;
    Some((angle(slot, origin + along * t), t))
}

/// The game's phase and round, for the gadget over the middle of the view: as the game's view
/// says them (`phase`, an identifier, in words; `round`), else, for the round, the ply where the
/// rules are written in Go, and the move otherwise, as Bingle's page counts them.
pub fn phase_line(view: &serde_json::Value, ply: u64, ruleset: bool, seats: usize) -> String {
    let phase = view
        .get("phase")
        .and_then(serde_json::Value::as_str)
        .map(words)
        .filter(|p| !p.is_empty());
    let count = match view.get("round").and_then(serde_json::Value::as_u64) {
        Some(round) if round > 0 => format!("Round {round}"),
        _ if ruleset => format!("Ply {ply}"),
        _ => format!("Move {}", ply / seats.max(1) as u64 + 1),
    };
    match phase {
        Some(phase) => format!("{phase} · {count}"),
        None => count,
    }
}

/// An identifier (`gather_power`) in words: "Gather power".
fn words(id: &str) -> String {
    let spaced = id.trim().replace(['_', '-'], " ");
    let mut chars = spaced.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// What a table says for the gadget over the middle of the view.
fn table_line(table: &Table) -> String {
    phase_line(
        &table.state.state.ext["view"],
        table.state.ply,
        table.info.engine == "ruleset",
        table.info.seats.len(),
    )
}

/// What is shown of the HUD.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Showing {
    /// Anything at all, and the placeholders left and right.
    pub any: bool,
    /// The action tray's gadget.
    pub tray: bool,
    /// The phase and round.
    pub top: bool,
    /// The grips and *Done*.
    pub grips: bool,
    /// Whether the action tray's choices are the HUD's, so that nothing is spread for them.
    pub tray_in_hud: bool,
}

/// What is shown: in a headset (or with `--hud`, `active`), while it is turned on and a game is
/// watched, or while it is adjusted; nothing while a menu or something spread stands in front of
/// the player (`covered`). The tray with choices to show (or to be placed while adjusted), the
/// phase and round in a game (or while adjusted).
pub fn showing(
    active: bool,
    shown: bool,
    adjusting: bool,
    watching: bool,
    covered: bool,
    choices: bool,
) -> Showing {
    let any = active && !covered && (adjusting || (shown && watching));
    Showing {
        any,
        tray: any && (choices || adjusting),
        top: any && (watching || adjusting),
        grips: any && adjusting,
        tray_in_hud: active && (shown || adjusting),
    }
}

/// Sends what is kept of the HUD to `config.toml`.
pub fn remember(net: &Net, shown: HudShown, reach: HudReach) {
    net.send(Request::RememberHud {
        shown: shown.0,
        reach,
    });
}

/// Turns the HUD on or off, and keeps it so (the controller's button, `vr.rs`).
#[cfg_attr(not(feature = "vr"), allow(dead_code))]
pub fn toggle(shown: &mut HudShown, reach: HudReach, net: Option<&Net>) {
    shown.0 = !shown.0;
    if let Some(net) = net {
        remember(net, *shown, reach);
    }
}

/// The systems that put the HUD where the head is, before the world's places are worked out.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct HudSystems;

pub struct VrHudPlugin {
    /// `--hud`: shown in the window too, carried with its camera.
    pub preview: bool,
}

/// Whether the HUD is shown in the window (`--hud`).
#[derive(Resource, Debug, Clone, Copy)]
struct Preview;

impl Plugin for VrHudPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("vr_hud/hud.wesl").as_slice(),
            );
        if self.preview {
            app.insert_resource(Preview).add_systems(
                PostUpdate,
                follow_window_camera
                    .before(HudSystems)
                    .before(TransformSystems::Propagate),
            );
        }
        app.add_plugins(MaterialPlugin::<HudMaterial>::default());
        add_hud(app);
    }
}

/// The HUD's resources and systems, without what draws it (which a test's app has not).
fn add_hud(app: &mut App) {
    app.init_resource::<HudHead>()
        .init_resource::<HudShown>()
        .init_resource::<HudAdjust>()
        .init_resource::<HudReach>()
        .init_resource::<InHud>()
        .init_resource::<action_tray::Shown>()
        .init_resource::<Inscriptions>()
        .init_resource::<WatchStatus>()
        .init_resource::<Open>()
        .add_message::<Cue>()
        .add_systems(Startup, (take_kept, spawn).chain())
        .add_systems(
            Update,
            (
                show,
                (tray, top_line),
                (shape, set_words, bars, dots, rings, paint_dots),
                (drag, light_grips).chain(),
            )
                .chain(),
        )
        .configure_sets(PostUpdate, HudSystems.before(TransformSystems::Propagate))
        .add_systems(PostUpdate, place.in_set(HudSystems));
}

/// The HUD's material: a color, or a picture tinted by it; unlit, over everything.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct HudMaterial {
    /// Linear, with its alpha.
    #[uniform(0)]
    color: Vec4,
    #[texture(1)]
    #[sampler(2)]
    picture: Handle<Image>,
    /// How much later it is drawn than its place would have it ([`Tier`]).
    bias: f32,
}

/// Which of the HUD's things is drawn over which, wherever they stand: a gadget's ground first,
/// then its lines and dots, then its words. And all of them after everything else.
#[derive(Debug, Clone, Copy)]
enum Tier {
    Ground,
    Line,
    Words,
}

impl Tier {
    fn bias(self) -> f32 {
        // Far more than anything else is biased by (an inscription's 1000), and steps far more
        // than a gadget's own depth, so the order holds however the head is turned.
        10_000.0
            + match self {
                Tier::Ground => 0.0,
                Tier::Line => 1.0,
                Tier::Words => 2.0,
            }
    }
}

impl Material for HudMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn depth_bias(&self) -> f32 {
        self.bias
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        // Over everything, and hiding nothing of what is drawn after it.
        if let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.depth_compare = Some(CompareFunction::Always);
            depth.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

/// The HUD's paints, in sRGB with their alpha: its lines, a line lit (pointed at), the ground
/// under a gadget, a placeholder's grey lines, and its words.
const LINE: Color = Color::srgba(0.45, 0.88, 1.0, 0.9);
const LIT: Color = Color::srgba(1.0, 0.85, 0.4, 1.0);
const GROUND: Color = Color::srgba(0.02, 0.05, 0.08, 0.72);
const FAINT: Color = Color::srgba(0.45, 0.88, 1.0, 0.3);
const INK: Color = Color::srgb(0.92, 0.97, 1.0);

/// Sizes, in metres at [`DISTANCE`]: a line's width, a corner's radius, and the grips.
const STROKE: f32 = 0.0016;
const CORNER: f32 = 0.006;
const GRIP: f32 = 0.012;
const GRIP_TAKEN: f32 = 0.04;

/// A tray's button: its size, the room between two, and its words' and dots' size.
const BUTTON: Vec2 = Vec2::new(0.085, 0.058);
const BUTTON_GAP: f32 = 0.012;
const BUTTON_WORDS: f32 = 0.0105;
const DOT: f32 = 0.0045;

/// The phase and round's frame: as tall as this, and its words this large.
const TOP_HIGH: f32 = 0.036;
const TOP_WORDS: f32 = 0.013;

/// A placeholder: its size, how far apart two stand, and its title's size.
const PLACEHOLDER: Vec2 = Vec2::new(0.11, 0.075);
const PLACEHOLDER_STEP: f32 = 0.09;
const TITLE_WORDS: f32 = 0.009;

/// *Done*'s size.
const DONE: Vec2 = Vec2::new(0.08, 0.036);

/// How many pixels a metre of words is drawn with: a pixel subtends about a fiftieth of a degree
/// at [`DISTANCE`], finer than a headset's.
const PIXELS_PER_METRE: f32 = 4000.0;

/// What `inscriptions::fit` leaves above and below words with no title: they are at most this
/// share of their picture's height.
const WORDS_SHARE: f32 = 0.25;

/// The HUD, carried with the head.
#[derive(Component)]
struct HudRoot;

/// A gadget, standing in its slot.
#[derive(Component)]
struct Gadget(Slot);

/// What the tray's buttons hang from, built again when the choices change.
#[derive(Component)]
struct TrayRow;

/// What the phase and round hang from, built again when they change.
#[derive(Component)]
struct TopLine;

/// A button of the tray: the choice shown `n`th.
#[derive(Component)]
struct TrayButton(usize);

/// *Done*: the adjusting is over.
#[derive(Component)]
struct DoneButton;

/// A grip: carries its slot's gadget in and out.
#[derive(Component)]
struct HudGrip(Slot);

/// A button's line and its two paints, at rest and pointed at.
#[derive(Component, Clone)]
struct Lights {
    line: Entity,
    rest: Handle<HudMaterial>,
    lit: Handle<HudMaterial>,
}

/// The materials the HUD is drawn with, made once, and those of its words and dots, kept.
#[derive(Resource, Clone)]
struct Paints {
    white: Handle<Image>,
    ground: Handle<HudMaterial>,
    line: Handle<HudMaterial>,
    lit: Handle<HudMaterial>,
    faint: Handle<HudMaterial>,
    kept: HashMap<([u8; 4], u8), Handle<HudMaterial>>,
    words: HashMap<Inscription, Handle<HudMaterial>>,
}

/// What the HUD's things are made with.
#[derive(SystemParam)]
struct Kit<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<HudMaterial>>,
    standard: ResMut<'w, Assets<StandardMaterial>>,
    images: ResMut<'w, Assets<Image>>,
    inscriptions: ResMut<'w, Inscriptions>,
    paints: Option<ResMut<'w, Paints>>,
}

/// A picture of one white pixel, for what is drawn in a flat color.
fn white() -> Image {
    Image::new_fill(
        Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[255, 255, 255, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

impl Kit<'_> {
    fn paints(&mut self) -> &mut Paints {
        self.paints.as_deref_mut().expect("the HUD's paints")
    }

    /// The material of a flat color in a tier, kept.
    fn paint(&mut self, color: Color, tier: Tier) -> Handle<HudMaterial> {
        let key = (color.to_srgba().to_u8_array(), tier as u8);
        if let Some(kept) = self.paints().kept.get(&key) {
            return kept.clone();
        }
        let picture = self.paints().white.clone();
        let made = self.materials.add(HudMaterial {
            color: LinearRgba::from(color).to_vec4(),
            picture,
            bias: tier.bias(),
        });
        self.paints().kept.insert(key, made.clone());
        made
    }

    /// A line of words `size` high at most, in a picture `wide` metres across: the quad that shows
    /// it, centred on its origin, and its material. The words are written in a frame or two.
    fn words(&mut self, text: &str, wide: f32, size: f32) -> (Mesh3d, MeshMaterial3d<HudMaterial>) {
        let room = Vec2::new(wide, size / WORDS_SHARE);
        let across = (wide * PIXELS_PER_METRE).round() as u32;
        let inscription = Inscription::new("", text, room.to_array(), across, Color::WHITE);
        let material = match self.paints().words.get(&inscription) {
            Some(kept) => kept.clone(),
            None => {
                let written =
                    self.inscriptions
                        .material(&inscription, &mut self.images, &mut self.standard);
                let picture = self
                    .standard
                    .get(&written)
                    .and_then(|m| m.base_color_texture.clone())
                    .unwrap_or_default();
                let made = self.materials.add(HudMaterial {
                    color: LinearRgba::from(INK).to_vec4(),
                    picture,
                    bias: Tier::Words.bias(),
                });
                self.paints().words.insert(inscription, made.clone());
                made
            }
        };
        (
            Mesh3d(self.meshes.add(Rectangle::from_size(room))),
            MeshMaterial3d(material),
        )
    }

    /// A rounded rectangle's ground and line: the ground's mesh and the line's.
    fn frame(&mut self, size: Vec2) -> (Handle<Mesh>, Handle<Mesh>) {
        (
            self.meshes.add(fill(size, CORNER)),
            self.meshes.add(outline(size, CORNER, STROKE)),
        )
    }
}

/// How many steps round a rounded corner.
const ROUND: usize = 6;

/// The outline of a rectangle `size` across, its corners rounded by `radius`, going round
/// anticlockwise from its right: `4 × (ROUND + 1)` points, the same for any size.
pub fn rounded(size: Vec2, radius: f32) -> Vec<Vec2> {
    let radius = radius.min(size.x / 2.0).min(size.y / 2.0).max(0.0);
    let inner = (size / 2.0 - Vec2::splat(radius)).max(Vec2::ZERO);
    let corners = [
        Vec2::new(inner.x, inner.y),
        Vec2::new(-inner.x, inner.y),
        Vec2::new(-inner.x, -inner.y),
        Vec2::new(inner.x, -inner.y),
    ];
    let mut points = Vec::with_capacity(4 * (ROUND + 1));
    for (n, corner) in corners.into_iter().enumerate() {
        for step in 0..=ROUND {
            let a = (n as f32 + step as f32 / ROUND as f32) * std::f32::consts::FRAC_PI_2;
            points.push(corner + radius * Vec2::new(a.cos(), a.sin()));
        }
    }
    points
}

/// A flat mesh facing +z of these points round `middle`, and the triangles of `indices`.
fn flat(points: Vec<Vec2>, size: Vec2, indices: Vec<u32>) -> Mesh {
    let positions: Vec<[f32; 3]> = points.iter().map(|p| [p.x, p.y, 0.0]).collect();
    let uvs: Vec<[f32; 2]> = points
        .iter()
        .map(|p| [p.x / size.x.max(1e-6) + 0.5, 0.5 - p.y / size.y.max(1e-6)])
        .collect();
    let normals = vec![[0.0, 0.0, 1.0]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

/// A rounded rectangle, filled: a fan from its middle.
pub fn fill(size: Vec2, radius: f32) -> Mesh {
    let edge = rounded(size, radius);
    let n = edge.len() as u32;
    let mut points = vec![Vec2::ZERO];
    points.extend(edge);
    let indices = (0..n).flat_map(|i| [0, 1 + i, 1 + (i + 1) % n]).collect();
    flat(points, size, indices)
}

/// A rounded rectangle's line, `width` wide inside its edge.
pub fn outline(size: Vec2, radius: f32, width: f32) -> Mesh {
    let outer = rounded(size, radius);
    let inner = rounded(
        (size - Vec2::splat(2.0 * width)).max(Vec2::ZERO),
        (radius - width).max(0.0),
    );
    let n = outer.len() as u32;
    let mut points = outer;
    points.extend(inner);
    let indices = (0..n)
        .flat_map(|i| {
            let j = (i + 1) % n;
            [i, j, n + j, i, n + j, n + i]
        })
        .collect();
    flat(points, size, indices)
}

/// What every one of the HUD's things has: the HUD's layer, and no part in the light.
fn hud_bits() -> impl Bundle {
    (
        RenderLayers::layer(LAYER),
        NotShadowCaster,
        NotShadowReceiver,
    )
}

/// How far in front of what it lies on a thing of the HUD is drawn, in metres: enough that the
/// mouse's picking with `--hud` meets it first.
const LIFT: f32 = 0.0005;

fn take_kept(kept: Option<Res<Kept>>, mut shown: ResMut<HudShown>, mut reach: ResMut<HudReach>) {
    let Some(kept) = kept else {
        return;
    };
    if let Some(on) = kept.shown {
        shown.0 = on;
    }
    if let Some(kept) = kept.reach {
        *reach = kept.within();
    }
}

/// The HUD: its gadgets in their slots, the placeholders, the grips and *Done*, all hidden.
fn spawn(mut commands: Commands, mut kit: Kit, reach: Res<HudReach>) {
    let white = kit.images.add(white());
    let mut paint = |color: Color, tier: Tier| {
        kit.materials.add(HudMaterial {
            color: LinearRgba::from(color).to_vec4(),
            picture: white.clone(),
            bias: tier.bias(),
        })
    };
    let paints = Paints {
        ground: paint(GROUND, Tier::Ground),
        line: paint(LINE, Tier::Line),
        lit: paint(LIT, Tier::Line),
        faint: paint(FAINT, Tier::Line),
        white: white.clone(),
        kept: HashMap::new(),
        words: HashMap::new(),
    };
    commands.insert_resource(paints.clone());
    let root = commands
        .spawn((
            Name::new("HUD"),
            HudRoot,
            Transform::default(),
            Visibility::Hidden,
        ))
        .id();
    let mut gadgets = HashMap::new();
    for slot in Slot::ALL {
        let gadget = commands
            .spawn((
                Name::new(format!("HUD's gadget: {slot:?}")),
                Gadget(slot),
                gadget_place(slot, reach.get(slot)),
                Visibility::Inherited,
                ChildOf(root),
            ))
            .id();
        gadgets.insert(slot, gadget);
    }
    commands.spawn((
        TrayRow,
        Transform::default(),
        Visibility::Hidden,
        ChildOf(gadgets[&Slot::Bottom]),
    ));
    commands.spawn((
        TopLine,
        Transform::default(),
        Visibility::Hidden,
        ChildOf(gadgets[&Slot::Top]),
    ));
    // The placeholders, two on each side, and their grips, beyond their outer edge.
    for (slot, titles) in [
        (Slot::Left, ["Seats", "Clock"]),
        (Slot::Right, ["Chat", "Moves"]),
    ] {
        for (n, title) in titles.into_iter().enumerate() {
            let y = PLACEHOLDER_STEP / 2.0 - n as f32 * PLACEHOLDER_STEP;
            placeholder(&mut commands, &paints, gadgets[&slot], title, y);
        }
    }
    let grip_at = |slot: Slot| match slot {
        Slot::Top => Vec3::new(0.0, TOP_HIGH / 2.0 + 0.022, 0.0),
        Slot::Bottom => Vec3::new(0.0, -BUTTON.y / 2.0 - 0.022, 0.0),
        Slot::Left => Vec3::new(-PLACEHOLDER.x / 2.0 - 0.024, 0.0, 0.0),
        Slot::Right => Vec3::new(PLACEHOLDER.x / 2.0 + 0.024, 0.0, 0.0),
    };
    for slot in Slot::ALL {
        grip(&mut commands, &paints, gadgets[&slot], slot, grip_at(slot));
    }
    // *Done*, in the middle of the view.
    let (ground, line) = (paints.ground.clone(), paints.line.clone());
    let done = commands
        .spawn((
            Name::new("HUD's Done"),
            DoneButton,
            Target { size: DONE },
            Pickable::default(),
            Transform::from_xyz(0.0, 0.0, -DISTANCE),
            Visibility::Hidden,
            hud_bits(),
            ChildOf(root),
        ))
        .observe(on_done)
        .observe(on_over)
        .observe(on_out)
        .id();
    frame_on(
        &mut commands,
        done,
        DONE,
        ground,
        line.clone(),
        paints.lit.clone(),
        true,
    );
    words_on(
        &mut commands,
        done,
        "Done",
        DONE.x * 0.8,
        TOP_WORDS,
        Vec3::ZERO,
    );
}

/// Words to be set on `parent` once the paints are in place: a child that asks for them.
#[derive(Component)]
struct Words {
    text: String,
    wide: f32,
    size: f32,
}

fn words_on(commands: &mut Commands, parent: Entity, text: &str, wide: f32, size: f32, at: Vec3) {
    commands.spawn((
        Words {
            text: text.to_string(),
            wide,
            size,
        },
        Transform::from_translation(at + Vec3::Z * LIFT * 2.0),
        Visibility::Inherited,
        hud_bits(),
        ChildOf(parent),
    ));
}

/// Gives each `Words` its picture and quad, once it is first shown: the picture is drawn once,
/// in a frame or two, and at the start the drawing of words may not be ready yet.
fn set_words(
    mut commands: Commands,
    mut kit: Kit,
    asked: Query<(Entity, &Words, &InheritedVisibility), Without<Mesh3d>>,
) {
    if kit.paints.is_none() {
        return;
    }
    for (entity, words, shown) in &asked {
        if !shown.get() {
            continue;
        }
        let drawn = kit.words(&words.text, words.wide, words.size);
        commands.entity(entity).insert(drawn);
    }
}

/// A rounded frame on `parent`: its ground on `parent` itself when `on_parent` (a button, which
/// takes the mouse's clicks by it), and its line on a child, which `Lights` lights.
fn frame_on(
    commands: &mut Commands,
    parent: Entity,
    size: Vec2,
    ground: Handle<HudMaterial>,
    line: Handle<HudMaterial>,
    lit: Handle<HudMaterial>,
    lights: bool,
) {
    commands.entity(parent).insert(Shape {
        size,
        ground,
        line: line.clone(),
    });
    if lights {
        commands
            .entity(parent)
            .insert(LightsAsked { rest: line, lit });
    }
}

/// A frame asked for on an entity: its size and paints; given its meshes by `shape`.
#[derive(Component)]
struct Shape {
    size: Vec2,
    ground: Handle<HudMaterial>,
    line: Handle<HudMaterial>,
}

/// A frame whose line lights when the beam is on it.
#[derive(Component)]
struct LightsAsked {
    rest: Handle<HudMaterial>,
    lit: Handle<HudMaterial>,
}

/// Gives each `Shape` its ground and its line.
fn shape(
    mut commands: Commands,
    mut kit: Kit,
    asked: Query<(Entity, &Shape, Option<&LightsAsked>)>,
) {
    for (entity, shape, lights) in &asked {
        let (ground, line) = kit.frame(shape.size);
        let drawn = commands
            .spawn((
                Mesh3d(line),
                MeshMaterial3d(shape.line.clone()),
                Transform::from_xyz(0.0, 0.0, LIFT),
                Visibility::Inherited,
                hud_bits(),
                ChildOf(entity),
            ))
            .id();
        let mut parent = commands.entity(entity);
        parent
            .insert((Mesh3d(ground), MeshMaterial3d(shape.ground.clone())))
            .remove::<Shape>();
        if let Some(lights) = lights {
            parent
                .insert(Lights {
                    line: drawn,
                    rest: lights.rest.clone(),
                    lit: lights.lit.clone(),
                })
                .remove::<LightsAsked>();
        }
    }
}

/// A placeholder: a frame with a title and three grey lines, `y` above its gadget's middle.
fn placeholder(commands: &mut Commands, paints: &Paints, gadget: Entity, title: &str, y: f32) {
    let frame = commands
        .spawn((
            Name::new(format!("HUD's placeholder: {title}")),
            Transform::from_xyz(0.0, y, 0.0),
            Visibility::Inherited,
            hud_bits(),
            ChildOf(gadget),
        ))
        .id();
    frame_on(
        commands,
        frame,
        PLACEHOLDER,
        paints.ground.clone(),
        paints.line.clone(),
        paints.lit.clone(),
        false,
    );
    let top = PLACEHOLDER.y / 2.0 - 0.014;
    words_on(
        commands,
        frame,
        title,
        PLACEHOLDER.x * 0.8,
        TITLE_WORDS,
        Vec3::new(0.0, top, 0.0),
    );
    for (n, wide) in [0.082, 0.064, 0.074].into_iter().enumerate() {
        commands.spawn((
            Bar(Vec2::new(wide, 0.004)),
            MeshMaterial3d(paints.faint.clone()),
            Transform::from_xyz(
                (wide - 0.082) / 2.0,
                top - 0.017 - n as f32 * 0.012,
                LIFT * 2.0,
            ),
            Visibility::Inherited,
            hud_bits(),
            ChildOf(frame),
        ));
    }
}

/// A straight bar asked for: its size; given its mesh by `bars`.
#[derive(Component)]
struct Bar(Vec2);

fn bars(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    asked: Query<(Entity, &Bar), Without<Mesh3d>>,
) {
    for (entity, bar) in &asked {
        commands
            .entity(entity)
            .insert(Mesh3d(meshes.add(fill(bar.0, bar.0.y / 2.0))));
    }
}

/// A round dot asked for, `radius` across; given its mesh by `dots`.
#[derive(Component)]
struct Dot(f32);

fn dots(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    asked: Query<(Entity, &Dot), Without<Mesh3d>>,
) {
    for (entity, dot) in &asked {
        commands
            .entity(entity)
            .insert(Mesh3d(meshes.add(Circle::new(dot.0))));
    }
}

/// A ring asked for: its outer and inner radius; given its mesh by `rings`.
#[derive(Component)]
struct Ring(f32, f32);

fn rings(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    asked: Query<(Entity, &Ring), Without<Mesh3d>>,
) {
    for (entity, ring) in &asked {
        commands
            .entity(entity)
            .insert(Mesh3d(meshes.add(Annulus::new(ring.1, ring.0))));
    }
}

/// A grip at `at` on its slot's gadget: a ring with a dot in it, and a bar across it along the
/// way it carries the gadget.
fn grip(commands: &mut Commands, paints: &Paints, gadget: Entity, slot: Slot, at: Vec3) {
    let across = match slot {
        Slot::Top | Slot::Bottom => Vec2::new(0.003, GRIP * 3.2),
        Slot::Left | Slot::Right => Vec2::new(GRIP * 3.2, 0.003),
    };
    let grip = commands
        .spawn((
            Name::new(format!("HUD's grip: {slot:?}")),
            HudGrip(slot),
            Grip {
                size: Vec2::splat(GRIP_TAKEN),
            },
            OnTop,
            Ring(GRIP, GRIP - 0.003),
            MeshMaterial3d(paints.line.clone()),
            Transform::from_translation(at + Vec3::Z * LIFT * 2.0),
            Visibility::Hidden,
            hud_bits(),
            ChildOf(gadget),
        ))
        .id();
    commands.spawn((
        Dot(GRIP * 0.35),
        MeshMaterial3d(paints.line.clone()),
        Transform::default(),
        Visibility::Inherited,
        hud_bits(),
        ChildOf(grip),
    ));
    commands.spawn((
        Bar(across),
        MeshMaterial3d(paints.faint.clone()),
        Transform::from_xyz(0.0, 0.0, -LIFT),
        Visibility::Inherited,
        hud_bits(),
        ChildOf(grip),
    ));
}

/// Who is in front of the player and what the game is: what `show` reads.
#[derive(SystemParam)]
struct Scene<'w> {
    in_headset: Option<Res<'w, InHeadset>>,
    preview: Option<Res<'w, Preview>>,
    escape: Option<Res<'w, EscapeMenu>>,
    menu: Option<Res<'w, VrMenu>>,
    open: Res<'w, Open>,
    watching: Res<'w, WatchStatus>,
    choices: Res<'w, action_tray::Shown>,
}

impl Scene<'_> {
    fn showing(&self, shown: bool, adjusting: bool) -> Showing {
        let active = self.preview.is_some() || self.in_headset.as_ref().is_some_and(|h| h.0);
        let spread = self
            .open
            .0
            .as_ref()
            .is_some_and(|s| s.who != action_tray::WHO);
        let covered = spread
            || self.escape.as_ref().is_some_and(|e| e.open)
            || self.menu.as_ref().is_some_and(|m| m.open);
        showing(
            active,
            shown,
            adjusting,
            self.watching.is_watching(),
            covered,
            !self.choices.0.is_empty(),
        )
    }
}

/// Shows and hides the HUD and its parts, and says whether the tray's choices are its own.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn show(
    scene: Scene,
    shown: Res<HudShown>,
    adjusting: Res<HudAdjust>,
    mut in_hud: ResMut<InHud>,
    mut parts: ParamSet<(
        Query<&mut Visibility, With<HudRoot>>,
        Query<&mut Visibility, With<TrayRow>>,
        Query<&mut Visibility, With<TopLine>>,
        Query<&mut Visibility, Or<(With<HudGrip>, With<DoneButton>)>>,
    )>,
) {
    let now = scene.showing(shown.0, adjusting.0);
    if in_hud.0 != now.tray_in_hud {
        in_hud.0 = now.tray_in_hud;
    }
    let set = |visibility: &mut Mut<Visibility>, on: bool| {
        let wanted = if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if **visibility != wanted {
            **visibility = wanted;
        }
    };
    for mut v in &mut parts.p0() {
        set(&mut v, now.any);
    }
    for mut v in &mut parts.p1() {
        set(&mut v, now.tray);
    }
    for mut v in &mut parts.p2() {
        set(&mut v, now.top);
    }
    for mut v in &mut parts.p3() {
        set(&mut v, now.grips);
    }
}

/// What the tray's gadget shows: each choice and the paint of its dots; or, with none while
/// the HUD is adjusted, a frame to place.
#[derive(Debug, Clone, PartialEq)]
enum TrayShows {
    Choices(Vec<TrayChoice>, [u8; 4]),
    Place,
    Nothing,
}

/// A choice as its button shows it: its label, and as many dots as the look shows pieces, or
/// rings where its piece is not the one most of the tray's are (a choice of none, shown as a
/// pawn among choices of stones).
#[derive(Debug, Clone, PartialEq)]
struct TrayChoice {
    label: String,
    count: usize,
    hollow: bool,
}

/// Which of these pieces are not the one most of them are (the first of those most often there,
/// where two are as often).
pub fn odd_ones(pieces: &[&str]) -> Vec<bool> {
    let often = |p: &str| pieces.iter().filter(|q| **q == p).count();
    let most = pieces
        .iter()
        .copied()
        .fold(None::<&str>, |best, p| match best {
            Some(b) if often(b) >= often(p) => Some(b),
            _ => Some(p),
        });
    pieces.iter().map(|p| Some(*p) != most).collect()
}

/// Builds the tray's buttons again when what they show changes.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn tray(
    mut commands: Commands,
    choices: Res<action_tray::Shown>,
    adjusting: Res<HudAdjust>,
    watching: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    paints: Option<Res<Paints>>,
    row: Query<Entity, With<TrayRow>>,
    mut was: Local<Option<TrayShows>>,
) {
    let (Some(paints), Ok(row)) = (paints, row.single()) else {
        return;
    };
    let paint = watching
        .table
        .as_ref()
        .and_then(|t| {
            let seat = t.yours()?;
            Some(
                appearances
                    .as_ref()?
                    .seat_paint(&t.info.id, &seat.color, seat.seat),
            )
        })
        .unwrap_or(colors::TEXT);
    let now = if !choices.0.is_empty() {
        let pieces: Vec<&str> = choices.0.iter().map(|c| c.piece.as_str()).collect();
        TrayShows::Choices(
            choices
                .0
                .iter()
                .zip(odd_ones(&pieces))
                .map(|(c, hollow)| TrayChoice {
                    label: c.label.clone(),
                    count: c.count,
                    hollow,
                })
                .collect(),
            paint.to_srgba().to_u8_array(),
        )
    } else if adjusting.0 {
        TrayShows::Place
    } else {
        TrayShows::Nothing
    };
    if was.as_ref() == Some(&now) {
        return;
    }
    commands.entity(row).despawn_related::<Children>();
    match &now {
        TrayShows::Choices(shown, _) => {
            let n = shown.len() as f32;
            let first = -(n - 1.0) * (BUTTON.x + BUTTON_GAP) / 2.0;
            for (i, choice) in shown.iter().enumerate() {
                let x = first + i as f32 * (BUTTON.x + BUTTON_GAP);
                tray_button(&mut commands, &paints, row, (i, x), choice, paint);
            }
        }
        TrayShows::Place => {
            let place = commands
                .spawn((
                    Transform::default(),
                    Visibility::Inherited,
                    hud_bits(),
                    ChildOf(row),
                ))
                .id();
            let size = Vec2::new(BUTTON.x * 2.0 + BUTTON_GAP, BUTTON.y);
            frame_on(
                &mut commands,
                place,
                size,
                paints.ground.clone(),
                paints.faint.clone(),
                paints.lit.clone(),
                false,
            );
            words_on(
                &mut commands,
                place,
                "Action tray",
                size.x * 0.8,
                BUTTON_WORDS,
                Vec3::ZERO,
            );
        }
        TrayShows::Nothing => {}
    }
    *was = Some(now);
}

/// The `n`th of the tray's buttons, its middle `x` along the row: its frame, its dots and its
/// label.
fn tray_button(
    commands: &mut Commands,
    paints: &Paints,
    row: Entity,
    (n, x): (usize, f32),
    choice: &TrayChoice,
    paint: Color,
) {
    let button = commands
        .spawn((
            Name::new(format!("HUD's tray button {n}")),
            TrayButton(n),
            Target { size: BUTTON },
            Pickable::default(),
            Transform::from_xyz(x, 0.0, 0.0),
            Visibility::Inherited,
            hud_bits(),
            ChildOf(row),
        ))
        .observe(on_tray_click)
        .observe(on_over)
        .observe(on_out)
        .id();
    frame_on(
        commands,
        button,
        BUTTON,
        paints.ground.clone(),
        paints.line.clone(),
        paints.lit.clone(),
        true,
    );
    commands.spawn((
        Dots {
            count: choice.count,
            paint: paint.to_srgba().to_u8_array(),
            hollow: choice.hollow,
        },
        Transform::from_xyz(0.0, BUTTON.y * 0.18, LIFT * 2.0),
        Visibility::Inherited,
        hud_bits(),
        ChildOf(button),
    ));
    words_on(
        commands,
        button,
        &choice.label,
        BUTTON.x * 0.9,
        BUTTON_WORDS,
        Vec3::new(0.0, -BUTTON.y * 0.2, 0.0),
    );
}

/// A row of `count` dots in a paint, or rings, asked for; given them by `paint_dots`.
#[derive(Component)]
struct Dots {
    count: usize,
    paint: [u8; 4],
    hollow: bool,
}

/// Where each of `count` dots stands along their row, from its middle.
pub fn dot_row(count: usize) -> Vec<f32> {
    let step = DOT * 2.6;
    let first = -(count.saturating_sub(1) as f32) * step / 2.0;
    (0..count).map(|i| first + i as f32 * step).collect()
}

fn paint_dots(
    mut commands: Commands,
    mut kit: Kit,
    asked: Query<(Entity, &Dots), Without<Children>>,
) {
    if kit.paints.is_none() {
        return;
    }
    for (entity, dots) in &asked {
        let [r, g, b, a] = dots.paint;
        let material = kit.paint(Color::srgba_u8(r, g, b, a), Tier::Line);
        for x in dot_row(dots.count) {
            let mesh = if dots.hollow {
                kit.meshes.add(Annulus::new(DOT * 0.55, DOT))
            } else {
                kit.meshes.add(Circle::new(DOT))
            };
            commands.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material.clone()),
                Transform::from_xyz(x, 0.0, 0.0),
                Visibility::Inherited,
                hud_bits(),
                ChildOf(entity),
            ));
        }
        if dots.count == 0 {
            // Nothing to draw: a child all the same, so that it is not asked again.
            commands.spawn((Transform::default(), ChildOf(entity)));
        }
    }
}

/// Builds the phase and round again when they change.
fn top_line(
    mut commands: Commands,
    watching: Res<WatchStatus>,
    paints: Option<Res<Paints>>,
    line: Query<Entity, With<TopLine>>,
    mut was: Local<Option<String>>,
) {
    let (Some(paints), Ok(line)) = (paints, line.single()) else {
        return;
    };
    let text = watching
        .table
        .as_ref()
        .map_or_else(|| "Phase · Round".to_string(), table_line);
    if was.as_deref() == Some(text.as_str()) {
        return;
    }
    commands.entity(line).despawn_related::<Children>();
    let wide = (text.chars().count() as f32 * TOP_WORDS * 0.62 + 0.03).clamp(0.12, 0.32);
    let size = Vec2::new(wide, TOP_HIGH);
    let frame = commands
        .spawn((
            Transform::default(),
            Visibility::Inherited,
            hud_bits(),
            ChildOf(line),
        ))
        .id();
    frame_on(
        &mut commands,
        frame,
        size,
        paints.ground.clone(),
        paints.line.clone(),
        paints.lit.clone(),
        false,
    );
    words_on(
        &mut commands,
        frame,
        &text,
        wide - 0.012,
        TOP_WORDS,
        Vec3::ZERO,
    );
    *was = Some(text);
}

fn on_over(
    over: On<PointerOver>,
    lights: Query<&Lights>,
    mut lines: Query<&mut MeshMaterial3d<HudMaterial>>,
) {
    if let Ok(lights) = lights.get(over.entity)
        && let Ok(mut line) = lines.get_mut(lights.line)
    {
        line.0 = lights.lit.clone();
    }
}

fn on_out(
    out: On<PointerOut>,
    lights: Query<&Lights>,
    mut lines: Query<&mut MeshMaterial3d<HudMaterial>>,
) {
    if let Ok(lights) = lights.get(out.entity)
        && let Ok(mut line) = lines.get_mut(lights.line)
    {
        line.0 = lights.rest.clone();
    }
}

/// A click on one of the tray's buttons makes its choice.
fn on_tray_click(
    click: On<PointerClick>,
    buttons: Query<&TrayButton>,
    shown: Res<action_tray::Shown>,
    net: Option<Res<Net>>,
    mut watching: ResMut<WatchStatus>,
    mut cues: MessageWriter<Cue>,
) {
    if click.button != PointerButton::Primary {
        return;
    }
    if let (Ok(button), Some(net)) = (buttons.get(click.entity), &net) {
        action_tray::choose(button.0, &shown, net, &mut watching, &mut cues);
    }
}

/// *Done*: the adjusting is over, and the reach is kept.
fn on_done(
    click: On<PointerClick>,
    mut adjusting: ResMut<HudAdjust>,
    shown: Res<HudShown>,
    reach: Res<HudReach>,
    net: Option<Res<Net>>,
) {
    if click.button != PointerButton::Primary {
        return;
    }
    adjusting.0 = false;
    if let Some(net) = &net {
        remember(net, *shown, *reach);
    }
}

/// A grip held: the slot it carries, and how far out of its gadget's middle it was taken.
struct Held {
    grip: Entity,
    slot: Slot,
    offset: f32,
}

/// Carries in or out the gadget whose grip each pointer holds.
fn drag(
    mut holds: Local<HashMap<Entity, Held>>,
    head: Res<HudHead>,
    mut reach: ResMut<HudReach>,
    mut pointers: Query<(Entity, &GlobalTransform, &mut RayPointer)>,
    grips: Query<&HudGrip>,
) {
    let Some(head) = head.0 else {
        holds.clear();
        return;
    };
    for (entity, place, mut pointer) in &mut pointers {
        let Some((grip, slot)) = pointer
            .holding()
            .and_then(|g| grips.get(g).ok().map(|s| (g, s.0)))
        else {
            holds.remove(&entity);
            continue;
        };
        let ray = Ray3d::new(place.translation(), place.forward());
        if holds.get(&entity).is_none_or(|h| h.grip != grip) {
            // Where it was taken, against the gadget's middle.
            let Some((at, _)) = pointed(slot, head, ray) else {
                continue;
            };
            holds.insert(
                entity,
                Held {
                    grip,
                    slot,
                    offset: at - reach.get(slot),
                },
            );
        }
        let held = &holds[&entity];
        if let Some((degrees, t)) = dragged(held.slot, held.offset, head, ray) {
            if (reach.get(held.slot) - degrees).abs() > 1e-4 {
                reach.set(held.slot, degrees);
            }
            pointer.hit = Some(t);
        }
    }
}

/// A grip pointed at or held is lit.
fn light_grips(
    pointers: Query<&RayPointer>,
    paints: Option<Res<Paints>>,
    mut grips: Query<(Entity, &mut MeshMaterial3d<HudMaterial>), With<HudGrip>>,
) {
    let Some(paints) = paints else {
        return;
    };
    for (grip, mut material) in &mut grips {
        let lit = pointers.iter().any(|p| {
            p.holding() == Some(grip) || (p.holding().is_none() && p.on_grip() == Some(grip))
        });
        let wanted = if lit { &paints.lit } else { &paints.line };
        if material.0 != *wanted {
            material.0 = wanted.clone();
        }
    }
}

/// Carries the HUD with the head, and stands each gadget at its reach.
fn place(
    head: Res<HudHead>,
    reach: Res<HudReach>,
    mut root: Query<&mut Transform, With<HudRoot>>,
    mut gadgets: Query<(&Gadget, &mut Transform), Without<HudRoot>>,
) {
    if let Some(head) = head.0 {
        for mut at in &mut root {
            if *at != head {
                *at = head;
            }
        }
    }
    if reach.is_changed() {
        for (gadget, mut at) in &mut gadgets {
            *at = gadget_place(gadget.0, reach.get(gadget.0));
        }
    }
}

/// With `--hud`: the HUD carried with the window's camera, which draws its layer too.
fn follow_window_camera(
    mut commands: Commands,
    cameras: Query<(Entity, &Transform, Option<&RenderLayers>), With<OrbitCamera>>,
    mut head: ResMut<HudHead>,
) {
    let Some((camera, at, layers)) = cameras.iter().next() else {
        return;
    };
    if layers.is_none_or(|l| !l.intersects(&RenderLayers::layer(LAYER))) {
        let layers = layers.cloned().unwrap_or_default().with(LAYER);
        commands.entity(camera).insert(layers);
    }
    let at = Some(*at);
    if head.0 != at {
        head.0 = at;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn close(a: Vec3, b: Vec3) -> bool {
        a.distance(b) < 1e-4
    }

    #[test]
    fn a_gadget_stands_as_far_out_as_its_reach_and_faces_the_eyes() {
        for slot in Slot::ALL {
            for degrees in [NEAREST, 20.0, FURTHEST] {
                let at = gadget_place(slot, degrees);
                assert!((at.translation.length() - DISTANCE).abs() < 1e-5);
                assert!(
                    (angle(slot, at.translation) - degrees).abs() < 1e-3,
                    "{slot:?}"
                );
                // Its face (+z) towards the eyes.
                let face = at.rotation * Vec3::Z;
                assert!(face.dot(-at.translation.normalize()) > 0.999, "{slot:?}");
            }
        }
        // Up is up, right is right.
        assert!(gadget_place(Slot::Top, 20.0).translation.y > 0.0);
        assert!(gadget_place(Slot::Bottom, 20.0).translation.y < 0.0);
        assert!(gadget_place(Slot::Left, 20.0).translation.x < 0.0);
        assert!(gadget_place(Slot::Right, 20.0).translation.x > 0.0);
        // Its up as near the head's as it may be: a gadget to the side stands upright.
        let side = gadget_place(Slot::Right, 30.0);
        assert!(close(side.rotation * Vec3::Y, Vec3::Y));
    }

    #[test]
    fn a_reach_is_kept_between_nearest_and_furthest() {
        let mut reach = HudReach::default();
        reach.set(Slot::Top, 2.0);
        reach.set(Slot::Left, 80.0);
        reach.set(Slot::Right, f32::NAN);
        assert_eq!(reach.top, NEAREST);
        assert_eq!(reach.left, FURTHEST);
        assert_eq!(reach.right, NEAREST);
        let wild = HudReach {
            top: -5.0,
            bottom: 400.0,
            left: 25.0,
            right: 25.0,
        };
        assert_eq!(
            wild.within(),
            HudReach {
                top: NEAREST,
                bottom: FURTHEST,
                left: 25.0,
                right: 25.0
            }
        );
    }

    #[test]
    fn a_ray_from_inside_leaves_the_sphere_once() {
        let t = leaves_sphere(Vec3::ZERO, Vec3::NEG_Z, 0.7).unwrap();
        assert!((t - 0.7).abs() < 1e-6);
        // From low down and back, towards the front.
        let from = Vec3::new(0.1, -0.3, 0.1);
        let along = Vec3::new(0.0, 0.3, -1.0).normalize();
        let t = leaves_sphere(from, along, 0.7).unwrap();
        assert!(((from + along * t).length() - 0.7).abs() < 1e-5);
        // From outside, away from it.
        assert!(leaves_sphere(Vec3::new(0.0, 0.0, 2.0), Vec3::Z, 0.7).is_none());
    }

    #[test]
    fn a_grip_carried_by_the_beam_takes_its_gadget_in_and_out() {
        // A head turned to its left (+x is then behind it), a hand below it, pointing ahead and
        // a little up through where the top gadget would be 25 degrees up.
        let head = Transform::from_xyz(0.3, 1.0, 0.2).with_rotation(Quat::from_rotation_y(0.9));
        let target = head.transform_point(direction(Slot::Top, 25.0) * DISTANCE);
        let hand = head.transform_point(Vec3::new(0.05, -0.35, -0.1));
        let ray = Ray3d::new(hand, Dir3::new(target - hand).unwrap());
        let (degrees, t) = dragged(Slot::Top, 0.0, head, ray).unwrap();
        assert!((degrees - 25.0).abs() < 0.01, "{degrees}");
        assert!(ray.get_point(t).distance(target) < 1e-4);
        // Taken 3 degrees beyond its middle, it stands 3 degrees in from where the beam is.
        let (degrees, _) = dragged(Slot::Top, 3.0, head, ray).unwrap();
        assert!((degrees - 22.0).abs() < 0.01);
        // Never past its ends.
        let (degrees, _) = dragged(Slot::Top, 40.0, head, ray).unwrap();
        assert_eq!(degrees, NEAREST);
    }

    #[test]
    fn the_phase_and_round_are_the_view_s_else_the_ply_or_the_move() {
        let view = json!({"phase": "gather_power", "round": 3});
        assert_eq!(phase_line(&view, 40, true, 4), "Gather power · Round 3");
        assert_eq!(phase_line(&json!({"round": 2}), 9, true, 2), "Round 2");
        assert_eq!(
            phase_line(&json!({"phase": "play"}), 9, true, 2),
            "Play · Ply 9"
        );
        // No view: a game of definitions counts moves, a seat each.
        assert_eq!(phase_line(&serde_json::Value::Null, 9, false, 2), "Move 5");
        assert_eq!(
            phase_line(&json!({"phase": "", "round": 0}), 0, false, 2),
            "Move 1"
        );
    }

    #[test]
    fn the_hud_shows_in_a_game_and_while_adjusted_and_never_under_a_menu() {
        // Not in a headset: nothing, and the tray stays the window's.
        assert_eq!(
            showing(false, true, false, true, false, true),
            Showing::default()
        );
        // In a game, shown: all but the grips, the tray with choices only.
        let s = showing(true, true, false, true, false, true);
        assert!(s.any && s.tray && s.top && !s.grips && s.tray_in_hud);
        assert!(!showing(true, true, false, true, false, false).tray);
        // Turned off: nothing, and the tray is spread as before.
        let off = showing(true, false, false, true, false, true);
        assert!(!off.any && !off.tray_in_hud);
        // Outside a game: nothing unless adjusted, and then all of it.
        assert!(!showing(true, true, false, false, false, false).any);
        let adjusting = showing(true, false, true, false, false, false);
        assert!(adjusting.any && adjusting.tray && adjusting.top && adjusting.grips);
        // A menu in front hides it, but the tray's choices stay the HUD's.
        let covered = showing(true, true, true, true, true, true);
        assert!(!covered.any && !covered.tray && !covered.grips && covered.tray_in_hud);
    }

    #[test]
    fn a_frame_s_line_runs_round_inside_its_edge() {
        let size = Vec2::new(0.1, 0.05);
        let edge = rounded(size, 0.01);
        assert_eq!(edge.len(), 4 * (ROUND + 1));
        for p in &edge {
            assert!(p.x.abs() <= size.x / 2.0 + 1e-6 && p.y.abs() <= size.y / 2.0 + 1e-6);
        }
        // The corners are rounded: none of the points is a corner of the rectangle.
        assert!(edge.iter().all(|p| p.distance(size / 2.0) > 0.002));
        let line = outline(size, 0.01, 0.002);
        assert_eq!(line.count_vertices(), 2 * edge.len());
        let filled = fill(size, 0.01);
        assert_eq!(filled.count_vertices(), edge.len() + 1);
        // A radius larger than the rectangle allows is cut to half its height.
        let pill = rounded(Vec2::new(0.08, 0.004), 1.0);
        assert!(pill.iter().all(|p| p.y.abs() <= 0.002 + 1e-6));
    }

    #[test]
    fn dots_stand_evenly_about_the_middle() {
        assert!(dot_row(0).is_empty());
        assert_eq!(dot_row(1), vec![0.0]);
        let three = dot_row(3);
        assert!((three[0] + three[2]).abs() < 1e-6 && three[1].abs() < 1e-6);
        assert!(three[1] - three[0] > 2.0 * DOT, "apart");
    }

    /// The HUD's systems in a headset, with nothing drawn, and what it asks the network for.
    fn app() -> (App, std::sync::mpsc::Receiver<Request>) {
        let (net, requests) = Net::for_test();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<HudMaterial>()
            .insert_resource(net)
            .insert_resource(InHeadset(true));
        add_hud(&mut app);
        app.update();
        (app, requests)
    }

    fn shown<C: Component>(app: &mut App) -> Vec<Visibility> {
        app.world_mut()
            .query_filtered::<&Visibility, With<C>>()
            .iter(app.world())
            .copied()
            .collect()
    }

    fn click(app: &mut App, entity: Entity) {
        use bevy::camera::NormalizedRenderTarget;
        use bevy::picking::backend::HitData;
        use bevy::picking::events::Pointer;
        use bevy::picking::pointer::{Location, PointerId};
        let location = Location {
            target: NormalizedRenderTarget::None {
                width: 1,
                height: 1,
            },
            position: Vec2::ZERO,
        };
        app.world_mut().trigger(PointerClick {
            entity,
            pointer: Pointer::new(PointerId::Mouse, location),
            button: PointerButton::Primary,
            hit: HitData::new(entity, 0.0, None, None),
            duration: std::time::Duration::ZERO,
            count: 1,
        });
        app.update();
    }

    #[test]
    fn adjusting_shows_the_grips_and_done_keeps_where_the_gadgets_stand() {
        let (mut app, requests) = app();
        // Outside a game, nothing.
        assert_eq!(shown::<HudRoot>(&mut app), vec![Visibility::Hidden]);
        assert!(app.world().resource::<InHud>().0, "the tray is the HUD's");

        app.world_mut().resource_mut::<HudAdjust>().0 = true;
        app.world_mut().resource_mut::<HudReach>().bottom = 30.0;
        app.update();
        app.update();
        assert_eq!(shown::<HudRoot>(&mut app), vec![Visibility::Inherited]);
        assert_eq!(shown::<TrayRow>(&mut app), vec![Visibility::Inherited]);
        assert_eq!(shown::<TopLine>(&mut app), vec![Visibility::Inherited]);
        let grips = shown::<HudGrip>(&mut app);
        assert_eq!(grips.len(), 4);
        assert!(grips.iter().all(|v| *v == Visibility::Inherited));
        // A frame to place where the tray goes, though there are no choices.
        let row = app
            .world_mut()
            .query_filtered::<&Children, With<TrayRow>>()
            .single(app.world())
            .unwrap()
            .len();
        assert_eq!(row, 1);
        // Each gadget at its reach.
        let bottom = app
            .world_mut()
            .query::<(&Gadget, &Transform)>()
            .iter(app.world())
            .find(|(g, _)| g.0 == Slot::Bottom)
            .map(|(_, at)| at.translation)
            .unwrap();
        assert!((angle(Slot::Bottom, bottom) - 30.0).abs() < 1e-3);

        let done = app
            .world_mut()
            .query_filtered::<Entity, With<DoneButton>>()
            .single(app.world())
            .unwrap();
        click(&mut app, done);
        assert!(!app.world().resource::<HudAdjust>().0);
        assert!(matches!(
            requests.try_recv(),
            Ok(Request::RememberHud { shown: true, reach }) if reach.bottom == 30.0
        ));
        app.update();
        assert_eq!(shown::<HudRoot>(&mut app), vec![Visibility::Hidden]);
        assert!(
            shown::<HudGrip>(&mut app)
                .iter()
                .all(|v| *v == Visibility::Hidden)
        );
    }

    #[test]
    fn a_held_grip_carries_its_gadget_as_far_as_the_beam_moves() {
        let (mut app, _requests) = app();
        app.world_mut().resource_mut::<HudAdjust>().0 = true;
        // The head at the origin, looking ahead.
        app.world_mut().resource_mut::<HudHead>().0 = Some(Transform::IDENTITY);
        app.update();
        let grip = app
            .world_mut()
            .query::<(Entity, &HudGrip)>()
            .iter(app.world())
            .find(|(_, g)| g.0 == Slot::Top)
            .map(|(e, _)| e)
            .unwrap();
        // A hand below the eyes, its beam on the sphere 26 degrees up, holding the top grip.
        let hand_at = Vec3::new(0.05, -0.3, -0.1);
        let aim = |degrees: f32| {
            Transform::from_translation(hand_at)
                .looking_at(direction(Slot::Top, degrees) * DISTANCE, Vec3::Y)
        };
        let hand = app
            .world_mut()
            .spawn((RayPointer::default(), aim(26.0)))
            .id();
        // Its place in the world is worked out at the end of a frame.
        app.update();
        app.world_mut()
            .get_mut::<RayPointer>(hand)
            .unwrap()
            .hold_for_test(grip, 0.6);
        app.update();
        let before = app.world().resource::<HudReach>().top;
        assert!(
            (before - HudReach::default().top).abs() < 1e-3,
            "taken, not moved"
        );
        *app.world_mut().get_mut::<Transform>(hand).unwrap() = aim(31.0);
        app.update();
        app.update();
        let after = app.world().resource::<HudReach>().top;
        assert!((after - before - 5.0).abs() < 0.01, "{before} to {after}");
        // The beam reaches the sphere.
        let hit = app.world().get::<RayPointer>(hand).unwrap().hit.unwrap();
        let reached = hand_at.distance(direction(Slot::Top, 31.0) * DISTANCE);
        assert!((hit - reached).abs() < 1e-3);
    }

    #[test]
    fn the_hud_s_button_turns_it_off_and_on_and_keeps_it() {
        let (net, requests) = Net::for_test();
        let mut shown = HudShown::default();
        let reach = HudReach::default();
        toggle(&mut shown, reach, Some(&net));
        assert!(!shown.0);
        assert!(matches!(
            requests.try_recv(),
            Ok(Request::RememberHud { shown: false, .. })
        ));
        toggle(&mut shown, reach, None);
        assert!(shown.0);
    }

    #[test]
    fn a_choice_of_another_piece_than_most_is_shown_in_rings() {
        assert_eq!(
            odd_ones(&["pawn", "stone", "stone", "stone"]),
            [true, false, false, false]
        );
        assert_eq!(odd_ones(&["stone", "stone"]), [false, false]);
        // As often: the first of them is the usual one.
        assert_eq!(odd_ones(&["a", "b"]), [false, true]);
        assert!(odd_ones(&[]).is_empty());
    }

    #[test]
    fn identifiers_read_as_words() {
        assert_eq!(words("gather_power"), "Gather power");
        assert_eq!(words("doom"), "Doom");
        assert_eq!(words(""), "");
    }
}
