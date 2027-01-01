// A star cut in the ground and what it opens on (`hellmouth.rs`): lines of fire that run from point to point; the
// ground they have burned to stone; the six stones of it, which fall and come up again; and the shaft under them,
// its walls laid in blocks, its floor a fire. One mesh, solid, placed here.
//
// A corner's first texture coordinates are what it is of (`KIND_...`) and which of those. The ground's position is
// from corner to corner of the area's picture (0 to 1); all else is in the star's own measure, its first point along
// x and 1 from its middle, the shaft 1 deep and the stones 1 thick.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Mouth {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how far the star's points are from its middle, and how deep the shaft
    // is.
    size: vec4<f32>,
    // How far the ground has burned to stone, how strong the lines burn and the shaft glows, and what is left of all
    // of it (each 0 to 1).
    goes: vec4<f32>,
    // Which way the star's first point is (radians), how thick the stones are, whether the shaft is open (0 or 1),
    // and how dark the room is.
    lays: vec4<f32>,
    // Of each point: how far its fire has caught and its line has run; and, of the first, how far the ring has
    // closed.
    runs: array<vec4<f32>, 5>,
    // The ring that rolls out: how far from the middle it is and how strong; how strong the shadow in the smoke is;
    // and whether what is drawn is that (1), or what awakens under the ground (0).
    rolls: vec4<f32>,
    // Where the torch is from the foot, and how strong it burns.
    torch: vec4<f32>,
    // The paint of the fire, and of the glow in the depth, linear.
    light: vec4<f32>,
    deep: vec4<f32>,
    // Where the board's picture is at the foot, and how far it goes on to the metre, along and across; and what it is
    // tinted, its last 0 where there is none.
    print: vec4<f32>,
    tint: vec4<f32>,
    // Where the first corner (x, z) of the area's distances is from the foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place is, how far its farthest corner is from the foot, and how high over that the air
    // is clear of what stands beside it.
    keeps: vec4<f32>,
    // Of each stone: how it is turned (a quaternion); and how far it is moved, and how far it goes on downward under
    // itself.
    turned: array<vec4<f32>, 6>,
    moved: array<vec4<f32>, 6>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> mouth: Mouth;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var print_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var print_sampler: sampler;

const TAU: f32 = 6.28318530718;
// How far over the foot the ground is as it is drawn, in metres; and how much of how far under that a thing is, is
// left of it.
const LIES: f32 = 0.0006;
const SQUEEZED: f32 = 0.00125;
// How far from the star's middle the corners between its points are (`hellmouth::INNER`).
const INNER: f32 = 0.381966;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// How far inside the area a place is (x, z from the foot), in metres: nothing outside it.
fn inside_area(p: vec2<f32>) -> f32 {
    let at = (p - mouth.lies.xy) / mouth.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * mouth.keeps.x;
}

// A place (x, z from the foot) in the star's own measure: its first point along x, 1 from its middle.
fn own(p: vec2<f32>) -> vec2<f32> {
    let c = cos(mouth.lays.x);
    let s = sin(mouth.lays.x);
    return vec2<f32>(p.x * c + p.y * s, p.y * c - p.x * s) / mouth.size.z;
}

// How far round from the nearest of the star's points (radians: 0 to a tenth of the way round).
fn from_tip(q: vec2<f32>) -> f32 {
    return abs(fract(atan2(q.y, q.x) / (TAU / 5.0) + 0.5) - 0.5) * TAU / 5.0;
}

// How far outside the star a place is, in its own measure: less than nothing in it.
fn star(q: vec2<f32>) -> f32 {
    let a = from_tip(q);
    let f = length(q) * vec2<f32>(cos(a), sin(a));
    let tip = vec2<f32>(1.0, 0.0);
    let along = INNER * vec2<f32>(cos(TAU / 10.0), sin(TAU / 10.0)) - tip;
    let off = f - tip - along * clamp(dot(f - tip, along) / dot(along, along), 0.0, 1.0);
    let side = along.x * f.y - along.y * (f.x - tip.x);
    return length(off) * select(1.0, -1.0, side > 0.0);
}

