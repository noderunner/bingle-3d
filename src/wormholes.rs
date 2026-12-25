//! Wormholes between areas of a picture board that touch though they lie apart, for a game whose look
//! says `[board.areas.links]` (format 88): the edge of a map that goes on at its other edge. Each is a
//! throat of light bent over from the one area to the other, a mouth like a trumpet's on each, light
//! streaming both ways through it. Which areas those are the look says, as its picture did with the
//! arrows this is in place of; whether a piece may go there is the server's.
//!
//! The board makes one for each link both of whose areas the game has (`board.rs`), on their own tops
//! where they stand higher; this gives it its material, drawn by a shader of our own
//! (`wormholes/wormhole.wesl`), and closes it while the view marks one of its areas burnt away
//! (`[board.areas.pit]`): there is nothing there to go to. Nothing of it is ever picked. Its light
//! stands still while the pieces are to be still (`Graphics::still_pieces`).
//!
//! The geometry (`point`, `radius`, `mesh`) has no systems in it.

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::appearance::Appearances;
use crate::board::Footing;
use crate::graphics::Graphics;
use crate::highlight;
use crate::map_zoom::{Edge, MapZoom};
use crate::net::WatchStatus;
use crate::scene::BloomOn;

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/wormhole.wesl";

pub struct WormholesPlugin;

impl Plugin for WormholesPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("wormholes/wormhole.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<WormholeMaterial>::default())
            .init_resource::<BloomOn>()
            .add_systems(Update, open);
    }
}

/// How high a throat rises over its mouths: so much, and further for each metre between them, but no
/// higher than the look says, or than that: over the pieces that stand by it, and not over the whole map.
const RISES: f32 = 0.010;
const RISE_PER_SPAN: f32 = 0.24;
pub const HIGHEST: f32 = 0.050;
/// How far up from its mouth a throat is still narrowing, against the mouth's radius, and how sharply.
const FLARE: f32 = 3.0;
const FLARES: i32 = 4;
/// How far round its mouth the light of it lies on the area, against its radius.
const HALO: f32 = 1.4;
/// How many pieces a throat is made of along it and round it.
const ALONG: usize = 60;
const ROUND: usize = 24;

/// How long one takes to close, or to open again, in seconds.
const CLOSES: f32 = 1.4;

/// A wormhole: between which areas, where its mouths lie (in its own space), how wide a mouth is and how
/// wide the throat between (their radius, in metres), and its two streams' colors.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Wormhole {
    pub areas: [String; 2],
    pub ends: [Vec3; 2],
    pub mouth: f32,
    pub neck: f32,
    /// How high it rises at the most, in metres.
    pub highest: f32,
    pub colors: [Color; 2],
}

impl Wormhole {
    /// How high its throat rises over the higher of its mouths.
    fn rise(&self) -> f32 {
        let [a, b] = self.ends;
        (RISES + a.xz().distance(b.xz()) * RISE_PER_SPAN).min(self.highest)
    }

    /// The point a share `t` of the way along the middle of its throat, which leaves each mouth straight
    /// up.
    fn point(&self, t: f32) -> Vec3 {
        let [a, b] = self.ends;
        // The middle of such a curve is three quarters of the way up to what it bends towards.
        let top = a.y.max(b.y) + self.rise() * 4.0 / 3.0;
        let (p, q) = (a.with_y(top), b.with_y(top));
        let u = 1.0 - t;
        a * u.powi(3) + p * 3.0 * u * u * t + q * 3.0 * u * t * t + b * t.powi(3)
    }

    /// How wide its throat is so far along it from the nearer mouth, in metres.
    fn radius(&self, near: f32) -> f32 {
        let left = (1.0 - near / (self.mouth * FLARE)).clamp(0.0, 1.0);
        self.neck + (self.mouth - self.neck) * left.powi(FLARES)
    }

