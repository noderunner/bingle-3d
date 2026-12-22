// The water of a pool (`pools.rs`): a `StandardMaterial` lit as Bevy lights one, so the room and
// the lamps shine on it, its paint and its slope made here. Drawn as the pieces standing in it
// are, in flat paint with drawn lines: dark water, darker towards its middle; a net of light
// wandering over it; foam along the rim and round each foot; and rings going out from the feet.
//
// Texture coordinates are where a point is on the surface, in metres of the rim's model.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_view_bindings as view_bindings,
};

struct Surface {
    // The water's paint and the light's on it (linear).
    color: vec4<f32>,
    light: vec4<f32>,
    // Half its reach across and deep, and how many stand in it.
    size: vec4<f32>,
    // Each one's place (x, z), and how far out its foot reaches.
    feet: array<vec4<f32>, 24>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> water: Surface;

// How many cells of the net of light lie to a metre; how far apart the rings are, how fast they
// go out (metres a second) and how far; and how wide the foam is.
const NET: f32 = 170.0;
const RING_APART: f32 = 0.0032;
const RING_SPEED: f32 = 0.0022;
const RING_REACH: f32 = 0.0075;
const FOAM: f32 = 0.0008;

fn hash2(p: vec2<f32>) -> vec2<f32> {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract(vec2<f32>((r.x + r.y) * r.x, (r.x + r.y) * r.y) * 7.13);
}

// How far a point is from the nearest edge between two cells, whose middles wander.
fn net(p: vec2<f32>, t: f32) -> f32 {
    let i = floor(p);
    let f = fract(p);
    var one = 8.0;
    var two = 8.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = vec2<f32>(f32(x), f32(y));
            let spot = 0.5 + 0.42 * sin(t + 6.2831 * hash2(i + c));
            let d = length(c + spot - f);
            if d < one {
                two = one;
                one = d;
            } else if d < two {
                two = d;
            }
        }
    }
    return two - one;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let p = in.uv;
    let t = view_bindings::globals.time;
    let pixel = max(length(fwidth(p)) * 0.7, 1e-6);
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    let sway = vec2<f32>(sin(p.y * 260.0 + t * 0.9), cos(p.x * 230.0 - t * 0.8)) * 0.0011;
    let q = p + sway;
    // Drawn as wide as a pixel at the least, and paler from too far to see it.
    let edge = net(q * NET, t * 0.55);
    let wide = max(0.055, pixel * NET);
    let line = (1.0 - smoothstep(wide * 0.6, wide * 1.4, edge)) * clamp(0.075 / wide, 0.0, 1.0);

    // From the rim: about how far, in metres.
    let r = length(p / water.size.xy);
    let from_rim = (1.0 / max(r, 0.05) - 1.0) * length(p);
    let shore = from_rim + (sway.x + sway.y) * 0.5;
    var foam = 1.0 - smoothstep(0.0034, 0.0040, shore);

    var ring = 0.0;
    var slope = vec2<f32>(0.0);
    for (var i = 0; i < i32(water.size.z); i++) {
        let foot = water.feet[i];
        let away = p - foot.xy;
        let out = length(away) - foot.z;
        if out < 0.0 || out > RING_REACH {
            continue;
        }
        let near = 1.0 - out / RING_REACH;
        // Each its own time, so they do not all ripple at once.
        let phase = out / RING_APART - t * RING_SPEED / RING_APART + f32(i) * 0.37;
        let crest = abs(fract(phase) - 0.5) * RING_APART;
        let thick = max(0.00028 * near, pixel * 0.6);
        ring = max(ring, (1.0 - smoothstep(thick * 0.6, thick * 1.5, crest)) * near * near);
        slope += normalize(away) * sin(phase * 6.2831) * near * 0.22;
        foam = max(foam, 1.0 - smoothstep(FOAM * 0.7, FOAM, out + sway.x * 0.25));
    }

    // Deeper towards the middle.
    let deep = mix(1.25, 0.55, smoothstep(0.0, 0.010, from_rim));
    var paint = water.color.rgb * deep;
    paint = mix(paint, water.light.rgb, line * mix(0.45, 0.22, smoothstep(0.0, 0.012, from_rim)));
    paint = mix(paint, water.light.rgb, ring * 0.65);
    paint = mix(paint, mix(water.light.rgb, vec3<f32>(1.0), 0.45), foam * 0.75);
    pbr_input.material.base_color = vec4<f32>(paint, 1.0);
    pbr_input.material.perceptual_roughness = mix(0.14, 0.7, foam);
    let small = vec2<f32>(cos(q.x * 700.0 + t * 1.3), sin(q.y * 640.0 - t * 1.1)) * 0.06;
    let local = normalize(vec3<f32>(-slope.x - small.x, 1.0, -slope.y - small.y));
    pbr_input.N = mesh_functions::mesh_normal_local_to_world(local, in.instance_index);
    pbr_input.world_normal = pbr_input.N;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    // Some of its light is its own, so it is water in a dark corner too.
    out.color += vec4<f32>(water.light.rgb * (line * 0.05 + ring * 0.05) + water.color.rgb * 0.05, 0.0);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
