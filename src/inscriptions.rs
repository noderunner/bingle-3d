//! Words written on things on the table: a title and the words under it, set in the
//! interface's typeface into a picture of their own, which a flat square lying on the thing's
//! face shows (`slates.rs`: what a slab's places and its tablets say). The words are a game's
//! own, any length and any letters, which the engraved glyphs of `coordinates.rs` (figures
//! and small letters) cannot be.
//!
//! - **How**: for each inscription asked for, a camera of this module's draws a node of Bevy's
//!   interface (the words, centred, as large as fill the room: [`fit`]) into an image for a
//!   few frames, and then goes with its node: the image keeps what was drawn, and costs
//!   nothing more. `fit` reckons from how many characters there are; once the words are laid
//!   out, they are made as large again as the room they took says they may be ([`refit`]),
//!   twice at the most, so many words fill the face as few do.
//! - **Shown**: by a material of ours ([`WordsMaterial`], `inscriptions/words.wesl`), a
//!   `StandardMaterial` in the ink's paint, lit as what the words lie on is, that takes the mean
//!   of a grid of samples of the picture across each pixel: the picture has no smaller copies
//!   of itself, and one sample of it, drawn smaller than it is, would break the letters up. So
//!   the words looked at are written in a picture larger than they are seen, and read sharp. A few are written each frame ([`AT_ONCE`]), so a table that asks for many
//!   at once does not stall. Those begun in the run's first seconds are drawn until
//!   [`WARM_UP`] after the first: the first time words are drawn into a picture, the drawing of
//!   them is made ready over some frames, and a camera gone by then would leave its picture
//!   blank. Whenever they are begun, they are drawn until the renderer is done compiling
//!   ([`COMPILES`] at the most).
//! - **Kept**: an inscription asked for again (the same words, as large) is the same picture
//!   and the same material, for as long as the client runs; a game has few of them. What is shown may be
//!   had again in a larger picture ([`Inscriptions::sharper`]), for a thing that comes nearer.
//!
//! [`fit`] and [`refit`] have no Bevy systems in them.

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Duration;

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::{ClearColorConfig, ImageRenderTarget, RenderTarget};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, TextureFormat};
use bevy::shader::ShaderRef;
use bevy::text::{Justify, LineBreak, TextLayoutInfo};

use crate::card_pictures::Waiting;
use crate::fonts::UiFonts;

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/words.wesl";

pub struct InscriptionsPlugin;

impl Plugin for InscriptionsPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("inscriptions/words.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<WordsMaterial>::default());
        add_systems(app);
    }
}

/// The inscriptions' resource and systems, without what draws them (which a test's app has
/// not).
fn add_systems(app: &mut App) {
    app.init_resource::<Inscriptions>()
        .add_systems(Update, (refit_words, finish, write).chain());
}

/// Words written with no renderer, each in its few frames.
#[cfg(test)]
pub fn add_for_test(app: &mut App) {
    app.add_plugins(AssetPlugin::default())
        .init_asset::<Image>()
        .init_asset::<WordsMaterial>()
        .insert_resource(UiFonts::for_test());
    add_systems(app);
    app.world_mut().resource_mut::<Inscriptions>().warm_up = Duration::ZERO;
}

/// What words on the table are shown in.
pub type WordsMaterial = ExtendedMaterial<StandardMaterial, Words>;

/// What it adds to a `StandardMaterial` in the ink's paint: the picture of the words, whose
/// alpha says where they are.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, PartialEq)]
pub struct Words {
    #[texture(100)]
    #[sampler(101)]
    pub picture: Handle<Image>,
}

impl MaterialExtension for Words {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }
}

/// How many inscriptions begin to be written in one frame, at most.
pub const AT_ONCE: usize = 6;

/// How many frames an inscription's camera draws before it goes: the words are laid out in
/// the first, and drawn in those after.
const FRAMES: u8 = 3;

