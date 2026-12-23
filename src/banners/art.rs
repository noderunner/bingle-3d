//! A banner drawn in a look's own art (`[banner.art]`, format 55), in place of the plain plate:
//! the seat's emblem in its medallion at the top, tentacles or whatever the look draws reaching
//! out of it to either side along the banner's edge, in the seat's paint and moving
//! ([`Limb`], `limb.wesl`), and under them the words on a dark that the table shows through
//! ([`Ground`], `ground.wesl`). A selection's words stand beside the icon of what was done, and
//! what they name is in bold, in the paint of the seat it is of (`nouns.rs`).
//!
//! **Every picture is one the look has already** but the border: the status board's emblems and
//! medallion, the action panel's icons, the pieces' portraits, the books' covers. What the look
//! leaves out is left out here, and no game's word is the client's own.
//!
//! Its sizes are at a window 1080 pixels tall and follow the window's height, smaller where its
//! room is narrower than the border ([`scale`]). The border comes out of the emblem as a banner
//! begins, and again as another seat's takes its place ([`Motion`]); it fades with the banner.
//!
//! [`tones`], [`scale`], [`icon`] and [`Motion`] have no Bevy systems in them.

use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::ui_render::prelude::{MaterialNode, UiMaterial, UiMaterialPlugin};

use super::nouns::{self, Nouns, Part, Picture, Run, Tone};
use super::{Banner, Deed, Faded, Within, asked_words, ok_button};
use crate::action_panel::Pictures;
use crate::appearance::{Appearance, BannerArt, Face, SceneLook};
use crate::fonts::UiFonts;
use crate::panel_art::{BONE, GOLD, INK, made_light_color};
use crate::status_board::{EMBLEM, GLOW};
use crate::warm::Warm;

/// The words' sizes, in pixels at a window 1080 tall: a seat's label, a phase's words, who sits
/// there, the game's words, and what the seat is asked.
const TITLE: f32 = 27.0;
const TITLE_LARGE: f32 = 34.0;
const TITLE_GREAT: f32 = 54.0;
const UNDER: f32 = 15.0;
const UNDER_GREAT: f32 = 19.0;
const LINE: f32 = 17.5;
const ASKED: f32 = 16.0;
/// The button under a turn that is over: its picture, its word, and how far under the words.
const OK: f32 = 52.0;
const OK_WORD: f32 = 19.0;
const OK_TOP: f32 = 10.0;
/// How wide the game's words and the icon beside them may be before they wrap.
const LINES_WIDTH: f32 = 648.0;
/// The icon beside a selection's words, how far from them it stands, and a picture among them.
const ICON: f32 = 38.0;
const ICON_GAP: f32 = 11.0;
const MARK: f32 = 23.0;
/// A space between two words, against their size: Fira Sans' own.
const SPACE: f32 = 0.265;
/// A piece's portrait within the ring round it.
const PORTRAIT: f32 = 0.82;
/// How far the dark reaches in from the border's ends, past the words' sides and under them.
const GROUND_IN: f32 = 8.0;
const SIDE: f32 = 62.0;
const FOOT: f32 = 40.0;
/// Over how much of its sides and its foot the dark runs out.
const FEATHER: f32 = 84.0;
const FEATHER_FOOT: f32 = 46.0;
/// How dark it is: the interface is blended in linear light, where a dark must hide much of
/// what is under it before it looks dark.
const DARK: f32 = 0.93;
/// How far the light the emblem throws on the dark reaches.
const GLOW_REACH: f32 = 250.0;
/// How strong the light behind the emblem is.
const GLOW_BEHIND: f32 = 0.55;
/// How far the border's ends sway, a share of its height.
const SWAY: f32 = 0.030;
/// How long the border takes to come out of the emblem, in seconds.
const REACH: f32 = 0.60;

/// The shaders and their renderers.
pub struct ArtPlugin;

const LIMB: &str = "shaders/banner_limb.wesl";
const GROUND: &str = "shaders/banner_ground.wesl";
const SCENE: &str = "shaders/banner_scene.wesl";

impl Plugin for ArtPlugin {
    fn build(&self, app: &mut App) {
        let files = app
            .world_mut()
            .resource_mut::<bevy::asset::io::embedded::EmbeddedAssetRegistry>();
        for (name, bytes) in [
            (LIMB, include_bytes!("limb.wesl").as_slice()),
            (GROUND, include_bytes!("ground.wesl").as_slice()),
            (SCENE, include_bytes!("scene.wesl").as_slice()),
        ] {
            files.insert_asset(std::path::PathBuf::new(), std::path::Path::new(name), bytes);
        }
        app.add_plugins((
            UiMaterialPlugin::<Limb>::default(),
            UiMaterialPlugin::<Ground>::default(),
            UiMaterialPlugin::<Scene>::default(),
        ));
    }
}

/// The border: a picture in greys drawn in a seat's paint, moving (`limb.wesl`).
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Limb {
    #[uniform(0)]
    pub limb: LimbUniform,
    #[texture(1)]
    #[sampler(2)]
    pub picture: Handle<Image>,
}

#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
pub struct LimbUniform {
    pub tones: [Vec4; 5],
    pub motion: Vec4,
}

