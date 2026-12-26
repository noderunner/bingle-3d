//! What stands on a picture board and is nobody's: a building, a rock, a statue, for a game whose look
//! says `[board.areas.landmarks.<name>]` (format 91). The game knows nothing of one: it is part of the map
//! as its picture is, only solid, and never picked, so a click on it is a click on the area under it.
//!
//! It is a figure to the rest of the client (`map_zoom.rs`: smaller as it comes to the window's edge,
//! gone past it), stands on its area however high that is (`relief.rs`), and goes down with everything
//! else there while a piece awakens in it (`clearing.rs`). One whose look gives it a `light` lights what
//! is near: as its engine's pulse goes, if a part of it is one (`engine.rs`), and steadily if not.

use bevy::gltf::GltfAssetLabel;
use bevy::light::NotShadowCaster;
use bevy::picking::Pickable;
use bevy::prelude::*;

use crate::appearance::{LandmarkLight, LandmarkLook};
use crate::assets;
use crate::engine;

/// What stands on the map in an area, and is no piece.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Landmark {
    pub cell: String,
}

/// Its light: how bright at its brightest, and whether it goes as an engine's.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
struct Lamp {
    lumens: f32,
    engine: bool,
}

/// How bright its light stays between an engine's pulses.
const SIMMERS: f32 = 0.3;

pub struct LandmarksPlugin;

impl Plugin for LandmarksPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, glow);
    }
}

/// A part of its model, as it is drawn: the material, and whether it is light itself.
pub struct Part {
    pub material: Handle<StandardMaterial>,
    pub alight: bool,
    pub engine: bool,
}

/// Where it stands: the area, its foot on the root, and how much a metre of its model is there.
pub struct Stands {
    pub cell: String,
    pub foot: Vec3,
    pub scale: f32,
}

/// Puts one on the board, its parts in its model's order, and gives the mesh of each that a line goes
/// round, if the look asks for one.
pub fn spawn(
    commands: &mut Commands,
    server: &AssetServer,
    (name, look): (&str, &LandmarkLook),
    stands: Stands,
    parts: Vec<Part>,
    root: Entity,
) -> Vec<Handle<Mesh>> {
    let mesh = |primitive: usize| -> Handle<Mesh> {
        let label = GltfAssetLabel::Primitive { mesh: 0, primitive };
        server.load(label.from_asset(assets::path(&look.model)))
    };
    let pulses = parts.iter().any(|p| p.engine);
    let at = Transform::from_translation(stands.foot)
        .with_rotation(Quat::from_rotation_y(look.turn.to_radians()))
        .with_scale(Vec3::splat(stands.scale));
    let mut lined = Vec::new();
    let mut whole = None;
    for (i, part) in parts.into_iter().enumerate() {
        let mesh = mesh(i);
        if !part.alight {
            lined.push(mesh.clone());
        }
        let drawn = (
            Mesh3d(mesh),
            MeshMaterial3d(part.material),
            Pickable::IGNORE,
        );
        let mut entity = match whole {
            None => commands.spawn((
                Name::new(format!("Landmark {name}")),
                Landmark {
                    cell: stands.cell.clone(),
                },
                at,
                drawn,
                ChildOf(root),
            )),
            Some(whole) => commands.spawn((drawn, ChildOf(whole))),
        };
        if part.alight {
            entity.insert(NotShadowCaster);
        }
        whole.get_or_insert(entity.id());
    }
    if let (Some(whole), Some(light)) = (whole, &look.light) {
        commands.spawn((lamp(light, pulses), ChildOf(whole)));
    }
    lined
}

fn lamp(light: &LandmarkLight, engine: bool) -> impl Bundle {
    let [red, green, blue] = light.color;
    (
        Name::new("Its light"),
        Lamp {
            lumens: light.lumens,
            engine,
        },
        PointLight {
            color: Color::srgb(red, green, blue),
            intensity: 0.0,
            range: light.reach,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_xyz(0.0, light.high, 0.0),
    )
}

/// Each light as bright as it is now.
fn glow(time: Res<Time>, mut lamps: Query<(&Lamp, &mut PointLight)>) {
    if lamps.is_empty() {
        return;
    }
    // The clock the engine's shader reads.
    let pulse = engine::globe(time.elapsed_secs_wrapped());
    for (lamp, mut light) in &mut lamps {
        let share = if lamp.engine {
            SIMMERS + (1.0 - SIMMERS) * pulse
        } else {
            1.0
        };
        let lumens = lamp.lumens * share;
        if light.intensity != lumens {
            light.intensity = lumens;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_light_goes_as_its_engine_does_and_a_plain_one_is_steady() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_systems(Update, glow);
        let light = LandmarkLight {
            color: [0.6, 0.3, 1.0],
            lumens: 40.0,
            high: 0.04,
            reach: 0.2,
        };
        let engine = app.world_mut().spawn(lamp(&light, true)).id();
        let plain = app.world_mut().spawn(lamp(&light, false)).id();
        app.update();
        let now = app.world().resource::<Time>().elapsed_secs_wrapped();
        let lumens = |of: Entity| app.world().get::<PointLight>(of).unwrap().intensity;
        assert_eq!(lumens(plain), 40.0);
        let want = 40.0 * (SIMMERS + (1.0 - SIMMERS) * engine::globe(now));
        assert!((lumens(engine) - want).abs() < 1e-3);
    }
}