// What is under the ground as it is to be drawn: where it is on the picture, but, as far as the depth buffer is
// told, just over the board, which is whole; and what is deeper under what is not. (The depth a place of the ground
// has in the picture, and a part of how much farther than that this is.)
fn over_board(clip: vec4<f32>) -> vec4<f32> {
    let ground = vec4<f32>(0.0, 1.0, 0.0, -(mouth.foot.y + LIES)) * view.world_from_clip;
    let there = -(ground.x * clip.x + ground.y * clip.y + ground.w * clip.w) / ground.z;
    return vec4<f32>(clip.xy, there + (clip.z - there) * SQUEEZED, clip.w);
}

// Where the line of sight to a place under the ground goes in (x, z from the foot).
fn goes_in(at: vec3<f32>) -> vec2<f32> {
    let eye = view.world_position - mouth.foot.xyz - vec3<f32>(0.0, LIES, 0.0);
    return mix(eye, at, eye.y / max(eye.y - at.y, 1e-5)).xz;
}

// The glow that stands in the shaft, so far down (to the shaft's depth): how much of it is before what is there.
fn hazy(down: f32) -> f32 {
    let d = max(down, 0.0);
    return 0.74 * (1.0 - exp(-4.2 * d * sqrt(d)));
}

fn glowing(down: f32) -> vec3<f32> {
    return mouth.deep.rgb * mix(0.16, 1.45, smoothstep(0.03, 0.42, down)) * mouth.goes.z;
}

const KIND_GROUND: f32 = 0.0;
const KIND_WALL: f32 = 1.0;
const KIND_FLOOR: f32 = 2.0;
const KIND_STONE: f32 = 3.0;

fn hash(p: vec2<f32>) -> f32 {
    let q = vec2<u32>(vec2<i32>(floor(p + 0.5)));
    var n = q.x * 1664525u + q.y * 2246822519u + 1013904223u;
    n = (n ^ (n >> 15u)) * 2246822519u;
    n = (n ^ (n >> 13u)) * 3266489917u;
    n ^= n >> 16u;
    return f32(n >> 8u) / 16777215.0;
}

fn turn(p: vec3<f32>, q: vec4<f32>) -> vec3<f32> {
    return p + 2.0 * cross(q.xyz, cross(q.xyz, p) + q.w * p);
}

struct Stone {
    @builtin(position) position: vec4<f32>,
    // Where it is from the foot; where it was before it moved; and which way it faces.
    @location(0) at: vec3<f32>,
    @location(1) rest: vec3<f32>,
    @location(2) normal: vec3<f32>,
    // A wall's: how far round it is, and how far down.
    @location(3) own: vec2<f32>,
    @location(4) @interpolate(flat) kind: vec2<f32>,
}

@vertex
fn vertex(vertex_in: Vertex) -> Stone {
    var out: Stone;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let kind = vertex.uv.x;
    let c = cos(mouth.lays.x);
    let s = sin(mouth.lays.x);
    let p = vertex.position;
    var rest = vec3<f32>(p.x * c - p.z * s, 0.0, p.z * c + p.x * s) * mouth.size.z;
    var normal = vec3<f32>(vertex.normal.x * c - vertex.normal.z * s, vertex.normal.y, vertex.normal.z * c + vertex.normal.x * s);
    var seen = mouth.goes.w * mouth.lays.z;
    var at = rest;
    if kind < KIND_GROUND + 0.5 {
        rest = vec3<f32>(mouth.lies.x + p.x * mouth.lies.z, 0.0, mouth.lies.y + p.z * mouth.lies.w);
        at = rest;
        seen = mouth.goes.w;
        out.position = position_world_to_clip(mouth.foot.xyz + at + vec3<f32>(0.0, 0.0005, 0.0));
    } else {
        if kind < KIND_FLOOR + 0.5 {
            rest.y = p.y * mouth.size.w;
            at = rest;
        } else {
            let which = i32(vertex.uv.y + 0.5);
            rest.y = p.y * mouth.lays.y;
            at = rest - vec3<f32>(0.0, vertex.uv_b.x * mouth.moved[which].w, 0.0);
            at = turn(at, mouth.turned[which]) + mouth.moved[which].xyz;
            normal = turn(normal, mouth.turned[which]);
        }
        out.position = over_board(position_world_to_clip(mouth.foot.xyz + at + vec3<f32>(0.0, LIES, 0.0)));
    }
    if seen <= 0.002 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.at = at;
    out.rest = rest;
    out.normal = normal;
    out.own = vertex.uv_b;
    out.kind = vertex.uv;
    return out;
}