/// How long after the run's first inscription began to be written its cameras, and those begun
/// meanwhile, go on drawing: long enough for the drawing of words into a picture to be made
/// ready (its shaders compiled) on a slow machine.
pub const WARM_UP: Duration = Duration::from_secs(4);
/// How long after that an inscription goes on being drawn at the most, for pipelines that are still
/// being compiled: on a slow or a busy computer the text's own was not ready, and a picture taken
/// down by the clock alone stayed empty for the run.
const COMPILES: Duration = Duration::from_secs(30);

/// How much nearer than they are words are drawn: the stone under them, a breath away, would
/// show through them in patches where it is looked at from far off.
const DEPTH_BIAS: f32 = 1000.0;

/// The room round the words, against the picture's width.
const PAD: f32 = 0.04;

/// How wide a character of the typeface is on average, and how tall a line is, against its
/// size; what [`fit`] reckons with, a little over what the face needs.
const CHAR: f32 = 0.5;
const LINE: f32 = 1.28;

/// How much larger a title is than the words under it, at most.
const TITLE: f32 = 1.45;

/// What is written, how large its picture is, and the paint it is written in: an
/// inscription, and the key it is kept by.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Inscription {
    pub title: String,
    pub words: String,
    /// The picture's size in pixels: across, and from top to bottom.
    pub pixels: UVec2,
    /// The paint, as sRGB bytes.
    pub ink: [u8; 3],
}

impl Inscription {
    /// The words `title` and `words` in a picture as wide as `across` pixels and as much
    /// smaller from top to bottom as `room` (across, top to bottom) says, in `ink`.
    pub fn new(title: &str, words: &str, room: [f32; 2], across: u32, ink: Color) -> Self {
        let high = (across as f32 * room[1] / room[0].max(1e-6)).round();
        let ink = ink.to_srgba().to_u8_array();
        Inscription {
            title: title.to_string(),
            words: words.to_string(),
            pixels: UVec2::new(across.max(8), (high as u32).clamp(8, across.max(8) * 4)),
            ink: [ink[0], ink[1], ink[2]],
        }
    }
}

/// The inscriptions asked for: each one's picture and the material that shows it, and those
/// still to be written.
#[derive(Resource)]
pub struct Inscriptions {
    written: HashMap<Inscription, Handle<Image>>,
    shown: HashMap<Inscription, Handle<WordsMaterial>>,
    waiting: VecDeque<(Inscription, Handle<Image>)>,
    /// The pictures whose cameras are done.
    done: HashSet<AssetId<Image>>,
    /// When the run's first inscription began to be written, and how long its cameras draw.
    first: Option<Duration>,
    warm_up: Duration,
}

impl Default for Inscriptions {
    fn default() -> Self {
        Self {
            written: HashMap::new(),
            shown: HashMap::new(),
            waiting: VecDeque::new(),
            done: HashSet::new(),
            first: None,
            warm_up: WARM_UP,
        }
    }
}

impl Inscriptions {
    /// The picture an inscription is written in. Kept, so the same inscription asked for again
    /// is the same; one not yet written is written in a frame or two, and is clear until it is.
    pub fn picture(
        &mut self,
        inscription: &Inscription,
        images: &mut Assets<Image>,
    ) -> Handle<Image> {
        if let Some(made) = self.written.get(inscription) {
            return made.clone();
        }
        let image = Image::new_target_texture(
            inscription.pixels.x,
            inscription.pixels.y,
            TextureFormat::Rgba8UnormSrgb,
            None,
        );
        let image = images.add(image);
        self.written.insert(inscription.clone(), image.clone());
        self.waiting.push_back((inscription.clone(), image.clone()));
        image
    }

    /// The material an inscription is shown in: see-through but for its words, in its ink, lit
    /// as what it lies on is ([`WordsMaterial`]). Kept, as its picture is.
    pub fn material(
        &mut self,
        inscription: &Inscription,
        images: &mut Assets<Image>,
        materials: &mut Assets<WordsMaterial>,
    ) -> Handle<WordsMaterial> {
        if let Some(made) = self.shown.get(inscription) {
            return made.clone();
        }
        let picture = self.picture(inscription, images);
        let [r, g, b] = inscription.ink;
        let made = materials.add(WordsMaterial {
            base: StandardMaterial {
                base_color: Color::srgb_u8(r, g, b),
                alpha_mode: AlphaMode::Blend,
                // Ink, matt: no shine over it that would grey it.
                perceptual_roughness: 1.0,
                reflectance: 0.0,
                // Drawn over the stone they lie on, however far off it is looked at from.
                depth_bias: DEPTH_BIAS,
                ..default()
            },
            extension: Words { picture },
        });
        self.shown.insert(inscription.clone(), made.clone());
        made
    }

