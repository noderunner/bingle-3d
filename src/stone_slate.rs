//! A slate of stone in the air that is written on: how a headset tells the player something, as a
//! thing of the table and not a pane of glass (`slab_tooltip.rs`, `wheel_slate.rs`).
//!
//! It is the slab the look lays beside the seats (`slates.rs`: its own model in its own material, as
//! large as it is asked for), a dark tablet laid in it over its places (`models/slate_tablet.glb`, its
//! shape Sculta's), with a band in the player's paint, and on the tablet's field an interface drawn by a
//! camera of its own (`world_panel.rs`). A game whose look has no slab has a plain one of dark stone.
//!
//! **Whoever has one made ([`make`]) says where it is and when it is shown** ([`show`]), and fills its
//! face with nodes given its camera (`UiTargetCamera`). It stands about its own middle, its face towards
//! +z and its top towards +y, as a panel of `world_panel.rs` does; [`facing`] turns it to somebody.
//!
//! [`Shape`], [`facing`], [`on_foot`], [`stands_so`], [`stands_at`], [`stretched`] and [`spans`] have no Bevy
//! systems in them.

use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;

use crate::camera::OrbitCamera;
use crate::ray_pointer::OfInterface;
use crate::slates::Slate;
use crate::vr_hud::HudHead;
use crate::vr_panels::InHeadset;
use crate::world_panel::{self, Hung};

/// The tablet, its parts `body` and `trim`.
pub const TABLET: &str = "models/slate_tablet.glb";

/// The tablet's sizes, in its model's metres (`assets-src/sculta/slate_tablet.sculta`): its side, half
/// its field's, and how high the field's floor is.
const SIDE: f32 = 0.04;
const FIELD: f32 = 0.0176;
const FLOOR: f32 = 0.0011;
/// How much of the slab shows round the tablet, in the same metres: what of the look's slab is outside
/// its places.
const RIM: f32 = 0.0053;
/// How thick a slab that is not the look's is.
const THICK: f32 = 0.005;
/// How far the tablet is set in the stone, and how far over the field's floor its face is drawn.
const SET_IN: f32 = 0.0003;
const LIES_OVER: f32 = 0.00025;
/// How steeply a slate leans back at the most: its rise against its run.
const STEEPEST: f32 = 4.0;
/// What is drawn where the interface draws nothing: the tablet's own dark.
pub const GROUND: Color = Color::srgb(0.052, 0.054, 0.07);
/// The band of a tablet that is in nobody's paint.
pub const BRONZE: Color = Color::srgb(0.6, 0.55, 0.45);

/// How large a slate is, and its face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    /// Its face in the interface's own pixels, how large one is in metres, and how many of the
    /// picture's there are to each.
    pub pixels: UVec2,
    pub metres: f32,
    pub scale: f32,
    /// How large its stone and its tablet are drawn against their models: how broad its rim is.
    pub grain: f32,
}

impl Shape {
    /// How large its face is, in metres.
    pub fn face(&self) -> Vec2 {
        self.pixels.as_vec2() * self.metres
    }

    /// How large the tablet in it is: its face, and the band and the lip round that.
    pub fn tablet(&self) -> Vec2 {
        self.face() + Vec2::splat((SIDE - 2.0 * FIELD) * self.grain)
    }

    /// How large the whole of it is.
    pub fn whole(&self) -> Vec2 {
        self.tablet() + Vec2::splat(2.0 * RIM * self.grain)
    }

    /// How far in front of the slate's middle its face is.
    pub fn front(&self) -> f32 {
        (FLOOR - SET_IN + LIES_OVER) * self.grain
    }
}

/// A slate: what is moved and shown, and its face.
#[derive(Debug, Clone, Copy)]
pub struct Made {
    pub node: Entity,
    pub hung: Hung,
    /// The stone, which nothing points at unless it is made `Pickable` as it is made, and which a section
    /// over another has with it; and the band (`Trim`).
    pub stone: Entity,
    pub trim: Entity,
}

/// The stone of a slate: how large it is to be, across and up, how large it is drawn against its model, and
/// how far its middle is over that of the tablet laid in it first ([`make_over`]).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
struct Stone {
    whole: Vec2,
    grain: f32,
    up: f32,
}

/// The slab it wears now: none is the plain one.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
struct Wears(Option<AssetId<Mesh>>);