// How far off the nearest fire on the ground is, as far as it has come, in metres (x); how near the head of a line
// that is running is (y, 1 at it); and how strong the fires at the points are there (z).
fn fires(q: vec2<f32>) -> vec3<f32> {
    var near = 1e3;
    var head = 0.0;
    var spots = 0.0;
    for (var i = 0; i < 5; i++) {
        let run = mouth.runs[i];
        let a = TAU * f32(i) / 5.0;
        let from_ = vec2<f32>(cos(a), sin(a));
        let b = a + TAU * 2.0 / 5.0;
        let along = vec2<f32>(cos(b), sin(b)) - from_;
        let far = clamp(dot(q - from_, along) / dot(along, along), 0.0, run.y);
        if run.y > 0.0 {
            near = min(near, length(q - from_ - along * far));
            let runs = smoothstep(0.0, 0.05, run.y) * (1.0 - smoothstep(0.93, 1.0, run.y));
            head = max(head, runs * exp(-length(q - from_ - along * run.y) * mouth.size.z / 0.0035));
        }
        let d = length(q - from_) * mouth.size.z;
        spots = max(spots, run.x * exp(-d / 0.0045));
    }
    // The ring closes from every point both ways.
    let round = mouth.runs[0].z;
    let a = from_tip(q);
    let over = max(a - round * TAU / 10.0, 0.0);
    if round > 0.0 {
        near = min(near, length(vec2<f32>(length(q) - 1.0, over * length(q))));
        // And a thin one outside it.
        near = min(near, length(vec2<f32>(length(q) - 1.10, over * length(q))) + 0.0007 / mouth.size.z);
    }
    return vec3<f32>(near * mouth.size.z, head, spots);
}

// The board's picture there, as the room lights it when it is light.
fn printed(p: vec2<f32>, along: vec2<f32>, across: vec2<f32>) -> vec3<f32> {
    let at = mouth.print.xy + p * mouth.print.zw;
    let picture = textureSampleGrad(print_texture, print_sampler, at, along * mouth.print.zw, across * mouth.print.zw).rgb;
    return mix(vec3<f32>(0.16, 0.14, 0.12), picture * mouth.tint.rgb, mouth.tint.w);
}

// The stone the ground is burned to, without its light: the picture is still on it, scorched.
fn burned(p: vec2<f32>, picture: vec3<f32>, near: f32) -> vec3<f32> {
    let coarse = noise(vec3<f32>(p * 9.0, 0.31));
    let fine = noise(vec3<f32>(p * 47.0, 0.77));
    let grey = vec3<f32>(0.115, 0.098, 0.090) * (0.55 + 0.9 * fine);
    var stone = mix(picture * 0.55, grey, 0.55 + 0.25 * coarse);
    // Cracks in it, and soot along the fire.
    let crack = 1.0 - smoothstep(0.010, 0.040, abs(noise(vec3<f32>(p * 14.0, 0.13)) - 0.5));
    stone *= 1.0 - 0.70 * crack;
    return stone * mix(0.40, 1.0, smoothstep(0.0005, 0.0060, near));
}

// What falls on level ground there: what is left of the room's light, and the fire's.
fn lit(near: f32, spots: f32) -> vec3<f32> {
    let room = mix(vec3<f32>(0.62), vec3<f32>(0.40, 0.17, 0.14), mouth.lays.w);
    let falls = 1.0 / (1.0 + near * near / 3.0e-5);
    return room + mouth.light.rgb * (1.5 * falls * mouth.goes.y + 2.0 * spots * mouth.goes.y) + mouth.deep.rgb * 0.22 * mouth.goes.z;
}

