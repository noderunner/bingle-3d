// What wheels round an abyss that is kept inside its area (`abyss.rs`): drawn as a `StandardMaterial`
// is, and only over that area. Where the area's outline goes through it, it is seen to be cut: its
// inside is one flat light.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Kept {
    // Where the first corner (x, z) of the area's distances is in the world, and how far they reach.
    lies: vec4<f32>,
    // The light of what is cut, linear.
    cut: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> kept: Kept;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var inside_sampler: sampler;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let at = (in.world_position.xz - kept.lies.xy) / kept.lies.zw;
    if textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r < 0.003 {
        discard;
    }
    let pbr_input = pbr_input_from_standard_material(in, is_front);
    var out: FragmentOutput;
    if is_front {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = vec4<f32>(kept.cut.rgb, 1.0);
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