/// The band of a slate's tablet, in the paint of whoever it is for.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Trim(pub Color);

/// The part of the tablet's model a mesh is waiting for, and how much longer it is each way.
#[derive(Component, Debug, Clone, PartialEq)]
struct Cut {
    model: Handle<Mesh>,
    by: Vec2,
}

pub struct StoneSlatePlugin;

impl Plugin for StoneSlatePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (cut_tablets, wear_stone, paint_trims));
    }
}

/// What a slate is made with.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Making<'w> {
    images: ResMut<'w, Assets<Image>>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    server: Option<Res<'w, AssetServer>>,
}

impl Making<'_> {
    /// A part of one of the client's models, for something that is laid on a slate.
    pub fn part(&self, model: &'static str, name: &str) -> Handle<Mesh> {
        (self.server.as_ref())
            .map(|server| crate::assets::load_part(server, model, name))
            .unwrap_or_default()
    }

    pub fn mesh(&mut self, mesh: Mesh) -> Handle<Mesh> {
        self.meshes.add(mesh)
    }

    pub fn material(&mut self, material: StandardMaterial) -> Handle<StandardMaterial> {
        self.materials.add(material)
    }
}

/// Makes a slate, hidden, at the world's origin.
pub fn make(commands: &mut Commands, making: &mut Making, name: &str, shape: Shape) -> Made {
    let node = commands
        .spawn((
            Name::new(name.to_string()),
            OfInterface,
            Transform::default(),
            Visibility::Hidden,
        ))
        .id();
    let stone = commands
        .spawn((
            Name::new("Its stone"),
            Stone {
                whole: shape.whole(),
                grain: shape.grain,
                up: 0.0,
            },
            Transform::default(),
            Visibility::default(),
            Pickable::IGNORE,
            ChildOf(node),
        ))
        .id();
    let (hung, trim) = lay_tablet(commands, making, node, shape);
    Made {
        node,
        hung,
        stone,
        trim,
    }
}

/// Makes a second tablet in the stone of a slate of shape `its`, joined to the top edge of the first: a
/// section over it, as wide, and the stone as much taller. It goes with that slate and is hidden as it is,
/// but its face is a camera's of its own, which `show` turns on and off.
pub fn make_over(
    commands: &mut Commands,
    making: &mut Making,
    name: &str,
    shape: Shape,
    (slate, its): (Made, Shape),
) -> Made {
    let tall = shape.tablet().y;
    let node = commands
        .spawn((
            Name::new(name.to_string()),
            Transform::from_xyz(0.0, (its.tablet().y + tall) / 2.0, 0.0),
            Visibility::Hidden,
            ChildOf(slate.node),
        ))
        .id();
    commands.entity(slate.stone).insert(Stone {
        whole: its.whole() + Vec2::new(0.0, tall),
        grain: its.grain,
        up: tall / 2.0,
    });
    let (hung, trim) = lay_tablet(commands, making, node, shape);
    Made {
        node,
        hung,
        stone: slate.stone,
        trim,
    }
}

/// The table's things lie face up (+y), their far side −z: stood up, their face is towards +z.
pub fn stood() -> Quat {
    Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)
}

/// A tablet of this shape on `node`, in the stone there: its face, and its band.
fn lay_tablet(
    commands: &mut Commands,
    making: &mut Making,
    node: Entity,
    shape: Shape,
) -> (Hung, Entity) {
    let Making {
        images,
        meshes,
        materials,
        server,
    } = making;
    let look = world_panel::Look {
        size: shape.pixels,
        scale: shape.scale,
        metres: shape.metres,
        background: GROUND,
    };
    let hung = world_panel::hang_in(commands, images, meshes, materials, look, |image| {
        // Lit as the stone round it is, and with a light of its own, so that it is read in a dim room.
        StandardMaterial {
            base_color: Color::linear_rgb(0.6, 0.6, 0.6),
            base_color_texture: Some(image.clone()),
            emissive: LinearRgba::gray(0.6),
            emissive_texture: Some(image),
            perceptual_roughness: 0.8,
            reflectance: 0.1,
            ..default()
        }
    });
    let grain = shape.grain;
    let by = shape.tablet() / grain - Vec2::splat(SIDE);
    let tablet = commands
        .spawn((
            Name::new("Its tablet"),
            // A hair in the stone, so that no light is seen under it.
            Transform::from_xyz(0.0, 0.0, -SET_IN * grain)
                .with_rotation(stood())
                .with_scale(Vec3::splat(grain)),
            Visibility::default(),
            ChildOf(node),
        ))
        .id();
    let mut trim = tablet;
    for part in ["body", "trim"] {
        let model = server
            .as_ref()
            .map(|server| crate::assets::load_part(server, TABLET, part))
            .unwrap_or_default();
        let mut made = commands.spawn((
            Name::new(format!("The tablet's {part}")),
            Cut { model, by },
            Transform::default(),
            Visibility::default(),
            Pickable::IGNORE,
            ChildOf(tablet),
        ));
        if part == "trim" {
            trim = made.insert(Trim(BRONZE)).id();
        } else {
            made.insert(MeshMaterial3d(materials.add(dark(GROUND))));
        }
    }
    commands.entity(hung.quad).insert((
        Transform::from_xyz(0.0, 0.0, shape.front()),
        Visibility::Inherited,
        ChildOf(node),
    ));
    (hung, trim)
}