// The fire in the lines themselves.
fn burning(p: vec2<f32>, fire: vec3<f32>) -> vec3<f32> {
    let t = mouth.foot.w;
    let licks = noise(vec3<f32>(p * 21.0 + vec2<f32>(0.0, t * 0.05), t * 0.33)) * 0.6 + noise(vec3<f32>(p * 55.0, t * 0.7)) * 0.4;
    let wide = 0.0011 * (0.65 + 0.8 * licks);
    let core = 1.0 - smoothstep(wide * 0.35, wide, fire.x);
    let about = exp(-fire.x / 0.0034) * (0.45 + 0.75 * licks);
    let hot = mix(mouth.light.rgb, vec3<f32>(1.0, 0.56, 0.13), 0.75);
    let light = mouth.light.rgb * 0.70 * about * (1.0 - core) + hot * core * (0.9 + 1.1 * licks);
    return (light + hot * (fire.y * 2.2 + fire.z * (0.6 + 1.0 * licks))) * mouth.goes.y;
}

// Blocks as they are laid: how near the middle of one it is from its joints (x, 0 in them), how near its lower edge
// (y), and a number of its own (z).
fn blocks(p: vec2<f32>) -> vec3<f32> {
    let high = mouth.size.w * 0.105;
    let row = floor(p.y / high);
    let long = high * (1.9 + 0.9 * hash(vec2<f32>(row, 3.0)));
    let along = p.x / long + hash(vec2<f32>(row, 9.0));
    let cell = vec2<f32>(floor(along), row);
    let f = vec2<f32>(fract(along), fract(p.y / high));
    let edge = min(min(f.x, 1.0 - f.x) * long, min(f.y, 1.0 - f.y) * high);
    return vec3<f32>(smoothstep(0.0004, 0.0017, edge), smoothstep(0.70, 0.95, f.y), hash(cell + vec2<f32>(17.0, 31.0)));
}