impl UiMaterial for Limb {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(LIMB).into())
    }
}

/// The dark under the words (`ground.wesl`).
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Ground {
    #[uniform(0)]
    pub ground: GroundUniform,
}

#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
pub struct GroundUniform {
    pub ink: Vec4,
    pub glow: Vec4,
    pub shape: Vec4,
}

impl UiMaterial for Ground {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(GROUND).into())
    }
}

/// A phase's scene (`BannerArt::scenes`): a picture and the lights that move over it
/// (`scene.wesl`).
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Scene {
    #[uniform(0)]
    pub scene: SceneUniform,
    #[texture(1)]
    #[sampler(2)]
    pub picture: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    pub lights: Handle<Image>,
}

#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
pub struct SceneUniform {
    /// What its lights shine in, linear.
    pub light: Vec4,
    /// How far it has come (0 to 1), how shown it is (0 to 1), and whether it has lights.
    pub motion: Vec4,
}

impl UiMaterial for Scene {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SCENE).into())
    }
}

/// The five paints a picture in greys is drawn in for a seat's: its ink, its shade (towards
/// violet, as a cel's shadow is), its body, its light and its shine, sRGB. A dark paint's body is
/// brought up a little, so that it reads on the dark. (The script that draws a border shows it
/// in these.)
pub fn tones(paint: Color) -> [Vec3; 5] {
    let c = paint.to_srgba();
    let p = Vec3::new(c.red, c.green, c.blue);
    let full = p / p.max_element().max(1e-3);
    [
        (p * 0.10).lerp(Vec3::new(0.03, 0.02, 0.05), 0.5),
        (p * 0.50).lerp(Vec3::new(0.13, 0.07, 0.28), 0.38),
        p.lerp(full * 0.80, 0.5),
        (full * 0.94).lerp(Vec3::ONE, 0.20),
        full.lerp(Vec3::ONE, 0.80),
    ]
}

/// How large a banner is drawn: at 1 in a window 1080 pixels tall, with its height, and no wider
/// than its room.
pub fn scale(height: f32, room: f32, art: &BannerArt) -> f32 {
    let fits = room / art.border_size[0].max(1.0);
    (height / 1080.0).clamp(0.8, 2.5).min(fits).max(0.4)
}

/// How far out the border has come, and whose it is: it comes out of the emblem as a banner
/// begins where none was, and as another seat's (or a phase's) takes its place.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Motion {
    since: f32,
    whose: Option<Option<u32>>,
}

impl Motion {
    /// `dt` seconds on, with `whose` banner showing, or none.
    pub fn step(&mut self, dt: f32, whose: Option<Option<u32>>) {
        if whose.is_none() || whose != self.whose {
            self.since = 0.0;
            self.whose = whose;
        } else {
            self.since += dt;
        }
    }

    /// How far out it is, from 0 to 1: quickly at first, a little past where it comes to rest,
    /// and back.
    pub fn reach(&self) -> f32 {
        let x = (self.since / REACH).clamp(0.0, 1.0) - 1.0;
        1.0 + 1.9 * x * x * x + 0.9 * x * x
    }
}

/// The picture beside a selection's words, and how it is shown.
#[derive(Debug, Clone, PartialEq)]
pub enum Icon {
    /// As it is.
    Tile(String),
    /// A piece's portrait, round, in the look's ring.
    Portrait(String),
}

/// The icon of what a selection did, from what the look has: the banner's own for its action,
/// the action panel's, the cover of the book it names (in its seat's `folio` of the codex), what
/// the panel marks its choice with, or else the portrait of the piece it names (`portrait`: a
/// piece's picture, by its kind).
pub fn icon(
    look: &Appearance,
    deed: &Deed,
    folio: Option<&str>,
    portrait: impl Fn(&str) -> Option<String>,
) -> Option<Icon> {
    let art = look.banner.as_ref()?.art.as_ref()?;
    if deed.action.is_empty() {
        return None;
    }
    if let Some(file) = art.icons.get(&deed.action) {
        return Some(Icon::Tile(file.clone()));
    }
    let piece = |id: &str| (!id.is_empty()).then(|| portrait(id)).flatten();
    if let Some(panel) = &look.action_panel {
        let of = panel
            .icons
            .iter()
            .find(|i| i.actions.contains(&deed.action));
        if let Some(icon) = of {
            if let Some(file) = &icon.picture {
                return Some(Icon::Tile(file.clone()));
            }
            let named = icon.pieces.get(&deed.action).map(String::as_str);
            if let Some(file) = piece(&deed.piece).or_else(|| piece(named?)) {
                return Some(Icon::Portrait(file));
            }
        }
        if let Some(file) = panel.pictures.get(&deed.action) {
            return Some(Icon::Tile(file.clone()));
        }
    }
    let covers = look.status.as_ref().map(|s| &s.card);
    if let Some(file) = covers
        .filter(|_| !deed.piece.is_empty())
        .and_then(|c| c.picture(folio, &deed.piece))
    {
        return Some(Icon::Tile(file.clone()));
    }
    let marks = look.action_panel.as_ref().map(|p| &p.marks);
    marks
        .and_then(|m| m.get(&deed.action))
        .map(|file| Icon::Tile(file.clone()))
        .or_else(|| piece(&deed.piece).map(Icon::Portrait))
}

