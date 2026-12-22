//! A glow round a piece that a click would choose by (`picks.rs`: an enemy's Cultist that may be
//! captured), drawn by the client on the piece itself rather than on its position: whatever
//! entity has an [`Aura`] gets, round every part of its model, the part's mesh drawn again a
//! little larger and inside out (`outline::shell_of`, as the ink line round a piece is), in a
//! material of its own (`AuraMaterial`, `aura/aura.wesl`) whose light is added to what is behind
//! it and breathes, out and brighter and back, about once a second. Where the camera blooms, it
//! blooms. A rigged part's glow shares the part's skin and bends with it (it waits for the
//! skin, as the line does). It is never picked, casts no shadow and has no depth prepass.
//!
//! Taking the `Aura` off takes the glow off every part. It is red unless it says otherwise: a
//! game's look may glow a piece in a paint of its own (`board::glow_tinted`).

use std::collections::HashMap;

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::outline::{Shell, shell_of};
use crate::rig::Rigs;

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/aura.wesl";

/// The glow's color at its brightest, linear: past white in red, so it blooms red.
pub const RED: Vec4 = Vec4::new(2.4, 0.22, 0.12, 1.0);

/// How bright the brightest part of a glow of another paint is: as red's.
const BRIGHTEST: f32 = 2.4;

/// A glow round this entity's model, standing `width` off it at its furthest, in the model's
/// metres, in `color` (linear, as bright as it is to bloom: [`RED`], or [`bright`]).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Aura {
    pub width: f32,
    pub color: Vec4,
    /// Whether a part of the model drawn on another of its meshes (a mark inlaid in a stone,
    /// which a piece's look dresses on its first part) glows too: where it stands out of the
    /// piece (a tentacle) it must; where it lies within it, its glow would stand over the piece
    /// and veil it, so a glow round the whole piece is only its body's.
    pub inlays: bool,
}

/// A paint (sRGB, as a look gives it) as a glow's color: as bright as red's, so it blooms as
/// red's does, its hue kept.
pub fn bright(paint: [f32; 3]) -> Vec4 {
    let linear = Color::srgb(paint[0], paint[1], paint[2]).to_linear();
    let most = linear.red.max(linear.green).max(linear.blue).max(1e-4);
    let k = BRIGHTEST / most;
    Vec4::new(linear.red * k, linear.green * k, linear.blue * k, 1.0)
}

/// The copy of a part's mesh its glow is drawn with, a child of the part.
#[derive(Component)]
struct AuraShell;

/// A part given its glow.
#[derive(Component)]
struct Glowing;

pub struct AuraPlugin;

impl Plugin for AuraPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("aura/aura.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<AuraMaterial>::default())
            .init_resource::<Auras>()
            .add_systems(PostUpdate, (fade, repaint, dress).chain());
    }
}

/// The glow's material: its color and how far out it stands.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct AuraMaterial {
    #[uniform(0)]
    aura: AuraUniform,
}

#[derive(Clone, Copy, Debug, ShaderType)]
struct AuraUniform {
    color: Vec4,
    width: Vec4,
}

