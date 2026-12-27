// The signs on the stones (`genesis.rs`): no letters of anyone's, rows of them cut in both faces of each,
// under one that is greater than the rest. They are written, stroke by stroke, as the stone comes to stand
// there, burn, and beat with the heart.
//
// A corner is where it is on its stone, which is 1 tall; its first texture coordinates are which stone that is
// and which face, its second where it is on the face.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Genesis {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, when the heap is torn open, and when all is called back.
    size: vec4<f32>,
    // How far the slime has come and how far it has gone back, how hard the heart beats, and what is left
    // of all of it (each 0 to 1).
    comes: vec4<f32>,
    // How bright the signs burn, how bright it is in the egg, how much they look at whoever looks, and the
    // light it is first seen in (each 0 to 1).
    burns: vec4<f32>,
    // The colors of its flesh, of its eyes and the signs, and of the slime, linear.
    flesh: vec4<f32>,
    glow: vec4<f32>,
    slime: vec4<f32>,
    // Which way it is looked at from (x, z), and when the first stone comes and its signs begin.
    faces: vec4<f32>,
    // Where the first corner (x, z) of the area's distances is from the foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place is, how far its farthest corner is from the foot, and how high over
    // that the air is clear of what stands beside it.
    keeps: vec4<f32>,
    // The stones: where the foot of each is, and how tall it is (0 for none); how it is turned; and how much
    // later than the first it comes, a number of its own, and how long ago one of the last beats was.
    stones: array<vec4<f32>, 7>,
    turns: array<vec4<f32>, 7>,
    lates: array<vec4<f32>, 7>,
    // The cells: where the middle of each is, and how far it reaches (0 for none).
    cells: array<vec4<f32>, 32>,
    // Which way it is about to divide, and how far that has come.
    ways: array<vec4<f32>, 32>,
    // Where its eye is from its middle, and how far open.
    eyes: array<vec4<f32>, 32>,
    // How flat it lies, how far it has gone back, and a number of its own.
    states: array<vec4<f32>, 32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> genesis: Genesis;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

const TAU: f32 = 6.28318530718;
const STONES: i32 = 7;
const CELLS: i32 = 32;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// How far inside the area a place is (x, z from the foot), in metres: nothing outside it.
fn inside_area(p: vec2<f32>) -> f32 {
    let at = (p - genesis.lies.xy) / genesis.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * genesis.keeps.x;
}

// Two numbers of a place's own (0 to 1).
fn chances(p: vec2<f32>) -> vec2<f32> {
    var q = fract(vec3<f32>(p.xyx) * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.xx + q.yz) * q.zy);
}

struct Sign {
    @builtin(position) position: vec4<f32>,
    @location(0) on: vec2<f32>,
    @location(1) at: vec3<f32>,
    @location(2) @interpolate(flat) which: vec2<f32>,
}

fn turned(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let u = 2.0 * cross(q.xyz, v);
    return v + q.w * u + cross(q.xyz, u);
}

@vertex
fn vertex(vertex_in: Vertex) -> Sign {
    var out: Sign;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let i = i32(vertex.uv.x + 0.5);
    let one = genesis.stones[i];
    out.which = vertex.uv;
    out.on = vertex.uv_b;
    if one.w <= 0.0 || genesis.burns.x <= 0.0 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
        return out;
    }
    // A hair before the stone.
    let lifted = vertex.position + vec3<f32>(0.0, 0.0, sign(vertex.position.z) * 0.004);
    out.at = one.xyz + turned(genesis.turns[i], lifted * one.w);
    out.position = position_world_to_clip(genesis.foot.xyz + out.at);
    return out;
}

fn line(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    let k = clamp(dot(p - a, b - a) / max(dot(b - a, b - a), 1e-5), 0.0, 1.0);
    return vec2<f32>(length(p - a - (b - a) * k), k);
}

// Round `c`, so far off, from the angle `a` for `turn` of a full turn.
fn arc(p: vec2<f32>, c: vec2<f32>, r: f32, a: f32, turn: f32) -> vec2<f32> {
    let d = p - c;
    let k = fract((atan2(d.y, d.x) - a) / TAU);
    if k <= turn {
        return vec2<f32>(abs(length(d) - r), k / turn);
    }
    let first = c + r * vec2<f32>(cos(a), sin(a));
    let last = c + r * vec2<f32>(cos(a + TAU * turn), sin(a + TAU * turn));
    let to_first = length(p - first);
    let to_last = length(p - last);
    return select(vec2<f32>(to_last, 1.0), vec2<f32>(to_first, 0.0), to_first < to_last);
}

