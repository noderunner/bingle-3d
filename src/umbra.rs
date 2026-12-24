//! A piece that awakens out of the dark, for a piece whose look says `umbra` (format 74): the
//! light fails, and shadow creeps in over the board from its edges, long arms of it crawling
//! before it; pale eyes open in it, a pair at a time, and look round (`WATCHERS`); a black pool
//! spreads where the piece is to stand, a crown of arms stands up out of it, and the piece is
//! drawn up in their midst (`RISE_AT`, for `RISE` seconds) while its own `rises` clip plays; then
//! every eye shuts, and a great burning eye of three lobes opens in the dark behind it (`WAKES`),
//! a wave of its fire runs out through the shadow, and the eyes that watch open again in its color;
//! last the great eye sinks into the piece's own (`SINKS`), and the dark is drawn in after it, down
//! into the pool (`DRAINS`), until nothing of it is left. It is told, waited for and looked at as a piece raised
//! out of a sea is (`sea::Rising`, whose `Element` this is): a move played meanwhile cuts it
//! short, the camera is carried to it where it follows what is played, and a player who has turned
//! the pieces' motion off sees none of it.
//!
//! Drawn by five shaders of our own: the dark that stands round the board and hides the room
//! (`umbra/veil.wesl`); the dark that lies on it, and the pool (`umbra/pool.wesl`); the arms, one
//! mesh of tubes bent in its vertex shader (`umbra/arms.wesl`); the eyes, the great one among them
//! (`umbra/eyes.wesl`); and the smoke, the motes drawn in and the embers thrown out
//! (`umbra/motes.wesl`).
//!
//! **Nothing in it flashes**: the great eye opens once, burns and wavers a little, and sinks.
//!
//! What is how strong when ([`Gloom`]), where the great eye is ([`great_eye`]) and the meshes have
//! no systems in them.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::board::{BoardFloor, BoardOutline};
use crate::camera::OrbitCamera;
use crate::environment::{Chosen, Environments};
use crate::sea::{CUT, Element, Rising, Shared, Spread, Swell, chance, linear, quads, smooth};

const VEIL_SHADER: &str = "shaders/umbra_veil.wesl";
const POOL_SHADER: &str = "shaders/umbra_pool.wesl";
const ARMS_SHADER: &str = "shaders/umbra_arms.wesl";
const EYES_SHADER: &str = "shaders/umbra_eyes.wesl";
const MOTES_SHADER: &str = "shaders/umbra_motes.wesl";

// --- When ------------------------------------------------------------------------------------

/// When the piece starts to be raised out of the pool, and how long that takes.
pub const RISE_AT: f32 = 3.2;
pub const RISE: f32 = 2.5;
/// When the great eye opens, and how long it takes to.
pub const WAKES: f32 = 6.1;
const OPENS: f32 = 0.55;
/// When the great eye starts to sink into the piece's own, and how long that takes.
const SINKS: f32 = 8.5;
const SINKING: f32 = 1.1;
/// When the dark starts to be drawn in.
pub const DRAINS: f32 = 8.9;
/// Until when the camera stays on it, how long whatever is next waits, and how long the whole
/// lasts.
pub const PLAYS: f32 = DRAINS + 2.1;
pub const HOLDS: f32 = DRAINS + 1.9;
pub const LENGTH: f32 = DRAINS + 2.4;

const DARK: Swell = Swell(0.0, 2.3, DRAINS + 0.9, LENGTH);
const VEIL: Swell = Swell(0.2, 2.6, DRAINS + 0.5, LENGTH - 0.2);
const FORM: Swell = Swell(RISE_AT - 0.8, RISE_AT + RISE, WAKES, WAKES + 0.5);
const SMOKE: Swell = Swell(0.6, 2.8, DRAINS + 0.2, LENGTH - 0.4);

