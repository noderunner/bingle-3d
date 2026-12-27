// A rift (`rift.rs`): a hole torn in the air, and what is behind it. Nothing of it lies on the surface.
// Each point looks on along its own line of sight through clouds that wind down a throat, the far ones
// showing between the near ones, past stars at three depths, to a light far off at its end. Along the edge
// burns the light it was torn with, licking in from there.
//
// The mesh says where on the rift a corner is. Its first texture coordinates are where on its face, both
// in the rift's heights, its middle at a half and a half; its second's `x` how far in from the rift's edge,
// in its heights too (nought on the edge), and `y` where its own pattern begins (0 to 1), so that what is
// seen from behind is another place. It needs tangents, as a mesh with a relief does: one with none is
// drawn as if looked at from straight before it.
//
// It takes no light and no shadow: it is not there to be lit.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::{globals, view};
@if(TONEMAP_IN_SHADER) import bevy_core_pipeline::tonemapping::tone_mapping;

struct Rift {
    deep: vec4<f32>,
    hot: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> rift: Rift;

const TAU: f32 = 6.28318530718;
// The least a line of sight leans into the rift: from beside it, all is far off.
const LEAST: f32 = 0.24;
// The layers of cloud: how many, how deep the first lies (in the rift's heights), and how much deeper each
// is than the one before it.
const LAYERS: i32 = 9;
const FIRST: f32 = 0.06;
const DEEPER: f32 = 1.42;
// How wide the throat is where it begins and at its end (its half height, in the rift's heights), and how
// much taller than wide.
const MOUTH: f32 = 0.50;
const NECK: f32 = 0.10;
const TALLER: f32 = 1.9;
// How far off the light at the throat's end is.
const END: f32 = 1.7;

// Numbers of a cell's own, 0 to 1, in whole numbers, so that they are the same from every side of the cell.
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

fn turned(p: vec2<f32>, a: f32) -> vec2<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec2<f32>(p.x * c - p.y * s, p.x * s + p.y * c);
}

// Stars at one depth: `p` in cells of theirs, `size` how large one is in them, `pixel` how wide a pixel is
// there. None is drawn smaller than a pixel: it is fainter for it.
fn stars(p: vec2<f32>, own: f32, few: f32, size: f32, pixel: f32, t: f32) -> f32 {
    let cell = vec3<f32>(floor(p), own);
    let lit = hash(cell);
    if lit < few {
        return 0.0;
    }
    let at = 0.25 + 0.5 * vec2<f32>(hash(cell + vec3<f32>(0.0, 0.0, 7.0)), hash(cell + vec3<f32>(0.0, 0.0, 13.0)));
    let big = (lit - few) / (1.0 - few);
    let r = size * (0.45 + 0.55 * big);
    let seen = max(r, pixel * 0.8);
    let twinkle = 0.72 + 0.28 * sin(t * (0.7 + 1.9 * hash(cell + vec3<f32>(0.0, 0.0, 29.0))) + lit * 90.0);
    return min(1.0, (r * r) / (seen * seen)) * (1.0 - smoothstep(seen * 0.35, seen * 1.2, length(fract(p) - at))) * twinkle;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    let own = floor(in.uv_b.y * 64.0 + 0.5) * 5.0;
    let hot = rift.hot.rgb;
    // The light's own hue washed out, for what is brightest and what is far.
    let pale = mix(vec3<f32>(dot(hot, vec3<f32>(0.4))), hot, 0.35) + 0.10;
    // What the clouds turn to farther in, whoever's the light is.
    let far_hue = mix(hot, vec3<f32>(0.20, 0.13, 0.95), 0.78);

    let p = in.uv - 0.5;
    // How far across the rift a line of sight goes for each of its heights that it goes in.
    var run = vec2<f32>(0.0);
@if(VERTEX_TANGENTS) {
    let to_eye = normalize(view.world_position - in.world_position.xyz);
    let n = normalize(in.world_normal);
    let across = normalize(in.world_tangent.xyz);
    // The texture's second coordinate runs down, where the tangents' frame has it run up.
    let up = cross(n, across) * in.world_tangent.w;
    run = vec2<f32>(-dot(to_eye, across), dot(to_eye, up)) / max(dot(to_eye, n), LEAST);
}
    let pixel = length(fwidth(p)) * 0.7;

    // The throat: clouds wind down its wall, turning all together, and each layer is open in its middle on
    // to the next, narrower and darker.
    var light = vec3<f32>(0.0);
    var left = 1.0;
    var deep = FIRST;
    for (var i = 0; i < LAYERS; i++) {
        let q = p + run * deep;
        let within = smoothstep(0.0, 1.1, deep);
        let wide = mix(MOUTH, NECK, sqrt(within));
        let wall = smoothstep(wide * 0.35, wide * 1.15, length(vec2<f32>(q.x * TALLER, q.y)));
        let at = vec3<f32>(turned(q, deep * 3.8 + t * 0.17) * (6.0 + 5.0 * within), deep * 4.6 + t * 0.24 + own);
        let n = 0.64 * noise(at) + 0.36 * noise(at * vec3<f32>(2.3, 2.3, 1.7) + vec3<f32>(5.2, 1.3, -t * 0.21));
        let cloud = smoothstep(0.46, 0.80, n) * wall;
        // A thread of light where the cloud folds.
        let thread = pow(1.0 - abs(2.0 * n - 1.0), 20.0) * wall;
        let paint = mix(hot, far_hue, smoothstep(0.05, 0.50, deep));
        light += left * paint * (cloud * cloud * 0.13 + thread * 0.44) * exp(-deep * 1.3);
        left *= 1.0 - 0.55 * cloud;
        deep *= DEEPER;
    }

    // The stars, behind it all but the last of the clouds.
    let near_sky = stars((p + run * 0.22) * 15.0, own, 0.80, 0.075, pixel * 15.0, t);
    let mid_sky = stars((p + run * 0.62) * 22.0 + 3.1, own + 1.0, 0.72, 0.085, pixel * 22.0, t);
    let far_sky = stars((p + run * 1.40) * 27.0 + 7.7, own + 2.0, 0.60, 0.080, pixel * 27.0, t);
    light += left * (vec3<f32>(1.0, 0.95, 0.86) * near_sky * 1.5 + pale * mid_sky * 1.1 + far_hue * far_sky * 1.6);

    // The light at the end of the throat, breathing.
    let off = p + run * END;
    let end = exp(-dot(off, off) * 30.0) * (0.75 + 0.25 * sin(t * TAU / 5.3));
    light += left * (pale * pow(end, 5.0) * 1.1 + far_hue * end * 0.34);

    // The edge: the light it was torn with, licking in from there in tongues.
    let lick = noise(vec3<f32>(p * 15.0, t * 0.85 + own)) * 0.65 + noise(vec3<f32>(p * 37.0, t * 1.6 + own)) * 0.35;
    let inside = in.uv_b.x;
    light += hot * (exp(-inside / mix(0.004, 0.022, lick * lick)) * 0.95 + exp(-inside / 0.05) * 0.13);
    light += pale * exp(-inside / 0.0035) * 0.6;

    var color = vec4<f32>(rift.deep.rgb + light, 1.0);
@if(TONEMAP_IN_SHADER) {
    color = tone_mapping(color, view.color_grading);
}
    return color;
}