    /// The material for the words that `shown` shows, in a picture `across` pixels wide: asked for the first
    /// time it is begun, and there is none until it is written, so that they are never seen blank.
    pub fn sharper(
        &mut self,
        shown: &Handle<WordsMaterial>,
        across: u32,
        images: &mut Assets<Image>,
        materials: &mut Assets<WordsMaterial>,
    ) -> Option<Handle<WordsMaterial>> {
        let (said, _) = self.shown.iter().find(|(_, made)| *made == shown)?;
        let mut said = said.clone();
        let high = said.pixels.y as f32 * across as f32 / said.pixels.x as f32;
        said.pixels = UVec2::new(across, high.round() as u32);
        let made = self.material(&said, images, materials);
        (self.done.contains(&self.written[&said].id())).then_some(made)
    }

    /// How many inscriptions are still to be written.
    #[cfg(test)]
    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }
}

/// The sizes, in pixels, of a title and of the words under it that fill a picture of
/// `pixels` without running over: the title on one line no wider than the room and at most
/// [`TITLE`] times the words, which fill what is left under it. Reckoned from how many
/// characters there are, not measured: a little room is left over.
pub fn fit(title: &str, words: &str, pixels: UVec2) -> (f32, f32) {
    let pad = pixels.x as f32 * PAD;
    let wide = (pixels.x as f32 - 2.0 * pad).max(1.0);
    let high = (pixels.y as f32 - 2.0 * pad).max(1.0);
    // A line broken where the words say leaves half a line empty on average.
    let breaks = words.matches('\n').count() as f32;
    let count = |s: &str| s.chars().filter(|c| !c.is_control()).count() as f32;
    let largest = high / 4.0;
    let smallest = high / 40.0;
    let body = |room: f32| {
        let chars = count(words);
        if chars == 0.0 {
            return 0.0;
        }
        // Each character takes `CHAR` by `LINE` of its size squared; a broken line takes
        // half a line of characters more.
        let mut size = (wide * room / (chars * CHAR * LINE)).sqrt();
        for _ in 0..3 {
            let per_line = wide / (CHAR * size);
            size = (wide * room / ((chars + breaks * per_line / 2.0) * CHAR * LINE)).sqrt();
        }
        (size * 0.92).clamp(smallest, largest)
    };
    if count(title) == 0.0 {
        return (0.0, body(high));
    }
    let first = body(high * 0.8).max(smallest);
    let title_size = (first * TITLE)
        .min(wide / (count(title) * CHAR * 1.1))
        .min(largest * 1.2);
    let under = high - title_size * LINE * 1.25;
    // The words never larger than the title over them.
    let words = body(under.max(high * 0.3)).min(title_size / 1.15);
    (title_size, words)
}

/// How many times words laid out are made larger or smaller to fill their room, at the most.
pub const REFITS: u8 = 2;

/// How much of the room the words are made to fill, as [`refit`] reckons: a little is left,
/// since a line breaks differently at another size.
const FILL: f32 = 0.96;

