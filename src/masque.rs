//! A piece that awakens in a masque, for a piece whose look says `masque` (format 77): the room goes
//! dark, and a rotting stage comes up out of the board (`cast.rs`), in a house where somebody sits in
//! every box; its footlights catch, one after another; its curtain parts on a country that is not
//! this one, under two suns and black stars; the trap opens in the boards and the piece is raised
//! through it, slowly, its back to that light. For a moment nothing moves. Then a sign burns behind
//! it (`WAKES`), its eyes light, and all the house looks up. It bows (`BOWS`); the curtain closes
//! (`CLOSES`), the footlights go out one by one, and the stage goes down again, until nothing of it
//! is left. It is told, waited for and looked at as a piece raised out of a sea is (`sea::Rising`,
//! whose `Element` this is): a move played meanwhile cuts it short, the camera is carried to it where
//! it follows what is played, and a player who has turned the pieces' motion off sees none of it.
//!
//! **A stage has a front**: it is turned once, as it begins, to where it is to be looked at from
//! ([`cast::Looker`]), and stands so; everything here is said in its own frame (x to the right of whoever
//! looks at it, y up, z toward them), and in heights of the piece's ([`OPENING`] is how large the
//! opening is that its curtain hangs in). The stage is a model of the look's, made for a piece 40 mm
//! tall, with one clip made to the times here: its footlights and its sign are its own. The rest is
//! drawn by five shaders of our own: the house (`masque/house.wesl`), the boards and the trap in them
//! (`masque/boards.wesl`), the other country (`masque/beyond.wesl`), the curtain, bent in its vertex
//! shader (`masque/curtain.wesl`), and what is light or air: the beams, the dust, the smoke of the
//! trap, the glow of the footlights, of the sign and of its eyes (`masque/motes.wesl`).
//!
//! **Nothing in it flashes**: each light comes up once, wavers a little and goes out.
//!
//! What is how strong when ([`Play`]) has no systems in it.

use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology, VertexAttributeValues};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::board::{BoardFloor, BoardOutline};
use crate::cast::{self, Cast, Cut, Cutter, Faces, Looker, UNSEEN};
use crate::environment::{Chosen, Environments};
use crate::sea::{CUT, Element, Rising, Shared, Spread, Swell, linear, quads, smooth};
use crate::umbra::{scene_material, walls};

const HOUSE_SHADER: &str = "shaders/masque_house.wesl";
const BOARDS_SHADER: &str = "shaders/masque_boards.wesl";
const BEYOND_SHADER: &str = "shaders/masque_beyond.wesl";
const CURTAIN_SHADER: &str = "shaders/masque_curtain.wesl";
const MOTES_SHADER: &str = "shaders/masque_motes.wesl";

// --- When ------------------------------------------------------------------------------------

/// When the stage starts to come up: when its clip starts. And when it stands there.
pub const STAGE_AT: f32 = 0.2;
pub const STANDS: f32 = 1.9;
/// When its footlights catch, the first of them and the last.
pub const LIGHTS: (f32, f32) = (1.6, 2.3);
/// When its curtain parts, and when it has.
pub const PARTS: (f32, f32) = (2.4, 3.9);
/// When the trap opens, and when it has.
const TRAP: (f32, f32) = (3.3, 3.9);
/// When the piece starts to be raised through it, and how long that takes.
pub const RISE_AT: f32 = 3.9;
pub const RISE: f32 = 2.6;
/// When the sign burns and its eyes light, and when it bows.
pub const WAKES: f32 = 7.1;
pub const BOWS: f32 = 9.0;
/// When the curtain starts to close.
pub const CLOSES: f32 = 9.9;
/// When the footlights go out, the first of them and the last; and when the stage goes down.
pub const DARKENS: (f32, f32) = (CLOSES + 0.7, CLOSES + 1.4);
const LEAVES: (f32, f32) = (CLOSES + 1.0, CLOSES + 2.3);
/// Until when the camera stays on it, how long whatever is next waits, and how long the whole
/// lasts.
pub const PLAYS: f32 = CLOSES + 2.1;
pub const HOLDS: f32 = CLOSES + 1.9;
pub const LENGTH: f32 = CLOSES + 2.7;