/// What a banner's art is drawn with: the look and its art, the fonts and the pictures, the
/// table's nouns, each seat's paint, and the banner's scale.
pub(super) struct Kit<'a> {
    pub look: &'a Appearance,
    pub art: &'a BannerArt,
    pub fonts: &'a UiFonts,
    pub server: Option<&'a AssetServer>,
    pub pictures: &'a mut Pictures,
    pub limbs: Option<&'a mut Assets<Limb>>,
    pub grounds: Option<&'a mut Assets<Ground>>,
    pub scenes: Option<&'a mut Assets<Scene>>,
    pub nouns: &'a Nouns,
    pub paint: &'a dyn Fn(u32) -> Color,
    /// The icon of each of the banner's lines, where it has one.
    pub icons: Vec<Option<Icon>>,
    /// The seat's color, by which the look has its emblem.
    pub color: Option<String>,
    pub s: f32,
}

impl Kit<'_> {
    pub(super) fn picture(&mut self, file: &str) -> Handle<Image> {
        self.pictures.get(self.server, file)
    }

    pub(super) fn face(&self, size: f32) -> TextFont {
        match self.art.face {
            Face::Sans => self.fonts.semibold(size),
            Face::Serif => self.fonts.serif(size),
        }
    }

    /// The paint a banner is drawn in: its seat's, or the look's for a phase's, else gold.
    fn paint_of(&self, banner: &Banner) -> Color {
        match (banner.paints.first(), self.art.paint) {
            (Some(paint), _) => *paint,
            (None, Some([r, g, b])) => Color::srgb(r, g, b),
            (None, None) => GOLD,
        }
    }
}