/// The sizes of a title and the words under it, made again from the room their layout took:
/// `used`, its height in pixels, and `widest`, its widest line, in a picture whose room inside
/// the padding is `room` (across, down). Words that wrap take room as their size squared (as
/// many more lines as each is longer), a title on one line as its size; so the words grow as the
/// square root of the room they have against what they took, or shrink where they ran over. A
/// line wider than the room (a word that cannot be broken) shrinks them all as much. The words
/// are never larger than a quarter of the room's height, nor than the title over them less a
/// little, as [`fit`] has it. `None` where the change would be too small to matter.
pub fn refit(
    (title, words): (f32, f32),
    (used, widest): (f32, f32),
    room: Vec2,
) -> Option<(f32, f32)> {
    if used <= 0.0 || room.x <= 0.0 || room.y <= 0.0 {
        return None;
    }
    let tall = (room.y * FILL / used).sqrt();
    let wide = if widest > room.x {
        room.x / widest
    } else {
        f32::INFINITY
    };
    let by = tall.min(wide);
    if (by - 1.0).abs() < 0.03 {
        return None;
    }
    let largest = room.y / 4.0;
    let new_title = if title > 0.0 {
        (title * by).min(largest * 1.2)
    } else {
        0.0
    };
    let mut new_words = (words * by).min(largest);
    if new_title > 0.0 {
        new_words = new_words.min(new_title / 1.15);
    }
    let moved = |was: f32, now: f32| (now - was).abs() > was * 0.02;
    (moved(words, new_words) || moved(title, new_title)).then_some((new_title, new_words))
}

/// An inscription being written: the camera drawing it, its node and its two lines of words
/// (where it has them), the sizes they are written at, the frames left, and how many more times
/// they may be made to fill their room.
#[derive(Component)]
struct Writer {
    picture: AssetId<Image>,
    node: Entity,
    title: Option<Entity>,
    words: Option<Entity>,
    sizes: (f32, f32),
    room: Vec2,
    left: u8,
    refits: u8,
    /// Not before this, in the run's real time: the warm-up's end.
    until: Duration,
}

/// Begins to write the inscriptions waiting, a few a frame: a camera drawing a node of their
/// words into each one's picture.
fn write(
    mut commands: Commands,
    mut inscriptions: ResMut<Inscriptions>,
    fonts: Option<Res<UiFonts>>,
    time: Res<Time<Real>>,
) {
    let Some(fonts) = fonts else {
        return;
    };
    if inscriptions.waiting.is_empty() {
        return;
    }
    let now = time.elapsed();
    let until = *inscriptions.first.get_or_insert(now) + inscriptions.warm_up;
    for _ in 0..AT_ONCE {
        let Some((inscription, image)) = inscriptions.waiting.pop_front() else {
            break;
        };
        let picture = image.id();
        let camera = commands
            .spawn((
                Name::new("Camera of an inscription"),
                Camera2d,
                Camera {
                    // Before the cameras whose pictures show it.
                    order: -6,
                    clear_color: ClearColorConfig::Custom(Color::NONE),
                    ..default()
                },
                RenderTarget::Image(ImageRenderTarget {
                    handle: image,
                    scale_factor: 1.0,
                }),
            ))
            .id();
        let [r, g, b] = inscription.ink;
        let ink = TextColor(Color::srgb_u8(r, g, b));
        let (title_size, words_size) =
            fit(&inscription.title, &inscription.words, inscription.pixels);
        let pad = inscription.pixels.x as f32 * PAD;
        let room = (inscription.pixels.as_vec2() - Vec2::splat(2.0 * pad)).max(Vec2::ONE);
        let pad = px(pad);
        let centred = TextLayout::new(Justify::Center, LineBreak::WordBoundary);
        let (mut title, mut words) = (None, None);
        let node = commands
            .spawn((
                Name::new("Inscription"),
                UiTargetCamera(camera),
                Node {
                    width: percent(100),
                    height: percent(100),
                    padding: UiRect::all(pad),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    row_gap: px(words_size * GAP),
                    overflow: Overflow::clip(),
                    ..default()
                },
            ))
            .with_children(|node| {
                if title_size > 0.0 {
                    title = Some(
                        node.spawn((
                            Text::new(inscription.title.clone()),
                            fonts.semibold(title_size),
                            ink,
                            centred,
                        ))
                        .id(),
                    );
                }
                if words_size > 0.0 {
                    words = Some(
                        node.spawn((
                            Text::new(inscription.words.clone()),
                            fonts.regular(words_size),
                            ink,
                            centred,
                        ))
                        .id(),
                    );
                }
            })
            .id();
        commands.entity(camera).insert(Writer {
            picture,
            node,
            title,
            words,
            sizes: (title_size, words_size),
            room,
            left: FRAMES,
            refits: REFITS,
            until,
        });
    }
}

