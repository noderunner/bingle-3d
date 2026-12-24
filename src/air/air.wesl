// The air about a piece that awakens (`air.rs`): smoke, mist, cloud or driven snow, with light in it.
//
// It is a body of air and not a picture of one: a pile of flat slices through it, each square to the way
// from whoever looks to its middle, the farthest first, so that it is as deep as it looks from every side
// and to each eye of a headset by itself, and whatever stands in it is hidden by as much of it as is
// before that. Where a slice is and how large is worked out here; how thick the air is there and what
// light falls on it is a matter of the place in the world alone, so that a head turned or tilted moves
// none of it.
//
// A slice's position is which one it is (0 the farthest); its first texture coordinates which corner
// this is (0 or 1 each way).

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Air {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far the air reaches from over the foot, low down and higher up, and how high its underside and
    // its top are, in metres.
    shape: vec4<f32>,
    // What is to be seen in it, which stands over the foot: how high that goes and how far round it reaches;
    // how clear the way to it is kept for whoever looks (0 to 1); and how far round it there is no air.
    piece: vec4<f32>,
    // The color of it as the room lights it, linear, and how thick it is: how much of the light through a
    // metre of it is lost, as a power of e.
    body: vec4<f32>,
    // How far it has wheeled round (radians) and risen (metres), how fine its grain is (to the metre), and
    // how torn it is (0 a haze, 1 rags).
    moves: vec4<f32>,
    // How many slices there are; how much closer its grain is upward than along; how soon it thins toward
    // its underside; and how much it is lit from above.
    grain: vec4<f32>,
    // How far it has settled: the higher the thinner (0 as thick all the way up, to 1); how much of it is
    // in the wall of it alone (0 all through, to 1); how much its grain shows in its color (0 to 1);
    // and how far it is wound, out to its edge and up to its top (radians).
    lays: vec4<f32>,
    // Two lights in it: where each is from the foot and how far it reaches, and its color, linear.
    lamps: array<vec4<f32>, 4>,
    // A shaft of light down through it to the foot: where that comes from and how wide it is there, and
    // its color, linear.
    shaft: array<vec4<f32>, 2>,
    // Where the first corner (x, z) of the area's distances is from the foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place is, how far its farthest corner is from the foot, and how high over
    // that the air is clear of what stands beside it.
    keeps: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> air: Air;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

struct Slice {
    @builtin(position) position: vec4<f32>,
    // Where it is from the foot, and how far apart the slices are.
    @location(0) at: vec4<f32>,
}

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// How far inside the area a place is (x, z from the foot), in metres: nothing outside it.
fn inside_area(p: vec2<f32>) -> f32 {
    let at = (p - air.lies.xy) / air.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * air.keeps.x;
}

@vertex
fn vertex(vertex_in: Vertex) -> Slice {
    var out: Slice;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let corner = vertex.uv * 2.0 - 1.0;
    let middle = vec3<f32>(0.0, (air.shape.z + air.shape.w) / 2.0, 0.0);
    let wide = max(air.shape.x, air.shape.y);
    let ball = length(vec2<f32>(wide, (air.shape.w - air.shape.z) / 2.0));
    let eye = view.world_position - air.foot.xyz;
    let apart = max(distance(middle, eye), 1e-4);
    let ahead = (middle - eye) / apart;
    // What is square to that, whether it is looked at from beside it or from straight above.
    let aside = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(ahead.y) > 0.98);
    let side = normalize(cross(aside, ahead));
    let over = cross(ahead, side);
    let many = air.grain.x;
    let step_length = 2.0 * ball / many;
    let far = ball - (vertex.position.x + 0.5) * step_length;
    let half = sqrt(max(ball * ball - far * far, 0.0)) + step_length;
    let at = middle + ahead * far + (side * corner.x + over * corner.y) * half;
    out.position = position_world_to_clip(air.foot.xyz + at);
    // None behind whoever looks, nor right before their eyes.
    if apart + far < 0.02 || air.body.w <= 0.0 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.at = vec4<f32>(at, step_length);
    return out;
}

