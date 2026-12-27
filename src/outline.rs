//! A dark line round a piece, as a comic or a cel inks one, drawn by the client (#174): a look
//! asks for it with `outline` on a piece (`OutlineLook`), so a model need not carry a line of its
//! own.
//!
//! **It is the piece's mesh drawn again, a little larger, inside out.** Each part of an outlined
//! kind is given a child (`Shell`) drawing a copy of the part's mesh (`shell_of`: the same
//! vertices, with their normals averaged wherever faces meet at a point, so a hard edge opens no
//! gap), in a material of its own (`OutlineMaterial`, `outline/outline.wesl`) whose vertex shader
//! pushes each vertex out along that normal by the look's width, and whose front faces are
//! culled: only the rim behind the piece is seen. One flat color; no light on it, no shadow from
//! it, no depth prepass; it is never picked.
//!
//! **The rest of the client never sees it.** A kind is registered by its meshes
//! (`Outlines::register`, in `board::Tools::piece_kit`), and every entity drawing one, wherever
//! it was spawned, is given its shell (`dress`), as `rig.rs` dresses a skeleton; the board's
//! systems ask for `MeshMaterial3d<StandardMaterial>`, which a shell has not. One entity alone
//! may be given a line by `Line` (the showcase's). A rigged part's
//! shell shares the part's skin and bends with it (it waits for the skin: a mesh with joints
//! drawn without one quits the client). A shell is hidden while its part is see-through (a
//! ghost, a piece shown taken: `see_through`).
//!
//! **A piece may be marked out by a line for a while** ([`Marked`]: the figure a hand in a headset would take,
//! `grasp.rs`): a second shell on each of its parts, which stands outside the piece's own line, and goes with
//! the mark.
//!
//! The width is in the model's metres, so a piece drawn larger, or smaller in a crowd, has a line
//! in proportion; the same in both eyes of a headset.

use std::collections::HashMap;

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::light::NotShadowCaster;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::mesh::{MeshVertexBufferLayoutRef, VertexAttributeValues};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;
use serde::Deserialize;

use crate::rig::Rigs;

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/outline.wesl";

/// The widest line a look may ask for, in the model's metres.
pub const WIDEST: f32 = 0.005;

/// A piece's line, as its look gives it (`PieceLook::outline`).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutlineLook {
    /// How far the line stands off the piece, in metres at the model's own size.
    pub width: f32,
    /// Its color (sRGB, as a material's `tint`).
    pub color: [f32; 3],
}

impl OutlineLook {
    /// What is wrong with it: a width that is no line or too wide one, a color out of range.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !(self.width > 0.0 && self.width <= WIDEST) {
            out.push(format!(
                "outline width {} is not a number of metres above 0 and at most {WIDEST}",
                self.width
            ));
        }
        if self.color.iter().any(|c| !(0.0..=1.0).contains(c)) {
            out.push(format!(
                "outline color {:?} is not three numbers from 0 to 1",
                self.color
            ));
        }
        out
    }
}

pub struct OutlinePlugin;

impl Plugin for OutlinePlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("outline/outline.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<OutlineMaterial>::default())
            .add_plugins(OutlineSystems);
    }
}

/// The systems alone, without the shader and its material's renderer: what a test with no
/// window adds (with `init_asset::<OutlineMaterial>`).
pub struct OutlineSystems;

impl Plugin for OutlineSystems {
    fn build(&self, app: &mut App) {
        app.init_resource::<Outlines>().add_systems(
            PostUpdate,
            (dress, mark, unmark, see_through)
                .chain()
                .after(crate::rig::RigSystems)
                .before(bevy::transform::TransformSystems::Propagate),
        );
    }
}

/// The line's material: its color and width (`outline.wesl` says what each means).
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct OutlineMaterial {
    #[uniform(0)]
    pub outline: Outline,
}

/// What the shader is told.
#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
pub struct Outline {
    pub color: Vec4,
    pub width: Vec4,
}

impl OutlineMaterial {
    pub fn of(look: &OutlineLook) -> Self {
        let [r, g, b] = look.color;
        OutlineMaterial {
            outline: Outline {
                color: Color::srgb(r, g, b).to_linear().to_vec4(),
                width: Vec4::new(look.width, 0.0, 0.0, 0.0),
            },
        }
    }
}

impl Material for OutlineMaterial {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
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
        // Inside out: only the far side of the shell, the rim behind the piece, is drawn.
        descriptor.primitive.cull_mode = Some(Face::Front);
        Ok(())
    }
}