/// A dark stone.
pub fn dark(paint: Color) -> StandardMaterial {
    StandardMaterial {
        base_color: paint,
        perceptual_roughness: 0.6,
        reflectance: 0.25,
        ..default()
    }
}

/// Where a slate of this shape is, drawn `large` times its size, that stands with its foot at `foot`, leaning
/// back until its face is towards `eyes`.
pub fn on_foot(foot: Vec3, shape: Shape, eyes: Vec3, large: f32) -> Transform {
    leaning(foot, shape.whole().y * large, eyes).with_scale(Vec3::splat(large))
}

/// The same for anything `tall`, at its own size.
pub fn leaning(foot: Vec3, tall: f32, eyes: Vec3) -> Transform {
    let mut at = Transform::from_translation(foot);
    // Its middle is where its lean puts it, and its lean is from there: a few times is near enough.
    for _ in 0..4 {
        at.rotation = facing(eyes - at.translation);
        at.translation = foot + at.rotation * Vec3::Y * tall / 2.0;
    }
    at
}

/// How far past the board's far edge the foot is of what stands across it, and how far over the slab, in metres.
const BEYOND: f32 = 0.04;
const OVER: f32 = 0.05;

/// Where a slate of this shape, drawn `large` times its size, stands past the far edge of a board of this
/// outline (x, z), leaning back to face `eyes`: it hides nothing of the board from them, and is out of the
/// hands' way. Nowhere with no board.
pub fn stands_so(shape: Shape, large: f32, outline: &[Vec2], eyes: Vec3) -> Option<Transform> {
    Some(stands_at(shape.whole() * large, outline, eyes)?.with_scale(Vec3::splat(large)))
}

/// The same for anything of this size, in metres.
pub fn stands_at(size: Vec2, outline: &[Vec2], eyes: Vec3) -> Option<Transform> {
    let far = outline.iter().map(|p| p.y).reduce(f32::min)?;
    let (left, right) = outline
        .iter()
        .fold((f32::MAX, f32::MIN), |(l, r), p| (l.min(p.x), r.max(p.x)));
    let foot = Vec3::new((left + right) / 2.0, OVER, far - BEYOND);
    let mut at = leaning(foot, size.y, eyes);
    // Turned to somebody at a side, its nearer end would be over the board: it stands further off for them.
    let half = size / 2.0;
    let near = [-half.x, half.x].map(|x| (at.rotation * Vec3::new(x, -half.y, 0.0)).z);
    let over = at.translation.z + near[0].max(near[1]) - foot.z;
    at.translation.z -= over.max(0.0);
    Some(at)
}

/// How fast a slate turns after the eyes (a share of the way a second).
const FOLLOWS: f32 = 7.0;

/// The slates' places, and what shows them.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Places<'w, 's> {
    places: Query<'w, 's, &'static mut Transform, Without<OrbitCamera>>,
    cameras: Query<'w, 's, &'static mut Camera>,
    seen: Query<'w, 's, &'static mut Visibility>,
}

