//! A piece that awakens out of the dark, for a piece whose look says `umbra` (format 74): the
//! light fails, and shadow creeps in over its area from the edges of it, arms of it crawling before
//! it; smoke gathers over that, and pale eyes open in it, a pair at a time, and look round
//! (`WATCHERS`); a black pool spreads where the piece is to stand, a crown of arms stands up out of
//! it, and the piece is drawn up in their midst (`RISE_AT`, for `RISE` seconds) while its own `rises`
//! clip plays; then every eye shuts, and a great burning eye of three lobes opens over its head
//! (`WAKES`), a wave of its fire runs out through the shadow, and the eyes that watch open again in its
//! color; last the great eye sinks into the piece's own (`SINKS`), and the dark is drawn in after it,
//! down into the pool (`DRAINS`), until nothing of it is left. It is told, waited for and looked at as
//! a piece raised out of a sea is (`sea::Rising`, whose `Element` this is): a move played meanwhile
//! cuts it short, the camera is carried to it where it follows what is played, and a player who has
//! turned the pieces' motion off sees none of it.
//!
//! **What lies on the board keeps to the area** (`plot.rs`), and what stands in the air goes past it
//! only where that is clear. The smoke is a body of air about the piece (`air.rs`), dark behind it from
//! wherever it is looked at. The rest is drawn by four shaders of our own: the dark that lies on the
//! area, and the pool (`umbra/pool.wesl`); the arms, one mesh of tubes bent in its vertex shader
//! (`umbra/arms.wesl`); the eyes, the great one among them (`umbra/eyes.wesl`); and the motes drawn in
//! and the embers thrown out (`umbra/motes.wesl`).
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

use crate::air::{AirMaterial, Airs};
use crate::cast::{Faces, Looker};
use crate::environment::{Chosen, Environments};
use crate::plot::{Plot, Plots};
use crate::sea::{
    CUT, Element, Rising, Shared, Swell, about_its_foot, chance, linear, quads, smooth,
};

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

/// How high over the board the great eye opens, against how tall the piece is.
const OVER: f32 = 1.42;

const DARK: Swell = Swell(0.0, 2.3, DRAINS + 0.9, LENGTH);
const FORM: Swell = Swell(RISE_AT - 0.8, RISE_AT + RISE, WAKES, WAKES + 0.5);
const SMOKE: Swell = Swell(0.6, 3.0, DRAINS + 0.3, LENGTH - 0.3);

/// How strong each part of it is at a moment, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Gloom {
    /// How far the room's light is let down.
    pub dark: f32,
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
    /// How thick the smoke about the piece is.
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
            // To its area's edge at once, and then slowly over it.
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
/// piece so tall that has an eye of its own at `own`: over its head, where it is over it for whoever
/// looks from wherever, until it sinks into its own.
pub fn great_eye(tall: f32, own: Option<Vec3>, sinks: f32) -> (Vec3, f32) {
    let own = own.unwrap_or(Vec3::Y * tall * 0.6);
    let at = (Vec3::Y * tall * OVER).lerp(own, sinks);
    (at, tall * (0.52 * (1.0 - sinks) + 0.05 * sinks))
}

// --- Materials -------------------------------------------------------------------------------

/// What every one of the shaders is told (each says what it reads of it).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq, Default)]
pub struct Umbra {
    /// Where the piece's foot is in the world, and the clock in seconds.
    pub foot: Vec4,
    /// How far the piece reaches and how tall it is, how much smoke there is about it, and when the
    /// great eye opens.
    pub size: Vec4,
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
    /// Where the area it is in lies, and what it keeps clear of (`Plot`).
    pub lies: Vec4,
    pub keeps: Vec4,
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
    /// The dark on the board's, and the pool's.
    PoolMaterial,
    umbra: Umbra,
    false,
    POOL_SHADER,
    3.0,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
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
    true,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// The eyes'.
    EyesMaterial,
    umbra: Umbra,
    true,
    EYES_SHADER,
    4.0,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);