const DARK: Swell = Swell(0.0, 1.5, CLOSES + 1.2, LENGTH);
const HOUSE: Swell = Swell(0.0, 1.7, CLOSES + 1.0, LENGTH - 0.2);
const BOARDS: Swell = Swell(0.3, 1.9, CLOSES + 1.1, LENGTH - 0.2);
const FOOT: Swell = Swell(LIGHTS.0, LIGHTS.1 + 0.2, DARKENS.0, DARKENS.1);
const BEAMS: Swell = Swell(PARTS.0 + 0.3, PARTS.1, CLOSES + 0.2, CLOSES + 1.1);
const SMOKE: Swell = Swell(TRAP.0, RISE_AT + 0.4, RISE_AT + RISE - 0.4, WAKES + 1.0);
const SIGN: Swell = Swell(WAKES, WAKES + 0.55, CLOSES - 0.1, CLOSES + 0.7);
const EYES_LIT: Swell = Swell(WAKES + 0.15, WAKES + 0.7, BOWS - 0.1, BOWS + 0.4);

/// How strong each part of it is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Play {
    /// How far the room's light is let down.
    pub dark: f32,
    /// How thick the house stands round the board, and how much of the boards is laid.
    pub house: f32,
    pub boards: f32,
    /// How far up the stage is.
    pub stands: f32,
    /// How bright the footlights are, and the two beams on the piece.
    pub foot: f32,
    pub beams: f32,
    /// How far the curtain is parted, and how far the trap is open.
    pub parted: f32,
    pub trap: f32,
    pub smoke: f32,
    /// How bright the sign burns, and the piece's eyes.
    pub sign: f32,
    pub eyes: f32,
    /// How far the house has looked up.
    pub looks: f32,
    /// What is left of all of it once it was cut short.
    pub left: f32,
}

impl Play {
    /// `secs` after the move was shown, having been cut short at `cut`, if it was.
    pub fn at(secs: f32, cut: Option<f32>) -> Play {
        // Cut short, it stays as it was and fades.
        let (then, left) = match cut {
            Some(cut) => (cut, 1.0 - smooth(0.0, CUT, secs - cut)),
            None => (secs, 1.0),
        };
        let raised = RISE_AT + RISE;
        Play {
            dark: DARK.at(then) * left,
            house: HOUSE.at(then) * left,
            boards: BOARDS.at(then) * left,
            stands: smooth(STAGE_AT, STANDS, then)
                * (1.0 - smooth(LEAVES.0, LEAVES.1, then))
                * left,
            foot: FOOT.at(then) * left,
            beams: BEAMS.at(then) * left,
            parted: smooth(PARTS.0, PARTS.1, then) * (1.0 - smooth(CLOSES, CLOSES + 1.1, then)),
            // It shuts under the piece once it is up.
            trap: smooth(TRAP.0, TRAP.1, then) * (1.0 - smooth(raised - 0.1, raised + 0.35, then)),
            smoke: SMOKE.at(then) * left,
            sign: SIGN.at(then) * left,
            eyes: EYES_LIT.at(then) * left,
            looks: smooth(WAKES + 0.1, WAKES + 1.0, then),
            left,
        }
    }

    /// How bright the sign burns, wavering.
    pub fn burns(&self, secs: f32) -> f32 {
        self.sign * (0.94 + 0.06 * (secs * 6.0).sin())
    }

    /// How bright the footlights are, wavering: gas.
    pub fn gas(&self, secs: f32) -> f32 {
        self.foot * (0.94 + 0.04 * (secs * 11.0).sin() + 0.02 * (secs * 17.3).sin())
    }
}

// --- Where -----------------------------------------------------------------------------------

/// The opening the curtain hangs in, in heights of the piece's: half how wide it is, how high, and
/// how far behind the piece's middle.
pub const OPENING: Vec3 = Vec3::new(0.82, 1.50, 0.56);
/// How tall a piece the stage's model is made for, in metres.
pub const MADE_FOR: f32 = 0.04;
/// Where the sign burns: how high, how far behind the piece, and how far it reaches.
pub const SIGN_AT: Vec3 = Vec3::new(1.04, 0.36, 0.40);
/// How far down the stage goes to be out of sight, in heights of the piece's: as tall as it is.
const DOWN: f32 = 2.2;
/// The most eyes a piece is given.
pub const EYES: usize = 2;

