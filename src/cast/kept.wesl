// What stands in a scene beside the piece that awakens (`cast.rs`): drawn as a `StandardMaterial` is,
// and cut off at the border of the board's floor, which it would else go through; and, for one kept
// inside the area it is in, at that area's outline, up to where nothing stands beside it. Where it is cut its inside is seen: one flat light.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Kept {
    // The middle of the board's floor in the world (x, z), and half its size.
    floor: vec4<f32>,
    // Where the first corner (x, z) of the area's distances is in the world, and how far they reach.
    lies: vec4<f32>,
    // The light of what is cut, linear; and 1 for one kept inside its area.
    cut: vec4<f32>,
    // How high in the world it is cut, where it is in an area.
    up_to: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> kept: Kept;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var inside_sampler: sampler;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let past = abs(in.world_position.xz - kept.floor.xy) - kept.floor.zw;
    let low = kept.cut.w < 0.5 || in.world_position.y < kept.up_to.x;
    if low && max(past.x, past.y) > 0.0 {
        discard;
    }
    if low && kept.cut.w > 0.5 {
        let at = (in.world_position.xz - kept.lies.xy) / kept.lies.zw;
        if textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r < 0.003 {
            discard;
        }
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
