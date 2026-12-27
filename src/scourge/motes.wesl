// All that is in the air as an area is scourged (`scourge.rs`): the beam, and the strands of light wound about it; the
// sparks it throws up; the flames that burst out of the ground behind it, and the embers over that; what is drawn up
// into the tear before it; the arcs that crawl out of that; the light about both; and what glitters as the wave goes
// by. One mesh of quads, each placed here from numbers of its own and the scene's clock.
//
// A quad's position is three numbers of its own (0 to 1); its first texture coordinates which corner this is
// (0 or 1 each way); its second what kind it is of (`KIND_...`) and a fourth number, its own or which of its kind it is.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Scourge {
    // (`ground.wesl` says what each of these is.)
    foot: vec4<f32>,
    size: vec4<f32>,
    now: vec4<f32>,
    goes: vec4<f32>,
    wave: vec4<f32>,
    tear: vec4<f32>,
    lands: vec4<f32>,
    hue: vec4<f32>,
    pale: vec4<f32>,
    path: array<vec4<f32>, 32>,
    lies: vec4<f32>,
    keeps: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> scourge: Scourge;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

const TAU: f32 = 6.28318530718;
const STEPS: i32 = 32;
const KIND_BEAM: f32 = 0.0;
const KIND_COILS: f32 = 1.0;
const KIND_SPARKS: f32 = 2.0;
const KIND_FLAMES: f32 = 3.0;
const KIND_EMBERS: f32 = 4.0;
const KIND_DRAWN: f32 = 5.0;
const KIND_ARCS: f32 = 6.0;
const KIND_GLOWS: f32 = 7.0;
const KIND_GLITTER: f32 = 8.0;
// How many strands there are and arcs, and of how many pieces each is (`COILS`, `ARCS`); and how many glows.
const STRANDS: f32 = 3.0;
const STRAND: f32 = 36.0;
const ARCS: f32 = 9.0;
const ARC: f32 = 14.0;
const GLOWS: f32 = 3.0;
// How far out the beam's own light goes, against how thick that is.
const AURA: f32 = 7.0;

struct Mote {
    @builtin(position) position: vec4<f32>,
    // Where on it this is, -1 to 1 each way.
    @location(0) uv: vec2<f32>,
    // Where it is from the foot, and what kind it is of.
    @location(1) at: vec4<f32>,
    // Its light, and how much of it is seen.
    @location(2) lit: vec4<f32>,
    // How old it is (0 to 1), numbers of its own, and how far along what it is part of (0 to 1).
    @location(3) own: vec4<f32>,
}

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// How far inside the area a place is (x, z from the foot), in metres: nothing outside it.
fn inside_area(p: vec2<f32>) -> f32 {
    let at = (p - scourge.lies.xy) / scourge.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * scourge.keeps.x;
}

// Where the beam meets the ground at a moment (`scourge::lands`): it is told where at even times.
fn lands(t: f32) -> vec2<f32> {
    let first = scourge.path[0].z;
    let last = scourge.path[STEPS - 1].z;
    let k = clamp((t - first) / (last - first), 0.0, 1.0) * f32(STEPS - 1);
    let i = min(i32(k), STEPS - 2);
    return mix(scourge.path[i].xy, scourge.path[i + 1].xy, k - f32(i));
}

// Two ways square to a third.
fn squares(way: vec3<f32>) -> mat2x3<f32> {
    let aside = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(way.y) > 0.9);
    let side = normalize(cross(aside, way));
    return mat2x3<f32>(side, cross(way, side));
}

