// What `cast/kept.wesl` draws, as it is told to the effects that work from how far off things are, how
// they face and how they move (smoothing over time, the shade in corners): cut off in the same places,
// or what is behind the part cut away would be lost to them.

import bevy_pbr::prepass::io::{VertexOutput, FragmentOutput};
@if(MOTION_VECTOR_PREPASS)
import bevy_pbr::render::pbr_prepass_functions::calculate_motion_vector;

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

fn is_cut(at_all: vec3<f32>) -> bool {
    if kept.cut.w > 0.5 && at_all.y >= kept.up_to.x {
        return false;
    }
    let place = at_all.xz;
    let past = abs(place - kept.floor.xy) - kept.floor.zw;
    if max(past.x, past.y) > 0.0 {
        return true;
    }
    if kept.cut.w > 0.5 {
        let at = (place - kept.lies.xy) / kept.lies.zw;
        return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r < 0.003;
    }
    return false;
}

@if(PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    if is_cut(in.world_position.xyz) {
        discard;
    }
    var out: FragmentOutput;
@if(NORMAL_PREPASS)
    out.normal = vec4<f32>(normalize(in.world_normal) * select(-0.5, 0.5, is_front) + vec3<f32>(0.5), 1.0);
@if(MOTION_VECTOR_PREPASS)
    out.motion_vector = calculate_motion_vector(in.world_position, in.previous_world_position);
    return out;
}
@else
@fragment
fn fragment(in: VertexOutput) {
    if is_cut(in.world_position.xyz) {
        discard;
    }
}
