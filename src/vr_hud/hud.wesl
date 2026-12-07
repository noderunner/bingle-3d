// The headset's HUD (`vr_hud.rs`): a flat color, or a picture of words tinted by it, unlit, and
// drawn over everything (its pipeline tests no depth), blended as its alpha says.

import bevy_pbr::render::forward_io::VertexOutput;

struct Hud {
    // Linear, with its alpha.
    color: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> hud: Hud;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var picture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var picture_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    return hud.color * textureSample(picture, picture_sampler, in.uv);
}