// --- Materials -------------------------------------------------------------------------------

/// What every one of the shaders is told (each says what it reads of it).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Masque {
    /// Where the piece's foot is in the world, and the clock in seconds.
    pub foot: Vec4,
    /// How far the piece reaches and how tall it is, how high the house stands, and when the sign
    /// burns.
    pub size: Vec4,
    /// The house's middle (x, z) from the foot, and half how far it reaches (x, z).
    pub spread: Vec4,
    /// The way the stage is turned (x, z), how thick the house stands, and how much of the boards is
    /// laid.
    pub front: Vec4,
    /// The opening: half how wide, how high, how far behind the piece, in metres; and how far up the
    /// stage is.
    pub opening: Vec4,
    /// How far the curtain is parted, how far the trap is open, how much smoke there is, and what is
    /// left of all of it.
    pub comes: Vec4,
    /// How bright the footlights are, the beams, the sign and the eyes.
    pub light: Vec4,
    /// The curtain's cloth, linear, and how far the house has looked up.
    pub cloth: Vec4,
    /// The sign's light, linear, and how far it reaches, in metres.
    pub sign: Vec4,
    /// Where the piece's eyes are from its foot (0 for the fourth: none).
    pub eyes: [Vec4; EYES],
    /// The floor of the board inside its border: its middle (x, z) from the foot, and half its size.
    /// What is on the board is cut off there.
    pub floor: Vec4,
}

scene_material!(
    /// The house's, drawn on walls seen from within alone.
    HouseMaterial,
    masque: Masque,
    false,
    HOUSE_SHADER,
    2.0,
    Some(Face::Back),
    false
);
scene_material!(
    /// The boards'.
    BoardsMaterial,
    masque: Masque,
    false,
    BOARDS_SHADER,
    3.0,
    None,
    false
);
scene_material!(
    /// The other country's: solid, so that what stands behind the stage is not seen through it.
    BeyondMaterial,
    masque: Masque,
    true,
    BEYOND_SHADER,
    1.0,
    None,
    true
);
scene_material!(
    /// The curtain's: solid, whichever fold of it lies before another.
    CurtainMaterial,
    masque: Masque,
    true,
    CURTAIN_SHADER,
    1.5,
    None,
    true
);
scene_material!(
    /// The beams', the dust's, the smoke's and every glow's.
    MotesMaterial,
    masque: Masque,
    true,
    MOTES_SHADER,
    5.0,
    None,
    false
);

// --- Shapes ----------------------------------------------------------------------------------

/// How many points a half of the curtain has across, and up.
const ACROSS: u32 = 120;
const UP: u32 = 44;

/// The curtain: its left half, its right half and the valance over them, each a grid whose first
/// texture coordinates are how far along it from its own edge and how far up it a point is (0 to 1),
/// and whose second which of the three it is (-1, 1, and 0 for the valance).
fn curtain() -> Mesh {
    let (mut at, mut lies, mut which, mut indices) = (vec![], vec![], vec![], vec![]);
    for side in [-1.0f32, 1.0, 0.0] {
        let first = at.len() as u32;
        for j in 0..=UP {
            for i in 0..=ACROSS {
                let (u, v) = (i as f32 / ACROSS as f32, j as f32 / UP as f32);
                at.push([u, v, 0.0]);
                lies.push([u, v]);
                which.push([side, 0.0]);
            }
        }
        for j in 0..UP {
            for i in 0..ACROSS {
                let a = first + j * (ACROSS + 1) + i;
                let b = a + ACROSS + 1;
                indices.extend([a, a + 1, b, a + 1, b + 1, b]);
            }
        }
    }
    grid(at, lies, which, indices)
}

/// One flat face, `[0, 1]` both ways, which its shader puts in the opening.
fn pane() -> Mesh {
    let corners = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    grid(
        corners.map(|c| [c[0], c[1], 0.0]).to_vec(),
        corners.to_vec(),
        vec![[0.0, 0.0]; 4],
        vec![0, 1, 2, 0, 2, 3],
    )
}

