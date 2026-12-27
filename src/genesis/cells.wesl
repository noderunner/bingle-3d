// The egg, and all that comes of it (`genesis.rs`): each cell a ball of thin flesh with an eye in it for a
// heart. Where one is pressed to another both are flat; so one that divides is a ball with a wall through it,
// then two, a furrow between them, then a heap of them. Sloughed off, they lie on the slime and creep.
//
// A ball's corner is told which of them it is of; how far out it is, is worked out here. The eye within is
// drawn on the flesh over it, where the line of sight would come on it.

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

struct Cell {
    @builtin(position) position: vec4<f32>,
    // Where it is from the foot of what awakens.
    @location(0) at: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // How near a wall it is to another (0 to 1).
    @location(2) pressed: f32,
    @location(3) @interpolate(flat) which: u32,
}

// How far from its cell's middle each half of an eye is as that divides (`genesis::PARTED`).
const PARTED: f32 = 0.46;

// The lesser of two, one running into the other.
fn lesser(a: f32, b: f32, k: f32) -> f32 {
    let h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}

// Where the `i`th cell ends, that way from its middle; and how near another it is.
fn ends_at(i: u32, way: vec3<f32>) -> vec4<f32> {
    let t = genesis.foot.w;
    let one = genesis.cells[i];
    let is = genesis.states[i];
    var far = one.w;
    var near = 0.0;
    for (var j = 0u; j < 32u; j++) {
        let other = genesis.cells[j];
        if j == i || other.w <= 0.0 {
            continue;
        }
        let gap = other.xyz - one.xyz;
        let apart = length(gap);
        if apart < 1e-5 || apart > one.w + other.w {
            continue;
        }
        let along = dot(way, gap / apart);
        if along <= 0.02 {
            continue;
        }
        let wall = max((apart * apart + one.w * one.w - other.w * other.w) / (2.0 * apart), one.w * 0.01) / along;
        near = max(near, smoothstep(one.w * 1.30, one.w * 0.92, wall));
        far = lesser(far, wall, one.w * 0.16);
    }
    // It is never still; and what creeps puts out feet.
    let own = is.z * 7.0;
    let feet = clamp(1.0 - is.x, 0.0, 0.5);
    let sways = noise(way * 0.17 + vec3<f32>(own, 0.10 * t, own * 1.7)) - 0.5;
    let reaches = noise(vec3<f32>(way.x * 0.30 + own, way.z * 0.30 - own, 0.16 * t)) - 0.42;
    far *= 1.0 + sways * 0.10 + 2.3 * feet * max(reaches, -0.12) * smoothstep(0.35, -0.2, way.y);
    let part = genesis.ways[i];
    let along = dot(way, part.xyz);
    far *= 1.0 + 0.30 * part.w * (1.0 - part.w) * (along * along - 0.33);
    return vec4<f32>(way * vec3<f32>(1.0, is.x, 1.0) * far, near);
}

@vertex
fn vertex(vertex_in: Vertex) -> Cell {
    var out: Cell;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let which = u32(vertex.uv.x + 0.5);
    let one = genesis.cells[which];
    let way = normalize(vertex.position);
    out.which = which;
    if one.w <= 1e-6 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
        return out;
    }
    let here = ends_at(which, way);
    let aside = normalize(cross(way, select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(way.y) > 0.9)));
    let over = cross(way, aside);
    let e = select(0.10, 0.05, which == 0u);
    let a = ends_at(which, normalize(way + aside * e)).xyz - here.xyz;
    let b = ends_at(which, normalize(way + over * e)).xyz - here.xyz;
    out.at = one.xyz + here.xyz;
    out.normal = normalize(cross(a, b));
    out.pressed = here.w;
    out.position = position_world_to_clip(genesis.foot.xyz + out.at);
    return out;
}

