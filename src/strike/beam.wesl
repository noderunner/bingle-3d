// The beam an area is struck with (`strike.rs`): a short, thick column of molten rock on its way down, white hot within
// and darker where it cools. It is one solid tube, bent and swollen here as it runs, so that it is as round as it looks
// from beside it, from straight above and to each eye of a headset.
//
// A corner's position is how far along the tube it is and how far round (0 to 1). Lengths are against the room there is
// where it lands, and its own matrix says where that is and how large.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_functions,
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Blow {
    // The clock in seconds, how long since it landed, how much of all of it is left, and how much heat is gathered.
    now: vec4<f32>,
    // How high the beam's tip and its tail are, how thick it is from its middle, and how high it starts.
    beam: vec4<f32>,
    // A number of its own; when it falls, lands and is spent.
    own: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> blow: Blow;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

const TAU: f32 = 6.28318530718;
// How fast what is in it runs down, in turns of the noise a second.
const RUNS: f32 = 1.5;

struct Skin {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // The way round it is, and how high.
    @location(2) at: vec3<f32>,
}

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// A place on the tube, `k` of the way from its tip to its tail and `a` of the way round.
fn skin(k: f32, a: f32) -> vec3<f32> {
    let t = blow.now.x;
    let tip = blow.beam.x;
    let tail = blow.beam.y;
    let thick = blow.beam.z;
    // Closer together at both ends, which are round.
    let y = mix(tip, tail, k * k * (3.0 - 2.0 * k));
    let way = vec2<f32>(cos(TAU * a), sin(TAU * a));
    let lumps = noise(vec3<f32>(way.x * 0.16 + blow.own.x, y * 0.17 + t * RUNS * 0.62, way.y * 0.16));
    let knots = noise(vec3<f32>(way.x * 0.33, y * 0.46 + t * RUNS, way.y * 0.33 + blow.own.x));
    var r = thick * (0.62 + 0.52 * lumps + 0.26 * knots);
    let low = clamp((y - tip) / max(thick * 1.5, 1e-4), 0.0, 1.0);
    let high = clamp((tail - y) / max(thick * 2.6, 1e-4), 0.0, 1.0);
    r *= sqrt(max(1.0 - (1.0 - low) * (1.0 - low), 0.0)) * sqrt(max(1.0 - (1.0 - high) * (1.0 - high), 0.0));
    // It spreads where it lands.
    r += thick * 1.1 * exp(-max(y, 0.0) * 5.5) * smoothstep(0.0, 0.16, blow.now.y) * step(1e-4, low);
    let bends = vec2<f32>(noise(vec3<f32>(0.2, y * 0.09 + t * 0.5, blow.own.x)), noise(vec3<f32>(0.7, y * 0.09 + t * 0.5, blow.own.x))) - 0.5;
    let middle = bends * 0.5 * smoothstep(0.0, 1.6, y) * (1.0 - smoothstep(0.55, 1.0, y / blow.beam.w));
    return vec3<f32>(middle.x + way.x * r, y, middle.y + way.y * r);
}

@vertex
fn vertex(vertex_in: Vertex) -> Skin {
    var out: Skin;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    let k = clamp(vertex.position.x, 0.002, 0.998);
    let a = vertex.position.y;
    let here = skin(k, a);
    let round = skin(k, a + 0.012) - skin(k, a - 0.012);
    let along = skin(k + 0.002, a) - skin(k - 0.002, a);
    let way = vec3<f32>(cos(TAU * a), 0.0, sin(TAU * a));
    var n = cross(along, round);
    n = select(way, normalize(n), dot(n, n) > 1e-14);
    n *= sign(dot(n, way) + 1e-5);
    out.world = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(here, 1.0)).xyz;
    out.normal = normalize((world_from_local * vec4<f32>(n, 0.0)).xyz);
    out.at = vec3<f32>(way.x, here.y, way.z);
    out.position = position_world_to_clip(out.world);
    if blow.beam.z <= 0.01 || blow.beam.y - blow.beam.x <= 0.02 || blow.now.x > blow.own.w {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    return out;
}

// The light of rock so hot (0 black, 1 white hot).
fn glows(heat: f32) -> vec3<f32> {
    var c = vec3<f32>(0.085, 0.006, 0.002) * smoothstep(0.0, 0.20, heat);
    c = mix(c, vec3<f32>(0.62, 0.045, 0.004), smoothstep(0.16, 0.42, heat));
    c = mix(c, vec3<f32>(1.35, 0.23, 0.012), smoothstep(0.38, 0.66, heat));
    c = mix(c, vec3<f32>(1.95, 0.62, 0.05), smoothstep(0.64, 0.90, heat));
    return mix(c, vec3<f32>(2.60, 1.50, 0.34), smoothstep(0.90, 1.18, heat));
}

@fragment
fn fragment(in: Skin) -> @location(0) vec4<f32> {
    let t = blow.now.x;
    let way = in.at.xz;
    let y = in.at.y;
    let facing = clamp(dot(normalize(in.normal), normalize(view.world_position - in.world)), 0.0, 1.0);
    // It runs down, the fine of it faster than the coarse, and is drawn out as it does.
    let own = blow.own.x;
    let coarse = noise(vec3<f32>(way.x * 0.21 + own, y * 0.15 + t * RUNS, way.y * 0.21));
    let fine = noise(vec3<f32>(way.x * 0.47, y * 0.33 + t * RUNS * 1.5 + coarse * 0.25, way.y * 0.47 + own));
    let veins = pow(1.0 - abs(2.0 * fine - 1.0), 5.0);
    // What has cooled on it, in rags, most of it at its sides.
    let crust = smoothstep(0.50, 0.66, coarse * 0.62 + fine * 0.38 + 0.13 * (1.0 - facing));
    var heat = 0.42 + 0.34 * pow(facing, 1.4) + 0.55 * (fine - 0.5) + 0.30 * veins;
    heat -= crust * (0.52 - 0.16 * facing);
    // Hottest at its tip, and where it bursts on the ground.
    heat += 0.22 * (1.0 - smoothstep(0.0, 0.9, y - max(blow.beam.x, 0.0)));
    heat += 0.34 * smoothstep(0.0, 0.15, blow.now.y) * (1.0 - smoothstep(0.2, 1.5, y));
    var light = glows(heat);
    // The light wound about it, caught along its sides.
    light += vec3<f32>(1.25, 0.40, 0.05) * pow(1.0 - facing, 3.0) * (0.30 + 0.9 * veins);
    return vec4<f32>(light, 1.0);
}
