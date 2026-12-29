// A tree's leaves and its wood in the wind (`leaves.rs`): a `StandardMaterial` lit as Bevy lights one, whose
// mesh says how it is moved. One file for the picture, for the depths drawn before it and for the shadows,
// so that a leaf, its shadow and what is known of its movement are always in the same place.
//
// The mesh's second texture coordinates are its share in the wind: x how much a point flutters (0 where a
// stalk holds it), y how far the bough under it swings, in metres. Its normals are its crown's, not each
// card's own, so that a tree is lit as one round thing: a card seen from behind keeps them.

import bevy_pbr::render::{
    mesh_functions,
    mesh_bindings::mesh,
    mesh_view_bindings::view,
    pbr_bindings,
    pbr_types,
    view_transformations::position_world_to_clip,
};
import bevy_render::globals::Globals;

@if(BINDLESS)
import bevy_pbr::render::pbr_bindings::material_indices;
@if(BINDLESS)
import bevy_render::bindless::{bindless_samplers_filtering, bindless_textures_2d};

@if(PREPASS_PIPELINE)
import bevy_pbr::prepass::io::{Vertex, VertexOutput, decompress_vertex};
@if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS)
import bevy_pbr::render::pbr_prepass_functions::calculate_motion_vector;

@if(!PREPASS_PIPELINE)
import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_view_bindings::globals,
};

// The passes before the picture have the time in a place of their own.
@if(PREPASS_PIPELINE)
@group(0) @binding(1) var<uniform> globals: Globals;

struct Leaves {
    // How far a leaf's tip flutters, in metres (x).
    told: vec4<f32>,
}

struct LeavesIndices {
    leaves: u32,
}

@if(BINDLESS) {
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<storage> leaves_indices: array<LeavesIndices>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<storage> leaves_array: array<Leaves>;

fn told_of(instance_index: u32) -> vec4<f32> {
    let slot = mesh[instance_index].material_and_lightmap_bind_group_slot & 0xffffu;
    return leaves_array[leaves_indices[slot].leaves].told;
}
}
@else {
@group(constants::MATERIAL_BIND_GROUP) @binding(50) var<uniform> leaves: Leaves;

fn told_of(instance_index: u32) -> vec4<f32> {
    return leaves.told;
}
}

// Where the wind blows to (x, z), and how much nearer than edge-on a card is no longer drawn: from there
// on it would be a streak.
const TOWARD: vec2<f32> = vec2<f32>(-0.83, 0.56);
const EDGE_ON: f32 = 0.20;
const SEEN: f32 = 0.46;
// The share of the sprays that cast a shadow.
const CASTS: f32 = 0.45;
// The least of a pixel a leaf must cover to be in it: one of its four samples, or, where it has but one, half.
@if(SOFT_EDGES)
const LEAST: f32 = 0.125;
@else
const LEAST: f32 = 0.5;

// How far the wind has moved a point that stands at `at` in still air. Gusts cross the garden, and what
// they reach swings with them, and its leaves tremble.
fn wind(at: vec3<f32>, share: vec2<f32>, flutters: f32, t: f32) -> vec3<f32> {
    let along = dot(at.xz, TOWARD);
    let gust = 0.5 + 0.5 * sin(along * 0.52 - t * 0.80) * sin(along * 0.21 - t * 0.31 + 1.3);
    let swing = (0.25 + 0.75 * gust) * (0.62 + 0.38 * sin(t * 1.55 - along * 0.9 + at.y * 0.4));
    let p = at * vec3<f32>(5.3, 6.7, 4.9);
    let tremble = vec3<f32>(
        sin(p.x + p.y + t * 3.1),
        1.3 * sin(p.y + p.z + t * 3.9 + 1.7),
        sin(p.z + p.x + t * 2.7 + 4.1),
    );
    return vec3<f32>(TOWARD.x, -0.12, TOWARD.y) * share.y * swing
        + tremble * share.x * flutters * (0.30 + 0.70 * gust);
}

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    let still = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
    var share = vec2<f32>(0.0);
@if(VERTEX_UVS_B)
    // The file's v runs downwards, as a picture's does.
    share = vec2<f32>(vertex.uv_b.x, 1.0 - vertex.uv_b.y);
    let flutters = told_of(vertex_in.instance_index).x;
    out.world_position = vec4<f32>(still.xyz + wind(still.xyz, share, flutters, globals.time), 1.0);
    out.position = position_world_to_clip(out.world_position.xyz);
@if(PREPASS_PIPELINE && VERTEX_COLORS && VERTEX_UVS_B) {
    // A crown is many sprays deep to the sun, and each is looked through for every one of them: a share of them
    // casts as good a shadow. A spray's points are of one color, which tells it from the next. What does not
    // flutter is no spray.
    if view.clip_from_view[3][3] == 1.0 && flutters > 0.0 && fract(vertex.color.r * 217.3) > CASTS {
        out.position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    }
}

@if(PREPASS_PIPELINE && UNCLIPPED_DEPTH_ORTHO_EMULATION) {
    out.unclipped_depth = out.position.z;
    out.position.z = min(out.position.z, 1.0);
}
@if(PREPASS_PIPELINE && MOTION_VECTOR_PREPASS) {
    let was = mesh_functions::mesh_position_local_to_world(
        mesh_functions::get_previous_world_from_local(vertex_in.instance_index),
        vec4<f32>(vertex.position, 1.0),
    );
    out.previous_world_position =
        vec4<f32>(was.xyz + wind(was.xyz, share, flutters, globals.time - globals.delta_time), 1.0);
}

@if(VERTEX_NORMALS && (!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS))
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex_in.instance_index);
@if(VERTEX_TANGENTS && (!PREPASS_PIPELINE || NORMAL_PREPASS_OR_DEFERRED_PREPASS))
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(
        world_from_local,
        vertex.tangent,
        vertex_in.instance_index,
    );