// How thick the air is at a place from the foot (0 to 1), how far up in it that is, and its grain there.
fn thickness(at: vec3<f32>) -> vec3<f32> {
    let h = (at.y - air.shape.z) / (air.shape.w - air.shape.z);
    if h <= 0.0 || h >= 1.0 {
        return vec3<f32>(0.0);
    }
    let r = length(at.xz);
    let wide = mix(air.shape.x, air.shape.y, smoothstep(0.0, 0.55, h));
    if r >= wide * 1.3 {
        return vec3<f32>(0.0, h, 0.0);
    }
    // Wheeled round, and wound the more the farther out and the higher.
    let wound = air.moves.x + air.lays.w * (r / wide + h);
    let c = cos(wound);
    let s = sin(wound);
    let turned = vec3<f32>(at.x * c - at.z * s, (at.y - air.moves.y) * air.grain.y, at.x * s + at.z * c) * air.moves.z;
    let great = noise(turned);
    var side = 1.0 - smoothstep(0.30, 1.0, r / (wide * (0.70 + 0.60 * great)));
    var ends = smoothstep(0.0, max(air.grain.z, 1e-3), h) * (1.0 - smoothstep(0.50, 1.0, h + (great - 0.5) * 0.7));
    ends *= mix(1.0, pow(1.0 - h, 3.0), air.lays.x);
    side *= mix(1.0, smoothstep(0.42, 0.72, r / (wide * (0.85 + 0.30 * great))), air.lays.y);
    if side * ends <= 0.001 {
        return vec3<f32>(0.0, h, 0.0);
    }
    // (Turned against the other, so that their repeats are nowhere in line.)
    let aslant = vec3<f32>(
        dot(turned, vec3<f32>(0.36, 0.48, -0.80)),
        dot(turned, vec3<f32>(-0.80, 0.60, 0.0)),
        dot(turned, vec3<f32>(0.48, 0.64, 0.60)),
    );
    let fine = noise(aslant * 2.7 + vec3<f32>(0.31, 0.17 * air.foot.w * 0.35, 0.73));
    let grain = great * 0.62 + fine * 0.38;
    let rags = smoothstep(0.50 * air.moves.w, 0.34 + 0.34 * air.moves.w, grain);
    // Low down it keeps to its area; higher it goes where it will, over what stands beside that.
    let low = 1.0 - smoothstep(air.keeps.z * 0.7, air.keeps.z * 1.15, at.y);
    let kept = mix(1.0, smoothstep(0.0, 0.007, inside_area(at.xz) + (fine - 0.5) * 0.003), low);
    var thick = side * ends * rags * kept;
    // None right about the piece.
    let hollow = air.piece.w;
    if hollow > 0.0 {
        let round = length(vec2<f32>(r, max(at.y - air.piece.x * 0.85, 0.0)));
        thick *= smoothstep(hollow * 0.65, hollow * 1.15, round + (great - 0.5) * hollow * 0.4);
    }
    return vec3<f32>(thick, h, grain);
}

@fragment
fn fragment(in: Slice) -> @location(0) vec4<f32> {
    let eye = view.world_position - air.foot.xyz;
    let way = normalize(in.at.xyz - eye);
    let middle = vec3<f32>(0.0, (air.shape.z + air.shape.w) / 2.0, 0.0);
    // How far the line of sight goes from one slice to the next; and looked up a part of that nearer or
    // farther, another at each pixel, so that no slice shows as one.
    let through = in.at.w / max(dot(way, normalize(middle - eye)), 0.35);
    let speck = fract(52.9829189 * fract(dot(floor(in.position.xy), vec2<f32>(0.06711056, 0.00583715))));
    let at = in.at.xyz + way * (speck - 0.5) * through;
    let there = thickness(at);
    if there.x <= 0.002 {
        discard;
    }
    var thick = there.x;
    // The way to what is to be seen is kept clear for whoever looks: what is before it is thinned. Where the
    // line of sight passes nearest to that, how far off that is, and how near.
    let climbs = way.y;
    let nears = dot(way, eye);
    let up = clamp((eye.y - climbs * nears) / max(1.0 - climbs * climbs, 1e-3), 0.0, air.piece.x);
    let far = max(up * climbs - nears, 1e-3);
    let aside = distance(eye + way * far, vec3<f32>(0.0, up, 0.0));
    let along = distance(at, eye);
    let wide = air.piece.y;
    let before = 1.0 - smoothstep(far - wide * 0.1, far + wide * 0.9, along);
    // The nearer to the eyes, the narrower that way is.
    let about = wide * clamp(along / far, 0.0, 1.0);
    thick *= 1.0 - air.piece.z * before * (1.0 - smoothstep(about * 0.9, about * 1.9, aside * clamp(along / far, 0.0, 1.0)));
    // Nor is there any right before their eyes.
    thick *= smoothstep(0.03, 0.12, along);
    let hides = 1.0 - exp(-thick * air.body.w * through);
    if hides <= 0.001 {
        discard;
    }
    var light = air.body.rgb * mix(1.0, 0.55 + 0.9 * there.y, air.grain.w);
    light *= mix(1.0, 0.30 + 1.9 * smoothstep(0.34, 0.68, there.z), air.lays.z);
    for (var i = 0; i < 2; i++) {
        let lamp = air.lamps[2 * i];
        let k = distance(at, lamp.xyz) / max(lamp.w, 1e-4);
        light += air.lamps[2 * i + 1].rgb * exp(-0.9 * k * k) / (0.35 + k);
    }
    let shaft = air.shaft[0];
    if shaft.w > 0.0 {
        let down = shaft.xyz;
        let on = clamp(dot(at, down) / dot(down, down), 0.0, 1.0);
        let off = length(at - down * on) / (shaft.w * mix(1.0, 0.45, on));
        light += air.shaft[1].rgb * exp(-1.6 * off * off) * (0.35 + 0.65 * on);
    }
    return vec4<f32>(light * hides, hides);
}