    /// All of it: its throat, and at each end a mouth lying flat (`wormhole.wesl` says what a point's
    /// texture coordinates are).
    pub fn mesh(&self) -> Mesh {
        let [a, b] = self.ends;
        let side = Vec3::Y.cross(b - a).normalize_or(Vec3::Z);
        // Closer together where it flares.
        let middles: Vec<Vec3> = (0..=ALONG)
            .map(|i| {
                let s = i as f32 / ALONG as f32;
                self.point(s - 0.125 * (std::f32::consts::TAU * s).sin())
            })
            .collect();
        let mut run = vec![0.0];
        for two in middles.windows(2) {
            run.push(run[run.len() - 1] + two[0].distance(two[1]));
        }
        let long = run[ALONG];
        let radii: Vec<f32> = run.iter().map(|s| self.radius(s.min(long - s))).collect();
        let mut rows = Vec::with_capacity((ALONG + 1) * (ROUND + 1) + 8);
        for i in 0..=ALONG {
            let (before, after) = (i.saturating_sub(1), (i + 1).min(ALONG));
            let on = match i {
                0 => Vec3::Y,
                ALONG => Vec3::NEG_Y,
                _ => (middles[after] - middles[before]).normalize_or(Vec3::Y),
            };
            let out = side.cross(on).normalize_or(Vec3::X);
            let widens = (radii[after] - radii[before]) / (run[after] - run[before]).max(1e-6);
            for k in 0..=ROUND {
                let round = k as f32 / ROUND as f32;
                let (sin, cos) = (round * std::f32::consts::TAU).sin_cos();
                let away = side * cos + out * sin;
                let normal = (away - on * widens).normalize_or(away);
                rows.push((
                    middles[i] + away * radii[i],
                    normal,
                    [run[i], round],
                    [0.0, long],
                ));
            }
        }
        let wide = ROUND as u32 + 1;
        let mut indices: Vec<u32> = (0..ALONG as u32)
            .flat_map(|i| (0..ROUND as u32).map(move |k| i * wide + k))
            .flat_map(|at| [at, at + wide, at + 1, at + 1, at + wide, at + wide + 1])
            .collect();
        for (which, end) in self.ends.iter().enumerate() {
            let first = rows.len() as u32;
            for (x, z) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (1.0, -1.0)] {
                let at = Vec2::new(x, z) * HALO;
                rows.push((
                    *end + Vec3::new(at.x, 0.0, at.y) * self.mouth,
                    Vec3::Y,
                    at.to_array(),
                    [1.0 + which as f32, long],
                ));
            }
            indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
        }
        highlight::mesh(rows, indices)
    }
}

/// What a wormhole is drawn in.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct WormholeMaterial {
    #[uniform(0)]
    hole: Hole,
}

/// What its shader is told.
#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
struct Hole {
    /// Its two streams' colors, linear.
    one: Vec4,
    other: Vec4,
    /// How far it is open, how fast its light runs (0 still), where its own pattern begins, and how bright
    /// all of it is.
    now: Vec4,
    /// The window of a map drawn larger, towards whose sides it fades.
    edge: Edge,
}

impl Material for WormholeMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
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

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // Its far side is seen through the near one.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// How bright its light is where the camera blooms, and where it does not.
const BRIGHT: f32 = 1.0;
const BRIGHT_WITHOUT_BLOOM: f32 = 0.7;

/// Gives each wormhole that is new its material, and opens and closes each on the watched game's board as
/// its areas burn away and are there again: one on a board first built (or built again) is as the position
/// has it.
fn open(
    mut commands: Commands,
    (watch, appearances, time): (Res<WatchStatus>, Option<Res<Appearances>>, Res<Time>),
    zoom: Option<Res<MapZoom>>,
    (graphics, bloom): (Option<Res<Graphics>>, Res<BloomOn>),
    roots: Query<(), With<Footing>>,
    holes: Query<(
        Entity,
        &Wormhole,
        &ChildOf,
        Option<&MeshMaterial3d<WormholeMaterial>>,
    )>,
    mut materials: ResMut<Assets<WormholeMaterial>>,
) {
    if holes.is_empty() {
        return;
    }
    let burnt = watch.table.as_ref().and_then(|table| {
        let look = appearances.as_deref()?.for_game(&table.info.id)?;
        let badge = &look.board.areas()?.pit.as_ref()?.badge;
        Some((table.state.state.badges(), badge.clone()))
    });
    let gone = |area: &String| {
        burnt
            .as_ref()
            .is_some_and(|(badges, badge)| badges.get(area).is_some_and(|b| b.contains(badge)))
    };
    let still = graphics.is_some_and(|g| g.still_pieces);
    let pace = if still { 0.0 } else { 1.0 };
    let bright = if bloom.0 {
        BRIGHT
    } else {
        BRIGHT_WITHOUT_BLOOM
    };
    let window = zoom.map_or(Edge::NONE, |z| z.edge());
    for (entity, hole, on, material) in &holes {
        // Another board's (a game's picture on its card) are open.
        let ours = roots.contains(on.parent());
        let shut = ours && hole.areas.iter().any(gone);
        let edge = if ours { window } else { Edge::NONE };
        let to = if shut { 0.0 } else { 1.0 };
        let Some(material) = material else {
            let [one, other] = hole.colors.map(|c| c.to_linear().to_vec3().extend(0.0));
            let own = crate::sea::chance(hole.ends[0].x.to_bits() ^ hole.ends[1].z.to_bits());
            let made = materials.add(WormholeMaterial {
                hole: Hole {
                    one,
                    other,
                    now: Vec4::new(to, pace, own, bright),
                    edge,
                },
            });
            commands.entity(entity).insert((
                MeshMaterial3d(made),
                NotShadowCaster,
                Pickable::IGNORE,
            ));
            continue;
        };
        let Some(was) = materials.get(&material.0).map(|m| m.hole) else {
            continue;
        };
        let step = time.delta_secs() / CLOSES;
        let open = was.now.x + (to - was.now.x).clamp(-step, step);
        let now = Hole {
            now: Vec4::new(open, pace, was.now.z, bright),
            edge,
            ..was
        };
        if now != was
            && let Some(mut m) = materials.get_mut(&material.0)
        {
            m.hole = now;
        }
    }
}