/// Draws a banner in the look's art.
pub(super) fn draw(root: &mut ChildSpawnerCommands, kit: &mut Kit, banner: &Banner) {
    let s = kit.s;
    let paint = kit.paint_of(banner);
    let [border_width, border_height] = kit.art.border_size;
    let width = border_width * s;
    let scene = banner.phase.as_ref().and_then(|p| kit.art.scenes.get(p));
    let own = scene.and_then(|s| s.paint);
    let paint = own.map_or(paint, |[r, g, b]| Color::srgb(r, g, b));
    // A scene has its line where its foot meets the words, and no emblem.
    let (line, ring) = match scene {
        Some(scene) => (scene.line * s, 0.0),
        None => (kit.art.border_line * s, kit.art.medallion_size * s),
    };
    root.spawn((
        Name::new("Banner"),
        Node {
            width: px(width),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect {
                top: px((line - ring / 2.0).max(0.0)),
                bottom: px(FOOT * s),
                left: px(SIDE * s),
                right: px(SIDE * s),
            },
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|b| {
        ground(b, kit, paint, line, None);
        match scene {
            Some(look) => scenery(b, kit, look, paint, width, None),
            None => {
                border(b, kit, paint, vec2(width, border_height * s));
                medallion(b, kit, banner, paint, ring);
            }
        }
        words(b, kit, banner, paint);
    });
}

/// The dark from the border's line down: a banner's, or one that stands (`stands`: how far of the
/// way out of its middle it has come).
pub(super) fn ground(
    b: &mut ChildSpawnerCommands,
    kit: &mut Kit,
    paint: Color,
    line: f32,
    stands: Option<f32>,
) {
    let s = kit.s;
    let place = Node {
        position_type: PositionType::Absolute,
        left: px(GROUND_IN * s),
        right: px(GROUND_IN * s),
        top: px(line),
        bottom: px(0),
        ..default()
    };
    let ink = LinearRgba::rgb(0.0035, 0.003, 0.0055);
    let light = made_light_color(paint).to_linear() * 0.045;
    match kit.grounds.as_deref_mut() {
        Some(grounds) => {
            let ground = grounds.add(Ground {
                ground: GroundUniform {
                    ink: Vec4::new(ink.red, ink.green, ink.blue, DARK),
                    glow: Vec4::new(light.red, light.green, light.blue, GLOW_REACH * s),
                    shape: Vec4::new(
                        FEATHER * s,
                        FEATHER_FOOT * s,
                        stands.unwrap_or(0.0),
                        f32::from(stands.is_some()),
                    ),
                },
            });
            let mut node = b.spawn((place, MaterialNode(ground), Pickable::IGNORE));
            if stands.is_some() {
                node.insert(Lasting);
            }
        }
        // Nothing draws it (a test): the dark alone.
        None => {
            b.spawn((
                place,
                BackgroundColor(Color::LinearRgba(ink.with_alpha(DARK))),
                Faded::default(),
                Pickable::IGNORE,
            ));
        }
    }
}

/// The look's border along the top, or a line in the seat's paint where it has none.
fn border(b: &mut ChildSpawnerCommands, kit: &mut Kit, paint: Color, size: Vec2) {
    let art = kit.art;
    let place = Node {
        position_type: PositionType::Absolute,
        left: px(0),
        top: px(0),
        width: px(size.x),
        height: px(size.y),
        ..default()
    };
    let picture = art.border.as_deref().map(|file| kit.picture(file));
    if let (Some(picture), Some(limbs)) = (picture, kit.limbs.as_deref_mut()) {
        let limb = limbs.add(Limb {
            limb: LimbUniform {
                tones: tones(paint).map(|t| t.extend(1.0)),
                motion: Vec4::new(0.0, 0.0, SWAY, 0.0),
            },
            picture,
        });
        b.spawn((place, MaterialNode(limb), Pickable::IGNORE));
        return;
    }
    let s = kit.s;
    b.spawn((
        Node {
            left: px(GROUND_IN * s),
            top: px(art.border_line * s - 2.0 * s),
            width: px(size.x - 2.0 * GROUND_IN * s),
            height: px(4.0 * s),
            ..place
        },
        BackgroundColor(paint),
        Faded::default(),
        Pickable::IGNORE,
    ));
}

/// A phase's scene along the top, in the middle of a banner `width` wide, which fades and comes
/// with it, or stands ([`ground`]).
pub(super) fn scenery(
    b: &mut ChildSpawnerCommands,
    kit: &mut Kit,
    look: &SceneLook,
    paint: Color,
    width: f32,
    stands: Option<f32>,
) {
    let size = Vec2::from(look.size) * kit.s;
    let place = Node {
        position_type: PositionType::Absolute,
        left: px((width - size.x) / 2.0),
        top: px(0),
        width: px(size.x),
        height: px(size.y),
        ..default()
    };
    let picture = kit.picture(&look.picture);
    let lights = look.lights.as_deref().map(|file| kit.picture(file));
    match kit.scenes.as_deref_mut() {
        Some(scenes) => {
            let light = made_light_color(paint).to_linear();
            let scene = scenes.add(Scene {
                scene: SceneUniform {
                    light: light.to_vec4(),
                    motion: Vec4::new(
                        stands.unwrap_or(0.0),
                        f32::from(stands.is_some()),
                        f32::from(lights.is_some()),
                        0.0,
                    ),
                },
                lights: lights.unwrap_or_else(|| picture.clone()),
                picture,
            });
            let mut node = b.spawn((place, MaterialNode(scene), Pickable::IGNORE));
            if stands.is_some() {
                node.insert(Lasting);
            }
        }
        // Nothing draws it (a test): the picture alone.
        None => {
            b.spawn((
                place,
                ImageNode::new(picture),
                Faded::default(),
                Pickable::IGNORE,
            ));
        }
    }
}

/// The seat's emblem, or the phase's, in the status board's medallion, over the border's middle.
fn medallion(
    b: &mut ChildSpawnerCommands,
    kit: &mut Kit,
    banner: &Banner,
    paint: Color,
    size: f32,
) {
    if size <= 0.0 {
        return;
    }
    let status = kit.look.status.as_ref();
    let emblem = match (&banner.phase, &kit.color) {
        (Some(phase), _) => kit.art.phases.get(phase),
        (None, Some(color)) => status.and_then(|s| s.emblems.get(color)),
        _ => None,
    };
    let emblem = emblem.cloned().map(|file| kit.picture(&file));
    let ring = status.and_then(|s| s.medallion.clone());
    let ring = ring.map(|file| kit.picture(&file));
    let glow = status.and_then(|s| s.medallion_glow.clone());
    let glow = glow.map(|file| kit.picture(&file));
    // Something square, this large, over the medallion's middle.
    let square = |across: f32| Node {
        position_type: PositionType::Absolute,
        left: px((size - across) / 2.0),
        top: px((size - across) / 2.0),
        width: px(across),
        height: px(across),
        border_radius: BorderRadius::all(px(across / 2.0)),
        ..default()
    };
    b.spawn((
        Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.0,
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|m| {
        if let Some(glow) = glow {
            m.spawn((
                square(size * GLOW),
                ImageNode::new(glow).with_color(made_light_color(paint).with_alpha(GLOW_BEHIND)),
                Faded::default(),
                Pickable::IGNORE,
            ));
        }
        // What the border shows of itself behind the glass is darkened by a bed of its own.
        let bed = Node {
            border: UiRect::all(px(if ring.is_some() { 0.0 } else { 2.0 * kit.s })),
            ..square(size * if ring.is_some() { 0.9 } else { 1.0 })
        };
        m.spawn((
            bed,
            BackgroundColor(Color::LinearRgba(tone_bed(paint))),
            BorderColor::all(paint),
            Faded::default(),
            Pickable::IGNORE,
        ));
        if let Some(ring) = ring {
            m.spawn((
                square(size),
                ImageNode::new(ring),
                Faded::default(),
                Pickable::IGNORE,
            ));
        }
        match emblem {
            Some(emblem) => m.spawn((
                square(size * EMBLEM),
                ImageNode::new(emblem),
                Faded::default(),
                Pickable::IGNORE,
            )),
            // The seat's dot, large.
            None => m.spawn((
                square(size * EMBLEM * 0.55),
                BackgroundColor(paint),
                Faded::default(),
                Pickable::IGNORE,
            )),
        };
    });
}

/// The bed the emblem lies on: near black, a little of the seat's paint in it.
fn tone_bed(paint: Color) -> LinearRgba {
    let c = paint.to_linear();
    LinearRgba::new(
        c.red * 0.10 + 0.004,
        c.green * 0.10 + 0.004,
        c.blue * 0.10 + 0.008,
        1.0,
    )
}

/// The banner's words: the round, whose it is or the phase, who sits there, what was done, a
/// line for each of the game's beside its icon, and what the seat is asked.
fn words(b: &mut ChildSpawnerCommands, kit: &mut Kit, banner: &Banner, paint: Color) {
    let s = kit.s;
    let shadow = TextShadow {
        offset: Vec2::splat(1.5 * s),
        color: INK,
    };
    let muted = BONE.with_alpha(0.72);
    let plain = |b: &mut ChildSpawnerCommands, text: String, font: TextFont, color, top: f32| {
        b.spawn((
            Text::new(text),
            font,
            TextColor(color),
            TextLayout::justify(Justify::Center),
            shadow,
            Node {
                margin: UiRect::top(px(top * s)),
                ..default()
            },
            Faded::default(),
            Pickable::IGNORE,
        ));
    };
    if let Some(over) = &banner.over {
        let font = kit.face(UNDER * s);
        plain(b, over.to_uppercase(), font, muted, 2.0);
    }
    if !banner.words.is_empty() {
        let title = match (banner.great, banner.large) {
            (true, _) => TITLE_GREAT,
            (_, true) => TITLE_LARGE,
            _ => TITLE,
        };
        let font = kit.face(title * s);
        let color = made_light_color(paint);
        plain(b, banner.words.to_uppercase(), font, color, -3.0);
    }
    if let Some(under) = banner.under.as_ref().filter(|_| banner.great) {
        let color = made_light_color(paint);
        ruled(b, kit, under, color, shadow);
    } else if let Some(under) = &banner.under {
        plain(b, under.clone(), kit.fonts.regular(UNDER * s), muted, -2.0);
    }
    if !banner.lines.is_empty() {
        let runs: Vec<Vec<Run>> = (banner.lines.iter())
            .map(|line| {
                // A heading is all of one paint.
                if nouns::is_heading(&line.words) {
                    return vec![Run::new(&line.words, Tone::Plain)];
                }
                kit.nouns.runs(&line.words, line.by.or(banner.seat))
            })
            .collect();
        for (icon, runs) in kit.icons.iter_mut().zip(&runs) {
            if icon.as_ref().is_some_and(|icon| says(runs, icon)) {
                *icon = None;
            }
        }
        let icons = kit.icons.iter().any(Option::is_some);
        b.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: px(7.0 * s),
                margin: UiRect::top(px(9.0 * s)),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|told| {
            for (n, line) in banner.lines.iter().enumerate() {
                let icon = kit.icons.get(n).cloned().flatten();
                let head = nouns::is_heading(&line.words);
                // A grid, not a flex row: Taffy reckons a flex row's height with its words on one
                // line, and what follows would be laid over the last of a line that wraps.
                let mut columns = vec![GridTrack::auto()];
                if icons && !head {
                    columns.insert(0, GridTrack::auto());
                }
                told.spawn((
                    Node {
                        display: Display::Grid,
                        grid_template_columns: columns,
                        align_items: AlignItems::Center,
                        column_gap: px(ICON_GAP * s),
                        align_self: if head {
                            AlignSelf::Center
                        } else {
                            AlignSelf::Auto
                        },
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|row| {
                    if icons && !head {
                        icon_node(row, kit, icon.as_ref());
                    }
                    let look = Lettering {
                        size: LINE * s,
                        color: if head { GOLD } else { BONE },
                        justify: JustifyContent::FlexStart,
                    };
                    let most = (LINES_WIDTH - if icons { ICON + ICON_GAP } else { 0.0 }) * s;
                    lettered(row, kit, &runs[n], look, most, 0.0);
                });
            }
        });
    }
    if let Some(asked) = &banner.asked {
        let look = Lettering {
            size: ASKED * s,
            color: muted,
            justify: JustifyContent::Center,
        };
        let words = asked_words(banner.asked_of.as_deref(), asked);
        let runs = kit.nouns.runs(&words, banner.seat);
        lettered(b, kit, &runs, look, LINES_WIDTH * s, 7.0 * s);
    }
    if banner.ok {
        ok(b, kit, paint, ok_button(), false);
    }
}

/// Whether a line has this icon among its own words, so that it need not stand beside it.
fn says(runs: &[Run], icon: &Icon) -> bool {
    let Icon::Tile(tile) = icon else {
        return false;
    };
    let file = |run: &Run| match &run.picture {
        Some(Picture::Before(file) | Picture::Instead(file)) => file == tile,
        None => false,
    };
    runs.iter().any(file)
}

/// What stands under a great heading: its words between two rules, each with a gem at its inner
/// end.
fn ruled(b: &mut ChildSpawnerCommands, kit: &Kit, words: &str, color: Color, shadow: TextShadow) {
    let s = kit.s;
    let rule = |row: &mut ChildSpawnerCommands| {
        row.spawn((
            Node {
                width: px(96.0 * s),
                height: px((1.6 * s).max(1.0)),
                ..default()
            },
            BackgroundColor(color.with_alpha(0.55)),
            Faded::default(),
            Pickable::IGNORE,
        ));
    };
    let gem = |row: &mut ChildSpawnerCommands| {
        row.spawn((
            Node {
                width: px(7.0 * s),
                height: px(7.0 * s),
                ..default()
            },
            UiTransform::from_rotation(Rot2::degrees(45.0)),
            BackgroundColor(color),
            Faded::default(),
            Pickable::IGNORE,
        ));
    };
    b.spawn((
        Node {
            align_items: AlignItems::Center,
            column_gap: px(10.0 * s),
            margin: UiRect::top(px(-6.0 * s)),
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|row| {
        rule(row);
        gem(row);
        row.spawn((
            Text::new(words.to_uppercase()),
            kit.face(UNDER_GREAT * s),
            TextColor(BONE),
            TextLayout::no_wrap(),
            shadow,
            Faded::default(),
            Pickable::IGNORE,
        ));
        gem(row);
        rule(row);
    });
}

/// The button that says it has been read: the look's picture with its word beside it. It fades
/// with its banner, unless what it is on stands ([`ground`]).
pub(super) fn ok(
    b: &mut ChildSpawnerCommands,
    kit: &mut Kit,
    paint: Color,
    button: impl Bundle,
    stands: bool,
) {
    let s = kit.s;
    let picture = kit.art.ok.as_deref().map(|file| kit.picture(file));
    let font = kit.face(OK_WORD * s);
    let fades = |mut part: EntityCommands| {
        if !stands {
            part.insert(Faded::default());
        }
    };
    b.spawn((
        button,
        Node {
            align_items: AlignItems::Center,
            column_gap: px(9.0 * s),
            margin: UiRect::top(px(OK_TOP * s)),
            padding: UiRect::axes(px(12.0 * s), px(3.0 * s)),
            flex_shrink: 0.0,
            ..default()
        },
    ))
    .with_children(|button| {
        if let Some(picture) = picture {
            fades(button.spawn((
                Node {
                    width: px(OK * s),
                    height: px(OK * s),
                    flex_shrink: 0.0,
                    ..default()
                },
                ImageNode::new(picture),
                Pickable::IGNORE,
            )));
        }
        fades(button.spawn((
            Text::new("OK"),
            font,
            TextColor(made_light_color(paint)),
            TextShadow {
                offset: Vec2::splat(1.5 * s),
                color: INK,
            },
            Pickable::IGNORE,
        )));
    });
}

/// The icon beside a line, or its place left free: a line that goes on from the one over it.
fn icon_node(row: &mut ChildSpawnerCommands, kit: &mut Kit, icon: Option<&Icon>) {
    let size = ICON * kit.s;
    let place = Node {
        width: px(size),
        height: px(if icon.is_some() { size } else { 0.0 }),
        flex_shrink: 0.0,
        ..default()
    };
    let ring = kit.look.status.as_ref();
    let ring = ring.and_then(|s| s.portrait_ring.clone());
    match icon {
        None => {
            row.spawn((place, Pickable::IGNORE));
        }
        Some(Icon::Tile(file)) => {
            let picture = kit.picture(file);
            row.spawn((
                place,
                ImageNode::new(picture),
                Faded::default(),
                Pickable::IGNORE,
            ));
        }
        Some(Icon::Portrait(file)) => {
            let picture = kit.picture(file);
            let ring = ring.map(|file| kit.picture(&file));
            let across = size * if ring.is_some() { PORTRAIT } else { 1.0 };
            row.spawn((place, Pickable::IGNORE)).with_children(|spot| {
                spot.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px((size - across) / 2.0),
                        top: px((size - across) / 2.0),
                        width: px(across),
                        height: px(across),
                        border_radius: BorderRadius::all(px(across / 2.0)),
                        ..default()
                    },
                    ImageNode::new(picture),
                    Faded::default(),
                    Pickable::IGNORE,
                ));
                if let Some(ring) = ring {
                    spot.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: px(0),
                            top: px(0),
                            width: px(size),
                            height: px(size),
                            ..default()
                        },
                        ImageNode::new(ring),
                        Faded::default(),
                        Pickable::IGNORE,
                    ));
                }
            });
        }
    }
}

