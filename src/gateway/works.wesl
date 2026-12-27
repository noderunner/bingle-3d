// The rings of a lock and its key (`gateway.rs`): bands of old metal cut with signs that burn, which lie on
// the ground and then leave it and tumble about one another; and a key of silver that comes down into the
// middle of them. One mesh, solid, bent and placed here.
//
// A corner's first texture coordinates are what it is of (`KIND_...`) and which of those. A ring's position is
// how far round it is (0 to 1), how far across its band (-1 to 1) and on which side of it (-1 or 1), and its
// normal how far outward and how far up it faces, as it lies; the key's are where they are on it, its tip at the
// origin and 1 long.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Gateway {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how far the ball reaches when it is full, and how far the lock
    // does on the ground.
    size: vec4<f32>,
    // How high the key's tip is, how far it is turned, how much of it is seen, and how long it is.
    key: vec4<f32>,
    // How high the ball's middle is and how far it reaches now, how far its skin has gone, and how far the
    // globes in it have come (the last two 0 to 1).
    ball: vec4<f32>,
    // The light of the lines, the burst's light, how far what is on the ground has gone out again, and what
    // is left of all of it (each 0 to 1).
    goes: vec4<f32>,
    // When its skin bursts, when the key turns, when the gateway opens, and which way the rings' marks are in
    // line (radians).
    when: vec4<f32>,
    // The light of the lock, and the color of the sky in the ball, linear.
    light: vec4<f32>,
    sky: vec4<f32>,
    // Where the first corner (x, z) of the area's distances is from the foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place is, how far its farthest corner is from the foot, and how high over
    // that the air is clear of what stands beside it.
    keeps: vec4<f32>,
    // Of each ring: how far it is turned and tilted, how high its middle is, and how far it reaches.
    rings: array<vec4<f32>, 5>,
    // And which way the axis lies it tilts about, half how wide it is, how much of it is there, and how much
    // is seen.
    ways: array<vec4<f32>, 5>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> gateway: Gateway;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

const TAU: f32 = 6.28318530718;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// How far inside the area a place is (x, z from the foot), in metres: nothing outside it.
fn inside_area(p: vec2<f32>) -> f32 {
    let at = (p - gateway.lies.xy) / gateway.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * gateway.keeps.x;
}

// A number of a cell's own, 0 to 1, in whole numbers, so that it is the same from every side of the cell.
fn hash(p: vec3<f32>) -> f32 {
    let q = vec3<u32>(vec3<i32>(floor(p + 0.5)));
    var n = q.x * 1664525u + q.y * 2246822519u + q.z * 3266489917u + 1013904223u;
    n = (n ^ (n >> 15u)) * 2246822519u;
    n = (n ^ (n >> 13u)) * 3266489917u;
    n ^= n >> 16u;
    return f32(n >> 8u) / 16777215.0;
}

// The colors of a film so thick, as of oil on dark water: rose, violet and teal.
fn film(thick: f32) -> vec3<f32> {
    return vec3<f32>(0.50, 0.30, 0.66) + vec3<f32>(0.44, 0.30, 0.30) * cos(TAU * (thick * vec3<f32>(1.0, 1.08, 0.74) + vec3<f32>(0.02, 0.46, 0.20)));
}

struct Metal {
    @builtin(position) position: vec4<f32>,
    // Where it is from the foot, and how much of it is seen.
    @location(0) at: vec4<f32>,
    @location(1) normal: vec3<f32>,
    // How far round a ring it is and how far across, or how high on the key; and which side it faces.
    @location(2) own: vec3<f32>,
    @location(3) @interpolate(flat) kind: vec2<f32>,
}

const KIND_RING: f32 = 0.0;
const KIND_KEY: f32 = 1.0;
const KIND_PEARL: f32 = 2.0;

// Turned about a line through the origin that is 1 long.
fn about(p: vec3<f32>, line: vec3<f32>, a: f32) -> vec3<f32> {
    return p * cos(a) + cross(line, p) * sin(a) + line * dot(line, p) * (1.0 - cos(a));
}