// A place on one of the strands wound about the beam, `k` of the way down it.
fn strand(which: f32, k: f32, t: f32) -> vec3<f32> {
    let top = scourge.tear.xyz;
    let end = vec3<f32>(scourge.lands.x, 0.0, scourge.lands.y);
    let round = squares(normalize(end - top));
    let a = TAU * (which / STRANDS + k * 2.3 - t * 1.7);
    let wavers = 0.70 + 0.75 * noise(vec3<f32>(k * 0.8 - t * 1.3, which * 0.31, 0.4));
    let wide = scourge.size.y * 2.5 * wavers * smoothstep(0.0, 0.25, k) * (1.0 + 0.5 * scourge.goes.w);
    return mix(top, end, k) + (round[0] * cos(a) + round[1] * sin(a)) * wide;
}

// A place on one of the arcs that crawl out of the tear, `k` of the way along it.
fn arc(which: f32, k: f32, t: f32) -> vec3<f32> {
    let large = scourge.size.x;
    let to_eye = normalize(view.world_position - scourge.foot.xyz - scourge.tear.xyz);
    let flat_ = squares(to_eye);
    let a = TAU * (which + 0.5) / ARCS + 0.7 * sin(t * 0.8 + which * 2.1);
    let way = flat_[0] * cos(a) * 0.75 + flat_[1] * sin(a);
    let reach = 0.35 + (0.8 + 0.7 * fract(which * 0.618)) * k;
    let s = vec3<f32>(k * 1.1 - t * 0.35, which * 0.37, t * 0.22);
    let bent = vec3<f32>(noise(s), noise(s + 0.33), noise(s + 0.67)) - 0.5;
    let kinks = vec3<f32>(noise(s * 3.7), noise(s * 3.7 + 0.33), noise(s * 3.7 + 0.67)) - 0.5;
    return scourge.tear.xyz + (way * reach + (bent * 1.5 + kinks * 0.55) * k) * large;
}

// The light of something so hot (0 black, 1 white).
fn glows(heat: f32) -> vec3<f32> {
    let hue = scourge.hue.rgb;
    var c = hue * 0.40 * smoothstep(0.0, 0.30, heat);
    c = mix(c, hue * 1.35, smoothstep(0.22, 0.55, heat));
    c = mix(c, scourge.pale.rgb * 1.9, smoothstep(0.50, 0.82, heat));
    return mix(c, vec3<f32>(2.9, 2.7, 3.1), smoothstep(0.80, 1.05, heat));
}