/// How a line of the game's words is written.
struct Lettering {
    size: f32,
    color: Color,
    justify: JustifyContent,
}

/// A line's runs laid a word after another, wrapped within `most`: what it names in bold, in its
/// paint, a picture before what the look has one for. A node for each word, since a line may be
/// broken between any two and never between a picture and its word, which Bevy's own pictures
/// among words allow.
fn lettered(
    parent: &mut ChildSpawnerCommands,
    kit: &mut Kit,
    runs: &[Run],
    look: Lettering,
    most: f32,
    top: f32,
) {
    let s = kit.s;
    let regular = kit.fonts.regular(look.size);
    let bold = kit.fonts.semibold(look.size);
    let shadow = TextShadow {
        offset: Vec2::splat(1.2 * s),
        color: INK,
    };
    parent
        .spawn((
            Node {
                flex_wrap: FlexWrap::Wrap,
                align_items: AlignItems::Center,
                justify_content: look.justify,
                margin: UiRect::top(px(top)),
                max_width: px(most),
                // As wide as its words, to the last bit: a hair less, and the last would wrap.
                flex_shrink: 0.0,
                ..default()
            },
            Within { inset: 0.0, most },
            Pickable::IGNORE,
        ))
        .with_children(|line| {
            let words = nouns::words(runs);
            for (n, word) in words.iter().enumerate() {
                // The space after a word is its own margin, not the row's gap: Taffy adds a row's
                // gaps up apart, in floats that may come out a hair over the row they made.
                let space = if n + 1 < words.len() { SPACE } else { 0.0 };
                let after = UiRect::right(px(look.size * space));
                let written = |tone: &Tone| match tone {
                    Tone::Plain => (regular.clone(), look.color),
                    Tone::Seat(seat) => (bold.clone(), made_light_color((kit.paint)(*seat))),
                    Tone::Bold => (bold.clone(), Color::WHITE),
                };
                // Letters that touch are one text, whatever they are written in.
                let spell = |spot: &mut ChildSpawnerCommands, letters: &[Part], margin| {
                    let mut parts = letters.iter().filter_map(|part| match part {
                        Part::Letters(words, tone) => {
                            let (font, color) = written(tone);
                            Some((words.clone(), font, TextColor(color), Faded::default()))
                        }
                        Part::Picture(_) => None,
                    });
                    let Some((first, font, color, faded)) = parts.next() else {
                        return;
                    };
                    let rest: Vec<_> = parts.collect();
                    spot.spawn((
                        Text::new(first),
                        font,
                        color,
                        faded,
                        TextLayout::no_wrap(),
                        shadow,
                        Node {
                            margin,
                            flex_shrink: 0.0,
                            ..default()
                        },
                        Pickable::IGNORE,
                    ))
                    .with_children(|text| {
                        for (words, font, color, faded) in rest {
                            text.spawn((TextSpan::new(words), font, color, faded));
                        }
                    });
                };
                let pictured = |part: &Part| matches!(part, Part::Picture(_));
                if !word.0.iter().any(pictured) {
                    spell(line, &word.0, after);
                    continue;
                }
                line.spawn((
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: px(3.0 * s),
                        margin: after,
                        flex_shrink: 0.0,
                        ..default()
                    },
                    Pickable::IGNORE,
                ))
                .with_children(|spot| {
                    for parts in word.0.chunk_by(|a, b| !pictured(a) && !pictured(b)) {
                        let Part::Picture(file) = &parts[0] else {
                            spell(spot, parts, UiRect::ZERO);
                            continue;
                        };
                        // No taller than its line, however large the picture.
                        let over = (MARK - look.size * 1.2 / s).max(0.0) * s / 2.0;
                        spot.spawn((
                            Node {
                                width: px(MARK * s),
                                height: px(MARK * s),
                                margin: UiRect::vertical(px(-over)),
                                flex_shrink: 0.0,
                                ..default()
                            },
                            ImageNode::new(kit.pictures.get(kit.server, file)),
                            Faded::default(),
                            Pickable::IGNORE,
                        ));
                    }
                });
            }
        });
}

