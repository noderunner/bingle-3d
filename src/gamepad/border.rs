//! The border of the area a controller's player has chosen on a map: in place of the ring round
//! what is chosen (`mark.rs`), which on an area is a small circle somewhere in its middle, all of
//! the area's own edge is marked, along each of its parts. A dark seat with bright dashes running
//! round it and light falling inwards from it lies on the area, and a low curtain of light stands
//! on its edge; a wave runs in from the edge as the area is chosen. **Nothing else on a map looks
//! so**: where a click would be taken glows in candlelight (`highlight.rs`), and the last move is
//! a band in its seat's paint (`last_move.rs`), and an area may be all three at once.
//!
//! Which area is chosen is read off where the chosen place is: the table offers an area by its
//! middle (`play::locate`). A piece chosen by itself (`board::locate_picked`), and a place of any
//! other board, is no area's middle, and keeps the ring.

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

use super::Plays;
use super::jump::{Jump, Thing, jump};
use crate::board::Places;
use crate::highlight::{self, Outline, Trace};
use crate::play::Spot;
use crate::scene::BloomOn;

pub struct BorderPlugin;

/// Where the border's shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/area_border.wesl";

impl Plugin for BorderPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("border.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<BorderMaterial>::default())
            .add_plugins(BorderSystems);
    }
}

/// The systems alone, without the shader and its material's renderer: what a test with no
/// window adds.
pub struct BorderSystems;

impl Plugin for BorderSystems {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bordered>()
            .init_resource::<BloomOn>()
            .add_systems(Update, show.in_set(Border).after(jump));
    }
}

/// Decides which area's border is marked: before the ring asks whether one is.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Border;

/// The area whose border is marked, and what is drawn of it.
#[derive(Resource, Debug, Default)]
pub struct Bordered {
    /// Its position, the entities of its parts, and whether it was drawn for a camera that
    /// blooms: it is drawn again when one of them changes.
    now: Option<(String, Vec<Entity>, bool)>,
    things: Vec<Entity>,
}

impl Bordered {
    /// Whether what is chosen is an area, whose border marks it.
    pub fn marks(&self) -> bool {
        self.now.is_some()
    }
}

/// How far out over the area's edge its border reaches and how far in, and how high the curtain
/// stands on it, in metres.
const OUT: f32 = 0.0045;
const IN: f32 = 0.022;
const RISE: f32 = 0.024;
/// How far over the area's top the border lies: over the light of a click's and the last move's
/// band, a fraction of a millimetre each.
const LIFT: f32 = 0.0009;
/// About how long a dash and the gap after it are, in metres, and the fewest there are round an
/// area's part (an islet's).
const DASH: f32 = 0.04;
const FEWEST: f32 = 4.0;