@vertex
fn vertex(vertex_in: Vertex) -> Mote {
    var out: Mote;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let own = vertex.position;
    let kind = vertex.uv_b.x;
    let who = vertex.uv_b.y;
    let corner = vertex.uv * 2.0 - 1.0;
    let t = scourge.now.x;
    let left = scourge.now.y;
    let hue = scourge.hue.rgb;
    let pale = scourge.pale.rgb;
    let large = scourge.size.x;
    let thick = scourge.size.y;
    let deep = scourge.size.z;
    let far = scourge.size.w;
    let top = scourge.tear.xyz;
    let end = vec3<f32>(scourge.lands.x, 0.0, scourge.lands.y);
    let strikes = scourge.path[0].z;
    let last = scourge.path[STEPS - 1].z;
    let severs = scourge.wave.z;
    let eye = view.world_position - scourge.foot.xyz;

    // Where its middle is, the way it is drawn out and how far, how large it is; or, of a piece of a line, both ends.
    var at = vec3<f32>(0.0);
    var drawn_out = vec3<f32>(0.0);
    var size = 0.0;
    var seen = 0.0;
    var lit = vec3<f32>(0.0);
    var old = 0.0;
    var along = 0.0;
    var placed = false;
    // Whether it keeps to the area where that is not clear.
    var keeps = true;

    if kind < KIND_BEAM + 0.5 {
        let ends = mix(top, end, scourge.goes.z);
        let k = vertex.uv.y;
        let way = normalize(end - top);
        let side = normalize(cross(way, eye - top));
        // Narrow where it bursts out of the tear.
        let wide = thick * AURA * (1.0 + 0.55 * scourge.goes.w);
        at = mix(top, ends, k) + side * corner.x * wide + way * thick * 0.5 * k;
        along = k * scourge.goes.z;
        seen = scourge.goes.y;
        lit = hue;
        placed = true;
        keeps = false;
    } else if kind < KIND_COILS + 0.5 {
        let which = floor(who * STRANDS);
        let k = (floor(fract(who * STRANDS) * STRAND) + vertex.uv.y) / STRAND;
        let here = strand(which, k, t);
        let ahead = strand(which, k + 0.01, t) - strand(which, k - 0.01, t);
        let side = normalize(cross(ahead, eye - here) + vec3<f32>(1e-7, 0.0, 0.0));
        at = here + side * corner.x * thick * 0.42;
        along = k;
        seen = scourge.goes.y * smoothstep(0.0, 0.12, scourge.goes.z - k + 0.12) * (1.0 - smoothstep(0.94, 1.0, k));
        lit = mix(hue, pale, 0.55) * 1.5;
        placed = true;
        keeps = false;
    } else if kind < KIND_SPARKS + 0.5 {
        // Thrown up where the beam is, and down again.
        let thrown = mix(strikes, severs, own.x);
        let s = t - thrown;
        let lives = 0.35 + 0.55 * own.y;
        old = clamp(s / lives, 0.0, 1.0);
        let from_ = lands(thrown);
        let a = TAU * who;
        let up = 0.35 + 0.65 * own.z;
        let speed = large * (3.0 + 5.5 * own.y * own.z);
        let way = vec3<f32>(cos(a) * (1.0 - 0.75 * up), up, sin(a) * (1.0 - 0.75 * up));
        let falls = large * 7.5;
        at = vec3<f32>(from_.x, 0.0, from_.y) + way * speed * s - vec3<f32>(0.0, falls * s * s, 0.0);
        let moves = way * speed - vec3<f32>(0.0, 2.0 * falls * s, 0.0);
        drawn_out = moves * 0.026;
        size = thick * (0.075 + 0.15 * who * who);
        seen = step(0.0, s) * step(s, lives) * (1.0 - old * old) * left * step(0.0, at.y);
        lit = glows(0.98 - 0.70 * old) * 1.2;
    } else if kind < KIND_FLAMES + 0.5 {
        // Out of the ground a moment after the beam has gone by, one after another along its way.
        let went = mix(strikes, last, who) + (own.x - 0.5) * 0.12;
        let s = t - went - scourge.wave.w;
        let lives = 0.62 + 0.40 * own.y;
        old = clamp(s / lives, 0.0, 1.0);
        let a = TAU * own.z;
        let place = lands(went) + vec2<f32>(cos(a), sin(a)) * thick * 2.0 * own.x;
        let grows = 1.0 - exp(-11.0 * max(s, 0.0));
        let high = large * (0.70 + 1.10 * own.y) * grows * (1.0 + 0.25 * old);
        let wide = high * (0.34 + 0.16 * own.z);
        let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), eye - vec3<f32>(place.x, 0.0, place.y)) + vec3<f32>(1e-6, 0.0, 0.0));
        at = vec3<f32>(place.x, -0.04 * high, place.y) + side * corner.x * wide + vec3<f32>(0.0, high * vertex.uv.y, 0.0);
        along = vertex.uv.y;
        seen = step(0.0, s) * smoothstep(0.0, 0.05, old) * (1.0 - smoothstep(0.70, 1.0, old)) * left;
        // The wave takes what is left of them.
        seen *= 1.0 - smoothstep(-0.12 * deep, 0.10 * deep, scourge.wave.y - distance(place, scourge.path[STEPS - 1].xy)) * step(1e-4, scourge.wave.y);
        lit = hue;
        placed = true;
    } else if kind < KIND_EMBERS + 0.5 {
        // Off the burnt ground, up and round.
        let begins = mix(strikes + 0.25, severs + 0.35, own.x);
        let s = t - begins;
        let lives = 0.9 + 1.2 * own.y;
        old = clamp(s / lives, 0.0, 1.0);
        let place = lands(begins - 0.25 - 0.4 * own.z);
        let a = TAU * who + 0.9 * s;
        let r = deep * (0.08 + 0.42 * own.z) * (1.0 + 0.35 * s);
        let sways = vec2<f32>(sin(s * 2.7 + TAU * own.y), cos(s * 2.1 + TAU * own.z)) * large * 0.10 * s;
        at = vec3<f32>(place.x + cos(a) * r + sways.x, large * (0.03 + (0.85 + 0.9 * own.y) * s), place.y + sin(a) * r + sways.y);
        size = thick * (0.07 + 0.12 * own.z * own.z);
        let twinkles = 0.65 + 0.35 * sin(t * (5.0 + 6.0 * who) + TAU * own.x);
        seen = step(0.0, s) * smoothstep(0.0, 0.10, old) * (1.0 - old) * twinkles * left;
        lit = glows(0.80 - 0.40 * old) * 1.25;
    } else if kind < KIND_DRAWN + 0.5 {
        // Off the ground and up into the tear, wound the tighter the nearer.
        let s = t - 0.15 - 0.95 * own.x;
        let lives = 0.55 + 0.35 * own.y;
        let k = clamp(s / lives, 0.0, 1.0);
        let goes = k * k;
        old = k;
        let a = TAU * who + 2.8 * goes;
        let r = far * (0.15 + 0.75 * own.z) * (1.0 - goes);
        at = vec3<f32>(top.x * goes + cos(a) * r, top.y * (0.02 + 0.98 * pow(k, 2.6)), top.z * goes + sin(a) * r);
        let ahead = vec3<f32>(top.x - at.x, top.y * 1.6 * k, top.z - at.z);
        drawn_out = ahead * (0.015 + 0.10 * goes) ;
        size = large * (0.008 + 0.016 * own.y * own.y);
        seen = step(0.0, s) * smoothstep(0.0, 0.15, k) * (1.0 - smoothstep(0.90, 1.0, k)) * left;
        lit = mix(hue, pale, goes) * (0.6 + 1.6 * goes);
    } else if kind < KIND_ARCS + 0.5 {
        let which = floor(who * ARCS);
        let k = (floor(fract(who * ARCS) * ARC) + vertex.uv.y) / ARC;
        let here = arc(which, k, t);
        let ahead = arc(which, k + 0.03, t) - arc(which, k - 0.03, t);
        let side = normalize(cross(ahead, eye - here) + vec3<f32>(1e-7, 0.0, 0.0));
        at = here + side * corner.x * large * 0.045 * (1.0 - 0.6 * k);
        along = k;
        // Each swells and sinks slowly, at its own time.
        let swells = 0.5 + 0.5 * sin(t * (2.0 + 0.5 * fract(which * 0.37)) + which * 2.4);
        let grown = smoothstep(0.35, 1.0, scourge.now.z);
        seen = grown * scourge.now.w * swells * smoothstep(k, k + 0.3, grown * 1.35) * (1.0 - k) * left;
        lit = mix(hue, pale, 0.65) * 1.5;
        placed = true;
        keeps = false;
    } else if kind < KIND_GLOWS + 0.5 {
        let which = i32(who * GLOWS);
        keeps = false;
        if which == 0 {
            // About the tear.
            at = top;
            size = large * 3.6;
            seen = (0.10 * min(scourge.now.z, 1.0) * left + 0.34 * scourge.goes.x);
            lit = hue;
        } else if which == 1 {
            // Where the beam meets the ground.
            at = end + vec3<f32>(0.0, thick * 0.9, 0.0);
            size = thick * (8.5 + 8.0 * scourge.goes.w);
            seen = scourge.goes.y * smoothstep(0.85, 1.0, scourge.goes.z);
            lit = mix(hue, pale, 0.30);
        } else {
            // Where it was cut off, as the wave runs out.
            at = end + vec3<f32>(0.0, thick * 1.5, 0.0);
            size = large * 3.2;
            seen = scourge.wave.x * exp(-6.0 * max(t - severs, 0.0));
            lit = pale;
        }
        old = f32(which);
    } else {
        // As the wave goes by, up off the ground.
        let a = TAU * own.x;
        let r = far * sqrt(own.y);
        let place = scourge.path[STEPS - 1].xy + vec2<f32>(cos(a), sin(a)) * r;
        // (`Now::front`, and `draw`.)
        let s = select(-1.0, t - severs - 0.85 * r / (far * 1.08), t > severs) - 0.10 * who;
        let lives = 0.55 + 0.70 * own.z;
        old = clamp(s / lives, 0.0, 1.0);
        at = vec3<f32>(place.x, large * (0.02 + (0.35 + 1.0 * who) * (1.0 - exp(-1.8 * max(s, 0.0)))), place.y);
        size = large * (0.008 + 0.016 * who * who);
        drawn_out = vec3<f32>(0.0, large * (0.015 + 0.10 * who * exp(-2.5 * max(s, 0.0))), 0.0);
        let twinkles = 0.55 + 0.45 * sin(t * (6.0 + 5.0 * own.z) + TAU * who);
        seen = step(0.0, s) * smoothstep(0.0, 0.12, old) * pow(1.0 - old, 1.3) * twinkles * left * step(0.001, inside_area(place));
        lit = mix(pale, vec3<f32>(1.2), 0.45) * 1.7;
    }

    if !placed {
        let long = length(drawn_out);
        let to_eye = normalize(eye - at);
        if long > 1e-6 {
            let way = drawn_out / long;
            let side = normalize(cross(way, to_eye) + vec3<f32>(1e-7, 0.0, 0.0));
            at += side * corner.x * size + way * corner.y * (size + long);
        } else {
            let round = squares(to_eye);
            at += (round[0] * corner.x + round[1] * corner.y) * size;
        }
    }
    if keeps {
        // Low down none of it goes past the area's outline.
        let clear = smoothstep(scourge.keeps.z, scourge.keeps.z * 1.3 + 1e-4, at.y);
        seen *= max(smoothstep(0.0, 0.0025, inside_area(at.xz)), clear);
    }
    out.position = position_world_to_clip(scourge.foot.xyz + at);
    if seen <= 0.002 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.uv = corner;
    out.at = vec4<f32>(at, kind);
    out.lit = vec4<f32>(lit, seen);
    out.own = vec4<f32>(old, own.y, who, along);
    return out;
}