// An eye: a ball there that reaches so far, from which the line of sight comes to it (`start`, `way`), looking
// that way and so far open. Its color, and how much of it is seen.
fn looks(start: vec3<f32>, way: vec3<f32>, at: vec3<f32>, round: f32, gaze: vec3<f32>, open: f32, own: f32) -> vec4<f32> {
    let to = at - start;
    let ahead = dot(to, way);
    let miss = dot(to, to) - ahead * ahead;
    let within = 1.0 - miss / (round * round);
    if within <= 0.0 {
        return vec4<f32>(0.0);
    }
    let m = (way * (ahead - sqrt(within) * round) - to) / round;
    let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), gaze));
    let over = cross(gaze, side);
    let u = dot(m, side);
    let w = dot(m, over);
    let front = dot(m, gaze);
    let off = length(vec2<f32>(u, w));
    // The white of it, sallow, with blood in it.
    let t = genesis.foot.w;
    let around = atan2(w, u);
    let blood = 1.0 - abs(noise(vec3<f32>(m * 0.42 + own)) - 0.5) * 10.0;
    var color = mix(vec3<f32>(0.62, 0.55, 0.36), vec3<f32>(0.46, 0.12, 0.10), smoothstep(0.2, 1.0, blood) * smoothstep(0.45, 0.95, off)) * (0.22 + 0.40 * max(front, 0.0)) * (1.0 - 0.35 * genesis.burns.z) + vec3<f32>(0.20, 0.05, 0.03) * genesis.burns.y * genesis.comes.z;
    // The iris, which is a light, and a slit in it.
    let glow = genesis.glow.rgb;
    let iris = 0.60;
    let fibers = noise(vec3<f32>(cos(around) * 0.9 + own, sin(around) * 0.9, off * 0.35)) * 0.7 + noise(vec3<f32>(cos(around) * 2.3, sin(around) * 2.3 + own, 0.3)) * 0.5;
    let k = off / iris;
    let burns = mix(glow * vec3<f32>(1.10, 0.95, 0.45), glow * vec3<f32>(0.45, 0.85, 0.55), smoothstep(0.35, 1.0, k)) * (0.35 + 1.05 * fibers) * (1.0 - 0.80 * smoothstep(0.80, 1.0, k));
    let is_iris = smoothstep(iris, iris * 0.95, off) * step(0.0, front);
    let beats = 0.80 + 0.35 * genesis.comes.z + 0.45 * genesis.burns.z;
    color = mix(color, burns * beats, is_iris);
    let wide = iris * mix(0.17, 0.30, genesis.burns.z) * sqrt(max(1.0 - pow(w / (iris * 0.86), 2.0), 0.0));
    color *= 1.0 - 0.97 * is_iris * smoothstep(wide + 0.035, wide, abs(u));
    // The light on it.
    let shine = smoothstep(0.16, 0.08, length(vec2<f32>(u + 0.22, w - 0.26)));
    color += vec3<f32>(0.75, 0.85, 0.75) * shine * 0.7 * step(0.0, front);
    // Its lids: flesh, shut on a line.
    let gape = open * 0.80 * sqrt(max(1.0 - pow(min(abs(u) / 0.96, 1.0), 2.0), 0.0));
    let shut = smoothstep(gape - 0.03, gape + 0.03, abs(w)) * step(-0.2, front);
    let crease = exp(-pow((abs(w) - gape) / 0.055, 2.0));
    let lid = genesis.flesh.rgb * genesis.flesh.rgb * mix(0.42, 0.10, crease);
    color = mix(color, lid, max(shut, step(front, -0.2)));
    return vec4<f32>(color, smoothstep(0.0, 0.16, within));
}

