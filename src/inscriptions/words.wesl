// Words written on things on the table (`inscriptions.rs`): a `StandardMaterial` in the ink's
// paint, lit as Bevy lights one, and seen where its picture of the words says. The picture has
// no smaller copies of itself (it is drawn into, not loaded), so where it is drawn smaller than
// it is, one sample of it would skip whole strokes of a letter and break them up. Each pixel
// instead takes the mean of a grid of samples across the part of the picture it covers: the
// letters stay whole and sharp whatever size they are seen at.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var picture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var picture_sampler: sampler;

// How many samples a pixel takes across and down the part of the picture it covers.
const TAPS: i32 = 4;

// How much of a pixel the words cover: the mean of the picture's alpha across its footprint.
fn coverage(uv: vec2<f32>) -> f32 {
    let across = dpdx(uv);
    let down = dpdy(uv);
    var sum = 0.0;
    for (var i = 0; i < TAPS; i++) {
        for (var j = 0; j < TAPS; j++) {
            let o = (vec2<f32>(f32(i), f32(j)) + 0.5) / f32(TAPS) - 0.5;
            sum += textureSampleLevel(picture, picture_sampler, uv + o.x * across + o.y * down, 0.0).a;
        }
    }
    return sum / f32(TAPS * TAPS);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let covered = coverage(in.uv);
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    // A stroke thinner than a pixel is not left faint: what little covers it, a little more.
    let seen = clamp(1.0 - pow(1.0 - covered, 1.6), 0.0, 1.0);
    pbr_input.material.base_color = vec4<f32>(pbr_input.material.base_color.rgb, seen);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