fn grid(at: Vec<[f32; 3]>, lies: Vec<[f32; 2]>, which: Vec<[f32; 2]>, indices: Vec<u32>) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, lies)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, which)
    .with_inserted_indices(Indices::U32(indices))
}

/// How many footlights there are: as many as the stage's model has shells for them.
pub const FOOTLIGHTS: u32 = 9;
/// How many beams there are, motes of dust in them, puffs of the trap's smoke, footlights' glows,
/// scraps of cloth that whirl about the piece as the sign burns, the sign's own glow, and eyes'.
const MOTES: [u32; 7] = [2, 420, 80, FOOTLIGHTS, 130, 1, EYES as u32];
/// Those of them that stand in a row, and are told which they are.
const COUNTED: [usize; 3] = [0, 3, 6];

/// Their mesh: `sea::quads`, but that the fourth number of one that stands in a row says where in it
/// (0 to 1, the middle of its share).
fn motes() -> Mesh {
    counted(&MOTES, &COUNTED)
}

/// So many quads of each kind, those of the kinds `rows` names told where among their kind they
/// come.
pub fn counted(kinds: &[u32], rows: &[usize]) -> Mesh {
    let mut mesh = quads(kinds);
    if let Some(VertexAttributeValues::Float32x2(all)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_1) {
        let mut first = 0;
        for (kind, many) in kinds.iter().enumerate() {
            let end = first + 4 * *many as usize;
            if rows.contains(&kind) {
                for (i, one) in all[first..end].iter_mut().enumerate() {
                    one[1] = ((i / 4) as f32 + 0.5) / *many as f32;
                }
            }
            first = end;
        }
    }
    mesh
}

// --- The scene -------------------------------------------------------------------------------

/// How high the house stands over the board: well over the stage, and never lower than this.
const HIGH_LEAST: f32 = 0.26;
/// The curtain's cloth and the sign's light, where a look gives none.
const CLOTH: [f32; 3] = [0.62, 0.45, 0.10];
const LIGHT: [f32; 3] = [1.0, 0.80, 0.16];
/// How bright the inside is of what is cut by the board's border, against the cloth's color.
const CUT_LIGHT: f32 = 0.03;
/// The footlights' light, the beams' and that of the other country's suns.
const GAS: [f32; 3] = [1.0, 0.66, 0.30];
const LIME: [f32; 3] = [0.96, 0.95, 0.78];
const SUNS: [f32; 3] = [0.92, 0.82, 0.50];
/// How bright each is on the piece, against the environment's own light on the table.
const FOOTLIT: f32 = 0.42;
const LIMELIT: f32 = 0.80;
const SUNLIT: f32 = 0.60;
const BURNS: f32 = 1.15;

/// A part of the masque, under its `Rising`.
#[derive(Component, Debug, Clone)]
enum Part {
    House(Handle<HouseMaterial>),
    Boards(Handle<BoardsMaterial>),
    Beyond(Handle<BeyondMaterial>),
    Curtain(Handle<CurtainMaterial>),
    Motes(Handle<MotesMaterial>),
    /// The stage, and whether it has begun its clip.
    Stage(bool),
    /// A lamp, with its intensity at its brightest: the footlights', to the left and the right; the
    /// beams'; the other country's, from behind; and the sign's.
    Foot(f32),
    Beam(f32),
    Suns(f32),
    Sign(f32),
}

/// What the parts are made with, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    houses: ResMut<'w, Assets<HouseMaterial>>,
    boards: ResMut<'w, Assets<BoardsMaterial>>,
    beyonds: ResMut<'w, Assets<BeyondMaterial>>,
    curtains: ResMut<'w, Assets<CurtainMaterial>>,
    motes: ResMut<'w, Assets<MotesMaterial>>,
    cutter: Cutter<'w>,
}

/// A place of the stage's own frame, from the piece's foot in the world's.
fn placed(at: Vec3, front: Vec2) -> Vec3 {
    let right = Vec2::new(front.y, -front.x);
    let level = right * at.x + front * at.z;
    Vec3::new(level.x, at.y, level.y)
}