/// Makes the words of each inscription being written as large as the room their layout took
/// says they may be ([`refit`]), once they are laid out; drawn again for its frames after.
fn refit_words(
    mut writers: Query<&mut Writer>,
    laid: Query<&TextLayoutInfo>,
    mut fonts: Query<&mut TextFont>,
    mut nodes: Query<&mut Node>,
) {
    for mut writer in &mut writers {
        if writer.refits == 0 {
            continue;
        }
        let parts = [writer.title, writer.words];
        let sizes: Vec<Vec2> = parts
            .iter()
            .flatten()
            .filter_map(|e| laid.get(*e).ok().map(|l| l.size))
            .collect();
        if sizes.len() != parts.iter().flatten().count() || sizes.iter().any(|s| s.y <= 0.0) {
            // Not laid out yet.
            continue;
        }
        let gap = writer.sizes.1 * GAP;
        let used = sizes.iter().map(|s| s.y).sum::<f32>() + gap * (sizes.len() - 1) as f32;
        let widest = sizes.iter().map(|s| s.x).fold(0.0, f32::max);
        writer.refits -= 1;
        let Some((title, words)) = refit(writer.sizes, (used, widest), writer.room) else {
            writer.refits = 0;
            continue;
        };
        writer.sizes = (title, words);
        for (part, size) in [(writer.title, title), (writer.words, words)] {
            if let Some(mut font) = part.and_then(|e| fonts.get_mut(e).ok()) {
                font.font_size = FontSize::Px(size);
            }
        }
        if let Ok(mut node) = nodes.get_mut(writer.node) {
            node.row_gap = px(words * GAP);
        }
        writer.left = FRAMES;
    }
}

/// The room between a title and the words under it, against the words' size.
const GAP: f32 = 0.45;