impl Places<'_, '_> {
    /// Has a slate where it is wanted, as far as it has come, `passed` seconds on: there at once as it comes,
    /// and after that following softly.
    pub fn put(&mut self, made: Made, wanted: Option<Transform>, coming: Coming, passed: f32) {
        let drawn = coming.drawn();
        let already = (self.cameras.get(made.hung.camera)).is_ok_and(|c| c.is_active);
        if let (Some(wanted), Ok(mut at)) = (wanted, self.places.get_mut(made.node))
            && drawn
        {
            let share = if already {
                1.0 - (-FOLLOWS * passed).exp()
            } else {
                1.0
            };
            at.translation = at.translation.lerp(wanted.translation, share);
            at.rotation = at.rotation.slerp(wanted.rotation, share);
            at.scale = wanted.scale * coming.size();
        }
        show(made, drawn, &mut self.cameras, &mut self.seen);
    }
}

/// Shows a slate or hides it; the camera of its face draws only while it is shown.
pub fn show(
    made: Made,
    shown: bool,
    cameras: &mut Query<&mut Camera>,
    seen: &mut Query<&mut Visibility>,
) {
    if let Ok(mut camera) = cameras.get_mut(made.hung.camera)
        && camera.is_active != shown
    {
        camera.is_active = shown;
    }
    let wanted = if shown {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    if let Ok(mut visibility) = seen.get_mut(made.node)
        && *visibility != wanted
    {
        *visibility = wanted;
    }
}

/// How long a slate takes to come or go, how much smaller it is as it does, and how many frames its face
/// is drawn before it is seen.
const COMES: f32 = 0.14;
const SMALLER: f32 = 0.12;
const DRAWN: u8 = 2;

/// How far a slate has come, 0 to 1, and how many frames of its face are still to be drawn first.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Coming {
    come: f32,
    draws: u8,
}

impl Coming {
    /// It `passed` seconds on, wanted or not.
    pub fn step(self, wanted: bool, passed: f32) -> Self {
        if wanted && self == Coming::default() {
            return Coming {
                come: 0.0,
                draws: DRAWN,
            };
        }
        if self.draws > 1 {
            return Coming {
                draws: self.draws - 1,
                ..self
            };
        }
        let by = if wanted { passed } else { -passed } / COMES;
        Coming {
            come: (self.come + by).clamp(0.0, 1.0),
            draws: 0,
        }
    }

    /// Whether its face is drawn: some frames before it is seen.
    pub fn drawn(&self) -> bool {
        self.come > 0.0 || self.draws > 0
    }

    /// How large it is, against its size; too small to see while its face is first drawn.
    pub fn size(&self) -> f32 {
        if self.come == 0.0 {
            return 0.001;
        }
        1.0 - SMALLER * (1.0 - crate::panel_art::ease_out(self.come))
    }
}

/// Where the player's eyes are, and how their head is turned: the headset's, or in the window the
/// camera's.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Eyes<'w, 's> {
    head: Option<Res<'w, HudHead>>,
    headset: Option<Res<'w, InHeadset>>,
    cameras: Query<'w, 's, &'static Transform, With<OrbitCamera>>,
}

impl Eyes<'_, '_> {
    pub fn at(&self) -> Option<Transform> {
        if self.headset.as_ref().is_some_and(|h| h.0) {
            return self.head.as_ref()?.0;
        }
        self.cameras.iter().next().copied()
    }
}

/// How something whose face is towards +z is turned to face along `towards`, its top as near up as it
/// may be: never lying quite flat, so that it always has one.
pub fn facing(towards: Vec3) -> Quat {
    let flat = towards.xz().length().max(1e-4);
    let way = Vec3::new(
        towards.x,
        towards.y.clamp(-STEEPEST * flat, STEEPEST * flat),
        towards.z
            + if towards.xz() == Vec2::ZERO {
                flat
            } else {
                0.0
            },
    );
    Transform::default().looking_to(-way, Vec3::Y).rotation
}

/// A mesh wider and deeper `by` so much: its quarters moved apart from its middle, so that its corners
/// and its edges stay as they were made.
pub fn stretched(mesh: &Mesh, by: Vec2) -> Mesh {
    let mut mesh = mesh.clone();
    if let Some(VertexAttributeValues::Float32x3(points)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        for p in points {
            p[0] += by.x / 2.0 * p[0].signum();
            p[2] += by.y / 2.0 * p[2].signum();
        }
    }
    mesh
}

/// The corners of the box a mesh is in, none of an empty one.
pub fn spans(mesh: &Mesh) -> Option<(Vec3, Vec3)> {
    let Some(VertexAttributeValues::Float32x3(points)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return None;
    };
    let all = points.iter().map(|p| Vec3::from(*p));
    all.map(|p| (p, p))
        .reduce(|(a, b), (p, _)| (a.min(p), b.max(p)))
        .filter(|(a, b)| (*b - *a).min_element() > 0.0)
}

