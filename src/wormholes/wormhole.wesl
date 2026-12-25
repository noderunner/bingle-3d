// A wormhole between two areas (`wormholes.rs`): a throat of light bent over from the one to the
// other, flaring out like a trumpet onto each. Two streams wind along it against each other, one each
// way, rings of light run in from both mouths, and its sides are bright where they are seen edge on, as
// glass is. In each mouth, on the area, light turns inward into the dark.
//
// Which part a point is of is its second texture coordinates' `x`: 0 the throat, 1 and 2 the mouths at
// its two ends. On the throat the first are how far along it a point is, in metres, and once round it (0
// to 1), and the second's `y` how long all of it is. In a mouth the first are where a point is, against
// the mouth's radius. Blended premultiplied: the light is added to what is behind, darkened first by the
// alpha.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{globals, view};

struct Hole {
    // The two streams' light, linear.
    one: vec4<f32>,
    other: vec4<f32>,
    // How far it is open (0 to 1), how fast its light runs (0 still), where its own pattern begins, and how
    // bright all of it is.
    now: vec4<f32>,
    // The window a map drawn larger is seen in (its least x and z on the table, and its greatest), how far
    // the map goes on past each of its sides (least x, greatest x, least z, greatest z; 0 to 1), and how far
    // in from there what is in the air fades (`map_zoom/veil.rs`).
    window: vec4<f32>,
    past: vec4<f32>,
    fades: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> hole: Hole;

const TAU: f32 = 6.28318530718;
// How far round a stream winds in a metre, how fast it runs (metres a second), and how many of its
// strands there are to a metre along it and round it.
const WINDS: f32 = 62.0;
const RUNS: f32 = 0.030;
const STRANDS: f32 = 46.0;
const ROUND: f32 = 2.3;
// How far apart the rings are, in metres.
const RINGS: f32 = 0.0125;

// A cell's own number, 0 to 1, in whole numbers, so that it is the same from every side of the cell.
fn hash(p: vec3<f32>) -> f32 {
    let q = vec3<u32>(vec3<i32>(floor(p + 0.5)));
    var n = q.x * 1664525u + q.y * 2246822519u + q.z * 3266489917u + 1013904223u;
    n = (n ^ (n >> 15u)) * 2246822519u;
    n = (n ^ (n >> 13u)) * 3266489917u;
    n ^= n >> 16u;
    return f32(n >> 8u) / 16777215.0;
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let e = vec2<f32>(0.0, 1.0);
    let near = mix(mix(hash(i + e.xxx), hash(i + e.yxx), u.x), mix(hash(i + e.xyx), hash(i + e.yyx), u.x), u.y);
    let far = mix(mix(hash(i + e.xxy), hash(i + e.yxy), u.x), mix(hash(i + e.xyy), hash(i + e.yyy), u.x), u.y);
    return mix(near, far, u.z);
}

// Strands of light along the throat, winding `way` round it and running that way along it.
fn stream(along: f32, round: f32, way: f32, t: f32) -> f32 {
    let a = round * TAU + way * along * WINDS;
    let s = (along - way * t * RUNS) * STRANDS;
    let p = vec3<f32>(cos(a) * ROUND, sin(a) * ROUND, s + way * 17.0 + hole.now.z * 40.0);
    let n = 0.68 * noise(p) + 0.32 * noise(p * 2.3 + 5.0);
    return pow(1.0 - abs(2.0 * n - 1.0), 8.0);
}

fn throat(in: VertexOutput, is_front: bool, t: f32) -> vec4<f32> {
    let along = in.uv.x;
    let long = in.uv_b.y;
    let near = min(along, long - along);
    let share = along / long;
    let toward = normalize(view.world_position - in.world_position.xyz);
    let facing = abs(dot(normalize(in.world_normal), toward));
    let edge = pow(1.0 - facing, 2.2);

    let there = stream(along, in.uv.y, 1.0, t);
    let back = stream(along, in.uv.y, -1.0, t);
    let paint = mix(hole.one.rgb, hole.other.rgb, smoothstep(0.15, 0.85, share));
    let ring = pow(0.5 + 0.5 * cos(TAU * (near / RINGS - t * 0.55)), 9.0);
    // Lines drawn down into each mouth, winding, as such a throat is drawn on paper.
    let funnel = 1.0 - smoothstep(0.004, 0.026, near);
    let lines = pow(0.5 + 0.5 * cos(in.uv.y * TAU * 9.0 + near * 260.0 - t * 0.8), 14.0) * funnel;

    var light = paint * (0.05 + 1.0 * edge + 0.75 * ring * (0.35 + 0.65 * edge) + 0.9 * lines);
    light += hole.one.rgb * there * 1.35 + hole.other.rgb * back * 1.35;
    // Paler where the two meet.
    light += (hole.one.rgb + hole.other.rgb + 0.25) * there * back * 1.1;
    // Its far side is seen through the near one.
    light *= select(0.45, 1.0, is_front);
    // It fades into the mouth's own light.
    let foot = smoothstep(0.0, 0.004, near);
    light *= 0.35 + 0.65 * foot;
    let dark = (0.42 + 0.36 * edge + 0.16 * max(there, back)) * (0.4 + 0.6 * foot);

    // Closing, it draws back from its middle into its mouths.
    let gate = 1.0 - smoothstep(hole.now.x * 1.15 - 0.15, hole.now.x * 1.15, near / (long * 0.5));
    let open = mix(gate, 1.0, step(1.0, hole.now.x));
    return vec4<f32>(light, dark) * open;
}

fn mouth(in: VertexOutput, t: f32) -> vec4<f32> {
    let r = length(in.uv) / max(hole.now.x, 0.001);
    let a = atan2(in.uv.y, in.uv.x);
    let first = in.uv_b.x < 1.5;
    let paint = select(hole.other.rgb, hole.one.rgb, first);
    let across = select(hole.one.rgb, hole.other.rgb, first);
    // Arms winding in, tighter toward the middle, and a second set the other way, finer.
    let wind = log(max(r, 0.02));
    let arms = pow(0.5 + 0.5 * sin(a * 3.0 + wind * 5.2 + t * 1.5), 2.5);
    let fine = pow(0.5 + 0.5 * sin(a * 7.0 + wind * 9.0 + t * 2.3 + hole.now.z * TAU), 4.0);
    let within = 1.0 - smoothstep(0.93, 1.0, r);
    let deep = smoothstep(0.10, 0.75, r);
    let rim = exp(-pow((r - 0.93) / 0.055, 2.0));
    let halo = exp(-max(r - 1.0, 0.0) / 0.11) * step(1.0, r) * smoothstep(1.38, 1.12, r);
    let light = paint * (arms * deep * within * 0.85 + rim * 1.5 + halo * 0.55) + across * fine * deep * within * 0.55;
    let dark = max(within * 0.90, halo * 0.25);
    return vec4<f32>(light, dark) * smoothstep(0.0, 0.05, hole.now.x);
}

// How much is left of it on its way out over the edge of the window.
fn seen_there(p: vec2<f32>) -> f32 {
    let away = vec4<f32>(p.x - hole.window.x, hole.window.z - p.x, p.y - hole.window.y, hole.window.w - p.y);
    let left = 1.0 - hole.past * (1.0 - smoothstep(vec4<f32>(0.0), hole.fades, away));
    return left.x * left.y * left.z * left.w;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let t = globals.time * hole.now.y + hole.now.z * 9.0;
    var out: vec4<f32>;
    if in.uv_b.x < 0.5 {
        out = throat(in, is_front, t);
    } else {
        out = mouth(in, t);
    }
    let left = seen_there(in.world_position.xz);
    return vec4<f32>(out.rgb * hole.now.w, clamp(out.a, 0.0, 1.0)) * left;
}