/// The kinds of piece with a line, by each of their meshes (the first part's and the others'),
/// and what is made for them: each mesh's shell (`shell_of`), each line's material.
#[derive(Resource, Default)]
pub struct Outlines {
    of: HashMap<AssetId<Mesh>, OutlineLook>,
    /// Each mesh's shell, or none for one that has none (`shell_of`).
    shells: HashMap<AssetId<Mesh>, Option<Handle<Mesh>>>,
    materials: Vec<(OutlineLook, Handle<OutlineMaterial>)>,
}

impl Outlines {
    /// Registers a kind of piece drawn by `meshes` (its first part and the others) to have the
    /// line `look` round each of them. Again with another look (another game's) replaces it.
    pub fn register(&mut self, meshes: &[Handle<Mesh>], look: &OutlineLook) {
        for mesh in meshes {
            self.of.insert(mesh.id(), *look);
        }
    }

    /// Whether what draws this mesh has a line round it.
    #[cfg(test)]
    pub fn lines(&self, mesh: &Handle<Mesh>) -> bool {
        self.of.contains_key(&mesh.id())
    }

    /// The shell of this mesh, or that it has none (`shell_of`), made where it is not yet; nothing while the mesh
    /// is not loaded.
    fn shell_for(
        &mut self,
        mesh: &Handle<Mesh>,
        meshes: &mut Assets<Mesh>,
    ) -> Option<Option<Handle<Mesh>>> {
        if let Some(shell) = self.shells.get(&mesh.id()) {
            return Some(shell.clone());
        }
        let made = shell_of(meshes.get(mesh)?).map(|shell| meshes.add(shell));
        self.shells.insert(mesh.id(), made.clone());
        Some(made)
    }

    /// The material a line is drawn in.
    fn material(
        &mut self,
        look: OutlineLook,
        materials: &mut Assets<OutlineMaterial>,
    ) -> Handle<OutlineMaterial> {
        if let Some((_, made)) = self.materials.iter().find(|(l, _)| *l == look) {
            return made.clone();
        }
        let made = materials.add(OutlineMaterial::of(&look));
        self.materials.push((look, made.clone()));
        made
    }

    /// The shell drawn for this mesh, once one is made.
    pub fn shell(&self, mesh: AssetId<Mesh>) -> Option<&Handle<Mesh>> {
        self.shells.get(&mesh)?.as_ref()
    }
}

/// A line round this one entity, whatever its mesh: for what is not a kind of piece (the
/// showcase's), where `Outlines::register` would line every entity drawing the mesh.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Line(pub OutlineLook);

/// A line round this entity's whole model, itself and its parts, for as long as it has this: so wide, in the
/// model's metres, outside whatever line it has of its own.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Marked(pub OutlineLook);

/// The shell a [`Marked`] one's line is drawn with, and a part that has one (or can have none).
#[derive(Component)]
struct Mark;
#[derive(Component)]
struct HasMark;

/// The copy of a mesh a shell draws: its positions, and its normals averaged over every vertex at
/// the same place (a hard edge's vertices are one per face, each with its face's normal: pushed
/// apart, they would open a gap), and what skins it, if anything. `None` for a mesh with no
/// positions or normals to read, and for one **turned inside out** (its triangles enclosing less
/// than nothing): that is a line already, a model's own shell, and a shell round it would be one
/// turned right way out, covering the piece.
pub fn shell_of(mesh: &Mesh) -> Option<Mesh> {
    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return None;
    };
    let Some(VertexAttributeValues::Float32x3(normals)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
    else {
        return None;
    };
    if enclosed(positions, mesh.indices()) < 0.0 {
        return None;
    }
    // Places to a micrometre: what an exporter writes twice for one point is the same to that.
    let place = |p: &[f32; 3]| p.map(|x| (x as f64 * 1.0e6).round() as i64);
    let mut sums: HashMap<[i64; 3], Vec3> = HashMap::new();
    for (p, n) in positions.iter().zip(normals) {
        *sums.entry(place(p)).or_default() += Vec3::from(*n);
    }
    let averaged: Vec<[f32; 3]> = positions
        .iter()
        .zip(normals)
        .map(|(p, n)| {
            sums[&place(p)]
                .try_normalize()
                .unwrap_or(Vec3::from(*n))
                .to_array()
        })
        .collect();
    let mut shell = Mesh::new(mesh.primitive_topology(), mesh.asset_usage);
    shell.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions.clone());
    shell.insert_attribute(Mesh::ATTRIBUTE_NORMAL, averaged);
    for attribute in [Mesh::ATTRIBUTE_JOINT_INDEX, Mesh::ATTRIBUTE_JOINT_WEIGHT] {
        if let Some(values) = mesh.attribute(attribute.id) {
            shell.insert_attribute(attribute, values.clone());
        }
    }
    if let Some(indices) = mesh.indices() {
        shell.insert_indices(indices.clone());
    }
    Some(shell)
}