@fragment
fn fragment(in: Mote) -> @location(0) vec4<f32> {
    let kind = in.at.w;
    let seen = in.lit.w;
    let t = scourge.now.x;
    let hue = scourge.hue.rgb;
    let pale = scourge.pale.rgb;
    let far = length(in.uv);
    if kind < KIND_BEAM + 0.5 {
        let k = in.own.w;
        // Out from its middle, in halves of how thick it is; it ripples, faster than it can be followed down.
        let ripples = (noise(vec3<f32>(k * 1.3 - t * 2.6, 0.2, t * 0.4)) - 0.5) * 0.55;
        let x = in.uv.x * AURA + ripples * smoothstep(0.05, 0.4, k);
        let swells = 0.72 + 0.28 * smoothstep(0.0, 0.22, k) + 0.30 * (noise(vec3<f32>(k * 2.1 - t * 3.1, 0.7, 0.3)) - 0.5);
        let off = abs(x) / (swells * (1.0 + 0.55 * scourge.goes.w));
        let threads = pow(1.0 - abs(2.0 * noise(vec3<f32>(x * 0.21, k * 0.55 - t * 1.9, 0.1)) - 1.0), 3.0);
        let veils = noise(vec3<f32>(x * 0.13 + 0.5, k * 0.9 - t * 1.4, t * 0.2));
        let core = exp(-pow(off / 0.46, 4.0));
        let body = exp(-pow(off / 1.10, 2.0));
        let aura = exp(-off / 1.55);
        var light = vec3<f32>(3.0, 2.75, 3.2) * core;
        light += mix(hue, pale, 0.18) * body * (0.9 + 1.5 * threads);
        light += hue * aura * (0.30 + 0.85 * veils);
        light *= 1.0 - smoothstep(0.75, 1.0, abs(in.uv.x));
        return vec4<f32>(light * seen, 0.55 * core * seen);
    }
    if kind < KIND_COILS + 0.5 || (kind > KIND_ARCS - 0.5 && kind < KIND_ARCS + 0.5) {
        let off = abs(in.uv.x);
        let core = exp(-off * off * 26.0);
        let light = mix(in.lit.rgb, vec3<f32>(2.2, 2.1, 2.4), core * 0.7) * core + in.lit.rgb * exp(-off * 4.0) * 0.45 * (1.0 - off);
        return vec4<f32>(light * seen, 0.0);
    }
    if kind > KIND_FLAMES - 0.5 && kind < KIND_FLAMES + 0.5 {
        let old = in.own.x;
        let own = in.own.y * 7.0 + in.own.z * 13.0;
        let y = in.own.w;
        let q = vec2<f32>(in.uv.x * 0.32, y * 0.62 - old * 1.15);
        let n = noise(vec3<f32>(q, own)) * 0.62 + noise(vec3<f32>(q * 2.3 + 0.37, own + 0.5)) * 0.38;
        // A tongue: wide at its foot, licked thin at its end.
        let bends = (noise(vec3<f32>(y * 0.45 - old * 0.8, own, 0.6)) - 0.5) * 1.1 * y;
        let wide = 0.62 * pow(1.0 - y, 0.55) * (0.55 + 0.75 * smoothstep(0.0, 0.16, y));
        let body = 1.0 - abs(in.uv.x - bends) / max(wide, 1e-3);
        let eaten = mix(0.10, 0.72, old) + 0.30 * y;
        let heat = body * 0.85 + (n - 0.5) * 1.5 - eaten + 0.42;
        let there = smoothstep(0.02, 0.22, heat) * smoothstep(0.0, 0.05, y);
        if there <= 0.002 {
            discard;
        }
        let light = glows(clamp(heat * 0.98 - 0.22 * y - 0.30 * old, 0.0, 1.0));
        // What has burnt out of it is smoke, and hides a little of what is behind it.
        return vec4<f32>(light * there * seen * 0.80, there * seen * (0.18 + 0.30 * old));
    }
    if far >= 1.0 {
        discard;
    }
    if kind > KIND_GLOWS - 0.5 && kind < KIND_GLOWS + 0.5 {
        let fades = 1.0 - smoothstep(0.55, 1.0, far);
        let low = smoothstep(0.0, scourge.size.x * 0.10, in.at.y);
        if in.own.x < 0.5 {
            return vec4<f32>(in.lit.rgb * exp(-far * 3.8) * fades * low * seen, 0.0);
        }
        let way = in.uv / max(far, 1e-4);
        let rays = noise(vec3<f32>(way * 0.75, t * 0.55)) * noise(vec3<f32>(way * 1.6, 0.4 - t * 0.4)) * 3.2;
        let shape = exp(-far * far * 26.0) * 1.1 + exp(-far * 4.2) * (0.22 + 0.50 * rays);
        return vec4<f32>(in.lit.rgb * shape * fades * mix(low, 1.0, 0.35) * seen, 0.0);
    }
    let core = exp(-far * far * 7.0);
    let light = mix(in.lit.rgb, vec3<f32>(2.0, 1.9, 2.1), 0.35 * core) * (1.0 - smoothstep(0.15, 1.0, far));
    return vec4<f32>(light * seen, 0.0);
}