/// How strong each part of it is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Gloom {
    /// How far the room's light is let down.
    pub dark: f32,
    /// How thick the dark round the board stands.
    pub veil: f32,
    /// How far in the shadow has crept, and how wide the pool is.
    pub creeps: f32,
    pub pool: f32,
    /// How far the crown of arms has stood up, and how far the crawling ones have come.
    pub crown: f32,
    pub crawls: f32,
    /// The cold light there is before the great eye opens.
    pub form: f32,
    /// How far open the great eye is, and how far it has sunk into the piece's.
    pub awake: f32,
    pub sinks: f32,
    /// How far the dark has been drawn in again.
    pub drains: f32,
    pub smoke: f32,
    /// What is left of all of it once it was cut short.
    pub left: f32,
}

impl Gloom {
    /// `secs` after the move was shown, having been cut short at `cut`, if it was.
    pub fn at(secs: f32, cut: Option<f32>) -> Gloom {
        // Cut short, it stays as it was and fades.
        let (then, left) = match cut {
            Some(cut) => (cut, 1.0 - smooth(0.0, CUT, secs - cut)),
            None => (secs, 1.0),
        };
        Gloom {
            dark: DARK.at(then) * left,
            veil: VEIL.at(then) * left,
            // From beyond the board to its edge at once, and then slowly over it.
            creeps: 0.37 * smooth(0.0, 0.9, then)
                + 0.63 * ((then - 0.75) / (RISE_AT - 0.75)).clamp(0.0, 1.0),
            pool: smooth(1.7, 3.3, then),
            crown: smooth(RISE_AT - 0.7, RISE_AT + 1.9, then),
            crawls: smooth(0.2, 3.1, then),
            form: FORM.at(then) * left,
            awake: smooth(WAKES, WAKES + OPENS, then),
            sinks: smooth(SINKS, SINKS + SINKING, then),
            drains: smooth(DRAINS, LENGTH - 0.15, then),
            smoke: SMOKE.at(then) * left,
            left,
        }
    }

    /// How bright the great eye burns: as open as it is, wavering, and less as it sinks, until it
    /// goes out within the piece's own.
    pub fn burns(&self, secs: f32) -> f32 {
        let wavers = 0.94 + 0.06 * (secs * 7.0).sin();
        self.awake * wavers * (1.0 - smooth(0.0, 0.22, self.drains)) * self.left
    }
}

/// Where the great eye is (from the piece's foot) and how large (how far its lobes reach), for a
/// piece that reaches so far and stands so tall and has an eye of its own at `own`, seen from
/// `toward` (level, 1 long): behind its shoulders until it sinks, over them, into its own.
pub fn great_eye(
    reach: f32,
    tall: f32,
    own: Option<Vec3>,
    toward: Vec2,
    sinks: f32,
) -> (Vec3, f32) {
    let toward = Vec3::new(toward.x, 0.0, toward.y);
    let behind = Vec3::Y * tall * 1.06 - toward * reach * 1.5;
    let own = own.unwrap_or(Vec3::Y * tall * 0.6) + toward * reach * 0.10;
    let at = behind.lerp(own, sinks);
    (at, tall * (0.78 * (1.0 - sinks) + 0.05 * sinks))
}

// --- Materials -------------------------------------------------------------------------------

/// What every one of the shaders is told (each says what it reads of it).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Umbra {
    /// Where the piece's foot is in the world, and the clock in seconds.
    pub foot: Vec4,
    /// How far the piece reaches and how tall it is, how high the dark stands, and when the great
    /// eye opens.
    pub size: Vec4,
    /// The dark's middle (x, z) from the foot, and half how far it reaches (x, z).
    pub spread: Vec4,
    /// Half the board (x, z); how thick the dark round it stands, and how much smoke there is.
    pub board: Vec4,
    /// How far the shadow has crept, the pool's width, how far the crown has stood up and the
    /// crawling arms have come.
    pub comes: Vec4,
    /// The cold light, how far open the great eye is, how far the dark has drained, and what is
    /// left of all of it.
    pub goes: Vec4,
    /// Where the great eye is from the foot, and how large.
    pub eye: Vec4,
    /// Its light, linear, and how bright it burns.
    pub fire: Vec4,
    /// The light along the shadow's edges, linear, and how far the great eye has sunk.
    pub rim: Vec4,
    /// The floor of the board inside its border: its middle (x, z) from the foot, and half its size.
    /// What is on the board is cut off there.
    pub floor: Vec4,
}