/// How much a mesh's triangles enclose, with the sign of the way they face: less than nothing for
/// a closed mesh turned inside out.
fn enclosed(positions: &[[f32; 3]], indices: Option<&bevy::mesh::Indices>) -> f64 {
    let at = |i: usize| {
        let [x, y, z] = positions[i];
        [f64::from(x), f64::from(y), f64::from(z)]
    };
    let order: Vec<usize> = match indices {
        Some(indices) => indices.iter().collect(),
        None => (0..positions.len()).collect(),
    };
    order
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| {
            let (a, b, c) = (at(t[0]), at(t[1]), at(t[2]));
            a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0])
        })
        .sum::<f64>()
        / 6.0
}

/// A shell: the child drawing the line round the entity it is under.
#[derive(Component, Debug, Clone, Copy)]
pub struct Shell;

/// A part given its shell, or one that is to have none (put on it as it is made).
#[derive(Component, Debug, Clone, Copy)]
pub struct Shelled;

/// Gives each entity drawing an outlined mesh (or with a `Line` of its own) its shell, once its
/// mesh is loaded and, for a rigged part, once it is skinned (its shell is then too).
#[allow(clippy::type_complexity)]
fn dress(
    mut commands: Commands,
    mut outlines: ResMut<Outlines>,
    rigs: Option<Res<Rigs>>,
    mut meshes: ResMut<Assets<Mesh>>,
    materials: Option<ResMut<Assets<OutlineMaterial>>>,
    parts: Query<
        (Entity, &Mesh3d, Option<&Line>, Option<&SkinnedMesh>),
        (Without<Shelled>, Without<Shell>),
    >,
) {
    let Some(mut materials) = materials else {
        return;
    };
    for (part, mesh, line, skinned) in &parts {
        let Some(look) = line
            .map(|l| l.0)
            .or_else(|| outlines.of.get(&mesh.id()).copied())
        else {
            continue;
        };
        if skinned.is_none() && rigs.as_ref().is_some_and(|r| r.is_skinned(mesh.id())) {
            continue;
        }
        // Not loaded yet: again next frame.
        let Some(shell) = outlines.shell_for(&mesh.0, &mut meshes) else {
            continue;
        };
        // With no line round it, it is never looked at again.
        commands.entity(part).insert(Shelled);
        let Some(shell) = shell else {
            continue;
        };
        let material = outlines.material(look, &mut materials);
        spawn_shell(&mut commands, part, shell, material, skinned);
    }
}

/// Draws a shell round a part, with the part's skin where it has one.
fn spawn_shell<'a>(
    commands: &'a mut Commands,
    part: Entity,
    shell: Handle<Mesh>,
    material: Handle<OutlineMaterial>,
    skinned: Option<&SkinnedMesh>,
) -> EntityCommands<'a> {
    let mut made = commands.spawn((
        Name::new("Outline"),
        Shell,
        Mesh3d(shell),
        MeshMaterial3d(material),
        Transform::IDENTITY,
        Visibility::Inherited,
        NotShadowCaster,
        Pickable::IGNORE,
        ChildOf(part),
    ));
    if let Some(skinned) = skinned {
        made.insert(skinned.clone());
    }
    made
}

/// Gives each part of a [`Marked`] model its line, as `dress` does.
#[expect(
    clippy::type_complexity,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn mark(
    mut commands: Commands,
    (mut outlines, rigs): (ResMut<Outlines>, Option<Res<Rigs>>),
    mut meshes: ResMut<Assets<Mesh>>,
    materials: Option<ResMut<Assets<OutlineMaterial>>>,
    marked: Query<(Entity, &Marked)>,
    children: Query<&Children>,
    // What is drawn in a look's material: no shell of ours, nor a glow's.
    parts: Query<
        (&Mesh3d, Option<&SkinnedMesh>),
        (With<MeshMaterial3d<StandardMaterial>>, Without<HasMark>),
    >,
) {
    let Some(mut materials) = materials else {
        return;
    };
    for (root, Marked(look)) in &marked {
        for part in std::iter::once(root).chain(children.iter_descendants(root)) {
            let Ok((mesh, skinned)) = parts.get(part) else {
                continue;
            };
            if skinned.is_none() && rigs.as_ref().is_some_and(|r| r.is_skinned(mesh.id())) {
                continue;
            }
            let Some(shell) = outlines.shell_for(&mesh.0, &mut meshes) else {
                continue;
            };
            commands.entity(part).insert(HasMark);
            let Some(shell) = shell else {
                continue;
            };
            let own = outlines.of.get(&mesh.id()).map_or(0.0, |own| own.width);
            let look = OutlineLook {
                width: look.width + own,
                ..*look
            };
            let material = outlines.material(look, &mut materials);
            spawn_shell(&mut commands, part, shell, material, skinned).insert(Mark);
        }
    }
}