@if(VERTEX_UVS_A)
    out.uv = vertex.uv;
@if(VERTEX_UVS_B)
    out.uv_b = vertex.uv_b;
@if(VERTEX_COLORS)
    out.color = vertex.color;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_in.instance_index;
@if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        vertex_in.instance_index,
        world_from_local[3],
    );
    return out;
}

// How much of a pixel the leaf in it covers (0 to 1): its picture's edge, softened over a pixel and no more.
// All of it for what is not cut out. A picture made smaller loses its thin leaves to the air between them,
// so there it is taken for fuller than it says.
fn cover(instance_index: u32, uv: vec2<f32>, at: vec3<f32>) -> f32 {
@if(BINDLESS) {
    let slot = mesh[instance_index].material_and_lightmap_bind_group_slot & 0xffffu;
    let flags = pbr_bindings::material_array[material_indices[slot].material].flags;
    let cutoff = pbr_bindings::material_array[material_indices[slot].material].alpha_cutoff;
    let texture = bindless_textures_2d[material_indices[slot].base_color_texture];
    let sampler_ = bindless_samplers_filtering[material_indices[slot].base_color_sampler];
}
@else {
    let flags = pbr_bindings::material.flags;
    let cutoff = pbr_bindings::material.alpha_cutoff;
    let texture = pbr_bindings::base_color_texture;
    let sampler_ = pbr_bindings::base_color_sampler;
}
    let size = vec2<f32>(textureDimensions(texture));
    let dx = dpdx(uv) * size;
    let dy = dpdy(uv) * size;
    let level = max(0.5 * log2(max(max(dot(dx, dx), dot(dy, dy)), 1e-8)) + view.mip_bias, 0.0);
    let alpha = textureSampleBias(texture, sampler_, uv, view.mip_bias).a * (1.0 + 0.22 * level);
    let sharp = clamp((alpha - cutoff) / max(fwidth(alpha), 1e-3) + 0.5, 0.0, 1.0);

    // Edge-on: only to an eye. A light whose rays run side by side sees every card there is.
    let face = cross(dpdx(at), dpdy(at));
    let toward = view.world_position.xyz - at;
    let facing = abs(dot(face, toward)) / max(length(face) * length(toward), 1e-12);
    let eye = view.clip_from_view[3][3] != 1.0;
    let shown = select(1.0, smoothstep(EDGE_ON, SEEN, facing), eye);

    let cut = (flags & pbr_types::STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS)
        == pbr_types::STANDARD_MATERIAL_FLAGS_ALPHA_MODE_MASK;
    return select(1.0, sharp * smoothstep(0.0, 1.0, shown), cut);
}

// The samples of a pixel that are covered, of the four there are where edges are smoothed so.
fn samples(cover: f32) -> u32 {
    let n = u32(cover * 4.0 + 0.5);
    return select(select(select(select(0xfu, 0x7u, n < 4u), 0x9u, n < 3u), 0x8u, n < 2u), 0u, n < 1u);
}

// --- The picture ---

@if(!PREPASS_PIPELINE) {
struct Drawn {
    @location(0) color: vec4<f32>,
@if(SOFT_EDGES)
    @builtin(sample_mask) mask: u32,
}

@fragment
fn fragment(in: VertexOutput) -> Drawn {
    var out: Drawn;
    let covered = cover(in.instance_index, in.uv, in.world_position.xyz);
@if(SOFT_EDGES)
    out.mask = samples(covered);
    if covered < LEAST {
        discard;
    }
    // Always as if from the front: its normals are the crown's.
    var pbr_input = pbr_input_from_standard_material(in, true);
    pbr_input.material.base_color.a = 1.0;
    // The side of a crown that looks away has no shine: at a slant like that all of the sky would be in it.
    pbr_input.material.reflectance *= smoothstep(0.0, 0.5, dot(pbr_input.N, pbr_input.V));
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
}

// --- The depths, and the shadows ---

@if(PREPASS_PIPELINE && PREPASS_FRAGMENT) {
struct Before {
@if(NORMAL_PREPASS)
    @location(0) normal: vec4<f32>,
@if(MOTION_VECTOR_PREPASS)
    @location(1) motion_vector: vec2<f32>,
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    @builtin(frag_depth) frag_depth: f32,
@if(SOFT_EDGES)
    @builtin(sample_mask) mask: u32,
}

@fragment
fn fragment(in: VertexOutput) -> Before {
    var out: Before;
@if(MAY_DISCARD) {
    let covered = cover(in.instance_index, in.uv, in.world_position.xyz);
    if covered < LEAST {
        discard;
    }
@if(SOFT_EDGES)
    out.mask = samples(covered);
}
@if(!MAY_DISCARD && SOFT_EDGES)
    out.mask = 0xfu;
@if(NORMAL_PREPASS)
    out.normal = vec4<f32>(normalize(in.world_normal) * 0.5 + vec3<f32>(0.5), 1.0);
@if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
@if(MOTION_VECTOR_PREPASS)
    out.motion_vector = calculate_motion_vector(in.world_position, in.previous_world_position);
    return out;
}
}

@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT && SOFT_EDGES) {
@fragment
fn fragment(in: VertexOutput) -> @builtin(sample_mask) u32 {
    let covered = cover(in.instance_index, in.uv, in.world_position.xyz);
    if covered < LEAST {
        discard;
    }
    return samples(covered);
}
}

@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT && !SOFT_EDGES) {
@fragment
fn fragment(in: VertexOutput) {
    if cover(in.instance_index, in.uv, in.world_position.xyz) < LEAST {
        discard;
    }
}
}