/// The nodes of one of the art's shaders that are a banner's: not those kept warm.
pub(super) type Drawn<'w, 's, M> =
    Query<'w, 's, &'static MaterialNode<M>, (Without<Warm>, Without<Lasting>)>;

/// Something in the art that is no banner's and does not fade with one: a battle's card
/// (`fight.rs`), which stands as long as it is wanted.
#[derive(Component)]
pub struct Lasting;

/// Keeps a node of each of the art's shaders in the window, see-through, so that their pipelines
/// are compiled before the first banner (`warm.rs`), whose border is there from the start.
pub(super) fn warm(
    commands: &mut Commands,
    picture: Handle<Image>,
    limbs: &mut Assets<Limb>,
    grounds: &mut Assets<Ground>,
    scenes: &mut Assets<Scene>,
) {
    let scene = Scene {
        scene: SceneUniform {
            light: Vec4::ZERO,
            motion: Vec4::ZERO,
        },
        picture: picture.clone(),
        lights: picture.clone(),
    };
    let small = Node {
        position_type: PositionType::Absolute,
        width: px(2),
        height: px(2),
        ..default()
    };
    let limb = Limb {
        limb: LimbUniform {
            tones: [Vec4::ZERO; 5],
            motion: Vec4::new(1.0, 0.0, 0.0, 0.0),
        },
        picture,
    };
    let ground = Ground {
        ground: GroundUniform {
            ink: Vec4::ZERO,
            glow: Vec4::ONE,
            shape: Vec4::new(1.0, 1.0, 1.0, 0.0),
        },
    };
    commands.spawn((
        Name::new("Warm border"),
        Warm::Banners,
        small.clone(),
        MaterialNode(limbs.add(limb)),
        Pickable::IGNORE,
    ));
    commands.spawn((
        Name::new("Warm scene"),
        Warm::Banners,
        small.clone(),
        MaterialNode(scenes.add(scene)),
        Pickable::IGNORE,
    ));
    commands.spawn((
        Name::new("Warm ground"),
        Warm::Banners,
        small,
        MaterialNode(grounds.add(ground)),
        Pickable::IGNORE,
    ));
}

