// What burns as a star is cut in the ground and its shaft opens (`hellmouth.rs`): flames along the lines and round the
// ring, a fire at each point, flames that lean in over the mouth, embers out of the depth, the torch of what has come
// up, its light and its sparks, and the flames of the ring that rolls out. Each a quad that stands on its root or
// faces whoever looks, placed here by four numbers of its own; of those that stand in a row, the fourth says where.

import bevy_pbr::render::{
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

const KIND_LINE: f32 = 0.0;
const KIND_RING: f32 = 1.0;
const KIND_POINT: f32 = 2.0;
const KIND_RIM: f32 = 3.0;
const KIND_EMBER: f32 = 4.0;
const KIND_SPARK: f32 = 5.0;
const KIND_TORCH: f32 = 6.0;
const KIND_GLOW: f32 = 7.0;
const KIND_ROLLS: f32 = 8.0;

struct Flame {
    @builtin(position) position: vec4<f32>,
    // Across it (-1 to 1) and up it (0 to 1; of what has no root, -1 to 1).
    @location(0) uv: vec2<f32>,
    // How much of it is seen, a number of its own, how high it is against how wide, and whether it is a point of
    // light (1), the torch's light (2) or a flame (0).
    @location(1) @interpolate(flat) own: vec4<f32>,
    // How hot an ember still is.
    @location(2) @interpolate(flat) hot: f32,
}

// A place in the star's own measure, in metres from the foot.
fn placed(q: vec2<f32>) -> vec2<f32> {
    let c = cos(mouth.lays.x);
    let s = sin(mouth.lays.x);
    return vec2<f32>(q.x * c - q.y * s, q.y * c + q.x * s) * mouth.size.z;
}

fn round(a: f32) -> vec2<f32> {
    return vec2<f32>(cos(a), sin(a));
}

@vertex
fn vertex(vertex_in: Vertex) -> Flame {
    var out: Flame;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let own_ = vertex.position;
    let kind = vertex.uv_b.x;
    let who = vertex.uv_b.y;
    let corner = vec2<f32>(vertex.uv.x * 2.0 - 1.0, vertex.uv.y);
    let t = mouth.foot.w;
    let tall = mouth.size.y;
    let wide = mouth.size.z;
    let lines = mouth.goes.y;
    let is_open = mouth.lays.z;

    // Where its root is, how high and how far across it is, and which way it leans.
    var root = vec3<f32>(0.0);
    var high = 0.0;
    var across = 0.0;
    var leans = vec2<f32>(0.0);
    var seen = 0.0;
    var hot = 1.0;
    var shape = 0.0;
    let flickers = 0.80 + 0.20 * sin(t * (5.0 + 4.0 * own_.y) + 40.0 * own_.z);
    if kind < KIND_LINE + 0.5 {
        let i = i32(floor(who * 5.0));
        let f = fract(who * 5.0) + (own_.x - 0.5) * 0.03;
        let run = mouth.runs[i].y;
        let a = TAU * f32(i) / 5.0;
        let q = mix(round(a), round(a + TAU * 2.0 / 5.0), f);
        let there = smoothstep(f, f + 0.03, run * 1.03);
        // Taller where the line is running.
        let runs = exp(-max(run - f, 0.0) / 0.10) * (1.0 - smoothstep(0.9, 1.0, run));
        // Where the stones have gone, only along the edge of what is left.
        let within = smoothstep(0.37, 0.40, f) * smoothstep(0.63, 0.60, f);
        let p = placed(q);
        root = vec3<f32>(p.x, 0.0, p.y);
        high = tall * (0.035 + 0.060 * own_.y * own_.y + 0.09 * runs) * there;
        across = 0.0022 + 0.0020 * own_.z;
        seen = there * lines * (1.0 - within * is_open) * (0.55 + 0.45 * runs);
    } else if kind < KIND_RING + 0.5 {
        let a = TAU * (who + 0.006 * (own_.x - 0.5));
        let q = round(a);
        let there = smoothstep(0.0, 0.12, mouth.runs[0].z * 1.12 - from_tip(q) / (TAU / 10.0));
        let p = placed(q);
        root = vec3<f32>(p.x, 0.0, p.y);
        high = tall * (0.030 + 0.055 * own_.y * own_.y) * there;
        across = 0.0022 + 0.0018 * own_.z;
        seen = there * lines * 0.6;
    } else if kind < KIND_POINT + 0.5 {
        let i = i32(floor(who * 5.0));
        let caught = mouth.runs[i].x;
        let p = placed(round(TAU * f32(i) / 5.0)) + (own_.xy - 0.5) * 0.0035;
        root = vec3<f32>(p.x, 0.0, p.y);
        high = tall * (0.16 + 0.16 * own_.z) * caught * mix(1.0, 0.72, is_open);
        across = high * 0.26 + 0.001;
        seen = caught * lines;
    } else if kind < KIND_RIM + 0.5 {
        // Along the mouth's edge, from each point to the corners beside it, leaning in over it.
        let e = floor(who * 10.0);
        let f = fract(who * 10.0);
        let one = round(TAU * e / 10.0) * select(INNER, 1.0, e % 2.0 < 0.5);
        let other = round(TAU * (e + 1.0) / 10.0) * select(1.0, INNER, e % 2.0 < 0.5);
        let q = mix(one, other, f) * 1.015;
        let p = placed(q);
        root = vec3<f32>(p.x, 0.0, p.y);
        let breathes = 0.5 + 0.5 * sin(t * (1.3 + own_.x) + 50.0 * own_.y);
        // Lower before what stands in the middle, for whoever looks, so that it is not hidden.
        let looks = normalize((view.world_position - mouth.foot.xyz).xz);
        let before = smoothstep(0.1, 0.9, dot(normalize(p), looks));
        high = tall * (0.14 + 0.20 * own_.z * breathes) * mix(1.0, 0.50, before) * mouth.goes.z * is_open;
        across = high * 0.30 + 0.0012;
        leans = -normalize(p) * 0.55;
        seen = mouth.goes.z * is_open * 0.85;
    } else if kind < KIND_EMBER + 0.5 {
        let k = fract(t * (0.16 + 0.15 * who) + own_.z);
        let a = TAU * own_.x + 1.2 * k * (own_.z - 0.5);
        let r = sqrt(own_.y) * mix(0.62, 0.45, k);
        let p = placed(round(a) * r);
        let up = mix(-0.75 * mouth.size.w, tall * (0.9 + 0.9 * who), k);
        let whirls = vec2<f32>(sin(t * 1.9 + 30.0 * own_.z), cos(t * 1.6 + 30.0 * own_.y)) * tall * 0.05 * k;
        root = vec3<f32>(p.x + whirls.x, up, p.y + whirls.y);
        across = 0.00028 + 0.00055 * who * who;
        hot = 1.0 - 0.75 * k;
        seen = mouth.goes.z * smoothstep(0.0, 0.1, k) * (1.0 - smoothstep(0.6, 1.0, k));
        shape = 1.0;
    } else if kind < KIND_SPARK + 0.5 {
        // Up off the torch.
        let k = fract(t * (0.55 + 0.5 * who) + own_.z);
        let a = TAU * own_.x + 2.0 * k;
        let out_by = tall * (0.02 + 0.10 * k * own_.y);
        root = mouth.torch.xyz + vec3<f32>(cos(a) * out_by, tall * (0.06 + 0.60 * k), sin(a) * out_by);
        across = 0.00025 + 0.00040 * who;
        hot = 1.0 - 0.8 * k;
        seen = mouth.torch.w * (1.0 - smoothstep(0.3, 1.0, k));
        shape = 1.0;
    } else if kind < KIND_TORCH + 0.5 {
        root = mouth.torch.xyz + vec3<f32>(own_.x - 0.5, 0.0, own_.y - 0.5) * tall * 0.014;
        let grown = mouth.torch.w;
        high = tall * (0.30 + 0.16 * who) * grown * (0.94 + 0.06 * sin(t * 7.0 + 9.0 * who));
        across = tall * 0.085 * (0.5 + 0.5 * grown);
        leans = vec2<f32>(sin(t * 1.7), cos(t * 1.3)) * 0.07;
        seen = smoothstep(0.0, 0.25, grown);
    } else if kind < KIND_GLOW + 0.5 {
        root = mouth.torch.xyz + vec3<f32>(0.0, tall * 0.08, 0.0);
        across = tall * 0.70;
        seen = mouth.torch.w * 0.36;
        shape = 2.0;
    } else {
        // Out over the ground, once.
        let a = TAU * (who + 0.01 * (own_.x - 0.5));
        let p = round(a) * (mouth.rolls.x - 0.004 * own_.y);
        root = vec3<f32>(p.x, 0.0, p.y);
        high = tall * (0.12 + 0.16 * own_.z) * mouth.rolls.y;
        across = 0.0030 + 0.0032 * own_.y;
        leans = -normalize(p) * 0.35;
        seen = mouth.rolls.y;
    }
    seen *= mouth.goes.w;

    // Low down none is past the outline of the area.
    if kind < KIND_EMBER - 0.5 || kind > KIND_GLOW + 0.5 {
        seen *= smoothstep(0.0010, 0.0035, inside_area(root.xz));
    }
    let centre = mouth.foot.xyz + root;
    let apart = distance(view.world_position, centre);
    let to_eye = (view.world_position - centre) / apart;
    seen *= smoothstep(0.05, 0.14, apart);
    if shape > 0.5 {
        // Never smaller than can be drawn steadily.
        let least = apart * 0.0006;
        if shape < 1.5 {
            seen *= clamp(across / least, 0.3, 1.0);
        }
        let drawn = max(across, least);
        let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye));
        let over = cross(to_eye, side);
        let at = centre + (side * corner.x + over * (corner.y * 2.0 - 1.0)) * drawn;
        out.position = position_world_to_clip(at);
        if kind < KIND_EMBER + 0.5 {
            if root.y < 0.0 {
                // Out of the depth, seen in at the mouth.
                let enters = goes_in(root);
                seen *= step(star(own(enters)), -0.01) * step(0.0005, inside_area(enters)) * is_open;
                out.position = over_board(out.position);
            } else {
                // Low down in the area, and higher up where nothing else stands.
                let low = smoothstep(0.0, 0.004, inside_area(root.xz));
                seen *= max(low, smoothstep(mouth.keeps.z, mouth.keeps.z + tall * 0.2, root.y));
            }
        }
        out.uv = vec2<f32>(corner.x, corner.y * 2.0 - 1.0);
    } else {
        // It stands on its root, leaning, its breadth to whoever looks.
        let up = normalize(vec3<f32>(leans.x, 1.0, leans.y));
        let side = normalize(cross(up, to_eye));
        // From above it is seen along itself: it is drawn up a little toward them.
        let over = normalize(up + 0.55 * max(to_eye.y, 0.0) * (up - to_eye * dot(up, to_eye)));
        let at = centre + side * corner.x * across + over * (corner.y * 1.06 - 0.06) * high + vec3<f32>(0.0, 0.0012, 0.0);
        out.position = position_world_to_clip(at);
        out.uv = corner;
        seen *= flickers * step(0.0004, high);
    }
    if seen <= 0.004 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.own = vec4<f32>(seen, fract(own_.x * 7.0 + own_.z * 3.0 + who * 11.0), high / max(across, 1e-5), shape);
    out.hot = hot;
    return out;
}