/// Gives the masque that has just begun its parts, nothing of them to be seen yet.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn gather(
    mut commands: Commands,
    shared: Option<Res<Shared>>,
    (makers, meshes): (Option<Makers>, Option<ResMut<Assets<Mesh>>>),
    (outline, floor): (Res<BoardOutline>, Res<BoardFloor>),
    cast: Res<Cast>,
    begun: Query<(Entity, &Rising, &Transform), Added<Rising>>,
    looker: Looker,
    (rooms, room): (Option<Res<Environments>>, Option<Res<Chosen>>),
) {
    let (Some(shared), Some(mut makers), Some(mut meshes)) = (shared, makers, meshes) else {
        return;
    };
    for (entity, rising, foot) in &begun {
        let Element::Masque(look) = &rising.element else {
            continue;
        };
        let spread = Spread::over(&outline.0, floor.0, foot.translation.xz(), rising.tall);
        let faces = looker.faces(foot.translation);
        let front = faces.0;
        commands.entity(entity).insert((spread, faces));
        let (reach, tall) = (rising.reach, rising.tall);
        let high = HIGH_LEAST.max(tall * 2.9);
        let mut eyes = [Vec4::ZERO; EYES];
        for (one, eye) in eyes.iter_mut().zip(&rising.eyes) {
            *one = eye.extend(1.0);
        }
        let masque = Masque {
            size: Vec4::new(reach, tall, high, WAKES),
            spread: Vec4::new(
                spread.middle.x,
                spread.middle.y,
                spread.half.x,
                spread.half.y,
            ),
            front: Vec4::new(front.x, front.y, 0.0, 0.0),
            opening: (OPENING * tall).extend(0.0),
            cloth: linear(look.cloth.unwrap_or(CLOTH)).extend(0.0),
            sign: linear(look.sign.unwrap_or(LIGHT)).extend(SIGN_AT.z * tall),
            eyes,
            floor: spread.floor,
            ..default()
        };
        let noise = || shared.noise.clone();
        let unseen = (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        let middle = Vec3::new(spread.middle.x, 0.0, spread.middle.y);
        let house = makers.houses.add(HouseMaterial {
            masque,
            noise: noise(),
        });
        commands.spawn((
            Name::new("The house"),
            Part::House(house.clone()),
            Mesh3d(meshes.add(walls(spread.middle, spread.half, high))),
            MeshMaterial3d(house),
            Transform::default(),
            unseen.clone(),
            ChildOf(entity),
        ));
        let boards = makers.boards.add(BoardsMaterial {
            masque,
            noise: noise(),
        });
        commands.spawn((
            Name::new("The boards"),
            Part::Boards(boards.clone()),
            Mesh3d(meshes.add(Mesh::from(Plane3d::new(Vec3::Y, spread.half)))),
            MeshMaterial3d(boards),
            Transform::from_translation(middle + Vec3::Y * 0.0008),
            unseen.clone(),
            ChildOf(entity),
        ));
        let beyond = makers.beyonds.add(BeyondMaterial {
            masque,
            noise: noise(),
        });
        commands.spawn((
            Name::new("The other country"),
            Part::Beyond(beyond.clone()),
            Mesh3d(meshes.add(pane())),
            MeshMaterial3d(beyond),
            Transform::default(),
            unseen.clone(),
            ChildOf(entity),
        ));
        let cloth = makers.curtains.add(CurtainMaterial {
            masque,
            noise: noise(),
        });
        commands.spawn((
            Name::new("The curtain"),
            Part::Curtain(cloth.clone()),
            Mesh3d(meshes.add(curtain())),
            MeshMaterial3d(cloth),
            Transform::default(),
            unseen.clone(),
            ChildOf(entity),
        ));
        let air = makers.motes.add(MotesMaterial {
            masque,
            noise: noise(),
        });
        commands.spawn((
            Name::new("Beams, dust and smoke"),
            Part::Motes(air.clone()),
            Mesh3d(meshes.add(motes())),
            MeshMaterial3d(air),
            Transform::default(),
            unseen,
            ChildOf(entity),
        ));
        if let Some(stage) = look.stage.as_ref().and_then(|asked| cast.of(asked)) {
            let wood = linear(look.cloth.unwrap_or(CLOTH)) * CUT_LIGHT;
            stage.spawn_cut(
                &mut commands,
                &mut makers.cutter,
                &Cut::at(spread.floor, wood),
                "The stage",
                Part::Stage(false),
                hidden(),
                entity,
            );
        }
        // A lamp of so many lumens gives so many lux at a distance: 1 / 4π of them over its square.
        let lux = rooms
            .as_ref()
            .zip(room.as_ref())
            .and_then(|(all, one)| all.chosen(one))
            .map_or(0.0, |room| room.key_light().illuminance);
        let mut lamp =
            |name: &str, color: [f32; 3], at: Vec3, bright: f32, part: fn(f32) -> Part| {
                // As bright on the piece's middle from wherever it is.
                let away = (at - Vec3::Y * 0.6).length() * tall;
                let lumens = lux * bright * 4.0 * std::f32::consts::PI * away * away;
                commands.spawn((
                    Name::new(name.to_string()),
                    part(lumens),
                    PointLight {
                        color: Color::srgb(color[0], color[1], color[2]),
                        intensity: 0.0,
                        range: tall * 12.0,
                        ..default()
                    },
                    Transform::from_translation(placed(at * tall, front)),
                    ChildOf(entity),
                ));
            };
        for side in [-1.0, 1.0] {
            let at = Vec3::new(side * 0.62, 0.10, 0.80);
            lamp("The footlights' light", GAS, at, FOOTLIT, Part::Foot);
            let at = Vec3::new(side * 0.95, 1.75, 0.95);
            lamp("The beams' light", LIME, at, LIMELIT * 0.5, Part::Beam);
        }
        let at = Vec3::new(-0.42, 0.95, -0.50);
        lamp("The suns' light", SUNS, at, SUNLIT, Part::Suns);
        let sign = look.sign.unwrap_or(LIGHT);
        let at = Vec3::new(0.0, SIGN_AT.x + 0.12, -SIGN_AT.y + 0.10);
        lamp("The sign's light", sign, at, BURNS, Part::Sign);
    }
}

/// The stage where it is not seen: under the board, and all but nothing.
fn hidden() -> Transform {
    Transform::from_xyz(0.0, -0.004, 0.0).with_scale(Vec3::splat(UNSEEN))
}

/// Draws the masque round each piece as it is now.
#[allow(clippy::type_complexity)]
fn draw(
    mut commands: Commands,
    makers: Option<Makers>,
    (cast, clips): (Res<Cast>, Option<Res<Assets<AnimationClip>>>),
    scenes: Query<(&Rising, &GlobalTransform, &Faces)>,
    mut parts: Query<(
        Entity,
        &mut Part,
        &ChildOf,
        &mut Transform,
        Option<&mut PointLight>,
    )>,
) {
    let Some(mut makers) = makers else {
        return;
    };
    for (entity, mut part, of, mut at, lamp) in &mut parts {
        let Ok((rising, foot, faces)) = scenes.get(of.0) else {
            continue;
        };
        let Element::Masque(look) = &rising.element else {
            continue;
        };
        let play = Play::at(rising.secs, rising.cut);
        let foot = foot.translation();
        let tall = rising.tall;
        let (gas, burns) = (play.gas(rising.secs), play.burns(rising.secs));
        let now = |m: &mut Masque| {
            m.foot = foot.extend(rising.secs);
            m.front.z = play.house;
            m.front.w = play.boards;
            m.opening.w = play.stands;
            m.comes = Vec4::new(play.parted, play.trap, play.smoke, play.left);
            m.light = Vec4::new(gas, play.beams, burns, play.eyes);
            m.cloth.w = play.looks;
        };
        let bright = match &mut *part {
            Part::House(h) => {
                if let Some(mut m) = makers.houses.get_mut(&*h) {
                    now(&mut m.masque);
                }
                continue;
            }
            Part::Boards(h) => {
                if let Some(mut m) = makers.boards.get_mut(&*h) {
                    now(&mut m.masque);
                }
                continue;
            }
            Part::Beyond(h) => {
                if let Some(mut m) = makers.beyonds.get_mut(&*h) {
                    now(&mut m.masque);
                }
                continue;
            }
            Part::Curtain(h) => {
                if let Some(mut m) = makers.curtains.get_mut(&*h) {
                    now(&mut m.masque);
                }
                continue;
            }
            Part::Motes(h) => {
                if let Some(mut m) = makers.motes.get_mut(&*h) {
                    now(&mut m.masque);
                }
                continue;
            }
            Part::Stage(begun) => {
                let since = rising.secs - STAGE_AT;
                let stage = look.stage.as_ref().and_then(|asked| cast.of(asked));
                let seen = stage.is_some_and(|stage| {
                    stage.plays(&mut commands, clips.as_deref(), entity, begun, since)
                });
                *at = if seen && play.stands > 0.0 {
                    Transform::from_xyz(0.0, -(1.0 - play.stands) * tall * DOWN, 0.0)
                        .with_rotation(faces.turned())
                        .with_scale(Vec3::splat(tall / MADE_FOR))
                } else {
                    hidden()
                };
                continue;
            }
            Part::Foot(lumens) => *lumens * gas,
            Part::Beam(lumens) => *lumens * play.beams * (1.0 - 0.35 * burns),
            Part::Suns(lumens) => *lumens * play.parted * play.stands,
            Part::Sign(lumens) => *lumens * burns,
        };
        if let Some(mut lamp) = lamp {
            lamp.intensity = bright;
        }
    }
}

pub struct MasquePlugin;

impl Plugin for MasquePlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (HOUSE_SHADER, include_bytes!("masque/house.wesl").as_slice()),
            (
                BOARDS_SHADER,
                include_bytes!("masque/boards.wesl").as_slice(),
            ),
            (
                BEYOND_SHADER,
                include_bytes!("masque/beyond.wesl").as_slice(),
            ),
            (
                CURTAIN_SHADER,
                include_bytes!("masque/curtain.wesl").as_slice(),
            ),
            (MOTES_SHADER, include_bytes!("masque/motes.wesl").as_slice()),
        ] {
            files.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                shader,
            );
        }
        app.add_plugins((
            MaterialPlugin::<HouseMaterial>::default(),
            MaterialPlugin::<BoardsMaterial>::default(),
            MaterialPlugin::<BeyondMaterial>::default(),
            MaterialPlugin::<CurtainMaterial>::default(),
            MaterialPlugin::<MotesMaterial>::default(),
        ))
        .add_systems(Update, (gather, draw).chain().after(cast::Ready));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moments() -> impl Iterator<Item = f32> {
        (0..=(LENGTH * 100.0) as u32).map(|i| i as f32 / 100.0)
    }

    #[test]
    fn the_curtain_parts_the_sign_burns_and_nothing_of_the_stage_is_left() {
        let start = Play::at(0.0, None);
        assert_eq!(
            start,
            Play {
                left: 1.0,
                ..default()
            }
        );
        // The house is dark and the stage lit, its curtain parted and its trap open, as the piece is
        // raised; which is up, with a moment between, before the sign burns.
        let raised = Play::at(RISE_AT, None);
        assert!(raised.dark == 1.0 && raised.house == 1.0 && raised.stands == 1.0);
        assert!(raised.foot == 1.0 && raised.parted == 1.0 && raised.trap == 1.0);
        assert_eq!((raised.sign, raised.eyes, raised.looks), (0.0, 0.0, 0.0));
        const { assert!(RISE_AT + RISE + 0.4 < WAKES) };
        // The trap has shut under it by then.
        assert_eq!(Play::at(WAKES, None).trap, 0.0);
        // The sign burns until the curtain closes; its eyes until it bows.
        let woken = Play::at(WAKES + 1.0, None);
        assert_eq!((woken.sign, woken.eyes, woken.looks), (1.0, 1.0, 1.0));
        assert_eq!(Play::at(CLOSES - 0.1, None).sign, 1.0);
        const { assert!(WAKES + 1.0 < BOWS && BOWS < CLOSES) };
        // The curtain is closed before the stage has gone, and all of it before the end.
        let shut = Play::at(CLOSES + 1.1, None);
        assert!(shut.parted == 0.0 && shut.stands > 0.9, "{shut:?}");
        let end = Play::at(LENGTH, None);
        assert_eq!((end.dark, end.house, end.boards), (0.0, 0.0, 0.0));
        assert_eq!((end.stands, end.foot, end.sign), (0.0, 0.0, 0.0));
        assert_eq!((end.beams, end.smoke, end.eyes), (0.0, 0.0, 0.0));
        const { assert!(HOLDS < PLAYS && PLAYS < LENGTH) };
    }

    #[test]
    fn the_masque_cut_short_fades_from_where_it_was() {
        let mut last = Play::at(7.6, Some(7.6));
        assert_eq!(last, Play::at(7.6, None));
        for i in 1..=20 {
            let now = Play::at(7.6 + CUT * i as f32 / 20.0, Some(7.6));
            assert!(now.dark <= last.dark && now.left <= last.left && now.stands <= last.stands);
            assert_eq!((now.parted, now.looks), (last.parted, last.looks));
            last = now;
        }
        assert_eq!((last.dark, last.house, last.left), (0.0, 0.0, 0.0));
        assert_eq!((last.burns(8.7), last.gas(8.7)), (0.0, 0.0));
    }

    #[test]
    fn nothing_in_the_masque_flashes() {
        // Each light comes up once, over half a second or so, wavers by no more than an eighth, and
        // goes out once.
        let sign = |t: f32| Play::at(t, None).burns(t);
        let gas = |t: f32| Play::at(t, None).gas(t);
        for t in moments() {
            assert!((sign(t + 0.01) - sign(t)).abs() < 0.05, "the sign at {t}");
            assert!((gas(t + 0.01) - gas(t)).abs() < 0.05, "the gas at {t}");
            let (a, b) = (Play::at(t, None), Play::at(t + 0.01, None));
            assert!((a.beams - b.beams).abs() < 0.03, "the beams at {t}");
            assert!((a.parted - b.parted).abs() < 0.03, "the suns at {t}");
        }
        for t in moments().filter(|t| (WAKES + 0.55..CLOSES - 0.1).contains(t)) {
            assert!((0.87..=1.0).contains(&sign(t)), "{} at {t}", sign(t));
            assert!((0.87..=1.0).contains(&gas(t)), "{} at {t}", gas(t));
        }
    }

    #[test]
    fn what_is_before_the_stage_is_before_whoever_looks() {
        // And its right is theirs.
        let front = Vec2::new(0.0, 1.0);
        assert!(placed(Vec3::Z, front).distance(Vec3::Z) < 1e-6);
        assert!(placed(Vec3::X, front).distance(Vec3::X) < 1e-6);
    }

    #[test]
    fn the_footlights_know_where_in_their_row_they_stand() {
        let mesh = motes();
        let Some(VertexAttributeValues::Float32x2(which)) = mesh.attribute(Mesh::ATTRIBUTE_UV_1)
        else {
            panic!("no kinds")
        };
        let of = |kind: f32| -> Vec<u32> {
            let ours = which.iter().filter(|w| w[0] == kind);
            let many = MOTES[kind as usize] as f32;
            ours.step_by(4).map(|w| (w[1] * many) as u32).collect()
        };
        assert_eq!(of(3.0), (0..FOOTLIGHTS).collect::<Vec<_>>());
        assert_eq!((of(0.0), of(6.0)), (vec![0, 1], vec![0, 1]));
        // The rest keep a number of their own.
        assert_ne!(of(4.0), (0..MOTES[4]).collect::<Vec<_>>());
    }

    #[test]
    fn the_curtain_is_two_halves_and_a_valance() {
        let mesh = curtain();
        assert_eq!(mesh.count_vertices() as u32, 3 * (ACROSS + 1) * (UP + 1));
        assert_eq!(mesh.indices().unwrap().len() as u32, 3 * ACROSS * UP * 6);
        let last = mesh.indices().unwrap().iter().max().unwrap();
        assert!(last < mesh.count_vertices());
    }
}
