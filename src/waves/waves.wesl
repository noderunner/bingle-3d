// Water that moves near its shore (`waves.rs`): a `StandardMaterial` lit as Bevy lights one,
// its color lightened towards a pale foam along slow crests that come in towards the shore. Its
// field (red: 1 at the shore, falling to 0 as far out as the waves reach, 0 where there are
// none) says where. The crests are narrow bands with edges softened over a pixel, as a cel's
// are; a slow swell along the shore keeps them from being copies of the coast.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_view_bindings as view_bindings,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var field_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var field_sampler: sampler;

// How many crests lie across the field's reach at once; how many seconds one takes to come in
// as far as the next; how much of a crest's width is foam; how far the water is lightened
// towards the foam on a crest at the shore, and by the slow brightening the shore's water has
// besides; and the foam's paint (linear).
const CRESTS: f32 = 2.5;
const PERIOD: f32 = 4.0;
const FOAM_WIDTH: f32 = 0.16;
const STRENGTH: f32 = 0.22;
const SHIMMER: f32 = 0.05;
const FOAM: vec3<f32> = vec3<f32>(0.80, 0.92, 1.0);

// How much a point of the field is foam at time t: on a crest, near enough the shore.
// No branch: a derivative (fwidth) is taken alike everywhere, and the fade is 0 where the field
// is 0.
fn foam(near: f32, uv: vec2<f32>, t: f32) -> f32 {
    let out = 1.0 - near;
    let swell = 0.06 * sin(uv.x * 140.0 + t * 0.35) * sin(uv.y * 110.0 - t * 0.27);
    // Less out as time goes on: each crest comes in towards the shore.
    let phase = (out + swell) * CRESTS + t / PERIOD;
    let f = fract(phase);
    let soft = max(fwidth(phase), 1e-4);
    let crest = clamp(f / soft, 0.0, 1.0) * clamp((FOAM_WIDTH - f) / soft, 0.0, 1.0);
    let fade = smoothstep(0.0, 0.35, near) * (0.5 + 0.5 * near);
    let shimmer = SHIMMER * near * near * (0.5 + 0.5 * sin(t * 0.8 + out * 6.0));
    return STRENGTH * crest * fade + shimmer;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );
    let near = textureSample(field_texture, field_sampler, in.uv).r;
    let t = view_bindings::globals.time;
    let base = pbr_input.material.base_color;
    pbr_input.material.base_color = vec4<f32>(mix(base.rgb, FOAM, foam(near, in.uv, t)), base.a);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
