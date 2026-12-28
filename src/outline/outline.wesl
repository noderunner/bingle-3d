// A dark line round a piece, as a comic or a cel inks one (`outline.rs`): the piece's mesh drawn
// again, each vertex pushed out along its normal (the client's copy of the mesh, whose normals are
// averaged where its faces meet, so a hard edge opens no gap), and its front faces culled, so that
// only the rim of it behind the piece is seen. It is moved as Bevy's own `mesh.wesl` moves a
// mesh, by its skeleton when it has one, so a rigged piece's line bends with it. One flat color;
// no light falls on it.

import bevy_pbr::render::{
    mesh_functions,
    skinning,
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    view_transformations::position_world_to_clip,
};

struct Outline {
    // Its color, linear, opaque.
    color: vec4<f32>,
    // How far it stands off the piece (x), in the model's metres.
    width: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> outline: Outline;

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    var off = normalize(vertex.normal) * outline.width.x;
    let placed = mesh_functions::get_world_from_local(vertex_in.instance_index);

@if(SKINNED)
    let world_from_local = skinning::skin_model(
        vertex.joint_indices,
        vertex.joint_weights,
        vertex_in.instance_index
    );
@else
    let world_from_local = placed;

    // A part its bone draws larger than the piece it is of (what a figure takes into its hand, which is
    // small in it until then) has the piece's own line, and no thicker one.
@if(SKINNED) {
    let own = length(placed * vec4<f32>(off, 0.0));
    let grown = length(world_from_local * vec4<f32>(off, 0.0));
    off *= min(1.0, own / max(grown, 1.0e-9));
}
    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position + off, 1.0)
    );
    out.position = position_world_to_clip(out.world_position.xyz);
@if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_in.instance_index;
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    return outline.color;
}
