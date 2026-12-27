//! The line drawn from a hand to a figure it points at from afar, to one that flies into it, and to what it may
//! click on a flat panel (`grasp.rs`): a strand of light in the player's paint, bent up over the table, by a shader
//! of our own (`grasp/strand.wesl`). Each hand has one. What it is between is the hand's to say ([`Line`]); here it
//! comes and goes softly, swings over from one figure or button to the next, and has its beads run to the hand.

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use super::yank::Bend;
use super::{GraspHand, Hands};

const SHADER: &str = "shaders/grasp_strand.wesl";

/// How many lengths the band is bent in.
const LENGTHS: u32 = 48;
/// How fast it comes, goes, takes hold and swings over to another figure: the share of the way left that goes in a
/// second is e to the minus this.
const COMES: f32 = 16.0;
const GOES: f32 = 11.0;
const HOLDS: f32 = 18.0;
const SWINGS: f32 = 24.0;
/// How many beads come to the hand in a second, with the figure only pointed at, and drawn taut.
const RUNS: [f32; 2] = [0.9, 5.0];
/// How much nearer to the eye it is taken to be among what is seen through, in metres: it hangs over the board,
/// and is drawn after what lies on that.
const NEARER: f32 = 1.0;

/// What a hand's strand is between now, in the world: from its fingertip, or its palm, to the figure or the place on
/// a button.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub from: Vec3,
    pub to: Vec3,
    /// How far the hand has hold of the figure (or presses the button), and how taut that is drawn, each 0 to 1.
    pub holds: f32,
    pub taut: f32,
    /// The figure is on its way: the strand's end goes with it, and does not swing after it.
    pub flies: bool,
    /// How many of the world's metres one of the player's own is.
    pub real: f32,
}

/// Its material.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct StrandMaterial {
    #[uniform(0)]
    strand: StrandUniform,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
struct StrandUniform {
    start: Vec4,
    over: Vec4,
    end: Vec4,
    paint: Vec4,
    now: Vec4,
    size: Vec4,
}

