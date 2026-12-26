//! What a look's own panels share: the status board's (`status_board.rs`) and the action bar's
//! (`action_panel/bar.rs`), each drawn in pictures of the look's. A picture cut in nine drawn
//! over the whole of a node, padding too ([`sliced`]); what of a panel stands out where it lies on the table
//! ([`Raised`]); the light that runs round a node in a
//! seat's paint, or crowns it ([`RunningLight`], `light.wesl`, a `UiMaterial` of ours); the
//! seat's paint made light ([`made_light`]); the lettering's paints; and an easing.
//!
//! [`light`], [`made_light`] and [`ease_out`] have no Bevy systems in them.

use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState, RenderPipelineDescriptor,
    ShaderType,
};
use bevy::shader::ShaderRef;
use bevy::ui_render::prelude::{UiMaterial, UiMaterialKey, UiMaterialPlugin};

/// The light's shader and its renderer: added once, by whichever panel needs it first.
pub struct PanelArtPlugin;

/// Where the light's shader is loaded from: compiled in, as every file the client uses is.
const SHADER: &str = "shaders/panel_light.wesl";

impl Plugin for PanelArtPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<bevy::asset::io::embedded::EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("panel_art/light.wesl").as_slice(),
            );
        app.add_plugins(UiMaterialPlugin::<RunningLight>::default());
    }
}

/// Adds the light's shader and renderer to `app` unless a panel already has.
pub fn add_to(app: &mut App) {
    if !app.is_plugin_added::<PanelArtPlugin>() {
        app.add_plugins(PanelArtPlugin);
    }
}

/// The lettering of a look's panels: figures and labels in bone, headings in tarnished gold,
/// each with a shadow of ink.
pub const BONE: Color = Color::srgb(0.925, 0.886, 0.784);
pub const GOLD: Color = Color::srgb(0.886, 0.745, 0.431);
pub const INK: Color = Color::srgba(0.04, 0.035, 0.055, 0.9);

/// What a part of a panel is, where the panel lies on something of the table and its parts stand out of it
/// (`hand_slate/relief.rs`). In the window nothing of it is seen.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Raised {
    /// The whole of a panel: a rim round it, as wide as it is padded, and what is on it stands within.
    Sheet,
    /// A plate, or a slip half as thick.
    Plate,
    Slip,
    /// A round thing, a little higher in its middle.
    Boss,
    /// Something to click that lies flat.
    Flat,
}

/// A picture cut in nine, drawn at this scale over the whole of its node, padding too (Bevy
/// draws a picture in the box inside the padding unless told): its corners at half their
/// pixels, the look's pictures being made at twice the size they are drawn at.
pub fn sliced(image: Handle<Image>, cut: [f32; 4], scale: f32, color: Color) -> ImageNode {
    ImageNode::new(image)
        .with_visual_box(bevy::ui::VisualBox::BorderBox)
        .with_mode(NodeImageMode::Sliced(TextureSlicer {
            border: BorderRect {
                min_inset: Vec2::new(cut[0], cut[1]),
                max_inset: Vec2::new(cut[2], cut[3]),
            },
            center_scale_mode: SliceScaleMode::Stretch,
            sides_scale_mode: SliceScaleMode::Stretch,
            max_corner_scale: 0.5 * scale,
        }))
        .with_color(color)
}

/// A seat's paint made light, for a light drawn in it: as bright as it can be at its own hue,
/// and a little towards white, so a dark blue or purple still reads on dark stone.
pub fn made_light(paint: Color) -> LinearRgba {
    let c = paint.to_linear();
    let top = c.red.max(c.green).max(c.blue).max(0.001);
    let lift = |v: f32| (v / top) * 0.8 + 0.2;
    LinearRgba::new(lift(c.red), lift(c.green), lift(c.blue), 1.0)
}

/// The seat's paint made light, as a color for the interface.
pub fn made_light_color(paint: Color) -> Color {
    Color::LinearRgba(made_light(paint))
}