/// How many dashes run round an outline: a whole number, so they meet where it closes.
fn dashes(corners: &[Vec2]) -> f32 {
    let n = corners.len();
    let round: f32 = (0..n)
        .map(|i| corners[i].distance(corners[(i + 1) % n]))
        .sum();
    (round / DASH).round().max(FEWEST)
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct BorderMaterial {
    #[uniform(0)]
    pub border: BorderLight,
}

/// What the shader is told (`border.wesl` says what each part means).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
pub struct BorderLight {
    pub line: Vec4,
    pub glow: Vec4,
    pub reach: Vec4,
    pub part: Vec4,
}

/// The dashes' light and the light round them, linear: nearly white, and gold, as the ring's.
const LINE: Vec3 = Vec3::new(1.0, 0.93, 0.74);
const GLOW: Vec3 = Vec3::new(1.0, 0.62, 0.14);

impl BorderLight {
    /// The part lying on the area, or the curtain, for an outline with so many `dashes` chosen
    /// at `since` (the shader's own clock, in seconds), for a camera that blooms or does not:
    /// with bloom the dashes are a little brighter than white, so that they bloom.
    fn of(curtain: bool, dashes: f32, since: f32, bloom: bool) -> Self {
        let (line, glow) = if bloom { (1.7, 0.8) } else { (1.1, 1.0) };
        BorderLight {
            line: (LINE * line).extend(dashes),
            glow: (GLOW * glow).extend(since),
            reach: Vec4::new(OUT, IN, 0.0, 0.0),
            part: Vec4::new(if curtain { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0),
        }
    }
}

impl Material for BorderMaterial {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    /// Drawn after the light of a click lying just under it.
    fn depth_bias(&self) -> f32 {
        0.002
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
        // The curtain is seen from inside across the area as well as from outside.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The area of a map whose middle a place is, of the positions `areas`.
fn area_at<'a>(
    place: Vec3,
    areas: impl Iterator<Item = &'a str>,
    middle: impl Fn(&str) -> Option<Vec3>,
) -> Option<&'a str> {
    areas
        .into_iter()
        .find(|id| middle(id).is_some_and(|m| m.distance_squared(place) < 1e-6))
}

/// Marks the border of the area chosen with a controller, and takes it away as another is or
/// none.
fn show(
    mut commands: Commands,
    (plays, jump, bloom, time): (Res<Plays>, Res<Jump>, Res<BloomOn>, Res<Time>),
    places: Places,
    areas: Query<(Entity, &Spot, &Outline)>,
    mut bordered: ResMut<Bordered>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<BorderMaterial>>,
) {
    let chosen = match jump.chosen.map(|c| c.thing) {
        Some(Thing::Place(place)) if *plays == Plays::Pad => Some(place),
        _ => None,
    };
    let of_map = || areas.iter().filter(|(.., o)| o.trace == Trace::Area);
    let now = chosen
        .and_then(|place| {
            area_at(place, of_map().map(|(_, s, _)| s.0.as_str()), |id| {
                Some(places.position(id)?.0)
            })
        })
        .map(|id| {
            let parts = of_map().filter(|(_, s, _)| s.0 == id).map(|(e, ..)| e);
            (id.to_string(), parts.collect::<Vec<_>>(), bloom.0)
        });
    if bordered.now == now {
        return;
    }
    for thing in bordered.things.drain(..) {
        // Gone already with the board it was on, where a new one has been laid.
        commands.entity(thing).try_despawn();
    }
    let since = time.elapsed_secs_wrapped();
    let parts = now.iter().flat_map(|(_, parts, _)| parts);
    for (area, _, outline) in parts.filter_map(|part| areas.get(*part).ok()) {
        let round = dashes(&outline.corners);
        let over = highlight::RING_LIFT + LIFT;
        let made = [
            highlight::area_band(outline, -OUT, IN, outline.top + over),
            highlight::area_wall(outline, RISE),
        ];
        for (curtain, mesh) in [false, true].into_iter().zip(made) {
            let border = BorderLight::of(curtain, round, since, bloom.0);
            let part = commands
                .spawn((
                    Name::new("Chosen area's border"),
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(materials.add(BorderMaterial { border })),
                    Transform::default(),
                    NotShadowCaster,
                    Pickable::IGNORE,
                    ChildOf(area),
                ))
                .id();
            bordered.things.push(part);
        }
    }
    bordered.now = now;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_area_chosen_is_the_one_whose_middle_the_place_is() {
        let middle = |id: &str| match id {
            "hook" => Some(Vec3::new(0.1, 0.02, 0.0)),
            "isles" => Some(Vec3::new(0.3, 0.02, 0.0)),
            _ => None,
        };
        let at = |x, y| area_at(Vec3::new(x, y, 0.0), ["hook", "isles"].into_iter(), middle);
        assert_eq!(at(0.3, 0.02), Some("isles"));
        assert_eq!(at(0.2, 0.02), None);
        // A piece standing on an area's middle is chosen halfway up it.
        assert_eq!(at(0.1, 0.035), None);
    }

    #[test]
    fn the_dashes_close_round_any_outline() {
        let square = |side: f32| {
            [(0.0, 0.0), (0.0, side), (side, side), (side, 0.0)]
                .map(|(x, y)| Vec2::new(x, y))
                .to_vec()
        };
        assert_eq!(dashes(&square(0.1)), 10.0);
        assert_eq!(dashes(&square(0.101)), 10.0, "a whole number of them");
        assert_eq!(dashes(&square(0.005)), FEWEST, "round an islet too");
    }
}