/// A material of a scene's own shader, told `$told` in its field `$field` and given the shared noise:
/// whether the shader has a vertex stage of its own, where it is, its place in the order they are
/// drawn in, the faces not drawn, and whether it is written into the depth buffer.
macro_rules! scene_material {
    ($(#[$said:meta])* $name:ident, $field:ident: $told:ty, $vertex:expr, $shader:expr, $bias:expr, $face:expr, $solid:expr $(, $(#[$bound:meta])* $more:ident: $kind:ty)*) => {
        $(#[$said])*
        #[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
        pub struct $name {
            #[uniform(0)]
            pub $field: $told,
            #[texture(1, dimension = "3d")]
            #[sampler(2)]
            pub noise: Handle<Image>,
            $($(#[$bound])* pub $more: $kind,)*
        }

        impl Material for $name {
            fn vertex_shader() -> ShaderRef {
                if $vertex {
                    ShaderRef::Path(crate::assets::path($shader).into())
                } else {
                    ShaderRef::Default
                }
            }

            fn fragment_shader() -> ShaderRef {
                ShaderRef::Path(crate::assets::path($shader).into())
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
                $bias
            }

            fn specialize(
                _pipeline: &MaterialPipeline,
                descriptor: &mut RenderPipelineDescriptor,
                _layout: &MeshVertexBufferLayoutRef,
                _key: MaterialPipelineKey<Self>,
            ) -> Result<(), SpecializedMeshPipelineError> {
                descriptor.primitive.cull_mode = $face;
                if $solid && let Some(depth) = &mut descriptor.depth_stencil {
                    depth.depth_write_enabled = Some(true);
                }
                Ok(())
            }
        }
    };
}

pub(crate) use scene_material;

scene_material!(
    /// The dark round the board's, drawn on walls seen from within alone.
    VeilMaterial,
    umbra: Umbra,
    false,
    VEIL_SHADER,
    2.0,
    Some(Face::Back),
    false
);
scene_material!(
    /// The dark on the board's, and the pool's.
    PoolMaterial,
    umbra: Umbra,
    false,
    POOL_SHADER,
    3.0,
    None,
    false
);
scene_material!(
    /// The arms': solid, so drawn first of them all and into the depth buffer, whichever of its
    /// tubes lies before the others.
    ArmsMaterial,
    umbra: Umbra,
    true,
    ARMS_SHADER,
    1.0,
    Some(Face::Back),
    true
);
scene_material!(
    /// The eyes'.
    EyesMaterial,
    umbra: Umbra,
    true,
    EYES_SHADER,
    4.0,
    None,
    false
);
scene_material!(
    /// The smoke's, the motes' and the embers'.
    MotesMaterial,
    umbra: Umbra,
    true,
    MOTES_SHADER,
    5.0,
    None,
    false
);

// --- Shapes ----------------------------------------------------------------------------------

/// How many arms crawl in over the board, and how many stand up out of the pool.
const ARMS: [u32; 2] = [46, 34];
/// How many rings an arm is made of, and how many sides it has.
const RINGS: u32 = 34;
const SIDES: u32 = 9;

/// The arms' mesh: tubes, each vertex telling the shader how far along its arm it is and how far
/// round (0 to 1), and three numbers of the arm's own; then its kind and where it comes among its
/// kind (0 to 1).
fn arms() -> Mesh {
    let mut at = Vec::new();
    let mut own = Vec::new();
    let mut kinds = Vec::new();
    let mut indices = Vec::new();
    let mut n = 0u32;
    for (kind, many) in ARMS.iter().enumerate() {
        for i in 0..*many {
            let first = at.len() as u32;
            let number = |k: u32| chance(61_001 + 5 * n + k);
            for ring in 0..=RINGS {
                for side in 0..SIDES {
                    at.push([
                        ring as f32 / RINGS as f32,
                        side as f32 / SIDES as f32,
                        number(0),
                    ]);
                    own.push([number(1), number(2)]);
                    kinds.push([kind as f32, (i as f32 + 0.8 * number(3)) / *many as f32]);
                }
            }
            for ring in 0..RINGS {
                for side in 0..SIDES {
                    let next = (side + 1) % SIDES;
                    let [a, b] = [side, next].map(|s| first + ring * SIDES + s);
                    indices.extend([a, b, a + SIDES, b, b + SIDES, a + SIDES]);
                }
            }
            n += 1;
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, own)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, kinds)
    .with_inserted_indices(Indices::U32(indices))
}

/// How many shells the dark round what awakens hangs in, one within another.
const SHELLS: u32 = 8;
/// How many points there are round each.
const ROUND: u32 = 72;

/// How far the box over the board (`middle` and `half`, from what awakens) reaches that way.
pub fn edge(middle: Vec2, half: Vec2, way: Vec2) -> f32 {
    let ends = (middle + way.signum() * half) / way;
    [(way.x, ends.x), (way.y, ends.y)]
        .into_iter()
        .filter(|(along, _)| along.abs() > 1e-3)
        .map(|(_, end)| end.abs())
        .fold(f32::MAX, f32::min)
}

/// The dark round the board: the far wall, then shells of smoke nearer and nearer to the foot of
/// what awakens, each a wall round it as the box over the board is shaped (`middle` and `half`,
/// x and z from that foot), scaled down to it; so that what stands behind it is lost, the more the
/// farther off. Drawn in this order, farthest first. Its second texture coordinates are which wall
/// this is (0 the farthest, to 1) and how far up it.
pub fn walls(middle: Vec2, half: Vec2, high: f32) -> Mesh {
    let (mut at, mut lies, mut which, mut indices) = (vec![], vec![], vec![], vec![]);
    for shell in 0..=SHELLS {
        let f = shell as f32 / SHELLS as f32;
        let size = 1.0 - 0.80 * f;
        let first = at.len() as u32;
        for i in 0..=ROUND {
            let way = Vec2::from_angle(TAU * i as f32 / ROUND as f32);
            let edge = edge(middle, half, way);
            for up in [0.0, 1.0] {
                let p = way * edge * size;
                at.push([p.x, up * high, p.y]);
                lies.push([i as f32 / ROUND as f32, up]);
                which.push([f, up]);
            }
        }
        for i in 0..ROUND {
            let a = first + 2 * i;
            // Seen from within.
            indices.extend([a, a + 2, a + 1, a + 1, a + 2, a + 3]);
        }
    }
    let up = vec![[0.0, 1.0, 0.0]; at.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, lies)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, which)
    .with_inserted_indices(Indices::U32(indices))
}

/// The dark on the board: one flat sheet, `half` its size each way, facing up.
fn sheet(half: Vec2) -> Mesh {
    Plane3d::new(Vec3::Y, half).into()
}

/// How many pairs of eyes open in the dark; and the great one.
const WATCHERS: u32 = 170;
/// How many puffs of smoke there are, motes drawn in to the piece, and embers the great eye
/// throws out as it opens.
const MOTES: [u32; 3] = [90, 190, 620];

// --- The scene -------------------------------------------------------------------------------

/// How high the dark stands over the board: well over the piece, and never lower than this.
const HIGH_LEAST: f32 = 0.24;
/// The fire of the great eye and the light along the shadow's edges, where a look gives none.
const FIRE: [f32; 3] = [1.0, 0.36, 0.08];
const RIM: [f32; 3] = [0.34, 0.38, 0.95];
/// How bright the cold light and the fire are on the piece, against the environment's own light on
/// the table.
const COLD: f32 = 0.85;
const BURNS: f32 = 1.1;
/// And that of the piece's own eye before it, against the great one's.
const HEART: f32 = 0.30;

/// A part of the dark, under its `Rising`.
#[derive(Component, Debug, Clone)]
enum Part {
    Veil(Handle<VeilMaterial>),
    Pool(Handle<PoolMaterial>),
    Arms(Handle<ArmsMaterial>),
    Eyes(Handle<EyesMaterial>),
    Motes(Handle<MotesMaterial>),
    /// A lamp of the cold light, to the left (-1) or the right (1) behind the piece, with its
    /// intensity at its brightest.
    Cold(f32, f32),
    /// The great eye's own light, with its intensity at its brightest.
    Fire(f32),
    /// What the piece's own eye answers it with, before its breast.
    Heart(f32),
}

/// What the parts are made with, as one system parameter.
#[derive(bevy::ecs::system::SystemParam)]
struct Makers<'w> {
    veils: ResMut<'w, Assets<VeilMaterial>>,
    pools: ResMut<'w, Assets<PoolMaterial>>,
    arms: ResMut<'w, Assets<ArmsMaterial>>,
    eyes: ResMut<'w, Assets<EyesMaterial>>,
    motes: ResMut<'w, Assets<MotesMaterial>>,
}

/// The way from a place on the board to whoever looks at it, level.
pub fn toward(camera: Option<&GlobalTransform>, foot: Vec3) -> Vec2 {
    camera
        .map(|c| (c.translation() - foot).xz())
        .and_then(|d| d.try_normalize())
        .unwrap_or(Vec2::Y)
}

/// Gives the dark that has just begun to gather its parts, nothing of them to be seen yet.
fn gather(
    mut commands: Commands,
    shared: Option<Res<Shared>>,
    (makers, meshes): (Option<Makers>, Option<ResMut<Assets<Mesh>>>),
    (outline, floor): (Res<BoardOutline>, Res<BoardFloor>),
    begun: Query<(Entity, &Rising, &Transform), Added<Rising>>,
    (rooms, room): (Option<Res<Environments>>, Option<Res<Chosen>>),
) {
    let (Some(shared), Some(mut makers), Some(mut meshes)) = (shared, makers, meshes) else {
        return;
    };
    for (entity, rising, foot) in &begun {
        let Element::Umbra(look) = &rising.element else {
            continue;
        };
        let spread = Spread::over(&outline.0, floor.0, foot.translation.xz(), rising.tall);
        commands.entity(entity).insert(spread);
        let (reach, tall) = (rising.reach, rising.tall);
        let high = HIGH_LEAST.max(tall * 2.6);
        let umbra = Umbra {
            size: Vec4::new(reach, tall, high, WAKES),
            spread: Vec4::new(
                spread.middle.x,
                spread.middle.y,
                spread.half.x,
                spread.half.y,
            ),
            board: Vec4::new(spread.board.x, spread.board.y, 0.0, 0.0),
            floor: spread.floor,
            fire: linear(look.fire.unwrap_or(FIRE)).extend(0.0),
            rim: linear(look.rim.unwrap_or(RIM)).extend(0.0),
            ..default()
        };
        let noise = || shared.noise.clone();
        let unseen = (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        let middle = Vec3::new(spread.middle.x, 0.0, spread.middle.y);
        let veil = makers.veils.add(VeilMaterial {
            umbra,
            noise: noise(),
        });
        commands.spawn((
            Name::new("The dark round the board"),
            Part::Veil(veil.clone()),
            Mesh3d(meshes.add(walls(spread.middle, spread.half, high))),
            MeshMaterial3d(veil),
            Transform::default(),
            unseen.clone(),
            ChildOf(entity),
        ));
        let pool = makers.pools.add(PoolMaterial {
            umbra,
            noise: noise(),
        });
        commands.spawn((
            Name::new("The dark on the board"),
            Part::Pool(pool.clone()),
            Mesh3d(meshes.add(sheet(spread.half))),
            MeshMaterial3d(pool),
            Transform::from_translation(middle + Vec3::Y * 0.0008),
            unseen.clone(),
            ChildOf(entity),
        ));
        let arm = makers.arms.add(ArmsMaterial {
            umbra,
            noise: noise(),
        });
        commands.spawn((
            Name::new("Arms of shadow"),
            Part::Arms(arm.clone()),
            Mesh3d(meshes.add(arms())),
            MeshMaterial3d(arm),
            Transform::default(),
            unseen.clone(),
            ChildOf(entity),
        ));
        let eyes = makers.eyes.add(EyesMaterial {
            umbra,
            noise: noise(),
        });
        commands.spawn((
            Name::new("Eyes in the dark"),
            Part::Eyes(eyes.clone()),
            Mesh3d(meshes.add(quads(&[WATCHERS, 1]))),
            MeshMaterial3d(eyes),
            Transform::default(),
            unseen.clone(),
            ChildOf(entity),
        ));
        let motes = makers.motes.add(MotesMaterial {
            umbra,
            noise: noise(),
        });
        commands.spawn((
            Name::new("Smoke and embers"),
            Part::Motes(motes.clone()),
            Mesh3d(meshes.add(quads(&MOTES))),
            MeshMaterial3d(motes),
            Transform::default(),
            unseen,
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
        let lamp = |color: [f32; 3]| PointLight {
            color: Color::srgb(color[0], color[1], color[2]),
            intensity: 0.0,
            range: away * 6.0,
            ..default()
        };
        for side in [-1.0, 1.0] {
            commands.spawn((
                Name::new("The cold light"),
                Part::Cold(side, lumens * COLD * 2.0),
                lamp(look.rim.unwrap_or(RIM)),
                Transform::from_xyz(0.0, tall, 0.0),
                ChildOf(entity),
            ));
        }
        commands.spawn((
            Name::new("The great eye's light"),
            Part::Fire(lumens * BURNS * 2.0),
            lamp(look.fire.unwrap_or(FIRE)),
            Transform::from_xyz(0.0, tall, 0.0),
            ChildOf(entity),
        ));
        commands.spawn((
            Name::new("Its own eye's light"),
            Part::Heart(lumens * BURNS * HEART * 2.0),
            lamp(look.fire.unwrap_or(FIRE)),
            Transform::from_xyz(0.0, tall, 0.0),
            ChildOf(entity),
        ));
    }
}

/// Draws the dark round each piece as it is now.
#[allow(clippy::type_complexity)]
fn draw(
    makers: Option<Makers>,
    scenes: Query<(&Rising, &GlobalTransform)>,
    cameras: Query<&GlobalTransform, With<OrbitCamera>>,
    mut parts: Query<(&Part, &ChildOf, &mut Transform, Option<&mut PointLight>)>,
) {
    let Some(mut makers) = makers else {
        return;
    };
    for (part, of, mut at, lamp) in &mut parts {
        let Ok((rising, foot)) = scenes.get(of.0) else {
            continue;
        };
        let gloom = Gloom::at(rising.secs, rising.cut);
        let foot = foot.translation();
        let toward = toward(cameras.iter().next(), foot);
        let (reach, tall) = (rising.reach, rising.tall);
        let own = rising.eyes.first().copied();
        let (eye, large) = great_eye(reach, tall, own, toward, gloom.sinks);
        let burns = gloom.burns(rising.secs);
        let now = |u: &mut Umbra| {
            u.foot = foot.extend(rising.secs);
            u.board.z = gloom.veil;
            u.board.w = gloom.smoke;
            u.comes = Vec4::new(gloom.creeps, gloom.pool, gloom.crown, gloom.crawls);
            u.goes = Vec4::new(gloom.form, gloom.awake, gloom.drains, gloom.left);
            u.eye = eye.extend(large);
            u.fire.w = burns;
            u.rim.w = gloom.sinks;
        };
        match part {
            Part::Veil(h) => {
                if let Some(mut m) = makers.veils.get_mut(h) {
                    now(&mut m.umbra);
                }
            }
            Part::Pool(h) => {
                if let Some(mut m) = makers.pools.get_mut(h) {
                    now(&mut m.umbra);
                }
            }
            Part::Arms(h) => {
                if let Some(mut m) = makers.arms.get_mut(h) {
                    now(&mut m.umbra);
                }
            }
            Part::Eyes(h) => {
                if let Some(mut m) = makers.eyes.get_mut(h) {
                    now(&mut m.umbra);
                }
            }
            Part::Motes(h) => {
                if let Some(mut m) = makers.motes.get_mut(h) {
                    now(&mut m.umbra);
                }
            }
            Part::Cold(side, lumens) => {
                // Behind its shoulders, whoever looks from wherever: it is drawn by its edges.
                let aside = Vec2::new(toward.y, -toward.x) * *side;
                let level = (aside * 1.3 - toward * 0.8) * reach.max(tall * 0.45);
                at.translation = Vec3::new(level.x, tall * 0.85, level.y);
                if let Some(mut lamp) = lamp {
                    lamp.intensity = lumens * gloom.form.max(0.45 * gloom.awake * gloom.dark);
                }
            }
            Part::Fire(lumens) => {
                // A little before the eye, so that it lights the arms round it; and out in front
                // of the piece as the eye comes to its own.
                let out = Vec3::new(toward.x, 0.0, toward.y) * reach * 0.8 * gloom.sinks;
                at.translation = eye + out;
                if let Some(mut lamp) = lamp {
                    lamp.intensity = lumens * burns * (1.0 - 0.75 * gloom.sinks);
                }
            }
            Part::Heart(lumens) => {
                let (own, _) = great_eye(reach, tall, own, toward, 1.0);
                at.translation = own + Vec3::new(toward.x, 0.0, toward.y) * reach * 1.1;
                if let Some(mut lamp) = lamp {
                    lamp.intensity = lumens * burns.max(0.12 * gloom.form);
                }
            }
        }
    }
}

pub struct UmbraPlugin;

impl Plugin for UmbraPlugin {
    fn build(&self, app: &mut App) {
        let files = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
        for (path, shader) in [
            (VEIL_SHADER, include_bytes!("umbra/veil.wesl").as_slice()),
            (POOL_SHADER, include_bytes!("umbra/pool.wesl").as_slice()),
            (ARMS_SHADER, include_bytes!("umbra/arms.wesl").as_slice()),
            (EYES_SHADER, include_bytes!("umbra/eyes.wesl").as_slice()),
            (MOTES_SHADER, include_bytes!("umbra/motes.wesl").as_slice()),
        ] {
            files.insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(path),
                shader,
            );
        }
        app.add_plugins((
            MaterialPlugin::<VeilMaterial>::default(),
            MaterialPlugin::<PoolMaterial>::default(),
            MaterialPlugin::<ArmsMaterial>::default(),
            MaterialPlugin::<EyesMaterial>::default(),
            MaterialPlugin::<MotesMaterial>::default(),
        ))
        .add_systems(Update, (gather, draw).chain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moments() -> impl Iterator<Item = f32> {
        (0..=(LENGTH * 100.0) as u32).map(|i| i as f32 / 100.0)
    }

    #[test]
    fn the_dark_gathers_wakes_what_rises_and_leaves_nothing() {
        let start = Gloom::at(0.0, None);
        assert_eq!(
            start,
            Gloom {
                left: 1.0,
                ..default()
            }
        );
        // It lies over the board, and round it, before the piece is raised; which is up before
        // the eye opens.
        let raised = Gloom::at(RISE_AT, None);
        assert!(raised.dark == 1.0 && raised.veil == 1.0 && raised.creeps == 1.0);
        assert!(raised.pool > 0.95 && raised.awake == 0.0);
        const { assert!(RISE_AT + RISE < WAKES) };
        // All of it is there as the eye opens, and the eye has sunk before the light is back.
        let woken = Gloom::at(WAKES + OPENS, None);
        assert!(woken.awake == 1.0 && woken.crown == 1.0 && woken.drains == 0.0);
        const { assert!(WAKES + OPENS < SINKS && SINKS < DRAINS) };
        let sunk = moments()
            .find(|t| Gloom::at(*t, None).sinks == 1.0)
            .unwrap();
        assert!(Gloom::at(sunk, None).dark > 0.5, "{sunk}");
        let end = Gloom::at(LENGTH, None);
        assert_eq!(
            (end.dark, end.veil, end.form, end.smoke),
            (0.0, 0.0, 0.0, 0.0)
        );
        assert_eq!((end.drains, end.burns(LENGTH)), (1.0, 0.0));
        const { assert!(HOLDS < PLAYS && PLAYS < LENGTH) };
    }

    #[test]
    fn the_dark_cut_short_fades_from_where_it_was() {
        let mut last = Gloom::at(6.4, Some(6.4));
        assert_eq!(last, Gloom::at(6.4, None));
        for i in 1..=20 {
            let now = Gloom::at(6.4 + CUT * i as f32 / 20.0, Some(6.4));
            assert!(now.dark <= last.dark && now.left <= last.left && now.awake == last.awake);
            last = now;
        }
        assert_eq!((last.dark, last.veil, last.left), (0.0, 0.0, 0.0));
        assert_eq!(last.burns(7.5), 0.0);
    }

    #[test]
    fn the_great_eye_never_flashes() {
        // It comes up once, over a third of a second at the least, wavers by no more than an
        // eighth, and goes down once.
        let burns = |t: f32| Gloom::at(t, None).burns(t);
        for t in moments() {
            assert!((burns(t + 0.01) - burns(t)).abs() < 0.05, "at {t}");
        }
        for t in moments().filter(|t| (WAKES + OPENS..DRAINS).contains(t)) {
            assert!((0.87..=1.0).contains(&burns(t)), "{} at {t}", burns(t));
        }
    }

    #[test]
    fn the_great_eye_opens_behind_the_piece_and_sinks_into_its_own() {
        let own = Vec3::new(0.0, 0.06, 0.01);
        let toward = Vec2::new(0.6, 0.8);
        let (at, large) = great_eye(0.03, 0.1, Some(own), toward, 0.0);
        assert!(
            at.xz().dot(toward) < -0.03,
            "behind it, as it is seen: {at}"
        );
        assert!(at.y + large > 0.1 && at.y - large > 0.0, "over it: {at}");
        let (end, small) = great_eye(0.03, 0.1, Some(own), toward, 1.0);
        assert!(end.distance(own) < 0.004 && small < 0.1 * large, "{end}");
    }

    #[test]
    fn each_arm_is_a_tube_of_numbers_of_its_own() {
        let mesh = arms();
        let count = ARMS.iter().sum::<u32>();
        assert_eq!(
            mesh.count_vertices() as u32,
            count * (RINGS + 1) * SIDES,
            "a ring at each end"
        );
        let faces = mesh.indices().unwrap().len() as u32 / 3;
        assert_eq!(faces, count * RINGS * SIDES * 2);
        let last = mesh.indices().unwrap().iter().max().unwrap();
        assert!(last < mesh.count_vertices());
    }
}
