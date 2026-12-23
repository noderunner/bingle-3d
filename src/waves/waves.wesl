// Moving water (`waves.rs`): a `StandardMaterial` lit as Bevy lights one, whose water swells, bends
// what is painted under it, carries a web of light, breaks in pale crests on its shores and
// glints. Its field says where: red, how near the shore it is (1 there, falling to 0 as far out as
// the crests reach); green, how much of it is water; blue, how open the water is (0 at a shore,
// 1 far out). A field that says only the first (a grey picture) has water only near its shores.
//
// It is drawn for a board that is read: what is painted there keeps its own color, lightened and
// darkened by the water over it, and nothing of it is moved further than a line's width or two.
// Edges are softened over a pixel and no harder, as a cel's are, and what would be finer than a
// pixel fades out.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_view_bindings as view_bindings,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var field_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var field_sampler: sampler;

// Every length here is of the picture's width, so the water is as large on any board.
//
// The swell: how far it moves what lies under it, how much it lightens and darkens it, and how
// much darker the open sea is than its shallows.
const BENDS: f32 = 0.0017;
const SWELL: f32 = 0.32;
const DEEP: f32 = 0.28;
// The web of light: how many of its cells lie across the picture, how wide its threads are
// against a cell, and how far they lighten the water in the shallows and out at sea.
const CELLS: f32 = 30.0;
const THREAD: f32 = 0.13;
const WEB_NEAR: f32 = 0.90;
const WEB_FAR: f32 = 0.68;
// The crests: how many lie across their reach at once; how many seconds one takes to come in as
// far as the next; how much of a crest's width is foam; how much of the paint is foam's on one;
// how wide the foam that lies along the shore is; and the foam's paint (linear).
const CRESTS: f32 = 2.0;
const PERIOD: f32 = 4.5;
const FOAM_WIDTH: f32 = 0.20;
const FOAM_STRENGTH: f32 = 0.50;
const SURF: f32 = 0.10;
const FOAM: vec3<f32> = vec3<f32>(0.80, 0.92, 1.0);
// How smooth the water is, and how far the swell tips its light.
const SMOOTH: f32 = 0.30;
const TIPS: f32 = 0.16;

const TURN: f32 = 6.2831853;

fn hash2(p: vec2<f32>) -> vec2<f32> {
    let q = fract(vec3<f32>(p.xyx) * vec3<f32>(0.1031, 0.1030, 0.0973));
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.xx + r.yz) * r.zy);
}

// One long wave: its slope (x, y) and its height (z), `waves` of them across the picture.
fn wave(p: vec2<f32>, toward: vec2<f32>, waves: f32, turns: f32, t: f32) -> vec3<f32> {
    let a = dot(p, toward) * waves * TURN - t * turns * TURN;
    return vec3<f32>(toward * cos(a), sin(a));
}

// The swell at a point: waves of several lengths that cross, so that it never repeats to the eye.
fn swell(p: vec2<f32>, t: f32) -> vec3<f32> {
    let bent = p + 0.012 * vec2<f32>(sin(p.y * 23.0 + t * 0.21), cos(p.x * 19.0 - t * 0.17));
    return 0.42 * wave(bent, vec2<f32>(0.80, 0.60), 9.0, 0.16, t)
        + 0.33 * wave(bent, vec2<f32>(-0.45, 0.89), 14.0, 0.21, t)
        + 0.25 * wave(bent, vec2<f32>(0.97, -0.26), 23.0, 0.30, t);
}

// Bends a web's straight threads into curves, as light through moving water is.
fn curled(p: vec2<f32>, t: f32) -> vec2<f32> {
    let a = p + 0.24 * vec2<f32>(sin(p.y * 2.3 + t * 0.61), sin(p.x * 2.1 - t * 0.53));
    return a + 0.13 * vec2<f32>(sin(a.y * 5.1 - t * 0.83), sin(a.x * 4.7 + t * 0.71));
}

// How near a point is to the edge between two cells of a web that drifts and changes, in cells:
// the difference between how far its two nearest points are.
fn web(p: vec2<f32>, t: f32) -> f32 {
    let cell = floor(p);
    let at = p - cell;
    var first = 8.0;
    var second = 8.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let next = vec2<f32>(f32(x), f32(y));
            let seed = hash2(cell + next);
            let point = next + 0.5 + 0.42 * sin(t * (0.45 + 0.35 * seed.yx) + TURN * seed);
            let d = distance(at, point);
            second = min(second, max(first, d));
            first = min(first, d);
        }
    }
    return second - first;
}