/// How a slab that lies on the table in this box (`low` to `high`) is laid in a slate, before it is stood
/// up: `whole` across and deep, its top at nought, `grain` times as thick as it is. One wider than it is
/// deep is turned a quarter where the slate is taller than it is wide.
fn laid((low, high): (Vec3, Vec3), whole: Vec2, grain: f32) -> Transform {
    let size = high - low;
    let turned = (size.x > size.z) != (whole.x > whole.y);
    let across = if turned { whole.yx() } else { whole };
    let scale = Vec3::new(across.x / size.x, grain, across.y / size.z);
    let turn = if turned {
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)
    } else {
        Quat::IDENTITY
    };
    let middle = Vec3::new((low.x + high.x) / 2.0, high.y, (low.z + high.z) / 2.0);
    Transform::from_rotation(turn).with_scale(scale) * Transform::from_translation(-middle)
}

/// Makes each part of a tablet as large as it is asked for, once its model is there.
fn cut_tablets(
    mut commands: Commands,
    waiting: Query<(Entity, &Cut), Without<Mesh3d>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (entity, cut) in &waiting {
        let Some(made) = meshes.get(&cut.model).map(|m| stretched(m, cut.by)) else {
            continue;
        };
        commands.entity(entity).insert(Mesh3d(meshes.add(made)));
    }
}

/// What a slab on the table is drawn with.
type Drawn<'a> = (&'a Mesh3d, &'a MeshMaterial3d<StandardMaterial>);