impl Material for AuraMaterial {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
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

/// What the glow is drawn with: each mesh's shell (none for one that has none), and a material
/// for each width asked for, in micrometres, and each color.
#[derive(Resource, Default)]
struct Auras {
    shells: HashMap<AssetId<Mesh>, Option<Handle<Mesh>>>,
    materials: HashMap<(u32, [u32; 4]), Handle<AuraMaterial>>,
}

impl Auras {
    /// The material a glow is drawn with.
    fn material(
        &mut self,
        aura: &Aura,
        materials: &mut Assets<AuraMaterial>,
    ) -> Handle<AuraMaterial> {
        let micrometres = (aura.width * 1e6).round().max(1.0) as u32;
        self.materials
            .entry((micrometres, aura.color.to_array().map(f32::to_bits)))
            .or_insert_with(|| {
                materials.add(AuraMaterial {
                    aura: AuraUniform {
                        color: aura.color,
                        width: Vec4::new(micrometres as f32 * 1e-6, 0.0, 0.0, 0.0),
                    },
                })
            })
            .clone()
    }
}

/// Draws the glow of an entity whose `Aura` was changed for another (another color) in that.
fn repaint(
    mut auras: ResMut<Auras>,
    mut materials: ResMut<Assets<AuraMaterial>>,
    roots: Query<(Entity, &Aura), Changed<Aura>>,
    children: Query<&Children>,
    mut shells: Query<&mut MeshMaterial3d<AuraMaterial>, With<AuraShell>>,
) {
    for (root, aura) in &roots {
        for part in children.iter_descendants(root) {
            if let Ok(mut shell) = shells.get_mut(part) {
                let material = auras.material(aura, &mut materials);
                if shell.0 != material {
                    shell.0 = material;
                }
            }
        }
    }
}

/// Gives each part of an entity with an `Aura` (itself, and whatever under it draws a mesh) its
/// glow, once its mesh is loaded and, for a rigged part, once it is skinned.
#[expect(
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn dress(
    mut commands: Commands,
    mut auras: ResMut<Auras>,
    rigs: Option<Res<Rigs>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<AuraMaterial>>,
    roots: Query<(Entity, &Aura)>,
    (children, parents, meshed): (Query<&Children>, Query<&ChildOf>, Query<(), With<Mesh3d>>),
    parts: Query<
        (&Mesh3d, Option<&SkinnedMesh>),
        (Without<Glowing>, Without<AuraShell>, Without<Shell>),
    >,
) {
    for (root, aura) in &roots {
        for part in std::iter::once(root).chain(children.iter_descendants(root)) {
            let Ok((mesh, skinned)) = parts.get(part) else {
                continue;
            };
            let inlaid =
                part != root && parents.get(part).is_ok_and(|p| meshed.contains(p.parent()));
            if inlaid && !aura.inlays {
                continue;
            }
            if skinned.is_none() && rigs.as_ref().is_some_and(|r| r.is_skinned(mesh.id())) {
                continue;
            }
            let shell = match auras.shells.get(&mesh.id()) {
                Some(shell) => shell.clone(),
                None => {
                    // Not loaded yet: again next frame.
                    let Some(source) = meshes.get(&mesh.0) else {
                        continue;
                    };
                    let made = shell_of(source).map(|shell| meshes.add(shell));
                    auras.shells.insert(mesh.id(), made.clone());
                    made
                }
            };
            commands.entity(part).insert(Glowing);
            let Some(shell) = shell else {
                continue;
            };
            let material = auras.material(aura, &mut materials);
            let mut made = commands.spawn((
                Name::new("Aura"),
                AuraShell,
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
        }
    }
}

/// Takes the glow off every part of an entity whose `Aura` was taken off, so that it may be
/// given one again.
fn fade(
    mut commands: Commands,
    mut gone: RemovedComponents<Aura>,
    roots: Query<(), With<Aura>>,
    children: Query<&Children>,
    shells: Query<(), With<AuraShell>>,
    glowing: Query<(), With<Glowing>>,
) {
    for root in gone.read() {
        if roots.contains(root) {
            continue;
        }
        for part in std::iter::once(root).chain(children.iter_descendants(root)) {
            if shells.contains(part) {
                if let Ok(mut e) = commands.get_entity(part) {
                    e.despawn();
                }
            } else if glowing.contains(part)
                && let Ok(mut e) = commands.get_entity(part)
            {
                e.remove::<Glowing>();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glow_changes_color_in_place_and_goes_with_its_aura() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<AuraMaterial>()
            .init_resource::<Auras>()
            .add_systems(PostUpdate, (fade, repaint, dress).chain());
        let mesh = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(Cuboid::default());
        let aura = |color| Aura {
            width: 0.01,
            color,
            inlays: true,
        };
        let gold = bright([1.0, 0.8, 0.5]);
        let piece = app.world_mut().spawn((Mesh3d(mesh), aura(gold))).id();
        let glow = |app: &mut App| -> Vec<Vec4> {
            app.update();
            let mut shells = app
                .world_mut()
                .query_filtered::<&MeshMaterial3d<AuraMaterial>, With<AuraShell>>();
            let shells: Vec<_> = shells.iter(app.world()).map(|m| m.id()).collect();
            let materials = app.world().resource::<Assets<AuraMaterial>>();
            let color = |id| materials.get(id).unwrap().aura.color;
            shells.into_iter().map(color).collect()
        };
        assert_eq!(glow(&mut app), [gold]);
        app.world_mut().entity_mut(piece).insert(aura(RED));
        assert_eq!(glow(&mut app), [RED]);
        app.world_mut().entity_mut(piece).remove::<Aura>();
        assert_eq!(glow(&mut app), []);
    }
}