@fragment
fn fragment(in: Flame) -> @location(0) vec4<f32> {
    let seen = in.own.x;
    let light = mouth.light.rgb;
    // What is hottest goes to gold, whatever the fire's paint: mixed, for added to it a red one turns pink.
    let gold = vec3<f32>(1.0, 0.56, 0.13);
    if in.own.w > 1.5 {
        let far = length(in.uv);
        let shines = exp(-far * far * 7.0) * 0.55 + exp(-far * far * 60.0) * 0.8;
        return vec4<f32>(mix(light, gold, 0.45) * shines * (1.0 - smoothstep(0.7, 1.0, far)) * seen, 0.0);
    }
    if in.own.w > 0.5 {
        let shape = 1.0 - smoothstep(0.35, 1.0, length(in.uv));
        let color = mix(light * 0.9, gold * 2.2, in.hot * in.hot);
        return vec4<f32>(color * shape * seen, 0.0);
    }
    // A flame: torn as it rises, by noise carried up it, its light low down and in the thick of it.
    let t = mouth.foot.w;
    let y = clamp(in.uv.y, 0.0, 1.0);
    let who = in.own.y;
    let stands = clamp(in.own.z, 1.0, 5.0);
    let p = vec3<f32>(in.uv.x * 0.10 + who * 3.7, y * 0.085 * stands - t * 0.42, who * 9.0 + t * 0.06);
    let slow = noise(p);
    let quick = noise(p * 2.3 - vec3<f32>(0.0, t * 0.55, 0.0));
    let torn = slow * 0.62 + quick * 0.38;
    let x = in.uv.x + (slow - 0.5) * 2.0 * y * y + (quick - 0.5) * 0.7 * y;
    let half = 0.80 * pow(1.0 - y, 0.75) * smoothstep(0.0, 0.14, y + 0.03) + 0.02;
    let body = 1.0 - smoothstep(half * 0.25, half, abs(x));
    let thick = body * clamp(1.22 - y * 1.10 + (torn - 0.5) * 2.2, 0.0, 1.0) * (1.0 - smoothstep(0.85, 1.0, y));
    let heat = thick * (1.15 - y * 0.85) + (torn - 0.5) * 0.35;
    var color = mix(light * 0.35, light * 1.15, smoothstep(0.08, 0.45, heat));
    color = mix(color, mix(light, gold, 0.55) * 1.45, smoothstep(0.38, 0.70, heat));
    color = mix(color, gold * 2.0, smoothstep(0.66, 1.05, heat));
    return vec4<f32>(color * thick, thick * 0.35) * seen;
}
