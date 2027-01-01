// A piece that is raised out of a burning shaft, drawn again (`hellmouth.rs`): what of it is still under the ground,
// where the board hides the piece itself, dark against the fire it comes out of; and its shadow, which stands larger
// than it in the smoke behind it. The piece's own mesh, moved as Bevy's `mesh.wesl` moves one, by its skeleton when
// it has one.

import bevy_pbr::render::{
    mesh_functions,
    skinning,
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

// How large its shadow is against it, and how far behind it that stands, against how tall it is.
const LARGER: f32 = 1.85;
const BEHIND: f32 = 0.80;

struct Shade {
    @builtin(position) position: vec4<f32>,
    // Where it is from the foot, and which way it faces.
    @location(0) at: vec3<f32>,
    @location(1) normal: vec3<f32>,
}

@vertex
fn vertex(vertex_in: Vertex) -> Shade {
    var out: Shade;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
@if(SKINNED)
    let world_from_local = skinning::skin_model(
        vertex.joint_indices,
        vertex.joint_weights,
        vertex_in.instance_index
    );
@else
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);

@if(SKINNED)
    out.normal = skinning::skin_normals(world_from_local, vertex.normal);
@else
    out.normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex_in.instance_index);
    let world = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0)).xyz;
    var at = world - mouth.foot.xyz;
    if mouth.rolls.w < 0.5 {
        at.y -= LIES;
        out.position = over_board(position_world_to_clip(world));
    } else {
        // Away from whoever looks at the scene, and swaying as what throws it burns.
        let t = mouth.foot.w;
        let sways = 0.03 * sin(t * 2.1) + 0.02 * sin(t * 3.7 + 1.0);
        let away = -vec2<f32>(cos(mouth.lays.x), sin(mouth.lays.x));
        at *= LARGER * (1.0 + 0.5 * sways);
        at += vec3<f32>(away.x, 0.0, away.y) * mouth.size.y * BEHIND;
        at += vec3<f32>(-away.y, 0.0, away.x) * at.y * sways;
        out.position = position_world_to_clip(mouth.foot.xyz + at);
    }
    if mouth.goes.w * max(mouth.lays.z, mouth.rolls.w) * mix(1.0, mouth.rolls.z, mouth.rolls.w) <= 0.002 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.at = at;
    return out;
}

@fragment
fn fragment(in: Shade) -> @location(0) vec4<f32> {
    let left = mouth.goes.w;
    let normal = normalize(in.normal);
    let eye = normalize(view.world_position - mouth.foot.xyz - in.at);
    let faces = clamp(dot(normal, eye), 0.0, 1.0);
    if mouth.rolls.w > 0.5 {
        // Soft at its edge, torn as the smoke is, and none of it low down, where it would stand among the others: what is highest
        // of the piece is what looms.
        let t = mouth.foot.w;
        let torn = noise(in.at * 7.0 + vec3<f32>(0.0, -t * 0.06, 0.0)) * 0.6 + noise(in.at * 17.0 + vec3<f32>(0.0, -t * 0.11, 0.3)) * 0.4;
        let low = smoothstep(mouth.keeps.z + mouth.size.y * 0.30, mouth.keeps.z + mouth.size.y * 0.90, in.at.y);
        let high = 1.0 - smoothstep(mouth.size.y * 1.5, mouth.size.y * 2.3, in.at.y);
        let hides = 0.80 * smoothstep(0.05, 0.75, faces) * smoothstep(0.15, 0.55, torn) * low * high * mouth.rolls.z * left;
        // The fire before it is seen along its edges, in the smoke.
        let edge = pow(1.0 - faces, 3.0) * smoothstep(0.02, 0.20, faces) * smoothstep(0.25, 0.65, torn);
        let burns = mix(mouth.light.rgb, mouth.deep.rgb, 0.5) * 0.32 * edge * low * high * mouth.rolls.z * left;
        return vec4<f32>(mouth.deep.rgb * 0.004 * hides + burns, hides);
    }
    if in.at.y > 0.0 {
        discard;
    }
    let enters = goes_in(in.at);
    let out = star(own(enters)) * mouth.size.z;
    let pixel = max(length(dpdx(enters)), length(dpdy(enters)));
    let here = (1.0 - smoothstep(-pixel, pixel, out)) * smoothstep(0.0003, 0.0014, inside_area(enters));
    if here <= 0.004 {
        discard;
    }
    let down = clamp(-in.at.y / mouth.size.w, 0.0, 1.0);
    // Lit from below and along its edges, from the walls.
    let under = clamp(0.35 - 0.65 * normal.y, 0.0, 1.0);
    let edge = pow(1.0 - faces, 2.5);
    var color = vec3<f32>(0.014, 0.008, 0.007);
    color += mouth.deep.rgb * (0.10 * under * under + 0.55 * edge) * mouth.goes.z * (0.35 + 1.3 * down);
    color = mix(color, glowing(down), hazy(down) * 0.85);
    return vec4<f32>(color, 1.0) * here * left;
}
