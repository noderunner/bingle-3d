// A glow round a piece a click would choose by (`aura.rs`): the piece's mesh drawn again, each
// vertex pushed out along its normal (the client's copy of the mesh, whose normals are averaged
// where its faces meet, so a hard edge opens no gap), and its front faces culled, so that only the
// rim of it behind the piece is seen; its light added to what is behind it. It breathes: a little
// further out and brighter, and back, about once a second. It is moved as Bevy's own `mesh.wesl`
// moves a mesh, by its skeleton when it has one, so a rigged piece's glow bends with it.

import bevy_pbr::render::{
    mesh_functions,
    skinning,
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_view_bindings::globals,
    view_transformations::position_world_to_clip,
};

struct Aura {
    // Its color, linear, at its brightest.
    color: vec4<f32>,
    // How far it stands off the piece (x), in the model's metres, at its furthest.
    width: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> aura: Aura;

// Between 0 and 1, once round about every 1.2 seconds.
fn breath() -> f32 {
    return 0.5 + 0.5 * sin(globals.time * 5.2);
}

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    var vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    vertex.position += normalize(vertex.normal) * aura.width.x * (0.7 + 0.3 * breath());

@if(SKINNED)
    let world_from_local = skinning::skin_model(
        vertex.joint_indices,
        vertex.joint_weights,
        vertex_in.instance_index
    );
@else
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);

    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0)
    );
    out.position = position_world_to_clip(out.world_position.xyz);
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_in.instance_index;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(aura.color.rgb * (0.55 + 0.45 * breath()), 1.0);
}
