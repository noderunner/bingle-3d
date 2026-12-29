// Spiders' webs over an area of a picture (`webs.rs`): a `StandardMaterial` lit as Bevy lights one, its paint
// and how much of the picture it hides made here. Round each hub a wheel: spokes out to the area's edges and
// beyond their wheel, and between them a spiral of threads that sag towards the hub, a few of them torn. From
// each hub to the next goes a long thread, and along the edges and close about the hubs lies silk too fine to
// see the threads of. Every thread throws a shadow on what is under it, a little to one side.
//
// The mesh's texture coordinates are places on the area's own plane, in metres, and every length here is in
// metres. No thread is drawn thinner than a pixel: it is fainter for it.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> size: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<uniform> place: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<uniform> hubs: array<vec4<f32>, 4>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var field_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var field_sampler: sampler;

const TAU: f32 = 6.28318530718;
// The silk's paint (linear), and the shadow's; how dark that is, and how far and which way it falls.
const SILK: vec3<f32> = vec3<f32>(0.90, 0.92, 0.95);
const SHADE: vec3<f32> = vec3<f32>(0.006, 0.006, 0.012);
const SHADOW: f32 = 0.55;
const FALLS: vec2<f32> = vec2<f32>(0.00075, 0.00095);
// How thick a spoke, a thread of the spiral and a long thread are.
const SPOKE: f32 = 0.00052;
const THREAD: f32 = 0.00040;
const LINE: f32 = 0.00060;
// How many spokes a wheel has, how far apart the turns of its spiral are (a share of how far it goes out, and
// at the least), how far a thread sags between two spokes, and how far out the spiral begins.
const SPOKES: f32 = 13.0;
const TURNS: f32 = 0.150;
const APART: f32 = 0.0026;
const SAGS: f32 = 0.13;
const INNER: f32 = 0.14;
// How much the finest silk hides, along the edges and about a hub, and how far in from the edge it goes.
const FINE: f32 = 0.42;
const EDGE: f32 = 0.0075;

// Numbers of a cell's own, 0 to 1, in whole numbers, so that they are the same from every side of the cell.
fn hash(p: vec2<f32>) -> f32 {
    let q = vec2<u32>(vec2<i32>(floor(p + 0.5)));
    var n = q.x * 1664525u + q.y * 2246822519u + 1013904223u;
    n = (n ^ (n >> 15u)) * 2246822519u;
    n = (n ^ (n >> 13u)) * 3266489917u;
    n ^= n >> 16u;
    return f32(n >> 8u) / 16777215.0;
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let e = vec2<f32>(0.0, 1.0);
    return mix(mix(hash(i), hash(i + e.yx), u.x), mix(hash(i + e.xy), hash(i + e.yy), u.x), u.y);
}

// How much of a pixel a thread this thick covers, its middle this far off.
fn thread(off: f32, thick: f32, pixel: f32) -> f32 {
    let wide = max(thick, pixel);
    return clamp((wide * 0.5 - off) / pixel + 0.5, 0.0, 1.0) * sqrt(thick / wide);
}

// The turn (of a wheel's spokes, from 0) the nth of them stands at: not quite evenly.
fn spoke(n: f32, own: f32) -> f32 {
    let nth = n - SPOKES * floor(n / SPOKES);
    return n + 0.56 * (hash(vec2<f32>(nth, own)) - 0.5);
}

