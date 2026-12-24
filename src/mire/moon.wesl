// The moon over the mire something awakens out of (`mire.rs`): a ball that hangs in the air, so that it
// is one from every side; pale, with its seas and its craters on it, until the bellow reaches it, and
// then the color of what burns in the throat of what awakens, closing in on it from its edge.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Mire {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, and when it bellows.
    size: vec4<f32>,
    // How far the water has come in and is swollen over what is to rise, how far up the moon is,
    // and how far it has turned (each 0 to 1).
    comes: vec4<f32>,
    // How many fireflies are out, how bright its throat burns, how far the water has drained, and
    // what is left of all of it (each 0 to 1).
    goes: vec4<f32>,
    // Where the moon is from the foot, and its radius.
    moon: vec4<f32>,
    // Its light, linear, and when what awakens starts to rise.
    pale: vec4<f32>,
    // The light in its throat, linear, and when its hooves come down.
    glow: vec4<f32>,
    // Where its maw is from the foot.
    maw: vec4<f32>,
    // When it heaves, from when it starts to rise.
    heaves: vec4<f32>,
    // What stands round it: where (x, z) from the foot, how tall (0 for none), and how much later
    // than the first it does what it does.
    young: array<vec4<f32>, 11>,
    // Where the first corner (x, z) of the area's distances is from the foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place is, how far its farthest corner is from the foot, and how high over
    // that the air is clear of what stands beside it.
    keeps: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> mire: Mire;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

struct Ball {
    @builtin(position) position: vec4<f32>,
    // Which way it faces there.
    @location(0) normal: vec3<f32>,
}

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

@vertex
fn vertex(vertex_in: Vertex) -> Ball {
    var out: Ball;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    out.normal = vertex.position;
    out.position = position_world_to_clip(mire.foot.xyz + mire.moon.xyz + vertex.position * mire.moon.w);
    if mire.comes.z <= 0.0 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    return out;
}

@fragment
fn fragment(in: Ball) -> @location(0) vec4<f32> {
    let normal = normalize(in.normal);
    let at = mire.foot.xyz + mire.moon.xyz + normal * mire.moon.w;
    let faces = clamp(dot(normal, normalize(view.world_position - at)), 0.0, 1.0);
    let off = sqrt(1.0 - faces * faces);
    let turned = smoothstep(0.0, 0.45, mire.comes.w * 1.45 - (1.0 - off));
    let light = mix(mire.pale.rgb, mire.glow.rgb * 0.62, turned);
    // Its seas, and its craters: a pit with a lit rim where the noise is lowest.
    let seas = smoothstep(0.40, 0.62, noise(normal * 0.42 + 0.3));
    let pits = noise(normal * 1.9 + 0.7);
    let small = noise(normal * 4.3 + 0.2);
    let pocked = 1.0 - 0.30 * smoothstep(0.44, 0.36, pits) + 0.22 * smoothstep(0.05, 0.0, abs(pits - 0.47)) + 0.30 * (small - 0.5);
    let limb = 0.35 + 0.65 * pow(faces, 0.55);
    let hides = smoothstep(0.0, 0.6, mire.comes.z);
    let color = light * mix(0.42, 1.0, seas) * pocked * limb * 1.15 * mire.comes.z;
    return vec4<f32>(color * hides, hides);
}