@fragment
fn fragment(in: Stone) -> @location(0) vec4<f32> {
    let t = mouth.foot.w;
    let left = mouth.goes.w;
    let kind = in.kind.x;
    let p = in.rest.xz;
    let along = dpdx(p);
    let across = dpdy(p);
    if kind < KIND_GROUND + 0.5 {
        // It ends at the area's outline, whose own line is left.
        let depth = inside_area(p);
        let ends = smoothstep(0.0003, 0.0014, depth);
        let q = own(p);
        let out = star(q) * mouth.size.z;
        let pixel = max(length(along), length(across));
        // Where the shaft is open, the stones are drawn by themselves.
        let here = ends * mix(1.0, smoothstep(-pixel, pixel, out), mouth.lays.z);
        if here <= 0.0 {
            discard;
        }
        let fire = fires(q);
        let picture = printed(p, along, across);
        // In the star it is burned to stone, and from there it chars out as far as the area goes, its edge in embers.
        let charred = mouth.goes.x * mouth.keeps.y * 1.15 - max(out, 0.0) + (noise(vec3<f32>(p * 8.0, 0.2)) - 0.5) * 0.030;
        let scorched = smoothstep(0.0, 0.012, charred) * mix(0.86, 1.0, exp(-max(out, 0.0) / (mouth.size.z * 0.5)));
        let creeps = exp(-charred * charred / 1.0e-5) * (1.0 - mouth.goes.x) * smoothstep(0.0, 0.15, mouth.goes.x);
        let near = exp(-fire.x / 0.010) * mouth.goes.y;
        let stone = mouth.goes.x * smoothstep(0.0008, -0.0008, out);
        let soot = max(0.86 * scorched * (0.85 + 0.3 * noise(vec3<f32>(p * 11.0, 0.6))), 0.5 * near);
        let hides = mix(min(soot, 0.9), 1.0, stone);
        var color = burned(p, picture, fire.x) * lit(fire.x, fire.z) * mix(soot, 1.0, stone);
        // The fire's light on what is not burned.
        color += picture * mouth.light.rgb * (1.0 - hides) * (1.3 * near + 1.6 * fire.z * mouth.goes.y);
        color += burning(p, fire) + mouth.light.rgb * creeps * 0.9 * noise(vec3<f32>(p * 40.0, t * 0.3));
        // Round the open shaft its edge glows.
        color += (mouth.deep.rgb + mouth.light.rgb * 0.5) * mouth.goes.z * mouth.lays.z * exp(-max(out, 0.0) / 0.0022) * 0.55;
        // The ring that rolls out, and the embers it leaves.
        let r = length(p);
        let rolled = r - mouth.rolls.x - (noise(vec3<f32>(p * 13.0, t * 0.2)) - 0.5) * 0.010;
        let front = exp(-rolled * rolled / 9.0e-6) * 1.3 + step(rolled, 0.0) * exp(rolled / 0.016) * 0.45;
        color += mouth.light.rgb * front * mouth.rolls.y * (0.5 + noise(vec3<f32>(p * 40.0, t * 0.5)));
        return vec4<f32>(color, hides) * here * left;
    }

    // Under the ground: only where the line of sight to it goes in at the mouth, and in the area.
    let enters = goes_in(in.at);
    let out = star(own(enters)) * mouth.size.z;
    let pixel = max(length(dpdx(enters)), length(dpdy(enters)));
    let here = (1.0 - smoothstep(-pixel, pixel, out)) * smoothstep(0.0003, 0.0014, inside_area(enters));
    if here <= 0.004 {
        discard;
    }
    let down = clamp(-in.at.y / mouth.size.w, 0.0, 1.0);
    let normal = normalize(in.normal);
    let deep = mouth.deep.rgb;
    let light = mouth.light.rgb;
    var color = vec3<f32>(0.0);
    if kind < KIND_WALL + 0.5 {
        let on = vec2<f32>(in.own.x * mouth.size.z, in.own.y * mouth.size.w);
        let block = blocks(on);
        let rough = noise(vec3<f32>(on * 34.0, in.kind.y * 0.13)) * 0.6 + noise(vec3<f32>(on * 92.0, 0.4)) * 0.4;
        let stone = vec3<f32>(0.20, 0.155, 0.135) * (0.45 + 0.55 * block.z) * (0.45 + 1.0 * rough) * mix(0.16, 1.0, block.x);
        // Lit from below, the lower edges of the blocks most; and by the fire round the mouth.
        let under = pow(down, 1.15) * 5.0 + 0.10;
        let top = exp(-down * mouth.size.w / 0.009);
        color = stone * (deep * under * (0.8 + 1.5 * block.y) * mouth.goes.z + light * top * 1.5 * mouth.goes.y);
        // Hot in its joints, farther down.
        color += deep * (1.0 - block.x) * smoothstep(0.10, 0.45, down) * 1.1 * mouth.goes.z;
    } else if kind < KIND_FLOOR + 0.5 {
        let flows = noise(vec3<f32>(p * 15.0 + vec2<f32>(t * 0.03, 0.0), t * 0.05)) * 0.6 + noise(vec3<f32>(p * 41.0, t * 0.09)) * 0.4;
        // A crust, and what is under it in its cracks.
        let cracks = 1.0 - smoothstep(0.0, 0.11, abs(flows - 0.5));
        color = deep * mix(0.10, 2.2, cracks) * mouth.goes.z;
        color += vec3<f32>(1.0, 0.56, 0.13) * cracks * cracks * 3.0 * mouth.goes.z;
    } else {
        let q = own(p);
        let fire = fires(q);
        // As it falls, the fire about its edge is left above.
        let sunk = exp(-max(-in.at.y + in.rest.y, 0.0) / (mouth.size.y * 0.16));
        if in.rest.y > -mouth.lays.y * 0.10 {
            // Its top, and the edge that is worn round.
            let picture = printed(p, along, across);
            let stone = burned(p, picture, fire.x);
            let falls = lit(fire.x, fire.z) * mix(0.22, 1.0, sunk) + deep * 0.50 * down * mouth.goes.z + light * 0.30 * mouth.torch.w;
            color = stone * falls * max(normal.y, 0.3) + burning(p, fire) * sunk;
        } else {
            let at = in.rest;
            let rough = noise(at * 31.0) * 0.55 + noise(at * 83.0) * 0.45;
            let lines = noise(vec3<f32>(at.x * 6.0, at.y * 120.0, at.z * 6.0));
            let stone = vec3<f32>(0.20, 0.15, 0.13) * (0.35 + 0.9 * rough) * (0.6 + 0.7 * lines);
            let under = 0.35 + 0.65 * clamp(-normal.y * 0.7 + 0.3, 0.0, 1.0);
            let near = exp(in.rest.y / 0.0025) * sunk;
            color = stone * (deep * under * (0.35 + 2.4 * down) * mouth.goes.z + light * near * 1.6 * mouth.goes.y);
        }
    }
    color = mix(color, glowing(down), hazy(down));
    return vec4<f32>(color, 1.0) * here * left;
}