// How much silk there is at a place, as threads.
fn threads(p: vec2<f32>, pixel: f32) -> f32 {
    let spun = size.z;
    let many = i32(size.w + 0.5);
    var out = 0.0;
    for (var i = 0; i < many; i++) {
        let hub = hubs[i];
        let own = floor(hub.w * 997.0);
        let v = p - hub.xy;
        let r = length(v);
        let far = hub.z;
        // Each a little after the one before it: its spokes, then its spiral.
        let since = clamp(spun * (1.0 + 0.16 * f32(many - 1)) - 0.16 * f32(i), 0.0, 1.0);
        let shot = smoothstep(0.0, 0.34, since);
        let wound = clamp((since - 0.26) / 0.74, 0.0, 1.0);

        // From its hub on to the next one's, sagging a little to one side, and a way beyond both.
        if i + 1 < many {
            let on = hubs[i + 1].xy - hub.xy;
            let long = length(on);
            let way = on / long;
            let k = dot(v, way) / long;
            if k > -0.3 && k < 1.3 * shot {
                let sag = 0.07 * long * 4.0 * k * (1.0 - k) * (hub.w - 0.5);
                let off = abs(dot(v, vec2<f32>(-way.y, way.x)) - sag);
                let ends = smoothstep(-0.3, -0.05, k) * (1.0 - smoothstep(1.05, 1.3, k));
                out = max(out, 0.9 * thread(off, LINE, pixel) * ends);
            }
        }
        if r > far * 1.9 {
            continue;
        }

        // Between which two spokes it lies.
        let turn = (atan2(v.y, v.x) / TAU + hub.w) * SPOKES;
        var left = floor(turn);
        if turn < spoke(left, own) {
            left -= 1.0;
        }
        if turn >= spoke(left + 1.0, own) {
            left += 1.0;
        }
        let a = spoke(left, own);
        let b = spoke(left + 1.0, own);
        let nth = left - SPOKES * floor(left / SPOKES);
        for (var k = 0; k < 2; k++) {
            let at = select(b, a, k == 0);
            let which = nth + f32(k) - select(0.0, SPOKES, nth + f32(k) >= SPOKES);
            let off = abs(turn - at) / SPOKES * TAU;
            // Some end at the edge of the wheel, and some go on to hold on by, finer and finer.
            let goes = far * mix(1.05, 1.85, pow(hash(vec2<f32>(which, own + 3.0)), 1.4)) * shot;
            if off < 1.2 && r < goes {
                out = max(out, thread(r * sin(off), SPOKE, pixel) * (1.0 - smoothstep(0.35 * far + 0.45 * goes, goes, r)));
            }
        }

        // The spiral, sagging between them; its threads hold on to the spokes, a turn of it as far out as one
        // more spoke has been passed.
        let along = clamp((turn - a) / (b - a), 0.0, 1.0);
        let out_to = r / (1.0 - SAGS * 4.0 * along * (1.0 - along));
        let apart = max(far * TURNS, APART);
        // The outermost turns end raggedly.
        let ends = far * (0.90 + 0.16 * hash(vec2<f32>(nth, own + 5.0)));
        let turns = out_to / apart - (nth + along) / SPOKES;
        let whole = floor(turns + 0.5);
        let torn = hash(vec2<f32>(nth + whole * 17.0, own + 7.0)) < 0.07;
        if !torn && out_to > far * INNER && out_to < min(ends, far * wound) {
            out = max(out, 0.92 * thread(abs(turns - whole) * apart, THREAD, pixel));
        }
        // The hub, wound round and round.
        out = max(out, shot * 0.9 * (1.0 - smoothstep(far * 0.045, far * 0.045 + pixel, r)));

    }
    return out;
}

// How much of the finest silk there is: a ragged sheet along the edges, and a haze about each hub.
fn fine(p: vec2<f32>, inside: f32) -> f32 {
    let many = i32(size.w + 0.5);
    var near = 0.0;
    for (var i = 0; i < many; i++) {
        let r = length(p - hubs[i].xy) / hubs[i].z;
        near = max(near, 1.0 - smoothstep(0.0, 1.15, r));
    }
    // Drawn out, as if pulled this way and that.
    let pulled = p + 0.004 * vec2<f32>(noise(p * 90.0), noise(p * 90.0 + 31.0));
    let strands = 0.6 * noise(vec2<f32>(pulled.x * 620.0 + pulled.y * 300.0, pulled.y * 90.0))
        + 0.4 * noise(vec2<f32>(pulled.x * 110.0, pulled.y * 700.0 - pulled.x * 260.0));
    let reach = EDGE * (0.35 + 1.5 * noise(p * 65.0 + 7.0));
    // Only near a web: the rest of the edge is bare.
    let edge = (1.0 - smoothstep(0.0, reach, inside)) * smoothstep(0.0, 0.25, near);
    let lies = smoothstep(0.25, 0.85, strands);
    return (edge * (0.35 + 0.65 * lies) + near * near * (0.16 + 0.55 * lies)) * smoothstep(0.1, 0.9, size.z);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let p = in.uv;
    let pixel = max(length(fwidth(p)) * 0.7071, 1e-6);
    let d = textureSample(field_texture, field_sampler, p * place.xy + place.zw).r * size.x;

    let silk = threads(p, pixel);
    let under = threads(p - FALLS, pixel * 1.6);
    let sheet = clamp(fine(p, d - size.y), 0.0, 1.0) * FINE;
    // The picture's ink between areas stays clear.
    let there = smoothstep(size.y, size.y + 0.0005, d);

    let shown = max(silk, sheet);
    let shaded = under * SHADOW * (1.0 - shown);
    let hides = shown + shaded;
    let paint = (SILK * shown + SHADE * shaded) / max(hides, 1e-4);
    pbr_input.material.base_color = vec4<f32>(paint, hides * there);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    // A little of the light goes through it, so it is pale on the side away from the sun too.
    out.color = vec4<f32>(out.color.rgb + SILK * shown * 0.05, out.color.a);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