/// Draws them in a headless test's app, without the shader (`MaterialPlugin`).
#[cfg(test)]
pub fn draw_in_test(app: &mut App) {
    app.init_asset::<WormholeMaterial>()
        .init_resource::<BloomOn>()
        .add_systems(Update, open);
}

/// How far open the one drawn in a material is: a test's.
#[cfg(test)]
pub fn openness(material: &WormholeMaterial) -> f32 {
    material.hole.now.x
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    fn hole(apart: f32, higher: f32) -> Wormhole {
        Wormhole {
            areas: ["hook".into(), "isles".into()],
            ends: [
                Vec3::new(-apart / 2.0, 0.01, 0.0),
                Vec3::new(apart / 2.0, 0.01 + higher, 0.02),
            ],
            mouth: 0.006,
            neck: 0.0022,
            highest: HIGHEST,
            colors: [Color::WHITE; 2],
        }
    }

    #[test]
    fn a_throat_goes_from_mouth_to_mouth_and_rises_over_both() {
        for (apart, higher) in [(0.03, 0.0), (0.12, 0.012), (0.8, 0.0)] {
            let hole = hole(apart, higher);
            assert!(hole.point(0.0).distance(hole.ends[0]) < 1e-6);
            assert!(hole.point(1.0).distance(hole.ends[1]) < 1e-6);
            let top = (0..=100)
                .map(|i| hole.point(i as f32 / 100.0).y)
                .fold(f32::MIN, f32::max);
            let over = top - hole.ends[1].y;
            assert!(over > 2.0 * hole.neck, "{apart} m apart it rises {over}");
            assert!(over <= HIGHEST + 1e-6, "{apart} m apart it rises {over}");
        }
    }

    /// One a look has rise higher goes over what stands between two areas far apart, and is no higher for it
    /// between two that are near.
    #[test]
    fn a_long_one_rises_as_high_as_the_look_says() {
        let rises = |apart: f32, highest: f32| {
            let hole = Wormhole {
                highest,
                ..hole(apart, 0.0)
            };
            hole.point(0.5).y - hole.ends[0].y
        };
        assert!((rises(0.7, HIGHEST) - HIGHEST).abs() < 1e-5);
        assert!((rises(0.7, 0.12) - 0.12).abs() < 1e-5);
        assert_eq!(rises(0.05, 0.12), rises(0.05, HIGHEST));
    }

    #[test]
    fn it_is_as_wide_as_its_mouths_where_they_are_and_narrow_between() {
        let hole = hole(0.1, 0.004);
        assert_eq!(hole.radius(0.0), hole.mouth);
        assert_eq!(hole.radius(hole.mouth * FLARE), hole.neck);
        assert!(hole.radius(hole.mouth) < hole.mouth / 2.0);
        let mesh = hole.mesh();
        let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("no positions")
        };
        // No part of it goes under the areas its mouths are on.
        let low = at.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        assert!((low - hole.ends[0].y).abs() < 1e-5, "{low}");
        for end in hole.ends {
            let widest = at[..(ALONG + 1) * (ROUND + 1)]
                .iter()
                .map(|p| Vec3::from_array(*p))
                .filter(|p| (p.y - end.y).abs() < 1e-5)
                .map(|p| p.distance(end))
                .fold(0.0, f32::max);
            assert!((widest - hole.mouth).abs() < 1e-5, "{widest}");
        }
    }

    #[test]
    fn its_outside_is_its_front() {
        let mesh = hole(0.1, 0.0).mesh();
        let read = |id| match mesh.attribute(id) {
            Some(VertexAttributeValues::Float32x3(v)) => {
                v.iter().map(|p| Vec3::from_array(*p)).collect::<Vec<_>>()
            }
            _ => panic!("not there"),
        };
        let at = read(Mesh::ATTRIBUTE_POSITION);
        let normal = read(Mesh::ATTRIBUTE_NORMAL);
        let all: Vec<usize> = mesh.indices().unwrap().iter().collect();
        for t in all.chunks(3) {
            let faces = (at[t[1]] - at[t[0]]).cross(at[t[2]] - at[t[0]]);
            if faces.length() > 1e-12 {
                assert!(faces.dot(normal[t[0]]) > 0.0, "{t:?}");
            }
        }
    }
}