@fragment
fn fragment(in: Cell) -> @location(0) vec4<f32> {
    let i = in.which;
    let one = genesis.cells[i];
    let is = genesis.states[i];
    let part = genesis.ways[i];
    let t = genesis.foot.w;
    let reach = genesis.size.x;
    let tall = genesis.size.y;
    // Low down none is past the outline of the area.
    if in.at.y < genesis.keeps.z && inside_area(in.at.xz) < 0.0006 {
        discard;
    }
    let eye = normalize(view.world_position - genesis.foot.xyz - in.at);
    let local = in.at - one.xyz;
    let m = local / one.w;
    var normal = normalize(in.normal);
    let own = is.z * 7.0;
    let wrinkles = vec3<f32>(noise(m * 0.55 + own), noise(m.yzx * 0.55 + own + 0.3), noise(m.zxy * 0.55 + own + 0.6)) - 0.5;
    normal = normalize(normal + wrinkles * 0.16);
    let facing = clamp(dot(normal, eye), 0.0, 1.0);
    let edge = 1.0 - facing;

    let flesh = genesis.flesh.rgb;
    let deep = flesh * flesh;
    let toward = vec3<f32>(genesis.faces.x, 0.0, genesis.faces.y);
    let key = normalize(toward + vec3<f32>(genesis.faces.y * 0.5, 1.5, -genesis.faces.x * 0.5));
    let lit = 0.5 + 0.5 * dot(normal, key);

    // What it is made of: thin flesh, paler where it is seen aslant, clouds and grains in it, and veins on it.
    let within = m - eye * 0.55 * facing;
    let cloud = noise(within * 0.36 + vec3<f32>(own, 0.02 * t, 0.0));
    let grains = smoothstep(0.60, 0.74, noise(within * 1.45 + own));
    let vein = 1.0 - abs(noise(m * 0.30 + vec3<f32>(own, own, 0.0)) - 0.5) * 15.0;
    let twig = 1.0 - abs(noise(m.zxy * 0.72 + own) - 0.5) * 11.0;
    let large = smoothstep(0.08, 0.26, one.w / tall);
    let veins = clamp(smoothstep(0.1, 1.0, vein) + 0.55 * smoothstep(0.2, 1.0, twig), 0.0, 1.0) * mix(0.35, 0.85, large);
    var body = mix(deep * 0.55, flesh * 0.85, 0.35 + 0.65 * cloud);
    body = mix(body, flesh * vec3<f32>(1.10, 1.05, 0.95), 0.55 * grains);
    body = mix(body, vec3<f32>(0.20, 0.016, 0.035), veins * 0.75);

    let gone = in.pressed;
    var color = body * (0.05 + 0.27 * lit * lit) * mix(1.0, 0.45, gone) * (1.0 - 0.45 * genesis.burns.z);
    // The light within: it comes through where the flesh is thin, and with each beat.
    let warm = genesis.burns.y * (0.42 + 1.05 * genesis.comes.z);
    let core = genesis.eyes[i].xyz / one.w;
    let to_core = length(within - core);
    let glows = exp(-to_core * to_core * 1.1) * 0.75 + 0.30 * pow(facing, 1.5);
    color += deep * vec3<f32>(1.75, 0.72, 0.50) * warm * glows * (0.45 + 0.9 * cloud) * (1.0 - 0.70 * veins);
    color += flesh * vec3<f32>(1.5, 0.50, 0.32) * warm * gone * 0.55;

    // The eye in it: one, or as it divides two.
    let bent = refract(-eye, normal, 0.82);
    let way = select(bent, -eye, dot(bent, bent) < 0.5);
    let seat = genesis.eyes[i];
    let round = one.w * 0.56 * mix(1.0, 0.80, part.w);
    let step_ = floor(t * 0.85 + is.z * 5.0);
    let turns = smoothstep(0.0, 0.14, fract(t * 0.85 + is.z * 5.0));
    let roams = mix(chances(vec2<f32>(step_ - 1.0, own * 31.0)), chances(vec2<f32>(step_, own * 31.0)), turns) - 0.5;
    // It looks about, and never far from whoever looks at it, from whichever side.
    let at_you = normalize(view.world_position - genesis.foot.xyz - one.xyz);
    let sideways = normalize(vec3<f32>(at_you.z, 0.0, -at_you.x) + vec3<f32>(1e-4, 0.0, 0.0));
    let idle = normalize(at_you + sideways * roams.x * 1.25 + vec3<f32>(0.0, roams.y * 0.8, 0.0));
    let gaze = normalize(mix(idle, at_you, genesis.burns.z));
    let split = part.xyz * part.w * PARTED * one.w;
    var seen = looks(local, way, seat.xyz + split, round, gaze, seat.w, own);
    if part.w > 0.0 {
        let other = looks(local, way, seat.xyz - split, round, gaze, seat.w, own + 0.4);
        let which = select(0.0, 1.0, dot(m, part.xyz) < 0.0);
        let both = mix(seen, other, which);
        seen = select(both, seen, other.a <= 0.0);
        seen = select(seen, other, seen.a <= 0.0);
    }
    // Seen through its flesh: clear in the middle, lost toward the edges and behind a wall.
    let clear = seen.a * smoothstep(0.12, 0.62, facing) * (1.0 - 0.55 * gone) * (1.0 - 0.25 * veins * (1.0 - seat.w));
    color = mix(color, seen.rgb + color * 0.18, clear * 0.94);

    // Its skin: pale at its edges, the signs' light on those turned to them, and wet.
    color += mix(flesh, vec3<f32>(1.0, 0.86, 0.80), 0.35) * pow(edge, 2.6) * 0.40 * (0.45 + 0.75 * lit) * (1.0 - 0.6 * gone);
    let behind = clamp(0.35 - dot(normal, toward), 0.0, 1.0);
    color += genesis.glow.rgb * genesis.burns.x * pow(edge, 2.0) * behind * 0.55;
    let half_way = normalize(key + eye);
    let hits = max(dot(normal, half_way), 0.0);
    color += vec3<f32>(0.92, 1.0, 0.92) * (0.75 * pow(hits, 170.0) + 0.09 * pow(hits, 22.0)) * (1.0 - 0.7 * gone);
    color += vec3<f32>(1.0, 0.92, 0.78) * genesis.burns.w * (0.24 * body * lit + 0.35 * pow(hits, 90.0));
    // Slime on it, low down.
    let low = smoothstep(tall * 0.16, 0.0, in.at.y) * smoothstep(0.40, 0.60, noise(m * 0.45 + own) + 0.25 * (1.0 - in.at.y / (tall * 0.16)));
    color = mix(color, genesis.slime.rgb * (0.12 + 0.32 * lit), 0.55 * low * (1.0 - clear * 0.7));
    return vec4<f32>(color, 1.0);
}