@vertex
fn vertex(vertex_in: Vertex) -> Metal {
    var out: Metal;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let kind = vertex.uv.x;
    let faces = gateway.when.w;
    var at = vec3<f32>(0.0);
    var normal = vec3<f32>(0.0);
    var seen = 0.0;
    if kind < KIND_RING + 0.5 {
        let which = i32(vertex.uv.y + 0.5);
        let ring = gateway.rings[which];
        let way = gateway.ways[which];
        let thick = gateway.size.y * 0.0085;
        let a = TAU * vertex.position.x + ring.x + faces;
        let out_way = vec3<f32>(cos(a), 0.0, sin(a));
        at = out_way * (ring.w + vertex.position.y * way.y) + vec3<f32>(0.0, vertex.position.z * thick, 0.0);
        normal = out_way * vertex.normal.x + vec3<f32>(0.0, vertex.normal.y, 0.0);
        let line = vec3<f32>(cos(way.x), 0.0, sin(way.x));
        at = about(at, line, ring.y);
        normal = about(normal, line, ring.y);
        at.y += ring.z + thick + 0.0004;
        out.own = vec3<f32>(vertex.position.x, vertex.position.y, vertex.normal.y);
        seen = way.w * step(0.001, way.z);
    } else {
        let long = gateway.key.w;
        let up = vec3<f32>(0.0, 1.0, 0.0);
        // About the upright x turns away from z: the other way round than the rings are measured.
        let turned = -(gateway.key.y + faces);
        at = about(vertex.position * long, up, turned) + up * gateway.key.x;
        normal = about(vertex.normal, up, turned);
        out.own = vertex.position;
        seen = gateway.key.z;
    }
    out.position = position_world_to_clip(gateway.foot.xyz + at);
    if seen <= 0.003 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.at = vec4<f32>(at, seen);
    out.normal = normal;
    out.kind = vertex.uv;
    return out;
}

fn line(d: f32, wide: f32) -> f32 {
    return 1.0 - smoothstep(wide * 0.6, wide * 1.4, abs(d));
}

// A sign no hand has made: an arc, a stroke across it and dots, by numbers of its own; `p` from -1 to 1.
fn sign(p: vec2<f32>, own: vec3<f32>) -> f32 {
    let a = hash(own);
    let b = hash(own + vec3<f32>(0.0, 0.0, 3.0));
    let c = hash(own + vec3<f32>(0.0, 0.0, 7.0));
    let r = 0.34 + 0.26 * a;
    let opens = floor(b * 8.0) * TAU / 8.0;
    let to_gap = abs(fract((atan2(p.y, p.x) - opens) / TAU + 0.5) - 0.5) * TAU;
    var on = line(length(p) - r, 0.085) * smoothstep(0.35, 0.55, to_gap + step(0.7, c) * 4.0);
    // A stroke through it, along one of four ways.
    let k = floor(c * 4.0) * TAU / 8.0;
    let q = vec2<f32>(p.x * cos(k) + p.y * sin(k), p.y * cos(k) - p.x * sin(k));
    on = max(on, line(q.x + (a - 0.5) * 0.5, 0.08) * step(abs(q.y), 0.72) * step(0.25, b));
    // And dots.
    let d = vec2<f32>(cos(opens + 1.2), sin(opens + 1.2)) * 0.74;
    on = max(on, 1.0 - smoothstep(0.08, 0.15, length(p - d)));
    on = max(on, (1.0 - smoothstep(0.08, 0.15, length(p + d * 0.2))) * step(0.5, a));
    return on;
}

// What a room of dark, a light over it and the ball's glow look like in something polished.
fn mirrored(way: vec3<f32>, at: vec3<f32>) -> vec3<f32> {
    let high = smoothstep(0.35, 0.95, way.y) * 0.55 + smoothstep(-0.2, 0.25, way.y) * smoothstep(0.45, 0.2, way.y) * 0.16;
    let to_ball = normalize(vec3<f32>(0.0, gateway.ball.x, 0.0) - at + vec3<f32>(0.0, 1e-5, 0.0));
    let burns = smoothstep(0.0, 0.3, gateway.ball.y / gateway.size.z) * (1.0 - gateway.ball.z);
    let ball = pow(max(dot(way, to_ball), 0.0), 3.0) * burns;
    // And three tall lights about it, or what is upright would have nothing to shine with.
    let round = atan2(way.z, way.x) - gateway.when.w;
    let tall = pow(0.5 + 0.5 * cos(3.0 * round + 0.9), 9.0) * (1.0 - smoothstep(0.35, 0.75, abs(way.y)));
    return vec3<f32>(0.62, 0.68, 0.86) * (high + 0.62 * tall) + (gateway.sky.rgb * 1.3 + film(way.y * 1.4 + way.x) * 0.35) * ball;
}

