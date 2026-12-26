// What flies in a rite (`rite.rs`): from each position it draws on two strands of light that wind about each
// other, up and over into the heart, motes carried along them; a star round the heart for each sign it earns;
// the shaft of light the heart comes down as; and embers thrown up where the wave runs over the map. One mesh
// of quads, each placed here from numbers of its own and the rite's clock.
//
// A quad's first texture coordinates say which corner this is (0 or 1 each way), its second what kind it is of
// (`KIND_...`) and a number of its own; its position is what the kind needs (`rite.rs`'s `air`).

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_functions,
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Rites {
    // (`ground.wesl` says what each of these is.)
    now: vec4<f32>,
    sign: vec4<f32>,
    heart: vec4<f32>,
    goes: vec4<f32>,
    map: vec4<f32>,
    paint: vec4<f32>,
    pale: vec4<f32>,
    begins: array<vec4<f32>, 24>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> rite: Rites;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

const TAU: f32 = 6.28318530718;
const KIND_STRAND: f32 = 0.0;
const KIND_MOTE: f32 = 1.0;
const KIND_EMBER: f32 = 2.0;
const KIND_STAR: f32 = 3.0;
const KIND_SHAFT: f32 = 4.0;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

struct Mote {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // How far along what it is a part of, what kind it is, and a number of its own.
    @location(1) own: vec3<f32>,
    // Its light, and how much of it is seen.
    @location(2) lit: vec4<f32>,
}

// Where a stream from there is, so far along it (0 to 1): up, and over into the heart.
fn stream(start: vec3<f32>, along: f32) -> vec3<f32> {
    let heart = rite.heart.xyz;
    let over = vec3<f32>(mix(start.x, heart.x, 0.22), heart.y * 1.22, mix(start.z, heart.z, 0.22));
    return mix(mix(start, over, along), mix(over, heart, along), along);
}

// The same, wound about that: a strand, so far round from the other.
fn strand(start: vec3<f32>, along: f32, turn: f32) -> vec3<f32> {
    let at = stream(start, along);
    let goes = normalize(stream(start, along + 0.01) - stream(start, along - 0.01));
    let side = normalize(cross(goes, vec3<f32>(0.0, 1.0, 0.0)) + vec3<f32>(1e-4, 0.0, 1e-4));
    let over = cross(side, goes);
    let round = turn + along * 15.0 - rite.now.x * 4.6;
    // Wide where it rises, and none of it by the time it is there.
    let wide = 0.0052 * smoothstep(0.0, 0.10, along) * pow(1.0 - along, 0.7) + 0.0004;
    return at + (side * cos(round) + over * sin(round)) * wide;
}

@vertex
fn vertex(vertex_in: Vertex) -> Mote {
    var out: Mote;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let to_world = mesh_functions::get_world_from_local(vertex.instance_index);
    let large = length(to_world[1].xyz);
    let own = vertex.position;
    let kind = vertex.uv_b.x;
    let who = vertex.uv_b.y;
    let corner = vertex.uv * 2.0 - 1.0;
    let t = rite.now.x;
    let left = rite.now.y;
    let falls = rite.goes.x;
    let paint = rite.paint.rgb;
    let pale = rite.pale.rgb;

    var at = vec3<f32>(0.0);
    // Which way it is drawn out, and how far; how wide it is; its light, and how much is seen.
    var goes = vec3<f32>(0.0);
    var size = 0.001;
    var lit = vec3<f32>(0.0);
    var seen = 0.0;
    var along = 0.0;
    var flat_strip = false;
    var is_none = false;

    if kind < KIND_MOTE + 0.5 {
        let which = i32(own.z + 0.5);
        let from_here = rite.begins[which];
        let since = t - from_here.w;
        let lives = select(0.0, 1.0, which < i32(rite.now.z)) * step(0.0, since);
        // How far the first of it has come, and from where on there is any: the last is drawn in as the heart
        // falls.
        let head = clamp(since / rite.now.w, 0.0, 1.0);
        let tail = smoothstep(0.0, 0.85, falls);
        if kind < KIND_STRAND + 0.5 {
            along = own.x;
            let turn = own.y * 0.5 * TAU + f32(which);
            at = strand(from_here.xyz, along, turn);
            goes = strand(from_here.xyz, along + 0.012, turn) - strand(from_here.xyz, along - 0.012, turn);
            flat_strip = true;
            size = mix(0.0062, 0.0021, pow(along, 0.45));
            seen = (1.0 - smoothstep(head - 0.06, head, along)) * smoothstep(tail - 0.12, tail + 0.001, along);
            lit = mix(paint * 1.25, mix(paint, pale, 0.65) * 1.35, along * along);
        } else {
            // Carried along it, faster and faster.
            let k = fract(t * (0.36 + 0.22 * who) + own.x);
            along = k * k * 0.55 + k * 0.45;
            let turn = own.y * TAU;
            let wide = (0.004 + 0.009 * who) * (1.0 - along);
            at = strand(from_here.xyz, along, turn) + vec3<f32>(cos(turn + t * 2.0), 0.3 * sin(turn * 3.0), sin(turn + t * 2.0)) * wide;
            goes = (stream(from_here.xyz, along + 0.02) - stream(from_here.xyz, along - 0.02)) * 0.28;
            size = 0.00045 + 0.00075 * own.y * who;
            seen = (1.0 - smoothstep(head - 0.04, head, along)) * smoothstep(tail - 0.05, tail + 0.001, along) * smoothstep(0.0, 0.06, along);
            lit = mix(paint, pale, 0.35 + 0.4 * who) * 1.7;
        }
        // None of it is seen on the black of the heart.
        let heart = rite.heart.w;
        seen *= lives * left * smoothstep(heart * 1.02, heart * 1.45 + 0.001, distance(at, rite.heart.xyz));
        is_none = lives == 0.0;
    } else if kind < KIND_EMBER + 0.5 {
        // Thrown up where the wave comes by, and up on the heat of it.
        let place = own.xy * rite.map.xy;
        let r = length(place);
        let since = t - rite.map.w - rite.paint.w * r / rite.goes.w - 0.10 * own.z;
        let s = max(since, 0.0);
        let life = 0.7 + 1.3 * who;
        let cools = clamp(s / life, 0.0, 1.0);
        let out_way = vec2<f32>(place.x, place.y) / max(r, 1e-3);
        let slowed = (1.0 - exp(-2.6 * s)) / 2.6;
        let up = (0.05 + 0.14 * who * own.z) * slowed + 0.010 * s * s;
        let whirls = vec2<f32>(sin(t * 2.3 + 40.0 * own.z), cos(t * 1.9 + 40.0 * who)) * 0.006 * s;
        let level = place + out_way * 0.05 * slowed + whirls;
        at = vec3<f32>(level.x, 0.010 + up, level.y);
        goes = vec3<f32>(out_way.x * 0.05, 0.05 + 0.14 * who * own.z, out_way.y * 0.05) * exp(-2.6 * s) * 0.028;
        size = 0.00055 + 0.00125 * who * own.z;
        seen = step(0.0, since) * (1.0 - smoothstep(0.45, 1.0, cools)) * left;
        lit = mix(mix(pale, paint, 0.25) * 2.4, paint * 1.1, smoothstep(0.0, 0.5, cools));
    } else if kind < KIND_STAR + 0.5 {
        // Round the heart, in a ring that leans; and up from where it was as that comes down.
        let many = max(rite.sign.w, 1.0);
        let round = TAU * own.x / many + t * 0.95;
        let breaks = smoothstep(rite.map.w - 0.1, rite.map.w + 2.4, t);
        let away = 0.050 * (1.0 + 0.35 * breaks);
        let up = 0.010 * sin(round + 0.6) + 0.004 * sin(t * 1.7 + 5.0 * who);
        at = rite.heart.xyz + vec3<f32>(cos(round) * away, up + 0.028 * breaks, sin(round) * away);
        size = 0.0125;
        seen = step(own.x + 0.5, rite.sign.w) * rite.sign.z;
        lit = mix(pale, paint, 0.15);
    } else {
        // The shaft, from the heart down to the ground: turned about its own length to whoever looks.
        along = vertex.uv.y;
        at = vec3<f32>(rite.heart.x, rite.heart.y * vertex.uv.y, rite.heart.z);
        goes = vec3<f32>(0.0, 1.0, 0.0);
        flat_strip = true;
        size = 0.026;
        let comes = smoothstep(rite.map.w - 0.16, rite.map.w + 0.04, t);
        // From above down.
        seen = smoothstep(0.0, 0.25, along - (1.0 - comes) * 1.3 + 0.25) * smoothstep(0.12, 0.85, rite.goes.y);
        lit = mix(pale, paint, 0.30) * 1.6;
    }

    let centre = (to_world * vec4<f32>(at, 1.0)).xyz;
    let apart = distance(view.world_position, centre);
    let to_eye = (view.world_position - centre) / apart;
    // Never smaller than can be drawn steadily; and nothing right before the eye.
    let least = apart * 0.0006;
    let wide = size * large;
    let drawn = max(wide, least);
    seen *= clamp(wide / least, 0.3, 1.0) * smoothstep(0.05, 0.14, apart);
    var side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye));
    var over = cross(to_eye, side);
    var world = centre;
    let turned = (to_world * vec4<f32>(goes, 0.0)).xyz;
    if flat_strip {
        // Across its length: each corner is where it is along it already.
        side = normalize(cross(turned, to_eye) + vec3<f32>(1e-6, 0.0, 0.0));
        let across = select(corner.y, corner.x, kind > KIND_STAR + 0.5);
        world = centre + side * across * drawn;
        out.uv = vec2<f32>(across, 0.0);
    } else {
        var long = drawn;
        let flies = turned - to_eye * dot(turned, to_eye);
        if length(flies) > drawn * 0.5 {
            over = normalize(flies);
            side = normalize(cross(over, to_eye));
            long = drawn + length(flies);
        }
        world = centre + side * corner.x * drawn + over * corner.y * long;
        out.uv = corner;
    }
    out.position = position_world_to_clip(world);
    out.own = vec3<f32>(along, kind, who);
    out.lit = vec4<f32>(lit, seen);
    if is_none || (seen <= 0.002 && !flat_strip) {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    return out;
}

