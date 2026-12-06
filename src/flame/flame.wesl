// A material that burns (`flame.rs`): a flame's mesh, drawn as a cel is inked, in two paints: its
// dark body, and the light licking up it and along its edge. No light falls on it and it casts no
// shadow: it is light.
//
// The mesh says where on the flame a vertex is, in its first texture coordinates: `y` how high
// (0 where it is rooted, 1 at the tip of the tallest tongue) and `x` the way round it (0 to 1).
// Its second, where it has them, say which tongue a vertex is of (`x`, each its own number
// from 0 to 1) and how far up that tongue it is (`y`). A mesh with neither is drawn still.
//
// It moves in the vertex shader: each tongue leans one way and another at a pace of its own,
// more the higher up it, its tip stretching and sinking, and a ripple running up its skin. All
// of it in proportion to how high the vertex stands over the model's foot, so a flame drawn at
// any size burns the same.

import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::{globals, view},
};

struct Flame {
    // Its body, linear: the dark of it.
    body: vec4<f32>,
    // Its light, linear: what licks up it and edges it. May be brighter than white.
    hot: vec4<f32>,
    // How fast it burns (x, 1 as it is drawn), and how far it leans (y, 1 as it is drawn).
    motion: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> flame: Flame;

const TAU: f32 = 6.28318530718;

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    var vertex = decompress_vertex(vertex_in, vertex_in.instance_index);

    // How high on the flame, which tongue, and how far up it.
    var high = 0.0;
    var who = 0.0;
@if(VERTEX_UVS_A)
    high = clamp(vertex.uv.y, 0.0, 1.0);
@if(VERTEX_UVS_A)
    who = vertex.uv.x;
    var up = high;
@if(VERTEX_UVS_B)
    who = vertex.uv_b.x;
@if(VERTEX_UVS_B)
    up = clamp(vertex.uv_b.y, 0.0, 1.0);

    let t = globals.time * flame.motion.x;
    let phase = who * 41.0;
    // As much as the vertex stands over the model's foot, so it is the same at any size.
    let reach = max(vertex.position.y, 0.0) * flame.motion.y;
    let lean = up * up;
    let sway = vec2<f32>(
        sin(t * 3.1 + phase) * 0.62 + sin(t * 5.7 + phase * 1.7 + high * 5.0) * 0.38,
        cos(t * 2.6 + phase * 1.3) * 0.62 + sin(t * 4.9 + phase * 2.1 + high * 4.0) * 0.38,
    );
    vertex.position.x += sway.x * lean * reach * 0.2;
    vertex.position.z += sway.y * lean * reach * 0.2;
    // The tip stretching and sinking.
    vertex.position.y += (sin(t * 6.3 + phase * 2.3) * 0.5 + sin(t * 9.1 + phase) * 0.5)
        * lean * up * reach * 0.13;
@if(VERTEX_NORMALS)
    vertex.position += normalize(vertex.normal)
        * sin(high * 15.0 - t * 7.0 + phase)
        * smoothstep(0.03, 0.35, up) * (1.0 - up * 0.6) * reach * 0.045;

    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
@if(VERTEX_NORMALS)
    out.world_normal = mesh_functions::mesh_normal_local_to_world(
        vertex.normal,
        vertex_in.instance_index
    );
    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0)
    );
    out.position = position_world_to_clip(out.world_position.xyz);
@if(VERTEX_UVS_A)
    out.uv = vertex.uv;
@if(VERTEX_UVS_B)
    out.uv_b = vertex.uv_b;
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_in.instance_index;
    return out;
}

// A step from 0 to 1 at `edge`, softened over a pixel or so, as a cel's ink meets its paint.
fn inked(x: f32, edge: f32) -> f32 {
    let soft = max(fwidth(x), 1e-4);
    return clamp((x - edge) / soft + 0.5, 0.0, 1.0);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time * flame.motion.x;
    var high = 0.5;
    var round = 0.0;
@if(VERTEX_UVS_A)
    high = clamp(in.uv.y, 0.0, 1.0);
@if(VERTEX_UVS_A)
    round = in.uv.x;
    var who = 0.0;
@if(VERTEX_UVS_B)
    who = in.uv_b.x;

    // How edge-on this is seen: a flame is lightest along its outline.
    var rim = 0.0;
@if(VERTEX_NORMALS)
    rim = 1.0 - abs(dot(normalize(in.world_normal), normalize(view.world_position - in.world_position.xyz)));

    // Licks of light climbing it, slanting one way and the other, each tongue's its own.
    let a = round * TAU + who * 17.0;
    let licks = sin(a * 3.0 + high * 11.0 - t * 5.0) * 0.55
        + sin(a * 5.0 - high * 17.0 + t * 3.4 + 1.3) * 0.45;
    // Hottest at its edge and where a lick is, cooler up the middle of it.
    let heat = rim * 1.25 + licks * 0.3 + (1.0 - high) * 0.1;

    // Three paints: the body, the body half way to its light, and the light.
    let ember = mix(flame.body.rgb, flame.hot.rgb, 0.3);
    var color = mix(flame.body.rgb, ember, inked(heat, 0.5));
    color = mix(color, flame.hot.rgb, inked(heat, 0.92));
    return vec4<f32>(color, 1.0);
}
