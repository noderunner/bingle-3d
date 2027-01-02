// The burst where a beam lands on an area (`strike.rs`): a ball of fire that throws itself up and out, rolls over
// into smoke and is torn away. It is a body of fire and not a picture of one: each point of the ball it is seen through
// follows its own line of sight on into it, so that it is as deep as it looks from every side and to each eye of a headset.
//
// Lengths are against the room there is where it lands, and its own matrix says where that is and how large. Low down it
// keeps to that room.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_functions,
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Blow {
    // (`beam.wesl` says what each of these is.)
    now: vec4<f32>,
    beam: vec4<f32>,
    own: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> blow: Blow;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

// The ball it is followed through: how high its middle is, and how far it reaches (`BALL`).
const MIDDLE: f32 = 1.05;
const REACH: f32 = 1.75;
const STEPS: i32 = 34;
// How much of the light through a length of it is lost, as a power of e.
const THICK: f32 = 15.0;
// When the last of its smoke is gone, in seconds after it landed.
const CLEARS: f32 = 2.1;

struct Ball {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec3<f32>,
    // Where whoever looks is.
    @location(1) @interpolate(flat) eye: vec3<f32>,
}

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

@vertex
fn vertex(vertex_in: Vertex) -> Ball {
    var out: Ball;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let m = mesh_functions::get_world_from_local(vertex_in.instance_index);
    let world = mesh_functions::mesh_position_local_to_world(m, vec4<f32>(vertex.position, 1.0)).xyz;
    out.position = position_world_to_clip(world);
    out.at = vertex.position;
    // Back from the world: it is turned, and as large one way as another.
    let turned = mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz);
    out.eye = transpose(turned) * (view.world_position - m[3].xyz) / max(dot(m[0].xyz, m[0].xyz), 1e-12);
    let since = blow.now.y;
    if since <= 0.0 || since >= CLEARS || blow.now.z <= 0.0 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    return out;
}

// The light of what is so hot (0 black, 1 white hot).
fn glows(heat: f32) -> vec3<f32> {
    var c = vec3<f32>(0.10, 0.006, 0.001) * smoothstep(0.0, 0.18, heat);
    c = mix(c, vec3<f32>(0.72, 0.062, 0.005), smoothstep(0.14, 0.40, heat));
    c = mix(c, vec3<f32>(1.70, 0.34, 0.020), smoothstep(0.36, 0.66, heat));
    c = mix(c, vec3<f32>(2.40, 0.95, 0.11), smoothstep(0.62, 0.90, heat));
    return mix(c, vec3<f32>(3.00, 1.95, 0.60), smoothstep(0.90, 1.20, heat));
}

// How thick the fire is at a place, and how hot.
fn fire(p: vec3<f32>, t: f32) -> vec2<f32> {
    let grown = 1.0 - exp(-5.0 * t);
    let high = 0.18 + 0.72 * grown + 0.26 * t;
    let wide = 0.20 + 0.86 * grown + 0.05 * t;
    let r = length(p.xz);
    // What is torn in it goes out with it, rolls up through it and is its own.
    let q = vec3<f32>(p.x, p.y - 0.42 * t, p.z) * (0.30 / (0.55 + 0.45 * grown)) + vec3<f32>(blow.own.x, 0.0, blow.own.x * 0.7);
    let coarse = noise(q);
    let fine = noise(q * 2.6 + vec3<f32>(0.31, 0.17 - 0.20 * t, 0.73));
    let grain = noise(q * 6.1 + vec3<f32>(0.57, 0.11 - 0.45 * t, 0.29));
    let torn = (coarse - 0.5) * 0.85 + (fine - 0.5) * 0.45 + (grain - 0.5) * 0.22;
    // The ball, flat under and round over; and what runs out over the ground from under it.
    let to = (p - vec3<f32>(0.0, high, 0.0)) * vec3<f32>(1.0, 0.92, 1.0);
    let ball = 1.15 * (1.0 - length(to) / wide);
    let skirt = (1.0 - length(vec2<f32>((r - 0.80 * grown) / 0.34, (p.y - 0.06) / (0.20 + 0.16 * t)))) * (1.0 - smoothstep(0.25, 0.95, t));
    let stem = (1.0 - length(vec2<f32>(r / 0.44, (p.y - 0.25) / 0.75))) * (1.0 - smoothstep(0.5, 1.5, t));
    let body = max(max(ball, skirt * 0.55), stem * 0.55);
    // It is eaten away as it goes.
    let eaten = 0.95 * smoothstep(0.30, CLEARS, t);
    // Low down it keeps to its room, and it ends before the ball it is seen through does.
    let kept = mix(1.0 - smoothstep(0.82, 1.02, r), 1.0 - smoothstep(1.15, 1.45, r), smoothstep(0.45, 1.0, p.y));
    let ends = 1.0 - smoothstep(0.82, 0.99, distance(p, vec3<f32>(0.0, MIDDLE, 0.0)) / REACH);
    let thick = smoothstep(0.0, 0.42, body + torn - eaten) * kept * ends;
    let cools = 0.62 * t + 0.35 * smoothstep(0.35, 1.2, t);
    // Hot within, dark where it has rolled out into the air, and in rags all through.
    let heat = 0.44 + 0.95 * max(body, 0.0) + 1.5 * (fine - 0.5) + 0.9 * (coarse - 0.5) + 0.7 * (grain - 0.5) - cools - 0.10 * p.y;
    return vec2<f32>(thick, heat);
}

@fragment
fn fragment(in: Ball) -> @location(0) vec4<f32> {
    let t = blow.now.y;
    let way = normalize(in.at - in.eye);
    let from_ = distance(in.at, in.eye);
    // Out of the ball again on its other side, or to the ground.
    let middle = in.eye - vec3<f32>(0.0, MIDDLE, 0.0);
    let b = dot(middle, way);
    let c = dot(middle, middle) - REACH * REACH;
    var to = -b + sqrt(max(b * b - c, 0.0));
    if way.y < -1e-4 {
        to = min(to, -in.eye.y / way.y);
    }
    if to <= from_ {
        discard;
    }
    let step_length = (to - from_) / f32(STEPS);
    // Another start at each pixel, so that no step shows as one.
    let speck = fract(52.9829189 * fract(dot(floor(in.position.xy), vec2<f32>(0.06711056, 0.00583715))));
    var light = vec3<f32>(0.0);
    var through = 1.0;
    // The smoke of it thins as it goes.
    let thick = THICK * (1.0 - 0.72 * smoothstep(0.35, 1.5, t));
    for (var i = 0; i < STEPS; i++) {
        let at = in.eye + way * (from_ + (f32(i) + speck) * step_length);
        let there = fire(at, t);
        if there.x > 0.003 {
            let hides = 1.0 - exp(-there.x * thick * step_length);
            // Smoke where it is cold, lit from under by what still burns.
            let under = vec3<f32>(0.34, 0.075, 0.012) * exp(-1.5 * max(at.y, 0.0)) * (1.0 - smoothstep(0.6, 2.2, t));
            let smoke = vec3<f32>(0.050, 0.038, 0.032) + under;
            light += through * hides * (smoke + glows(there.y));
            through *= 1.0 - hides;
            if through < 0.02 {
                break;
            }
        }
    }
    let seen = blow.now.z * (1.0 - smoothstep(CLEARS - 0.6, CLEARS, t)) * smoothstep(0.0, 0.05, t);
    return vec4<f32>(light * seen, (1.0 - through) * seen);
}