scene_material!(
    /// The smoke's, the motes' and the embers'.
    MotesMaterial,
    umbra: Umbra,
    true,
    MOTES_SHADER,
    5.0,
    None,
    false,
    #[texture(3)]
    #[sampler(4)]
    inside: Handle<Image>
);

// --- Shapes ----------------------------------------------------------------------------------

/// How many arms crawl in from the area's edges, and how many stand up out of the pool.
const ARMS: [u32; 2] = [18, 34];
/// How many rings an arm is made of, and how many sides it has.
const RINGS: u32 = 34;
const SIDES: u32 = 9;
/// The farthest an arm is told its area reaches, in metres.
const MOST_ENDS: f32 = 4.0;

/// The arms' mesh: tubes, each vertex telling the shader how far along its arm it is and how far
/// round (0 to 1), and three numbers of the arm's own; then its kind and where it comes among its
/// kind (0 to 1). A kind is told with how far the area reaches that way added to it, a tenth of it to
/// the metre.
fn arms(plot: &Plot) -> Mesh {
    let mut at = Vec::new();
    let mut own = Vec::new();
    let mut kinds = Vec::new();
    let mut indices = Vec::new();
    let mut n = 0u32;
    for (kind, many) in ARMS.iter().enumerate() {
        for i in 0..*many {
            let first = at.len() as u32;
            let number = |k: u32| chance(61_001 + 5 * n + k);
            let place = (i as f32 + 0.8 * number(3)) / *many as f32;
            let ends = plot.ends(Vec2::from_angle(TAU * place)).min(MOST_ENDS);
            for ring in 0..=RINGS {
                for side in 0..SIDES {
                    at.push([
                        ring as f32 / RINGS as f32,
                        side as f32 / SIDES as f32,
                        number(0),
                    ]);
                    own.push([number(1), number(2)]);
                    kinds.push([kind as f32 + ends / 10.0, place]);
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
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, own)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, kinds)
    .with_inserted_indices(Indices::U32(indices));
    about_its_foot(mesh)
}

/// How many pairs of eyes open in the smoke.
const WATCHERS: u32 = 46;
/// How many motes are drawn in to the piece, and how many embers the great eye throws out as it opens.
const MOTES: [u32; 2] = [170, 520];

// --- The scene -------------------------------------------------------------------------------

/// The fire of the great eye and the light along the shadow's edges, where a look gives none.
const FIRE: [f32; 3] = [1.0, 0.36, 0.08];
const RIM: [f32; 3] = [0.34, 0.38, 0.95];
/// How bright the cold light and the fire are on the piece, against the environment's own light on
/// the table.
const COLD: f32 = 0.85;
const BURNS: f32 = 1.1;
/// And that of the piece's own eye before it, against the great one's.
const HEART: f32 = 0.30;

/// The smoke: how far it reaches higher up against low down, how high, against how tall the piece is, how
/// thick it is (how much of the light through a reach of it is lost, as a power of e), and its color.
const SMOKE_SPREADS: f32 = 1.18;
const SMOKE_HIGH: f32 = 2.3;
const THICK: f32 = 5.5;
const NIGHT: Vec3 = Vec3::new(0.0030, 0.0030, 0.0085);

/// A part of the dark, under its `Rising`.
#[derive(Component, Debug, Clone)]
enum Part {
    Smoke(Handle<AirMaterial>),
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
    pools: ResMut<'w, Assets<PoolMaterial>>,
    arms: ResMut<'w, Assets<ArmsMaterial>>,
    eyes: ResMut<'w, Assets<EyesMaterial>>,
    motes: ResMut<'w, Assets<MotesMaterial>>,
}

/// Gives the dark that has just begun to gather its parts, nothing of them to be seen yet.
#[allow(clippy::too_many_arguments)]
fn gather(
    mut commands: Commands,
    shared: Option<Res<Shared>>,
    (makers, meshes): (Option<Makers>, Option<ResMut<Assets<Mesh>>>),
    (mut plots, airs): (Plots, Option<Airs>),
    begun: Query<(Entity, &Rising, &Transform, &ChildOf), Added<Rising>>,
    boards: Query<&GlobalTransform, Without<crate::map_zoom::Zooms>>,
    looker: Looker,
    (rooms, room): (Option<Res<Environments>>, Option<Res<Chosen>>),
) {
    let (Some(shared), Some(mut makers), Some(mut meshes)) = (shared, makers, meshes) else {
        return;
    };
    let Some(mut airs) = airs else { return };
    for (entity, rising, foot, on) in &begun {
        let Element::Umbra(look) = &rising.element else {
            continue;
        };
        let world = boards
            .get(on.0)
            .map_or(rising.on_table(foot.translation), |b| {
                b.transform_point(foot.translation)
            });
        let plot = plots.of(rising, foot.translation, on.0);
        commands.entity(entity).insert(looker.faces(world));
        let (reach, tall) = (rising.reach, rising.tall);
        let umbra = Umbra {
            size: Vec4::new(reach, tall, 0.0, WAKES),
            fire: linear(look.fire.unwrap_or(FIRE)).extend(0.0),
            rim: linear(look.rim.unwrap_or(RIM)).extend(0.0),
            lies: plot.lies,
            keeps: plot.keeps,
            ..default()
        };
        let noise = || shared.noise.clone();
        let inside = || plot.inside.clone();
        let unseen = (NotShadowCaster, NoFrustumCulling, Pickable::IGNORE);
        let (smoke, air) = airs.make(&mut meshes, &shared, (rising, &plot));
        commands.spawn((Name::new("Smoke"), Part::Smoke(smoke), air, ChildOf(entity)));
        let (middle, half) = plot.sheet();
        let middle = Vec3::new(middle.x, 0.0, middle.y);
        let pool = makers.pools.add(PoolMaterial {
            umbra,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("The dark on the board"),
            Part::Pool(pool.clone()),
            Mesh3d(meshes.add(Plane3d::new(Vec3::Y, half))),
            MeshMaterial3d(pool),
            Transform::from_translation(middle + Vec3::Y * 0.0008),
            unseen.clone(),
            ChildOf(entity),
        ));
        let arm = makers.arms.add(ArmsMaterial {
            umbra,
            noise: noise(),
            inside: inside(),
        });
        commands.spawn((
            Name::new("Arms of shadow"),
            Part::Arms(arm.clone()),
            Mesh3d(meshes.add(arms(&plot))),
            MeshMaterial3d(arm),
            Transform::default(),
            unseen.clone(),
            ChildOf(entity),
        ));
        let eyes = makers.eyes.add(EyesMaterial {
            umbra,
            noise: noise(),
            inside: inside(),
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
            inside: inside(),
        });
        commands.spawn((
            Name::new("Motes and embers"),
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
    airs: Option<Airs>,
    scenes: Query<(&Rising, &GlobalTransform, &Faces)>,
    mut parts: Query<(&Part, &ChildOf, &mut Transform, Option<&mut PointLight>)>,
) {
    let (Some(mut makers), Some(mut airs)) = (makers, airs) else {
        return;
    };
    for (part, of, mut at, lamp) in &mut parts {
        let Ok((rising, foot, faces)) = scenes.get(of.0) else {
            continue;
        };
        let gloom = Gloom::at(rising.secs, rising.cut);
        let foot = foot.translation();
        let toward = faces.0;
        let (reach, tall) = (rising.reach, rising.tall);
        let own = rising.eyes.first().copied();
        let (eye, large) = great_eye(tall, own, gloom.sinks);
        let burns = gloom.burns(rising.secs);
        let now = |u: &mut Umbra| {
            u.foot = foot.extend(rising.secs);
            u.size.z = gloom.smoke;
            u.comes = Vec4::new(gloom.creeps, gloom.pool, gloom.crown, gloom.crawls);
            u.goes = Vec4::new(gloom.form, gloom.awake, gloom.drains, gloom.left);
            u.eye = eye.extend(large);
            u.fire.w = burns;
            u.rim.w = gloom.sinks;
        };
        match part {
            Part::Smoke(h) => airs.now(h, foot, rising.secs, |air| {
                // It is drawn in and down at the last, turning.
                let drawn = 1.0 - 0.72 * gloom.drains;
                let wide = air.fills(reach) * drawn;
                air.shape = Vec4::new(
                    wide,
                    wide * SMOKE_SPREADS,
                    0.0,
                    tall * SMOKE_HIGH * (0.45 + 0.55 * gloom.smoke) * drawn,
                );
                // The great eye is to be seen in it too, for as long as it is there.
                let up = if gloom.awake > 0.0 {
                    eye.y + large * 0.6
                } else {
                    tall
                };
                air.piece.x = tall.max(up);
                air.body = NIGHT.extend(THICK * gloom.smoke / wide);
                air.moves = Vec4::new(
                    0.16 * rising.secs + 5.0 * gloom.drains * gloom.drains,
                    tall * (0.10 * rising.secs - 1.5 * gloom.drains),
                    0.95 / wide,
                    0.80,
                );
                let (Element::Umbra(look), behind) = (&rising.element, toward * reach * 1.4) else {
                    return;
                };
                let cold = linear(look.rim.unwrap_or(RIM)) * 0.13 * gloom.form;
                let level = Vec3::new(-behind.x, tall * 0.7, -behind.y);
                air.lit(0, level, reach * 1.9, cold);
                let fire = linear(look.fire.unwrap_or(FIRE)) * 0.30 * burns;
                air.lit(1, eye, tall * (0.80 - 0.45 * gloom.sinks), fire);
            }),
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
                let (own, _) = great_eye(tall, own, 1.0);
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
    use bevy::mesh::VertexAttributeValues;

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
        // It has crept over the area before the piece is raised; which is up before the eye opens.
        let raised = Gloom::at(RISE_AT, None);
        assert!(raised.dark == 1.0 && raised.creeps == 1.0);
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
        assert_eq!((end.dark, end.form, end.smoke), (0.0, 0.0, 0.0));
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
        assert_eq!((last.dark, last.left), (0.0, 0.0));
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
    fn the_great_eye_opens_over_the_piece_and_sinks_into_its_own() {
        let own = Vec3::new(0.0, 0.06, 0.01);
        let (at, large) = great_eye(0.1, Some(own), 0.0);
        // Right over it, so that it is over it from wherever it is looked at; and clear of its head.
        assert_eq!(at.xz(), Vec2::ZERO);
        assert!(at.y - 0.62 * large > 0.1, "over it: {at}");
        let (end, small) = great_eye(0.1, Some(own), 1.0);
        assert!(end.distance(own) < 0.004 && small < 0.1 * large, "{end}");
    }

    #[test]
    fn each_arm_is_a_tube_of_numbers_of_its_own() {
        // One way its area goes a hand's breadth, and the other way for ever.
        let plot = Plot {
            polygons: vec![vec![
                Vec2::new(-0.1, -50.0),
                Vec2::new(50.0, -50.0),
                Vec2::new(50.0, 50.0),
                Vec2::new(-0.1, 50.0),
            ]],
            ..default()
        };
        let mesh = arms(&plot);
        assert_eq!(crate::sea::middle(&mesh), Vec3::ZERO, "where it stands");
        let count = ARMS.iter().sum::<u32>();
        assert_eq!(
            crate::sea::drawn(&mesh) as u32,
            count * (RINGS + 1) * SIDES,
            "a ring at each end"
        );
        let faces = mesh.indices().unwrap().len() as u32 / 3;
        assert_eq!(faces, count * RINGS * SIDES * 2);
        // Each is told how far that goes its way, and is of its kind still.
        let Some(VertexAttributeValues::Float32x2(kinds)) = mesh.attribute(Mesh::ATTRIBUTE_UV_1)
        else {
            panic!("no kinds")
        };
        let kinds = &kinds[..crate::sea::drawn(&mesh)];
        let ends: Vec<f32> = kinds.iter().map(|k| k[0].fract() * 10.0).collect();
        assert!(ends.iter().any(|e| (e - 0.1).abs() < 0.03));
        assert!(ends.iter().all(|e| (0.09..=MOST_ENDS + 1e-3).contains(e)));
        assert!(kinds.iter().all(|k| k[0] < ARMS.len() as f32));
    }
}