impl Material for StrandMaterial {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn depth_bias(&self) -> f32 {
        NEARER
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
        // A band turned to the eye, whichever way round.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// A hand's strand: whose it is, and how it is now.
#[derive(Component)]
struct Strand {
    of: Entity,
    material: Handle<StrandMaterial>,
    line: Option<Line>,
    there: f32,
    holds: f32,
    runs: f32,
}

/// A hand that has one.
#[derive(Component)]
struct Strung;

pub(super) fn add(app: &mut App) {
    let embedded = app.world_mut().resource_mut::<EmbeddedAssetRegistry>();
    embedded.insert_asset(
        std::path::PathBuf::new(),
        std::path::Path::new(SHADER),
        include_bytes!("strand.wesl").as_slice(),
    );
    app.add_plugins(MaterialPlugin::<StrandMaterial>::default())
        .add_systems(Update, give_strands)
        .add_systems(
            PostUpdate,
            draw_strands
                .after(super::feel)
                .before(bevy::transform::TransformSystems::Propagate),
        );
}

/// The band: how far along (x) and which side (y) each corner is.
fn band() -> Mesh {
    let along = |i: u32| i as f32 / LENGTHS as f32;
    let corners: Vec<[f32; 3]> = (0..=LENGTHS)
        .flat_map(|i| [[along(i), -1.0, 0.0], [along(i), 1.0, 0.0]])
        .collect();
    let faces = (0..LENGTHS).flat_map(|i| {
        let a = i * 2;
        [a, a + 2, a + 1, a + 1, a + 2, a + 3]
    });
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; corners.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners)
        .with_inserted_indices(Indices::U32(faces.collect()))
}

/// Gives each hand its strand, and takes it away with the hand.
fn give_strands(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StrandMaterial>>,
    hands: Query<Entity, (With<GraspHand>, Without<Strung>)>,
    all: Query<(), With<GraspHand>>,
    strands: Query<(Entity, &Strand)>,
) {
    for (entity, strand) in &strands {
        if !all.contains(strand.of) {
            commands.entity(entity).despawn();
        }
    }
    for of in &hands {
        let material = materials.add(StrandMaterial {
            strand: StrandUniform::default(),
        });
        commands.spawn((
            Name::new("Strand from a hand"),
            Mesh3d(meshes.add(band())),
            MeshMaterial3d(material.clone()),
            Strand {
                of,
                material,
                line: None,
                there: 0.0,
                holds: 0.0,
                runs: 0.0,
            },
            Transform::default(),
            Visibility::Hidden,
            // The main screen hangs in the front room.
            crate::front_room::in_both(),
            // Where it is only its shader knows.
            NoFrustumCulling,
            (NotShadowCaster, NotShadowReceiver, Pickable::IGNORE),
        ));
        commands.entity(of).insert(Strung);
    }
}

impl Strand {
    /// `passed` seconds on, with the hand's line `wanted`.
    fn step(&mut self, wanted: Option<Line>, passed: f32) {
        let part = |rate: f32| 1.0 - (-rate * passed).exp();
        match wanted {
            Some(wanted) => {
                let to = match self.line {
                    Some(line) if !wanted.flies => line.to.lerp(wanted.to, part(SWINGS)),
                    _ => wanted.to,
                };
                self.line = Some(Line { to, ..wanted });
                self.there += (1.0 - self.there) * part(COMES);
                self.holds += (wanted.holds - self.holds) * part(HOLDS);
                let runs = RUNS[0] + (RUNS[1] - RUNS[0]) * wanted.taut.max(wanted.holds * 0.35);
                self.runs = (self.runs + runs * passed).fract();
            }
            None => {
                self.there -= self.there * part(GOES);
                if self.there < 0.01 {
                    (self.line, self.there, self.holds) = (None, 0.0, 0.0);
                }
            }
        }
    }
}

fn draw_strands(
    (time, hands): (Res<Time>, Res<Hands>),
    all: Query<&GraspHand>,
    mut strands: Query<(&mut Strand, &mut Transform, &mut Visibility)>,
    mut materials: ResMut<Assets<StrandMaterial>>,
) {
    for (mut strand, mut at, mut visibility) in &mut strands {
        let wanted = all.get(strand.of).ok().and_then(|hand| hand.line);
        if wanted.is_some() || strand.line.is_some() {
            strand.step(wanted, time.delta_secs());
        }
        visibility.set_if_neq(match strand.line {
            Some(_) => Visibility::Inherited,
            None => Visibility::Hidden,
        });
        let Some(line) = strand.line else {
            continue;
        };
        let bend = Bend::new(line.from, line.to);
        // What it is sorted by among what is seen through.
        at.translation = bend.at(0.5);
        if let Some(mut material) = materials.get_mut(&strand.material) {
            let long = (0..8)
                .map(|i| {
                    bend.at(i as f32 / 8.0)
                        .distance(bend.at((i + 1) as f32 / 8.0))
                })
                .sum::<f32>();
            material.strand = StrandUniform {
                start: bend.from.extend(0.0),
                over: bend.over.extend(0.0),
                end: bend.to.extend(0.0),
                paint: hands.paint.to_vec4(),
                now: Vec4::new(strand.there, strand.holds, line.taut, strand.runs),
                size: Vec4::new(line.real, long / line.real, 0.0, 0.0),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Side;
    use super::*;
    use bevy::camera::visibility::RenderLayers;

    fn line(to: f32) -> Line {
        Line {
            from: Vec3::Y,
            to: Vec3::X * to,
            holds: 0.0,
            taut: 0.0,
            flies: false,
            real: 1.0,
        }
    }

    fn strand() -> Strand {
        Strand {
            of: Entity::PLACEHOLDER,
            material: Handle::default(),
            line: None,
            there: 0.0,
            holds: 0.0,
            runs: 0.0,
        }
    }

    #[test]
    fn a_strand_comes_swings_over_to_another_figure_and_goes() {
        let mut strand = strand();
        strand.step(Some(line(1.0)), 0.01);
        assert!(strand.there > 0.0 && strand.there < 0.5, "softly");
        assert_eq!(strand.line, Some(line(1.0)), "but at its place at once");
        for _ in 0..60 {
            strand.step(Some(line(1.0)), 0.01);
        }
        assert!(strand.there > 0.99);
        // To another it swings over.
        strand.step(Some(line(0.0)), 0.01);
        let on_its_way = strand.line.unwrap().to.x;
        assert!(on_its_way < 1.0 && on_its_way > 0.5, "{on_its_way}");
        // With one that flies it goes at once.
        let flies = Line {
            flies: true,
            ..line(0.2)
        };
        strand.step(Some(flies), 0.01);
        assert_eq!(strand.line, Some(flies));
        // With nothing to be between it fades where it was.
        strand.step(None, 0.01);
        assert_eq!(strand.line, Some(flies));
        for _ in 0..100 {
            strand.step(None, 0.01);
        }
        assert_eq!((strand.line, strand.there), (None, 0.0));
    }

    #[test]
    fn a_strand_is_seen_in_the_front_room_as_at_the_table() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StrandMaterial>>()
            .add_systems(Update, give_strands);
        app.world_mut().spawn(GraspHand::new(Side::Left));
        app.update();
        let mut strands = app.world_mut().query::<(&Strand, &RenderLayers)>();
        let (_, layers) = strands.single(app.world()).unwrap();
        assert_eq!(*layers, crate::front_room::in_both());
    }

    #[test]
    fn its_beads_run_the_faster_the_tauter_it_is() {
        let ran = |holds: f32, taut: f32| {
            let mut strand = strand();
            strand.step(
                Some(Line {
                    holds,
                    taut,
                    ..line(1.0)
                }),
                0.05,
            );
            strand.runs
        };
        assert!(ran(0.0, 0.0) > 0.0);
        assert!(ran(1.0, 0.0) > ran(0.0, 0.0) && ran(1.0, 1.0) > ran(1.0, 0.0));
    }

    #[test]
    fn a_band_goes_from_end_to_end_on_both_sides() {
        let mesh = band();
        let corners = (mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap())
            .as_float3()
            .unwrap();
        assert_eq!(corners.len() as u32, (LENGTHS + 1) * 2);
        assert_eq!((corners[0][0], corners[corners.len() - 1][0]), (0.0, 1.0));
        assert_eq!(mesh.indices().unwrap().len() as u32, LENGTHS * 6);
    }
}