// How far off the nearest stroke of a sign is that has been written so far (`written`, 0 to 1).
fn strokes(p: vec2<f32>, seed: vec2<f32>, written: f32) -> f32 {
    var near = 9.0;
    for (var s = 0; s < 4; s++) {
        let own = chances(seed * 7.3 + f32(s) * 19.0);
        let more = chances(seed * 3.1 + f32(s) * 41.0 + 5.0);
        let began = f32(s) * 0.25;
        let done = clamp((written - began) / 0.25, 0.0, 1.0);
        if done <= 0.0 {
            break;
        }
        var stroke = vec2<f32>(9.0, 0.0);
        if own.x < 0.42 {
            let c = (more - 0.5) * vec2<f32>(0.7, 0.8);
            stroke = arc(p, c, 0.26 + 0.42 * own.y, TAU * more.y, 0.35 + 0.55 * more.x);
        } else if own.x < 0.82 {
            let a = (floor(own.y * 8.0) + 0.3 * more.x) * TAU / 8.0;
            let way = vec2<f32>(cos(a), sin(a));
            let c = (more - 0.5) * 0.7;
            stroke = line(p, c - way * 0.62, c + way * 0.55);
        } else {
            stroke = vec2<f32>(max(length(p - (more - 0.5) * 1.3) - 0.10, 0.0), 0.0);
        }
        if stroke.y <= done {
            near = min(near, stroke.x);
        }
    }
    return near;
}

// The one over the rest: an eye, in rings that do not close.
fn great(p: vec2<f32>, own: f32, written: f32) -> f32 {
    var near = 9.0;
    for (var s = 0; s < 6; s++) {
        let done = clamp(written * 6.0 - f32(s), 0.0, 1.0);
        if done <= 0.0 {
            break;
        }
        var stroke = vec2<f32>(9.0, 0.0);
        let a = TAU * chances(vec2<f32>(own * 97.0, f32(s) * 3.0)).x;
        if s < 2 {
            // Its lids.
            let up = select(-1.0, 1.0, s == 0);
            stroke = arc(p, vec2<f32>(0.0, -0.75 * up), 1.25, up * 0.927 + select(-0.004, 0.0, s == 0), 0.205);
            if s == 1 {
                stroke = arc(p, vec2<f32>(0.0, 0.75), 1.25, -TAU * 0.5 + 0.927, 0.205);
            }
        } else if s < 4 {
            stroke = arc(p, vec2<f32>(0.0), select(0.17, 0.36, s == 2), a, 0.80);
        } else {
            let k = f32(s) - 4.5;
            stroke = arc(p, vec2<f32>(0.0), 0.93 + 0.13 * (k + 0.5), a, 0.30 + 0.12 * k);
        }
        if stroke.y <= done {
            near = min(near, stroke.x);
        }
    }
    return near;
}

@fragment
fn fragment(in: Sign) -> @location(0) vec4<f32> {
    let i = i32(in.which.x + 0.5);
    let one = genesis.stones[i];
    let late = genesis.lates[i];
    let t = genesis.foot.w;
    // Not in the slime, nor past the outline.
    let clear = smoothstep(0.0, genesis.size.x * 0.06, in.at.y - genesis.size.x * 0.10) * smoothstep(0.0004, 0.0016, inside_area(in.at.xz));
    if clear <= 0.0 {
        discard;
    }
    let since = t - genesis.faces.w - late.x;
    let p = in.on;
    let own = late.y + in.which.y * 0.37;
    var near = 9.0;
    // The great one, high on it.
    let up = vec2<f32>(0.0, 0.725);
    let size = 0.108;
    near = great((p - up) / size, own, clamp((since - 0.7) / 1.0, 0.0, 1.0)) * size;
    // The rows, read from the top.
    let cell = vec2<f32>(0.106, 0.122);
    let row = floor((0.575 - p.y) / cell.y);
    if row >= 0.0 && row < 4.0 {
        let column = floor(p.x / cell.x + 0.5);
        let middle = vec2<f32>(column * cell.x, 0.575 - (row + 0.5) * cell.y);
        if abs(column) < 1.5 {
            let order = (row * 3.0 + column + 1.0) / 13.0;
            let written = clamp((since - order * 1.5) / 0.35, 0.0, 1.0);
            let seed = vec2<f32>(row * 5.0 + column + own * 91.0, own * 53.0 + row);
            near = min(near, strokes((p - middle) / (cell * vec2<f32>(0.40, 0.38)), seed, written) * cell.x * 0.40);
        }
    }
    // Cut by hand, and worn.
    let worn = noise(vec3<f32>(p * 3.1, own)) - 0.5;
    let wide = 0.0050 * (1.0 + 1.1 * worn);
    let core = smoothstep(wide * 1.5, wide * 0.55, near);
    let halo = exp(-near / 0.012) * 0.26 + exp(-near / 0.045) * 0.09;
    let beats = 0.62 + 0.45 * genesis.comes.z + 0.55 * genesis.burns.w;
    let glow = genesis.glow.rgb;
    let color = (mix(glow, vec3<f32>(1.0), 0.28) * core * 1.35 + glow * halo) * beats * genesis.burns.x * clear * genesis.comes.w;
    return vec4<f32>(color, core * 0.4 * genesis.burns.x * clear);
}