/// Changes the material of each node of one of the art's shaders, where there are renderers.
pub(super) fn paint<M: UiMaterial>(
    nodes: &Drawn<M>,
    all: Option<&mut Assets<M>>,
    change: impl Fn(&mut M),
) {
    let Some(all) = all else {
        return;
    };
    for node in nodes {
        if let Some(mut material) = all.get_mut(&node.0) {
            change(&mut material);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up look with the banner's art, an action panel and a seat's card.
    fn look() -> Appearance {
        Appearance::parse(
            r#"
            games = ["g"]
            [banner]
            phase = "step"
            [banner.phases]
            sow = "Sowing"
            [banner.art]
            [banner.art.icons]
            signal = "signal.png"
            [[action_panel.icons]]
            actions = ["march", "ride"]
            picture = "march.png"
            [[action_panel.icons]]
            actions = ["muster"]
            pieces = { muster = "squire" }
            [action_panel.pictures]
            burn = "burn.png"
            signal = "other.png"
            [action_panel.marks]
            study = "mark.png"
            [status]
            [status.card.pictures]
            "red/embers" = "embers.png"
            "#,
        )
        .unwrap()
    }

    fn deed(action: &str, piece: &str) -> Deed {
        Deed {
            action: action.into(),
            piece: piece.into(),
            color: String::new(),
        }
    }

    #[test]
    fn a_selection_s_icon_is_the_one_the_look_has_for_it_already() {
        let look = look();
        let of = |action: &str, piece: &str| {
            icon(&look, &deed(action, piece), Some("red"), |piece| {
                (piece != "ghost").then(|| format!("{piece}.png"))
            })
        };
        let tile = |file: &str| Some(Icon::Tile(file.into()));
        let portrait = |file: &str| Some(Icon::Portrait(file.into()));
        assert_eq!(of("ride", "knight"), tile("march.png"), "the panel's icon");
        assert_eq!(of("burn", ""), tile("burn.png"), "its picture of a choice");
        assert_eq!(
            of("signal", ""),
            tile("signal.png"),
            "the banner's own first"
        );
        // An icon with no picture is the piece's: the one named, or the look's for the choice.
        assert_eq!(of("muster", "knight"), portrait("knight.png"));
        assert_eq!(of("muster", ""), portrait("squire.png"));
        // A book of the seat's by its cover, then the panel's mark, then a piece's portrait.
        assert_eq!(of("learn", "embers"), tile("embers.png"));
        assert_eq!(of("study", "knight"), tile("mark.png"));
        assert_eq!(of("fall", "knight"), portrait("knight.png"));
        assert_eq!(of("fall", "ghost"), None);
        assert_eq!(of("done", ""), None);
        assert_eq!(of("", "knight"), None, "nothing says what it was");
        let bare = Appearance::parse("games = [\"g\"]").unwrap();
        assert_eq!(icon(&bare, &deed("ride", ""), None, |_| None), None);
    }

    #[test]
    fn a_paint_s_tones_go_from_its_ink_to_its_shine() {
        let bright = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        for paint in [
            Color::srgb(0.18, 0.44, 0.71),
            Color::srgb(0.70, 0.20, 0.17),
            Color::srgb(0.95, 0.95, 0.95),
            Color::srgb(0.08, 0.08, 0.10),
        ] {
            let all = tones(paint);
            for pair in all.windows(2) {
                assert!(bright(pair[0]) < bright(pair[1]), "{paint:?}: {all:?}");
            }
            assert!(bright(all[0]) < 0.12, "ink is dark in any paint");
            assert!(bright(all[4]) > 0.75, "and shine light");
            assert!(
                all.iter()
                    .all(|c| c.min_element() >= 0.0 && c.max_element() <= 1.0)
            );
        }
        let black = tones(Color::BLACK);
        assert!(black.iter().all(|c| c.is_finite()), "{black:?}");
    }

    #[test]
    fn a_banner_grows_with_the_window_and_keeps_to_its_room() {
        let art = look().banner.unwrap().art.unwrap();
        assert_eq!(scale(1080.0, 1500.0, &art), 1.0);
        assert_eq!(scale(2160.0, 3000.0, &art), 2.0);
        assert_eq!(scale(600.0, 1500.0, &art), 0.8, "never too small to read");
        assert_eq!(scale(1080.0, 390.0, &art), 0.5, "but as narrow as its room");
        assert_eq!(scale(1080.0, f32::INFINITY, &art), 1.0, "a headset's panel");
    }

    #[test]
    fn the_border_comes_out_again_as_another_seat_s_takes_its_place() {
        let mut motion = Motion::default();
        motion.step(0.1, Some(Some(1)));
        assert_eq!(motion.reach(), 0.0, "a banner begins with none of it out");
        motion.step(REACH / 2.0, Some(Some(1)));
        assert!(motion.reach() > 0.5, "quickly at first");
        motion.step(REACH, Some(Some(1)));
        assert_eq!(motion.reach(), 1.0);
        // The same seat's next banner leaves it out; another's, or a phase's, begins anew.
        motion.step(0.1, Some(Some(1)));
        assert_eq!(motion.reach(), 1.0);
        motion.step(0.1, Some(None));
        assert_eq!(motion.reach(), 0.0);
        motion.step(REACH, Some(None));
        motion.step(0.1, None);
        motion.step(0.1, Some(None));
        assert_eq!(motion.reach(), 0.0, "and after none has shown");
    }
}
