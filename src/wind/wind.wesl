// A light wind over a surface (`wind.rs`): a `StandardMaterial` lit as Bevy lights one, over which gusts go
// now and then. A gust runs in a lane of its own, along lines that all bend alike, so that one follows the
// next: a soft haze with fine threads in it that stream faster than it goes, thin at its head and at its
// tail, and dust between them. Most lanes are empty at any time, and then the ground is as it is painted.
//
// Every length is in metres of the table.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions,
    mesh_view_bindings as view_bindings,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> paint: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<uniform> toward: vec4<f32>;

// How many sets of lanes lie over one another; how wide a lane of the first is, and how much wider each of
// the next; how far a gust goes from out of sight to out of sight, how long that takes it at the least, and
// how long it is.
const SETS: i32 = 3;
const LANE: f32 = 0.085;
const WIDER: f32 = 1.55;
const RUN: f32 = 1.7;
const LASTS: f32 = 7.5;
const LONG: f32 = 0.42;
// How many of the lanes have a gust in them at any time, how much of the ground the thickest of it hides, and
// how much darker the ground is under it.
const FEW: f32 = 0.48;
const HIDES: f32 = 0.62;
const DARKER: f32 = 0.10;
// How many threads there are to a metre across, how many times one is as long as it is wide, and how fast they
// stream through the gust, in metres a second.
const THREADS: f32 = 210.0;
const DRAWN: f32 = 26.0;
const STREAMS: f32 = 0.16;
const DUST: f32 = 520.0;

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

// How much of a stream there is at a point `along` the wind and `off` its lines: its haze (x), its threads
// (y) and its dust (z). `pixel` is how wide a pixel is there.
fn gusts(along: f32, off: f32, pixel: f32, t: f32) -> vec3<f32> {
    var out = vec3<f32>(0.0);
    var lane_wide = LANE;
    for (var i = 0; i < SETS; i++) {
        let own = f32(i) * 37.0;
        let at = off / lane_wide + 0.37 * f32(i);
        let lane = floor(at);
        let lasts = LASTS * (1.0 + 0.45 * hash(vec2<f32>(lane, own + 1.0)));
        let gone = t / lasts + hash(vec2<f32>(lane, own + 2.0));
        let turn = floor(gone);
        let long = LONG * (0.65 + 0.7 * hash(vec2<f32>(lane + turn * 7.0, own + 3.0)));
        let blows = step(hash(vec2<f32>(lane + turn * 13.0, own + 4.0)), FEW);
        // How far behind its head this is, of its length.
        let head = (gone - turn) * (RUN + long) - RUN * 0.5;
        let behind = (head - along) / long;
        let there = smoothstep(0.0, 0.22, behind) * (1.0 - smoothstep(0.35, 1.0, behind));
        // Narrower towards its tail, and it wavers from one edge of its lane to the other.
        let side = (at - lane - 0.5 + 0.13 * sin(along * 17.0 + lane * 2.1 + own)) * 2.0;
        let wide = mix(0.78, 0.42, clamp(behind, 0.0, 1.0));
        let across = max(1.0 - side * side / (wide * wide), 0.0);
        let body = blows * there * across;
        if body > 0.0 {
            let run = along - t * STREAMS;
            // What is finer than a pixel is seen as its mean.
            let seen = clamp(1.0 / (THREADS * pixel * 1.6), 0.0, 1.0);
            let coarse = noise(vec2<f32>(run * THREADS / DRAWN + own, off * THREADS));
            let fine = noise(vec2<f32>(run * THREADS / DRAWN * 1.7 + own + 9.0, off * THREADS * 2.3));
            let thread = mix(0.22, pow(1.0 - abs(2.0 * coarse - 1.0), 5.0), seen)
                + 0.5 * mix(0.22, pow(1.0 - abs(2.0 * fine - 1.0), 6.0), clamp(seen * 1.5 - 0.5, 0.0, 1.0));
            // Dust: a grain in a few of the cells of a net that is carried on.
            let net = vec2<f32>((along - t * STREAMS * 1.9) * DUST * 0.42, off * DUST);
            let cell = floor(net);
            let grain = step(0.93, hash(cell + own))
                * (1.0 - smoothstep(0.10, 0.42, length((fract(net) - 0.5) * vec2<f32>(0.8, 1.0))));
            out += body * vec3<f32>(across, thread, grain * clamp(1.4 - DUST * pixel, 0.0, 1.0));
        }
        lane_wide *= WIDER;
    }
    return min(out, vec3<f32>(1.0));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );
    // Where it is on the board, however large its map is drawn (`map_zoom.rs`).
    let m = mesh_functions::get_world_from_local(in.instance_index);
    let turned = transpose(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz));
    let p = (turned * (in.world_position.xyz - m[3].xyz) / dot(m[0].xyz, m[0].xyz)).xz;
    let t = view_bindings::globals.time;

    // Along the wind and off it, the lines it follows bending slowly to one side and the other.
    let way = toward.xy;
    let along = dot(p, way);
    let off = dot(p, vec2<f32>(-way.y, way.x))
        + 0.024 * sin(along * 7.3 + 0.9 + t * 0.045)
        + 0.011 * sin(along * 16.1 + 2.4 - t * 0.06);
    let pixel = max(length(fwidth(p)) * 0.7, 1e-6);
    let blown = gusts(along, off, pixel, t);

    let base = pbr_input.material.base_color.rgb;
    let haze = blown.x * 0.26;
    let cover = clamp(haze + blown.y * 0.52 + blown.z * 0.55, 0.0, 1.0) * HIDES;
    let color = mix(base * (1.0 - DARKER * blown.x), paint.rgb, cover);
    pbr_input.material.base_color = vec4<f32>(color, pbr_input.material.base_color.a);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