// How much of the water's paint the foam is: on the crests that come in to the shore, torn by the
// web, and on the shore itself. No branch: a derivative (fwidth) is taken alike everywhere, and
// it is 0 where the field is 0.
fn foam(near: f32, p: vec2<f32>, torn: f32, t: f32) -> f32 {
    let out = 1.0 - near;
    let wander = 0.10 * sin(p.x * 70.0 + t * 0.35) * sin(p.y * 62.0 - t * 0.27);
    // Less out as time goes on: each crest comes in towards the shore.
    let phase = (out + wander) * CRESTS + t / PERIOD;
    let f = fract(phase);
    let soft = max(fwidth(phase), 1e-4);
    let wide = FOAM_WIDTH * (0.45 + 0.75 * torn) * (0.35 + 0.65 * near);
    let crest = clamp(f / soft, 0.0, 1.0) * clamp((wide - f) / soft, 0.0, 1.0);
    let edge = SURF * (1.0 + 0.6 * sin(t * TURN / PERIOD + p.x * 40.0 + p.y * 33.0)) * (0.6 + 0.8 * torn);
    let along = max(fwidth(near), 1e-4);
    let surf = smoothstep(1.0 - edge - along, 1.0 - edge + along, near) * step(0.02, near);
    return clamp(crest * smoothstep(0.0, 0.30, near) + surf, 0.0, 1.0);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let size = vec2<f32>(textureDimensions(field_texture));
    let across = vec2<f32>(1.0, size.x / size.y);
    let t = view_bindings::globals.time;
    let field = textureSample(field_texture, field_sampler, in.uv);
    let near = field.r;
    let wet = field.g;
    let open = smoothstep(0.0, 1.0, field.b);
    let p = in.uv / across;
    let lift = swell(p, t);

    // What is painted under it is seen where the swell bends it to: not at a shore, whose line is
    // the land's too.
    var bent = in;
    bent.uv = in.uv + lift.xy * across * BENDS * wet * smoothstep(0.0, 0.35, field.b);
    var pbr_input = pbr_input_from_standard_material(bent, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );
    let base = pbr_input.material.base_color;

    // The web, drawn out along the swell; a finer one in it where the camera is near enough.
    let q = p * CELLS + lift.xy * 0.16;
    let pixel = max(fwidth(q.x) + fwidth(q.y), 1e-4);
    let apart = web(curled(q, t), t);
    let finer = web(curled(q * 2.7 + 17.0, t * 1.3), t * 1.3);
    // A thread is a bright line in a softer light, wider where the swell is high.
    let wide = THREAD * (0.7 + 0.6 * lift.z);
    let seen = clamp(THREAD * 6.0 / pixel, 0.0, 1.0);
    let threads = (0.62 * (1.0 - smoothstep(wide * 0.45, wide * 0.45 + pixel, apart))
        + 0.38 * (1.0 - smoothstep(0.0, wide * 3.2, apart))) * seen;
    let small = (1.0 - smoothstep(0.0, THREAD + pixel * 2.7, finer)) * (1.0 - smoothstep(0.02, 0.10, pixel)) * 0.40;
    // Brightest where the swell gathers it.
    let gathered = 0.55 + 0.45 * lift.z;
    let light = max(threads, small) * gathered * mix(WEB_NEAR, WEB_FAR, open);

    var color = base.rgb * (1.0 - DEEP * open) * (1.0 + SWELL * lift.z);
    color = mix(color, color * 2.3 + vec3<f32>(0.030, 0.065, 0.080), light);
    color = mix(color, FOAM, FOAM_STRENGTH * foam(near, p, clamp(apart * 1.6, 0.0, 1.0), t));
    pbr_input.material.base_color = vec4<f32>(mix(base.rgb, color, wet), base.a);

    // The room's lights glint on it: it is smoother than what it lies on, and the swell tips it.
    let was = pbr_input.material.perceptual_roughness;
    pbr_input.material.perceptual_roughness = mix(was, SMOOTH, wet);
    let tipped = vec3<f32>(-lift.x, 0.0, -lift.y) * TIPS * wet;
    pbr_input.N = normalize(pbr_input.N + tipped - pbr_input.N * dot(pbr_input.N, tipped));

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