/// Gives each slate the slab the board has beside the seats, as it comes and goes, or a plain one.
fn wear_stone(
    mut commands: Commands,
    laid_there: Query<Drawn, With<Slate>>,
    stones: Query<(Entity, &Stone, Option<&Wears>, Option<&Pickable>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if stones.is_empty() {
        return;
    }
    let slab = laid_there
        .iter()
        .next()
        .and_then(|(mesh, material)| Some((mesh, material, spans(meshes.get(&mesh.0)?)?)));
    let wanted = Wears(slab.as_ref().map(|(mesh, ..)| mesh.0.id()));
    for (entity, stone, wears, pickable) in &stones {
        if wears == Some(&wanted) {
            continue;
        }
        let stood = Transform::from_xyz(0.0, stone.up, 0.0).with_rotation(stood());
        let (mesh, material, at) = match &slab {
            Some((mesh, material, span)) => (
                (*mesh).clone(),
                (*material).clone(),
                laid(*span, stone.whole, stone.grain),
            ),
            None => {
                let thick = THICK * stone.grain;
                let block = Cuboid::new(stone.whole.x, thick, stone.whole.y);
                (
                    Mesh3d(meshes.add(block)),
                    MeshMaterial3d(materials.add(dark(Color::srgb(0.2, 0.2, 0.21)))),
                    Transform::from_xyz(0.0, -thick / 2.0, 0.0),
                )
            }
        };
        // Drawn by a part of its own, a new one each time. One that is on the screen and is given another
        // material in its place, before that one's pictures are on the graphics card, is not drawn again:
        // of the slab only its outline is seen, all black.
        commands
            .entity(entity)
            .insert(wanted.clone())
            .despawn_related::<Children>()
            .with_child((
                Name::new("The slab it is"),
                mesh,
                material,
                stood * at,
                pickable.copied().unwrap_or(Pickable::IGNORE),
            ));
    }
}

/// Paints the band of each slate's tablet as it is said.
fn paint_trims(
    mut commands: Commands,
    trims: Query<(Entity, &Trim), Changed<Trim>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (entity, trim) in &trims {
        let metal = materials.add(crate::slab_buttons::metal(trim.0));
        commands.entity(entity).insert(MeshMaterial3d(metal));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPE: Shape = Shape {
        pixels: UVec2::new(740, 330),
        metres: 0.0003,
        scale: 1.0,
        grain: 2.0,
    };

    #[test]
    fn a_slate_is_as_large_as_its_face_and_what_is_round_it() {
        assert!((SHAPE.face() - Vec2::new(0.222, 0.099)).length() < 1e-6);
        let band = (SIDE - 2.0 * FIELD) * 2.0;
        assert!((SHAPE.tablet() - SHAPE.face() - Vec2::splat(band)).length() < 1e-6);
        assert!(SHAPE.whole().cmpgt(SHAPE.tablet()).all());
    }

    #[test]
    fn a_slate_is_drawn_before_it_is_seen_and_comes_and_goes() {
        let mut now = Coming::default();
        assert!(!now.step(false, 0.01).drawn());
        now = now.step(true, 0.01);
        assert!(now.drawn() && now.size() < 0.01, "its face first");
        for _ in 0..30 {
            now = now.step(true, 0.01);
        }
        assert_eq!(now.size(), 1.0);
        now = now.step(false, 0.01);
        assert!(now.drawn() && now.size() < 1.0 && now.size() > 0.8);
        for _ in 0..30 {
            now = now.step(false, 0.01);
        }
        assert_eq!(now, Coming::default());
    }

    #[test]
    fn a_slate_faces_the_eyes_and_stands_upright() {
        for to in [
            Vec3::new(0.0, 0.4, 0.5),
            Vec3::new(0.3, 0.2, 0.5),
            Vec3::new(-0.4, 0.1, -0.2),
        ] {
            let turn = facing(to);
            assert!((turn * Vec3::Z).dot(to.normalize()) > 0.999, "{to}");
            assert!((turn * Vec3::X).y.abs() < 1e-5, "level");
            assert!((turn * Vec3::Y).y > 0.0, "its top is up");
        }
        // From straight above it is as steep as it goes, and still the right way up.
        let above = facing(Vec3::Y);
        assert!(above.is_finite() && (above * Vec3::Y).y > 0.1);
        assert!((above * Vec3::Z).y > 0.9);
    }

    #[test]
    fn a_tablet_is_made_larger_and_keeps_its_corners() {
        let block = Cuboid::new(0.04, 0.002, 0.04).mesh().build();
        let larger = stretched(&block, Vec2::new(0.06, 0.02));
        let (low, high) = spans(&larger).unwrap();
        assert!((high - low - Vec3::new(0.1, 0.002, 0.06)).length() < 1e-6);
        assert_eq!(spans(&Rectangle::new(1.0, 1.0).mesh().build()), None);
    }

    #[test]
    fn a_slab_is_laid_as_large_as_the_slate_turned_where_that_is_taller() {
        let span = (Vec3::new(-0.05, 0.0, -0.02), Vec3::new(0.07, 0.005, 0.04));
        for whole in [Vec2::new(0.24, 0.12), Vec2::new(0.2, 0.36)] {
            let at = laid(span, whole, 2.0);
            let corners = [span.0, span.1].map(|p| at.transform_point(p));
            let (low, high) = (corners[0].min(corners[1]), corners[0].max(corners[1]));
            let size = high - low;
            assert!((size.x - whole.x).abs() < 1e-5, "{whole}: {size}");
            assert!((size.z - whole.y).abs() < 1e-5, "{whole}: {size}");
            assert!((high.x + low.x).abs() < 1e-5 && (high.z + low.z).abs() < 1e-5);
            assert!(high.y.abs() < 1e-6 && (low.y + 0.01).abs() < 1e-6);
        }
    }

    #[test]
    fn a_section_over_a_slate_is_in_the_same_stone_which_is_as_much_taller() {
        const OVER: Shape = Shape {
            pixels: UVec2::new(740, 100),
            ..SHAPE
        };
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StoneSlatePlugin))
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_systems(Startup, |mut commands: Commands, mut making: Making| {
                let under = make(&mut commands, &mut making, "A slate", SHAPE);
                make_over(&mut commands, &mut making, "Over it", OVER, (under, SHAPE));
            });
        app.update();
        app.update();
        let world = app.world_mut();
        let (stone, drawn) = world
            .query::<(&Stone, &Children)>()
            .single(world)
            .map(|(stone, drawn)| (*stone, drawn[0]))
            .expect("one stone");
        let at = *world.get::<Transform>(drawn).unwrap();
        let mesh = world.get::<Mesh3d>(drawn).unwrap().0.clone();
        // Its foot is where the slate's own is, and its top as far over the section as over the slate's.
        let (low, high) = spans(world.resource::<Assets<Mesh>>().get(&mesh).unwrap()).unwrap();
        let ends = [low, high].map(|p| at.transform_point(p).y);
        let (foot, top) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
        assert!((foot + SHAPE.whole().y / 2.0).abs() < 1e-5, "{foot}");
        assert!(
            (top - SHAPE.whole().y / 2.0 - OVER.tablet().y).abs() < 1e-5,
            "{top}"
        );
        assert_eq!(stone.whole.x, SHAPE.whole().x);
        // The two tablets meet edge to edge.
        let over = world
            .query::<(&Name, &Transform)>()
            .iter(world)
            .find(|(name, _)| name.as_str() == "Over it")
            .unwrap()
            .1
            .translation
            .y;
        assert!((over - OVER.tablet().y / 2.0 - SHAPE.tablet().y / 2.0).abs() < 1e-6);
    }

    #[test]
    fn a_slate_wears_the_board_s_slab_while_there_is_one() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StoneSlatePlugin))
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>();
        let made = std::sync::Arc::new(std::sync::Mutex::new(None));
        let keep = made.clone();
        app.add_systems(
            Startup,
            move |mut commands: Commands, mut making: Making| {
                *keep.lock().unwrap() = Some(make(&mut commands, &mut making, "A slate", SHAPE));
            },
        );
        app.update();
        app.update();
        let drawn = |app: &mut App| {
            app.world_mut()
                .query::<(&Wears, &Children)>()
                .single(app.world())
                .map(|(wears, drawn)| (wears.0, drawn[0], drawn.len()))
                .unwrap()
        };
        let worn = |app: &mut App| {
            let (wears, part, parts) = drawn(app);
            assert_eq!(parts, 1, "nothing of what it wore before");
            (app.world().get::<Mesh3d>(part).unwrap().0.clone(), wears)
        };
        assert_eq!(worn(&mut app).1, None, "a plain one");
        let plain = drawn(&mut app).1;
        let world = app.world_mut();
        let slab = world
            .resource_mut::<Assets<Mesh>>()
            .add(Cuboid::new(0.114, 0.005, 0.059));
        let stone = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        let lies = world
            .spawn((
                Slate {
                    seat: 1,
                    covers: Rect::new(-0.04, -0.04, 0.04, 0.04),
                    top: 0.0,
                },
                Mesh3d(slab.clone()),
                MeshMaterial3d(stone),
            ))
            .id();
        app.update();
        app.update();
        assert_eq!(worn(&mut app), (slab.clone(), Some(slab.id())));
        assert_ne!(drawn(&mut app).1, plain, "a new part, never the old one's");
        app.world_mut().despawn(lies);
        app.update();
        app.update();
        assert_eq!(worn(&mut app).1, None);
        // Hidden until it is shown, its face drawn only then.
        let made = made.lock().unwrap().unwrap();
        let world = app.world();
        assert_eq!(
            world.get::<Visibility>(made.node),
            Some(&Visibility::Hidden)
        );
        assert!(!world.get::<Camera>(made.hung.camera).unwrap().is_active);
    }

    #[test]
    fn what_stands_past_the_far_edge_hides_nothing_of_the_board() {
        let shape = Shape {
            pixels: UVec2::new(960, 430),
            metres: 0.00082,
            scale: 1.5,
            grain: 4.0,
        };
        let board = [(-0.5, -0.3), (0.5, -0.3), (0.5, 0.3), (-0.5, 0.3)].map(Vec2::from);
        assert_eq!(stands_so(shape, 1.0, &[], Vec3::Y), None);
        // Sat at the table, leaning over it, standing, and off to a side.
        for eyes in [
            Vec3::new(0.0, 0.45, 0.75),
            Vec3::new(0.0, 0.6, 0.35),
            Vec3::new(0.0, 0.95, 0.7),
            Vec3::new(0.6, 0.5, 0.6),
        ] {
            let at = stands_so(shape, 1.0, &board, eyes).unwrap();
            let half = shape.whole() / 2.0;
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let corner = at.transform_point((Vec2::new(x, y) * half).extend(0.0));
                // Over the table where it is past the edge: a line from the eyes to it comes down on nothing
                // nearer.
                assert!(corner.z < -0.3, "{corner} from {eyes}");
                assert!(corner.y > 0.03, "{corner} from {eyes}");
            }
            // Its face is towards them.
            let to = (eyes - at.translation).normalize();
            assert!((at.rotation * Vec3::Z).dot(to) > 0.95);
        }
    }
}
