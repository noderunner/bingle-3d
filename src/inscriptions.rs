//! Words written on things on the table: a title and the words under it, set in the
//! interface's typeface into a picture of their own, which a flat square lying on the thing's
//! face shows (`slates.rs`: what a slab's places and its tablets say). The words are a game's
//! own, any length and any letters, which the engraved glyphs of `coordinates.rs` (figures
//! and small letters) cannot be.
//!
//! - **How**: for each inscription asked for, a camera of this module's draws a node of Bevy's
//!   interface (the words, centred, as large as fill the room: [`fit`]) into an image for a
//!   few frames, and then goes with its node: the image keeps what was drawn, and costs
//!   nothing more. A few are written each frame ([`AT_ONCE`]), so a table that asks for many
//!   at once does not stall. Those begun in the run's first seconds are drawn until
//!   [`WARM_UP`] after the first: the first time words are drawn into a picture, the drawing of
//!   them is made ready over some frames, and a camera gone by then would leave its picture
//!   blank.
//! - **Kept**: an inscription asked for again (the same words, as large) is the same picture
//!   and the same material, for as long as the client runs; a game has few of them.
//!
//! [`fit`] has no Bevy systems in it.

use std::collections::{HashMap, VecDeque};
use std::time::Duration;

use bevy::camera::{ClearColorConfig, ImageRenderTarget, RenderTarget};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::text::{Justify, LineBreak};

use crate::fonts::UiFonts;

pub struct InscriptionsPlugin;

impl Plugin for InscriptionsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Inscriptions>()
            .add_systems(Update, (finish, write).chain());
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

/// How much nearer than they are words are drawn: the stone under them, a breath away, would
/// show through them in patches where it is looked at from far off.
const DEPTH_BIAS: f32 = 1000.0;

/// The room round the words, against the picture's width.
const PAD: f32 = 0.06;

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
    written: HashMap<Inscription, Handle<StandardMaterial>>,
    waiting: VecDeque<(Inscription, Handle<Image>)>,
    /// When the run's first inscription began to be written, and how long its cameras draw.
    first: Option<Duration>,
    warm_up: Duration,
}

impl Default for Inscriptions {
    fn default() -> Self {
        Self {
            written: HashMap::new(),
            waiting: VecDeque::new(),
            first: None,
            warm_up: WARM_UP,
        }
    }
}

impl Inscriptions {
    /// The material an inscription is shown in: see-through but for its words, lit as what
    /// it lies on is. Kept, so the same inscription asked for again is the same; one not yet
    /// written is written in a frame or two, and shows nothing until it is.
    pub fn material(
        &mut self,
        inscription: &Inscription,
        images: &mut Assets<Image>,
        materials: &mut Assets<StandardMaterial>,
    ) -> Handle<StandardMaterial> {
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
        let made = materials.add(StandardMaterial {
            base_color_texture: Some(image.clone()),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.95,
            reflectance: 0.2,
            // Drawn over the stone they lie on, however far off it is looked at from.
            depth_bias: DEPTH_BIAS,
            ..default()
        });
        self.written.insert(inscription.clone(), made.clone());
        self.waiting.push_back((inscription.clone(), image));
        made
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

/// An inscription being written: the camera drawing it, its node, and the frames left.
#[derive(Component)]
struct Writer {
    node: Entity,
    left: u8,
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
        let pad = px(inscription.pixels.x as f32 * PAD);
        let centred = TextLayout::new(Justify::Center, LineBreak::WordBoundary);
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
                    row_gap: px(words_size * 0.45),
                    overflow: Overflow::clip(),
                    ..default()
                },
            ))
            .with_children(|node| {
                if title_size > 0.0 {
                    node.spawn((
                        Text::new(inscription.title.clone()),
                        fonts.semibold(title_size),
                        ink,
                        centred,
                    ));
                }
                if words_size > 0.0 {
                    node.spawn((
                        Text::new(inscription.words.clone()),
                        fonts.regular(words_size),
                        ink,
                        centred,
                    ));
                }
            })
            .id();
        commands.entity(camera).insert(Writer {
            node,
            left: FRAMES,
            until,
        });
    }
}

/// Takes away each camera that has drawn its inscription for long enough, with its node.
fn finish(
    mut commands: Commands,
    mut writers: Query<(Entity, &mut Writer)>,
    time: Res<Time<Real>>,
) {
    for (camera, mut writer) in &mut writers {
        if writer.left == 0 && time.elapsed() >= writer.until {
            commands.entity(writer.node).despawn();
            commands.entity(camera).despawn();
        } else {
            writer.left = writer.left.saturating_sub(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .insert_resource(UiFonts::for_test())
            .add_plugins(InscriptionsPlugin);
        app.world_mut().resource_mut::<Inscriptions>().warm_up = Duration::ZERO;
        app
    }

    fn ask(app: &mut App, inscription: &Inscription) -> Handle<StandardMaterial> {
        let world = app.world_mut();
        world.resource_scope(|world, mut inscriptions: Mut<Inscriptions>| {
            world.resource_scope(|world, mut images: Mut<Assets<Image>>| {
                let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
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
            let materials = app.world().resource::<Assets<StandardMaterial>>();
            materials
                .get(&made)
                .unwrap()
                .base_color_texture
                .clone()
                .unwrap()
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
}