@fragment
fn fragment(in: Metal) -> @location(0) vec4<f32> {
    let seen = in.at.w;
    let at = in.at.xyz;
    // Low down it keeps to its area, and higher to where nothing else stands.
    let within = smoothstep(0.0002, 0.0012, inside_area(at.xz));
    let clear = smoothstep(gateway.keeps.z, gateway.keeps.z + gateway.size.x * 0.25, at.y);
    var there = seen * max(within, clear);
    let t = gateway.foot.w;
    let eye = normalize(view.world_position - gateway.foot.xyz - at);
    let normal = normalize(in.normal);
    let faces = clamp(abs(dot(normal, eye)), 0.0, 1.0);
    let edge = pow(1.0 - faces, 4.0);
    let light = gateway.light.rgb;
    let locked = smoothstep(gateway.when.y, gateway.when.y + 0.9, t);
    var color = vec3<f32>(0.0);
    if in.kind.x < KIND_RING + 0.5 {
        let which = i32(in.kind.y + 0.5);
        let ring = gateway.rings[which];
        let way = gateway.ways[which];
        // It draws itself round from its mark, both ways, its ends burning.
        let from_mark = abs(fract(in.own.x + 0.5) - 0.5) * 2.0;
        if from_mark > way.z {
            discard;
        }
        let drawing = (1.0 - smoothstep(0.0, 0.07, way.z - from_mark)) * (1.0 - smoothstep(0.95, 1.0, way.z));
        // Worn: darker in its hollows.
        let round = TAU * ring.w * in.own.x;
        let across = in.own.y * way.y;
        let worn = noise(vec3<f32>(round * 60.0, across * 60.0, in.kind.y * 0.31)) * 0.6 + noise(vec3<f32>(round * 210.0, across * 210.0, 0.4)) * 0.4;
        let rough = (worn - 0.5) * 0.35;
        let way_back = reflect(-eye, normalize(normal + rough * vec3<f32>(eye.z, 0.2, -eye.x)));
        let metal = mix(vec3<f32>(0.40, 0.25, 0.10), vec3<f32>(0.84, 0.62, 0.32), worn);
        color = metal * (0.020 + 0.75 * mirrored(way_back, at)) + metal * edge * 0.12;
        // The signs, and a line along either side of them; on its faces, not on its edges.
        let flat_face = step(0.5, abs(in.own.z));
        let many = 18.0 + 6.0 * in.kind.y;
        let cell = floor(in.own.x * many);
        let long = TAU * ring.w / many;
        let p = vec2<f32>((fract(in.own.x * many) - 0.5) * long / way.y, in.own.y) * vec2<f32>(1.0, 1.35);
        let own = vec3<f32>(cell, in.kind.y, 11.0 + step(0.0, in.own.z));
        // Each breathes at a pace of its own, brighter once the lock is open.
        let breathes = 0.55 + 0.45 * sin(t * (1.1 + 1.7 * hash(own + vec3<f32>(0.0, 0.0, 19.0))) + cell * 2.3);
        // And as the rings fall in line, a light runs round them.
        let runs = exp(-pow((fract(in.own.x - (t - gateway.when.y) * 0.9 - 0.13 * in.kind.y) - 0.5) * 5.0, 2.0)) * locked;
        let signs = sign(p * step(abs(p.x), 1.0) + vec2<f32>(9.0, 0.0) * step(1.0, abs(p.x)), own);
        let rims = line(abs(in.own.y) - 0.86, 0.05);
        // Off the ground they burn the brighter.
        let aloft = smoothstep(0.0, gateway.size.y * 0.15, ring.z);
        let burns = 0.30 + 0.35 * breathes + 0.9 * locked + 1.4 * runs + 1.3 * aloft;
        color += light * flat_face * (signs * burns + rims * (0.22 + 0.5 * locked));
        // Its mark: a wedge that is in line with the others' once the lock is open.
        let m = (in.own.x - round_to(in.own.x)) * TAU * ring.w / way.y;
        let wedge = 1.0 - smoothstep(0.0, 0.16, abs(m) - 0.42 * (0.55 + 0.45 * in.own.y));
        color = mix(color, light * (0.8 + 1.9 * locked), wedge * flat_face);
        color += light * drawing * 2.4;
        color += light * (1.0 - flat_face) * 0.10 * (0.4 + locked);
    } else if in.kind.x < KIND_KEY + 0.5 {
        let way_back = reflect(-eye, normal);
        let silver = vec3<f32>(0.80, 0.83, 0.92);
        color = silver * (0.030 + 1.75 * mirrored(way_back, at)) + silver * edge * 0.55;
        // Lines cut round its stem and light in them, up from its bit as it turns.
        let climbs = smoothstep(0.0, 0.25, (t - gateway.when.y) * 0.9 - in.own.y + 0.15);
        let cuts = pow(0.5 + 0.5 * sin(in.own.y * 190.0 + 3.0 * atan2(in.own.z, in.own.x)), 14.0) * step(0.24, in.own.y) * step(in.own.y, 0.52);
        color += light * (cuts * (0.35 + 1.8 * climbs) + 0.10 * climbs + 0.03);
        // Where it goes into the lock it is lit from below.
        color += light * exp(-max(at.y, 0.0) / (gateway.size.y * 0.05)) * 0.9 * gateway.goes.x;
    } else {
        let thick = 0.8 + normal.y * 0.9 + t * 0.21 + in.kind.y + noise(normal * 0.4 + vec3<f32>(0.0, t * 0.05, 0.0)) * 0.8;
        color = film(thick) * (0.10 + 0.75 * pow(1.0 - faces, 1.6)) + mirrored(reflect(-eye, normal), at) * 0.7 + gateway.sky.rgb * 0.16;
    }
    if there <= 0.01 {
        discard;
    }
    return vec4<f32>(color * there, there);
}

fn round_to(x: f32) -> f32 {
    return floor(x + 0.5);
}