// How far inside a star of five points a place is (less than 0 inside), its points 1 from the middle.
fn star(at: vec2<f32>) -> f32 {
    let half = TAU / 10.0;
    let a = atan2(at.x, at.y);
    let folded = abs(a - TAU / 5.0 * round(a / (TAU / 5.0)));
    let p = length(at) * vec2<f32>(sin(folded), cos(folded));
    let tip = vec2<f32>(0.0, 1.0);
    let dent = 0.42 * vec2<f32>(sin(half), cos(half));
    let edge = dent - tip;
    return dot(p - tip, normalize(vec2<f32>(-edge.y, edge.x)));
}

@fragment
fn fragment(in: Mote) -> @location(0) vec4<f32> {
    let kind = in.own.y;
    let t = rite.now.x;
    let seen = in.lit.w;
    if kind < KIND_STRAND + 0.5 {
        let across = abs(in.uv.x);
        let flows = noise(vec3<f32>(in.own.x * 2.6 - t * 0.85, in.own.z * 7.0, 0.4)) * 1.5 + 0.25;
        let body = exp(-across * across * 14.0) * 1.1 + exp(-across * 3.4) * 0.30 * (1.0 - smoothstep(0.7, 1.0, across));
        return vec4<f32>(in.lit.rgb * body * flows * seen, 0.0);
    }
    if kind < KIND_EMBER + 0.5 {
        let shape = 1.0 - smoothstep(0.35, 1.0, length(in.uv));
        return vec4<f32>(in.lit.rgb * shape * seen, 0.0);
    }
    if kind < KIND_STAR + 0.5 {
        // Its lines, a flame in the middle of it, and a glow. A whole one is well inside the quad.
        let p = in.uv * 1.65;
        let wide = max(length(fwidth(p)), 1e-4);
        let away = star(p);
        let lines = 1.0 - smoothstep(0.055, 0.055 + wide * 1.5, abs(away));
        let flame = exp(-pow(p.x / 0.10, 2.0) - pow((p.y - 0.02) / (0.24 + 0.04 * sin(t * 7.0 + in.own.z * 20.0)), 2.0));
        let glow = exp(-dot(p, p) * 1.7) * (1.0 - smoothstep(0.75, 1.0, length(in.uv)));
        let within = 1.0 - smoothstep(-wide, wide, away);
        return vec4<f32>(in.lit.rgb * (lines * 1.5 + flame * 1.3 + glow * 0.28) * seen, within * 0.45 * seen);
    }
    let across = abs(in.uv.x);
    let streaks = 0.7 + 0.6 * noise(vec3<f32>(in.uv.x * 1.7, in.own.x * 0.35 + t * 1.6, 0.9));
    let body = exp(-across * across * 70.0) * 2.0 + exp(-across * 4.6) * 0.55 * (1.0 - smoothstep(0.75, 1.0, across));
    return vec4<f32>(in.lit.rgb * body * streaks * seen, 0.0);
}