/// Takes away each camera that has drawn its inscription for long enough, with its node. While the
/// renderer is still compiling, what a camera draws may be missing from its picture, so its frames
/// are counted from when it is done ([`COMPILES`] at the most).
fn finish(
    mut commands: Commands,
    mut inscriptions: ResMut<Inscriptions>,
    mut writers: Query<(Entity, &mut Writer)>,
    time: Res<Time<Real>>,
    waiting: Option<Res<Waiting>>,
) {
    let compiling = waiting.is_some_and(|w| w.any());
    for (camera, mut writer) in &mut writers {
        if compiling && time.elapsed() < writer.until + COMPILES {
            writer.left = FRAMES;
        } else if writer.left == 0 && time.elapsed() >= writer.until {
            commands.entity(writer.node).despawn();
            commands.entity(camera).despawn();
            inscriptions.done.insert(writer.picture);
        } else {
            writer.left = writer.left.saturating_sub(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        add_for_test(&mut app);
        app
    }

    fn ask(app: &mut App, inscription: &Inscription) -> Handle<WordsMaterial> {
        let world = app.world_mut();
        world.resource_scope(|world, mut inscriptions: Mut<Inscriptions>| {
            world.resource_scope(|world, mut images: Mut<Assets<Image>>| {
                let mut materials = world.resource_mut::<Assets<WordsMaterial>>();
                inscriptions.material(inscription, &mut images, &mut materials)
            })
        })
    }

    fn writers(app: &mut App) -> usize {
        app.world_mut().query::<&Writer>().iter(app.world()).count()
    }

    #[test]
    fn an_inscription_is_drawn_once_by_a_camera_that_then_goes() {
        let mut app = app();
        let said = Inscription::new("Title", "Words.", [0.03, 0.02], 300, Color::BLACK);
        assert_eq!(said.pixels, UVec2::new(300, 200));
        let made = ask(&mut app, &said);
        // Asked for again, the same; another is another.
        assert_eq!(ask(&mut app, &said), made);
        let other = Inscription::new("Title", "Other words.", [0.03, 0.02], 300, Color::BLACK);
        assert_ne!(ask(&mut app, &other), made);
        assert_eq!(app.world().resource::<Inscriptions>().waiting(), 2);
        // Its picture is the material's, as large as asked.
        let image = {
            let materials = app.world().resource::<Assets<WordsMaterial>>();
            let material = materials.get(&made).unwrap();
            // In its ink, matt, the picture saying only where the words are.
            assert_eq!(material.base.base_color, Color::srgb_u8(0, 0, 0));
            assert_eq!(material.base.base_color_texture, None);
            assert_eq!(material.base.reflectance, 0.0);
            material.extension.picture.clone()
        };
        let size = app
            .world()
            .resource::<Assets<Image>>()
            .get(&image)
            .unwrap()
            .size();
        assert_eq!(size, UVec2::new(300, 200));
        app.update();
        assert_eq!(app.world().resource::<Inscriptions>().waiting(), 0);
        assert_eq!(writers(&mut app), 2);
        let texts = app
            .world_mut()
            .query::<&Text>()
            .iter(app.world())
            .map(|t| t.0.clone())
            .collect::<Vec<_>>();
        assert!(texts.contains(&"Other words.".to_string()), "{texts:?}");
        for _ in 0..FRAMES {
            app.update();
        }
        assert_eq!(writers(&mut app), 2, "still drawing");
        app.update();
        app.update();
        assert_eq!(writers(&mut app), 0);
        assert_eq!(
            app.world_mut().query::<&Text>().iter(app.world()).count(),
            0
        );
    }

    #[test]
    fn the_same_words_are_had_in_a_larger_picture_once_that_is_written() {
        let mut app = app();
        let small = Inscription::new("Title", "Words.", [0.03, 0.02], 300, Color::BLACK);
        let made = ask(&mut app, &small);
        let sharper = |app: &mut App, shown: &Handle<WordsMaterial>| {
            let shown = shown.clone();
            let ask = move |mut all: ResMut<Inscriptions>,
                            mut images: ResMut<Assets<Image>>,
                            mut materials: ResMut<Assets<WordsMaterial>>| {
                all.sharper(&shown, 900, &mut images, &mut materials)
            };
            app.world_mut().run_system_once(ask).unwrap()
        };
        assert_eq!(sharper(&mut app, &made), None, "not written yet");
        for _ in 0..(FRAMES + 3) {
            app.update();
        }
        let large = sharper(&mut app, &made).expect("written");
        assert_ne!(large, made);
        let same = Inscription::new("Title", "Words.", [0.03, 0.02], 900, Color::BLACK);
        assert_eq!(ask(&mut app, &same), large);
        assert_eq!(
            sharper(&mut app, &Handle::default()),
            None,
            "no inscription"
        );
    }

    #[test]
    fn in_the_first_seconds_of_a_run_an_inscription_is_drawn_until_the_warm_up_is_over() {
        let mut app = app();
        app.world_mut().resource_mut::<Inscriptions>().warm_up = Duration::from_secs(1);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(100),
        ));
        app.update();
        ask(
            &mut app,
            &Inscription::new("", "Early", [1.0, 1.0], 64, Color::BLACK),
        );
        for _ in 0..(FRAMES + 3) {
            app.update();
        }
        assert_eq!(writers(&mut app), 1, "drawn for its frames, and on");
        for _ in 0..10 {
            app.update();
        }
        assert_eq!(writers(&mut app), 0, "gone once the warm-up is over");
        // One begun after it draws only its frames.
        ask(
            &mut app,
            &Inscription::new("", "Later", [1.0, 1.0], 64, Color::BLACK),
        );
        for _ in 0..(FRAMES + 3) {
            app.update();
        }
        assert_eq!(writers(&mut app), 0);
    }

    #[test]
    fn an_inscription_is_drawn_until_the_renderer_has_compiled_what_draws_it() {
        let mut app = app();
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(100),
        ));
        let waiting = Waiting::default();
        app.insert_resource(waiting.clone());
        app.update();
        waiting.set(2);
        ask(
            &mut app,
            &Inscription::new("", "Slow", [1.0, 1.0], 64, Color::BLACK),
        );
        for _ in 0..(FRAMES as usize * 5) {
            app.update();
        }
        assert_eq!(writers(&mut app), 1, "its picture may be empty still");
        waiting.set(0);
        for _ in 0..FRAMES {
            app.update();
        }
        assert_eq!(writers(&mut app), 1, "its frames count from here");
        app.update();
        app.update();
        assert_eq!(writers(&mut app), 0);
        // One that is never done does not keep it for ever.
        waiting.set(1);
        ask(
            &mut app,
            &Inscription::new("", "Stuck", [1.0, 1.0], 64, Color::BLACK),
        );
        for _ in 0..(COMPILES.as_millis() / 100 + 20) {
            app.update();
        }
        assert_eq!(writers(&mut app), 0);
    }

    #[test]
    fn a_few_are_begun_each_frame() {
        let mut app = app();
        for i in 0..(AT_ONCE + 2) {
            ask(
                &mut app,
                &Inscription::new("", &format!("{i}"), [1.0, 1.0], 64, Color::BLACK),
            );
        }
        app.update();
        assert_eq!(writers(&mut app), AT_ONCE);
        assert_eq!(app.world().resource::<Inscriptions>().waiting(), 2);
        app.update();
        assert_eq!(app.world().resource::<Inscriptions>().waiting(), 0);
    }

    #[test]
    fn words_are_as_large_as_fill_the_picture_and_no_larger() {
        let room = UVec2::new(640, 420);
        let long = "Kill and/or Devour 2 enemy units in a battle. (Both kill requirements \
                    can be met in one battle by killing or devouring 3 or more.)";
        let (_, few) = fit("", "Win.", room);
        let (_, many) = fit("", long, room);
        assert!(many < few, "{many} {few}");
        // Few words are no larger than a quarter of the room's height.
        assert!(few <= (420.0 - 2.0 * 640.0 * PAD) / 4.0 + 1e-3);
        // Many fill it without running over: the characters' room is within the picture's.
        let inner = (640.0 * (1.0 - 2.0 * PAD)) * (420.0 - 2.0 * 640.0 * PAD);
        let needs = long.len() as f32 * CHAR * many * LINE * many;
        assert!(needs < inner && needs > inner * 0.5, "{needs} {inner}");
        // A title is larger than the words under it, but fits on one line.
        let (title, words) = fit("Seek and Destroy", "Pre-Battle\nMove them all here.", room);
        assert!(
            title > words && title <= words * TITLE + 1e-3,
            "{title} {words}"
        );
        assert!(16.0 * CHAR * title <= 640.0 * (1.0 - 2.0 * PAD));
        // Breaks in the words take room of their own.
        let (_, broken) = fit("", "a\nb\nc\nd\ne\nf\ng\nh\ni\nj", room);
        let (_, whole) = fit("", "a b c d e f g h i j", room);
        assert!(broken < whole, "{broken} {whole}");
        assert_eq!(fit("", "", room), (0.0, 0.0));
    }

    #[test]
    fn words_laid_out_are_made_to_fill_their_room() {
        let room = Vec2::new(600.0, 380.0);
        // Laid out, they took half the room's height: they grow by about the square root of
        // twice, and fill it.
        let (title, words) = refit((30.0, 20.0), (190.0, 560.0), room).unwrap();
        let by = words / 20.0;
        assert!((by - (2.0 * FILL).sqrt()).abs() < 0.01, "{by}");
        assert!((title / 30.0 - by).abs() < 0.01);
        // They ran over: smaller.
        let (_, words) = refit((30.0, 20.0), (500.0, 560.0), room).unwrap();
        assert!(words < 20.0);
        // A word wider than the room: smaller by as much, however short they are.
        let (_, words) = refit((0.0, 40.0), (100.0, 900.0), room).unwrap();
        assert!((words - 40.0 * 600.0 / 900.0).abs() < 0.01, "{words}");
        // Nearly full already: left as they are.
        assert_eq!(refit((30.0, 20.0), (380.0 * FILL, 560.0), room), None);
        // Few words never grow past a quarter of the room's height, nor past the title.
        let (title, words) = refit((60.0, 40.0), (60.0, 200.0), room).unwrap();
        assert!(words <= room.y / 4.0 + 1e-3);
        assert!(words <= title / 1.15 + 1e-3, "{title} {words}");
        assert_eq!(refit((30.0, 20.0), (0.0, 0.0), room), None, "not laid out");
    }
}