/// Takes the line off every part of one that is [`Marked`] no more.
fn unmark(
    mut commands: Commands,
    mut gone: RemovedComponents<Marked>,
    marked: Query<(), With<Marked>>,
    children: Query<&Children>,
    marks: Query<(), With<Mark>>,
    parts: Query<(), With<HasMark>>,
) {
    for root in gone.read() {
        if marked.contains(root) {
            continue;
        }
        for part in std::iter::once(root).chain(children.iter_descendants(root)) {
            let Ok(mut part_commands) = commands.get_entity(part) else {
                continue;
            };
            if marks.contains(part) {
                part_commands.despawn();
            } else if parts.contains(part) {
                part_commands.remove::<HasMark>();
            }
        }
    }
}

/// Hides a shell while the part it is round is see-through (a ghost, a piece shown taken), and
/// shows it again when it is not.
fn see_through(
    standard: Res<Assets<StandardMaterial>>,
    parts: Query<&MeshMaterial3d<StandardMaterial>, With<Shelled>>,
    mut shells: Query<(&ChildOf, &mut Visibility), With<Shell>>,
) {
    for (parent, mut visibility) in &mut shells {
        let solid = parts
            .get(parent.parent())
            .ok()
            .and_then(|m| standard.get(&m.0))
            .is_none_or(|m| matches!(m.alpha_mode, AlphaMode::Opaque | AlphaMode::Mask(_)));
        visibility.set_if_neq(if solid {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};

    #[test]
    fn a_shells_normals_are_averaged_where_faces_meet_so_a_hard_edge_opens_no_gap() {
        // A cube, as an exporter writes one: each corner three times, once for each face.
        let cube = Mesh::from(Cuboid::new(2.0, 2.0, 2.0));
        let shell = shell_of(&cube).expect("a shell");
        let Some(VertexAttributeValues::Float32x3(positions)) =
            shell.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        let Some(VertexAttributeValues::Float32x3(normals)) =
            shell.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("normals");
        };
        for (p, n) in positions.iter().zip(normals) {
            // At each corner, along the diagonal out of it: every copy of the corner moves the
            // same way, so the shell stays closed.
            let out = Vec3::from(*p).normalize();
            assert!(Vec3::from(*n).abs_diff_eq(out, 1e-5), "{p:?}: {n:?}");
        }
        assert_eq!(
            shell.indices().map(Indices::len),
            cube.indices().map(Indices::len)
        );
        assert!(
            shell.attribute(Mesh::ATTRIBUTE_UV_0).is_none(),
            "only what the shell needs"
        );
        // Nothing to read: no shell.
        let bare = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        assert!(shell_of(&bare).is_none());
        // Turned inside out (a model's own line): none either.
        let mut inside_out = cube.clone();
        let Some(Indices::U32(order)) = cube.indices().cloned() else {
            panic!("a cuboid's indices are u32");
        };
        inside_out.insert_indices(Indices::U32(
            order
                .as_chunks::<3>()
                .0
                .iter()
                .flat_map(|t| [t[0], t[2], t[1]])
                .collect(),
        ));
        assert!(shell_of(&inside_out).is_none());
    }

    #[test]
    fn a_line_is_a_width_above_nothing_and_a_color() {
        let good = OutlineLook {
            width: 0.0005,
            color: [0.02, 0.02, 0.03],
        };
        assert!(good.problems().is_empty());
        for width in [0.0, -0.001, 0.01, f32::NAN] {
            assert_eq!(OutlineLook { width, ..good }.problems().len(), 1, "{width}");
        }
        assert_eq!(
            OutlineLook {
                color: [1.2, 0.0, 0.0],
                ..good
            }
            .problems()
            .len(),
            1
        );
    }

    /// An outlined piece in a headless app: a shell under it and under its part, in the line's
    /// material, cast no shadow and never picked; a plain piece none, unless it has a `Line` of
    /// its own; a see-through one hidden.
    #[test]
    fn each_part_of_an_outlined_piece_has_its_shell_and_a_see_through_one_hides_it() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<OutlineMaterial>()
            .add_plugins(OutlineSystems);
        let (first, part, plain) = {
            let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
            (
                meshes.add(Mesh::from(Cuboid::default())),
                meshes.add(Mesh::from(Sphere::default())),
                meshes.add(Mesh::from(Cuboid::default())),
            )
        };
        let (solid, clear) = {
            let mut materials = app.world_mut().resource_mut::<Assets<StandardMaterial>>();
            (
                materials.add(StandardMaterial::default()),
                materials.add(StandardMaterial {
                    alpha_mode: AlphaMode::Blend,
                    ..default()
                }),
            )
        };
        let look = OutlineLook {
            width: 0.0005,
            color: [0.0, 0.0, 0.0],
        };
        app.world_mut()
            .resource_mut::<Outlines>()
            .register(&[first.clone(), part.clone()], &look);
        let world = app.world_mut();
        let piece = world
            .spawn((Mesh3d(first.clone()), MeshMaterial3d(solid.clone())))
            .id();
        let its_part = world
            .spawn((
                Mesh3d(part.clone()),
                MeshMaterial3d(solid.clone()),
                ChildOf(piece),
            ))
            .id();
        let bare = world
            .spawn((Mesh3d(plain.clone()), MeshMaterial3d(solid.clone())))
            .id();
        let ghost = world.spawn((Mesh3d(first), MeshMaterial3d(clear))).id();
        let lined = world
            .spawn((
                Mesh3d(plain.clone()),
                MeshMaterial3d(solid.clone()),
                Line(look),
            ))
            .id();
        app.update();
        app.update();
        let world = app.world_mut();
        let mut shells = world.query_filtered::<(&ChildOf, &Visibility, Has<NotShadowCaster>, &Pickable), With<Shell>>();
        let under: Vec<(Entity, Visibility)> = shells
            .iter(world)
            .map(|(parent, visibility, unshadowed, pickable)| {
                assert!(unshadowed && *pickable == Pickable::IGNORE);
                (parent.parent(), *visibility)
            })
            .collect();
        assert_eq!(under.len(), 4, "{under:?}");
        assert!(
            under.contains(&(lined, Visibility::Inherited)),
            "a line of its own"
        );
        assert!(under.contains(&(piece, Visibility::Inherited)));
        assert!(under.contains(&(its_part, Visibility::Inherited)));
        assert!(under.contains(&(ghost, Visibility::Hidden)));
        assert!(!under.iter().any(|(e, _)| *e == bare));

        // Marked out, each of its parts has another line round its own, until it is so no more; and so has one
        // with none of its own.
        let widths = |app: &mut App, of: Entity| -> Vec<f32> {
            app.update();
            let world = app.world_mut();
            let mut shells = world.query::<(&ChildOf, &MeshMaterial3d<OutlineMaterial>)>();
            let materials = world.resource::<Assets<OutlineMaterial>>();
            let mut widths: Vec<f32> = (shells.iter(world))
                .filter(|(parent, _)| parent.parent() == of)
                .map(|(_, m)| materials.get(&m.0).unwrap().outline.width.x)
                .collect();
            widths.sort_by(f32::total_cmp);
            widths
        };
        let light = OutlineLook {
            width: 0.001,
            color: [1.0, 1.0, 1.0],
        };
        for entity in [piece, bare] {
            app.world_mut().entity_mut(entity).insert(Marked(light));
        }
        assert_eq!(widths(&mut app, piece), [0.0005, 0.0015]);
        assert_eq!(widths(&mut app, its_part), [0.0005, 0.0015]);
        assert_eq!(widths(&mut app, bare), [0.001]);
        for entity in [piece, bare] {
            app.world_mut().entity_mut(entity).remove::<Marked>();
        }
        assert_eq!(widths(&mut app, piece), [0.0005]);
        assert_eq!(widths(&mut app, its_part), [0.0005]);
        assert!(widths(&mut app, bare).is_empty());
        // And again, as often as it is.
        app.world_mut().entity_mut(piece).insert(Marked(light));
        assert_eq!(widths(&mut app, piece), [0.0005, 0.0015]);
    }
}