/// Quickly at first, slowly at the end: `x` from 0 to 1.
pub fn ease_out(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    1.0 - (1.0 - x) * (1.0 - x)
}

/// The light round a node: running round it (a seat on impulse, a tile chosen), or a crown of
/// light round the winner's plaque (`light.wesl`).
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct RunningLight {
    #[uniform(0)]
    pub light: LightUniform,
}

/// What the shader is told (`light.wesl` says what each part means).
#[derive(ShaderType, Debug, Clone, Copy, PartialEq)]
pub struct LightUniform {
    pub color: Vec4,
    pub edge: Vec4,
    pub motion: Vec4,
}

impl UiMaterial for RunningLight {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }

    /// Its light is added to what is under it.
    fn specialize(descriptor: &mut RenderPipelineDescriptor, _key: UiMaterialKey<Self>) {
        if let Some(fragment) = descriptor.fragment.as_mut() {
            for target in fragment.targets.iter_mut().flatten() {
                target.blend = Some(BlendState {
                    color: BlendComponent {
                        src_factor: BlendFactor::One,
                        dst_factor: BlendFactor::One,
                        operation: BlendOperation::Add,
                    },
                    alpha: BlendComponent::OVER,
                });
            }
        }
    }
}

/// How a light round a node is drawn, in logical pixels (times the panel's scale): how far it
/// spills past the node's edge (the node that draws it is this much larger on every side), the
/// radius of the edge's corners, the line's width and the halo's reach; and how many times a
/// second it runs round, and how long each running stretch's tail is, a share of the way round.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    pub out: f32,
    pub radius: f32,
    pub line: f32,
    pub reach: f32,
    pub rounds: f32,
    pub tail: f32,
}

/// The light's uniform in a seat's paint, round an edge, running (`crown` false) or crowning,
/// this strong (0 to 1, as it fades in and out).
pub fn light(paint: Color, edge: Edge, crown: bool, strength: f32) -> LightUniform {
    let color = if crown {
        // The winner's: its paint, warmed towards gold.
        let p = made_light(paint);
        LinearRgba::new(
            p.red * 0.5 + 0.5,
            p.green * 0.5 + 0.42,
            p.blue * 0.5 + 0.18,
            1.0,
        )
    } else {
        made_light(paint)
    };
    LightUniform {
        color: Vec4::new(color.red, color.green, color.blue, 1.0),
        edge: Vec4::new(edge.out, edge.radius, edge.line, edge.reach),
        motion: Vec4::new(
            edge.rounds,
            edge.tail,
            if crown { 1.0 } else { 0.0 },
            strength.clamp(0.0, 1.0),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The light is the seat's paint as bright as it goes at its hue, a little towards white;
    /// the crown's is warmer; the edge is the one it is given.
    #[test]
    fn the_light_is_the_seats_paint_made_light_round_the_edge_given() {
        let light_of = made_light(Color::srgb(0.2, 0.4, 0.1));
        assert!(light_of.green > light_of.red && light_of.red > light_of.blue);
        assert!((light_of.green - 1.0).abs() < 1e-5);
        assert!(light_of.blue >= 0.2, "a little towards white");
        let edge = Edge {
            out: 9.0,
            radius: 7.0,
            line: 1.5,
            reach: 4.0,
            rounds: 0.4,
            tail: 0.25,
        };
        let running = light(Color::srgb(0.2, 0.4, 0.1), edge, false, 1.0);
        let crown = light(Color::srgb(0.2, 0.4, 0.1), edge, true, 1.0);
        assert_eq!((running.motion.z, crown.motion.z), (0.0, 1.0));
        assert!(crown.color.x > running.color.x, "warmer");
        assert_eq!(running.edge, Vec4::new(9.0, 7.0, 1.5, 4.0));
        assert_eq!((running.motion.x, running.motion.y), (0.4, 0.25));
        assert_eq!(light(Color::WHITE, edge, false, 3.0).motion.w, 1.0);
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(2.0), 1.0);
        assert!(ease_out(0.5) > 0.5);
    }
}
