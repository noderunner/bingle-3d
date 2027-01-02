// All that flies and glows as an area is struck (`strike.rs`): the glow of the ground and the knot of heat over it that
// the beam comes out of; the light about the beam and the strands wound round it; what crawls out over the ground, and
// the ring that runs out, as it lands; the specks drawn up before, and the sparks, the gobs of molten rock and the embers
// it throws up after. One mesh of quads, each placed here from numbers of its own and the clock.
//
// A quad's position is three numbers of its own (0 to 1); its first texture coordinates which corner this is (0 or 1 each
// way); its second what kind it is of (`KIND_...`) and a fourth number, its own or which of its kind it is. Lengths are
// against the room there is where the beam lands, and its own matrix says where that is and how large.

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

const TAU: f32 = 6.28318530718;
const KIND_GLOWS: f32 = 0.0;
const KIND_AURA: f32 = 1.0;
const KIND_STRANDS: f32 = 2.0;
const KIND_CRAWLS: f32 = 3.0;
const KIND_RING: f32 = 4.0;
const KIND_DRAWN: f32 = 5.0;
const KIND_SPARKS: f32 = 6.0;
const KIND_GOBS: f32 = 7.0;
const KIND_EMBERS: f32 = 8.0;
// How many of each there are that are counted, and of how many pieces a line is (`motes` in `strike.rs`).
const GLOWS: f32 = 3.0;
const STRANDS: f32 = 5.0;
const STRAND: f32 = 48.0;
const CRAWLS: f32 = 9.0;
const CRAWL: f32 = 16.0;
// How fast what is thrown up is drawn down again.
const FALLS: f32 = 7.0;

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

// Two ways square to a third.
fn squares(way: vec3<f32>) -> mat2x3<f32> {
    let aside = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(way.y) > 0.9);
    let side = normalize(cross(aside, way));
    return mat2x3<f32>(side, cross(way, side));
}

// A place on one of the strands wound about the beam, `k` of the way up it.
fn strand(which: f32, k: f32, t: f32) -> vec3<f32> {
    let y = mix(max(blow.beam.x, 0.0), blow.beam.y, k);
    let way = select(-1.0, 1.0, fract(which * 0.5) < 0.25);
    let a = TAU * (which / STRANDS + blow.own.x) + way * (y * 1.9 + t * 9.0);
    let kinks = noise(vec3<f32>(y * 0.55 + t * 1.7, which * 0.37, t * 0.9)) - 0.5;
    let wide = blow.beam.z * (1.30 + 0.9 * kinks + 0.25 * sin(y * 3.0 + which));
    return vec3<f32>(cos(a + kinks * 1.4) * wide, y, sin(a + kinks * 1.4) * wide);
}

// A place on one of those that crawl out over the ground, `k` of the way out.
fn crawl(which: f32, k: f32, t: f32) -> vec3<f32> {
    let s = vec3<f32>(k * 0.7, which * 0.29 + blow.own.x, t * 0.55);
    let bends = (noise(s) - 0.5) * 1.9 + (noise(s * 2.9 + 0.4) - 0.5) * 0.8;
    let a = TAU * (which + 0.4 * fract(which * 0.618)) / CRAWLS + bends * k;
    let r = 0.16 + 0.80 * k * (0.72 + 0.28 * fract(which * 0.377));
    let hops = 0.05 + 0.20 * k * (1.0 - k) * noise(s + 0.7);
    return vec3<f32>(cos(a) * r, hops, sin(a) * r);
}

// The light of something so hot (0 black, 1 white hot).
fn glows(heat: f32) -> vec3<f32> {
    var c = vec3<f32>(0.10, 0.007, 0.002) * smoothstep(0.0, 0.22, heat);
    c = mix(c, vec3<f32>(0.80, 0.070, 0.005), smoothstep(0.18, 0.45, heat));
    c = mix(c, vec3<f32>(1.80, 0.42, 0.030), smoothstep(0.42, 0.72, heat));
    return mix(c, vec3<f32>(2.60, 1.30, 0.28), smoothstep(0.70, 1.0, heat));
}

@vertex
fn vertex(vertex_in: Vertex) -> Mote {
    var out: Mote;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let m = mesh_functions::get_world_from_local(vertex_in.instance_index);
    let turned = mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz);
    let eye = transpose(turned) * (view.world_position - m[3].xyz) / max(dot(m[0].xyz, m[0].xyz), 1e-12);
    let own = vertex.position;
    let kind = vertex.uv_b.x;
    let who = vertex.uv_b.y;
    let corner = vertex.uv * 2.0 - 1.0;
    let t = blow.now.x;
    let since = blow.now.y;
    let left = blow.now.z;
    let gathers = blow.now.w;
    let tip = blow.beam.x;
    let tail = blow.beam.y;
    let thick = blow.beam.z;
    let high = blow.beam.w;
    let falls = blow.own.y;
    let lands = blow.own.z;
    let spent = blow.own.w;
    // How much of the beam there is to have light about it.
    let pours = smoothstep(falls - 0.05, falls + 0.15, t) * (1.0 - smoothstep(spent - 0.25, spent, t));

    // Where its middle is, the way it is drawn out and how far, how large it is; or, of a piece of a line, both ends.
    var at = vec3<f32>(0.0);
    var drawn_out = vec3<f32>(0.0);
    var size = 0.0;
    var seen = 0.0;
    var lit = vec3<f32>(0.0);
    var old = 0.0;
    var along = 0.0;
    var placed = false;

    if kind < KIND_GLOWS + 0.5 {
        let which = i32(who * GLOWS);
        old = f32(which);
        if which == 0 {
            // The ground, before.
            at = vec3<f32>(corner.x * 0.98, 0.012, corner.y * 0.98);
            seen = gathers;
            lit = vec3<f32>(1.0);
            placed = true;
        } else if which == 1 {
            // The knot the beam comes out of, which is drawn out after it.
            at = vec3<f32>(0.0, high, 0.0);
            size = 1.25;
            seen = gathers;
            lit = vec3<f32>(1.7, 0.42, 0.04);
        } else {
            // Where it lands.
            at = vec3<f32>(0.0, 0.35, 0.0);
            size = 2.9;
            seen = smoothstep(0.0, 0.22, since) * exp(-2.1 * max(since - 0.15, 0.0)) * left;
            lit = vec3<f32>(1.1, 0.24, 0.02);
        }
    } else if kind < KIND_AURA + 0.5 {
        let low = max(tip, 0.0);
        let y = mix(low, tail, vertex.uv.y);
        let middle = vec3<f32>(0.0, y, 0.0);
        let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), eye - middle) + vec3<f32>(1e-6, 0.0, 0.0));
        at = middle + side * corner.x * thick * 4.4;
        along = vertex.uv.y;
        seen = pours;
        lit = vec3<f32>(0.75, 0.13, 0.010);
        placed = true;
    } else if kind < KIND_STRANDS + 0.5 {
        let which = floor(who * STRANDS);
        let k = (floor(fract(who * STRANDS) * STRAND) + vertex.uv.y) / STRAND;
        let here = strand(which, k, t);
        let ahead = strand(which, k + 0.012, t) - strand(which, k - 0.012, t);
        let side = normalize(cross(ahead, eye - here) + vec3<f32>(1e-7, 0.0, 0.0));
        let swells = 0.45 + 0.55 * sin(t * 7.0 + which * 2.4);
        at = here + side * corner.x * 0.052;
        along = k;
        seen = pours * max(swells, 0.12) * smoothstep(0.0, 0.05, k) * (1.0 - smoothstep(0.80, 1.0, k));
        lit = vec3<f32>(2.2, 0.95, 0.20);
        placed = true;
    } else if kind < KIND_CRAWLS + 0.5 {
        let which = floor(who * CRAWLS);
        let k = (floor(fract(who * CRAWLS) * CRAWL) + vertex.uv.y) / CRAWL;
        let here = crawl(which, k, t);
        let ahead = crawl(which, k + 0.03, t) - crawl(which, k - 0.03, t);
        let side = normalize(cross(ahead, eye - here) + vec3<f32>(1e-7, 0.0, 0.0));
        let goes = 0.35 + 0.55 * fract(which * 0.618);
        at = here + side * corner.x * 0.060 * (1.0 - 0.55 * k);
        along = k;
        seen = smoothstep(k - 0.15, k + 0.15, since * 4.5) * step(1e-4, since) * (1.0 - smoothstep(goes, goes + 0.45, since));
        lit = vec3<f32>(2.0, 0.75, 0.12);
        placed = true;
    } else if kind < KIND_RING + 0.5 {
        at = vec3<f32>(corner.x, 0.016, corner.y);
        seen = step(1e-4, since) * (1.0 - smoothstep(0.25, 0.85, since));
        lit = vec3<f32>(1.7, 0.42, 0.04);
        placed = true;
    } else if kind < KIND_DRAWN + 0.5 {
        // Off the ground and up into the knot, wound the tighter the nearer.
        let s = t - 0.05 - (falls - 0.42) * own.x;
        let lives = 0.48 + 0.24 * own.y;
        let k = clamp(s / lives, 0.0, 1.0);
        let goes = k * k;
        old = k;
        let a = TAU * who + 3.4 * goes;
        let r = (0.18 + 0.74 * own.z) * (1.0 - goes) + 0.05;
        at = vec3<f32>(cos(a) * r, high * (0.01 + 0.99 * pow(k, 2.2)), sin(a) * r);
        drawn_out = vec3<f32>(-at.x, high * 1.5 * k, -at.z) * (0.012 + 0.075 * goes);
        size = 0.016 + 0.026 * own.y * own.y;
        seen = step(0.0, s) * smoothstep(0.0, 0.15, k) * (1.0 - smoothstep(0.88, 1.0, k)) * smoothstep(0.0, 0.25, gathers);
        lit = glows(0.55 + 0.45 * goes);
    } else if kind < KIND_SPARKS + 0.5 {
        // Thrown up where it lands, for as long as it pours, and down again.
        let thrown = lands + 0.42 * own.x * own.x;
        let s = t - thrown;
        let lives = 0.45 + 0.75 * own.y;
        old = clamp(s / lives, 0.0, 1.0);
        let a = TAU * who;
        let up = 0.50 + 0.50 * own.z;
        let speed = 2.1 + 3.9 * own.y * (0.35 + 0.65 * own.z);
        let aside = (1.0 - 0.80 * up) * 1.35;
        let way = vec3<f32>(cos(a) * aside, up, sin(a) * aside);
        at = vec3<f32>(0.0, 0.10, 0.0) + way * speed * s - vec3<f32>(0.0, 0.5 * FALLS * s * s, 0.0);
        let moves = way * speed - vec3<f32>(0.0, FALLS * s, 0.0);
        drawn_out = moves * 0.030;
        size = 0.014 + 0.026 * own.x * own.x;
        seen = step(0.0, s) * step(s, lives) * smoothstep(0.0, 0.06, s) * (1.0 - old * old) * smoothstep(-0.02, 0.02, at.y);
        lit = glows(1.02 - 0.68 * old) * 1.15;
    } else if kind < KIND_GOBS + 0.5 {
        // Gobs of what it was, in an arc, cooling as they fly.
        let s = t - lands - 0.16 * own.x;
        let speed = 2.0 + 1.9 * own.y;
        let lives = 2.0 * speed / FALLS;
        old = clamp(s / lives, 0.0, 1.0);
        let a = TAU * who;
        let out_ = (0.22 + 0.62 * own.z) / lives;
        at = vec3<f32>(cos(a) * out_ * s, 0.04 + speed * s - 0.5 * FALLS * s * s, sin(a) * out_ * s);
        let moves = vec3<f32>(cos(a) * out_, speed - FALLS * s, sin(a) * out_);
        drawn_out = moves * 0.018;
        size = 0.022 + 0.040 * own.x * own.x;
        seen = step(0.0, s) * step(s, lives) * smoothstep(0.0, 0.08, s) * (1.0 - smoothstep(0.88, 1.0, old));
        lit = glows(1.0 - 0.62 * old);
    } else {
        // Up out of it after, and swaying.
        let s = since - 0.20 - 1.0 * own.x;
        let lives = 0.9 + 0.9 * own.y;
        old = clamp(s / lives, 0.0, 1.0);
        let a = TAU * who + 0.8 * s;
        let r = (0.10 + 0.70 * own.z) * (1.0 - 0.25 * old);
        let sways = vec2<f32>(sin(s * 2.9 + TAU * own.y), cos(s * 2.3 + TAU * own.z)) * 0.12 * s;
        at = vec3<f32>(cos(a) * r + sways.x, 0.05 + (0.75 + 1.1 * own.y) * s, sin(a) * r + sways.y);
        size = 0.012 + 0.020 * own.z * own.z;
        let twinkles = 0.68 + 0.32 * sin(t * (4.0 + 4.0 * who) + TAU * own.x);
        seen = step(0.0, s) * smoothstep(0.0, 0.12, old) * (1.0 - old) * twinkles * left;
        lit = glows(0.82 - 0.40 * old) * 1.2;
    }

    if !placed {
        let long = length(drawn_out);
        let to_eye = normalize(eye - at);
        if long > 1e-5 {
            let way = drawn_out / long;
            let side = normalize(cross(way, to_eye) + vec3<f32>(1e-7, 0.0, 0.0));
            at += side * corner.x * size + way * corner.y * (size + long);
        } else {
            let round = squares(to_eye);
            at += (round[0] * corner.x + round[1] * corner.y) * size;
        }
    }
    // Low down what flies keeps to its room.
    if kind > KIND_DRAWN + 0.5 {
        seen *= max(1.0 - smoothstep(0.90, 1.05, length(at.xz)), smoothstep(0.7, 1.2, at.y));
    }
    let world = mesh_functions::mesh_position_local_to_world(m, vec4<f32>(at, 1.0)).xyz;
    out.position = position_world_to_clip(world);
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
    let t = blow.now.x;
    let far = length(in.uv);
    if kind < KIND_GLOWS + 0.5 {
        if far >= 1.0 {
            discard;
        }
        let fades = 1.0 - smoothstep(0.55, 1.0, far);
        if in.own.x < 0.5 {
            // The ground reddens from its middle, and cracks.
            let p = in.uv * 0.55;
            let n = noise(vec3<f32>(p, blow.own.x));
            let fine = noise(vec3<f32>(p * 2.3 + 0.4, blow.own.x + 0.3));
            let cracks = pow(1.0 - abs(2.0 * mix(n, fine, 0.35) - 1.0), 9.0);
            let reaches = smoothstep(0.0, 0.5, seen * 1.35 - far);
            let heat = reaches * (0.20 + 0.66 * cracks + 0.26 * (1.0 - far)) * (0.55 + 0.45 * seen);
            let light = glows(heat) * reaches;
            return vec4<f32>(light * seen, 0.62 * reaches * seen) * fades;
        }
        if in.own.x < 1.5 {
            // It winds in on itself.
            let a = atan2(in.uv.y, in.uv.x);
            let winds = vec2<f32>(cos(a + 2.6 * far + t * 5.0), sin(a + 2.6 * far + t * 5.0)) * far;
            let rags = noise(vec3<f32>(winds * 0.42, t * 0.5)) * 0.6 + noise(vec3<f32>(winds * 0.95 + 0.3, t * 0.8)) * 0.4;
            let core = exp(-far * far * 30.0);
            let body = exp(-far * 5.2) * smoothstep(0.28, 0.72, rags) * 2.1;
            let light = vec3<f32>(2.8, 1.6, 0.45) * core + in.lit.rgb * (body + 0.22 * exp(-far * 3.4));
            return vec4<f32>(light * fades * seen, 0.45 * core * seen);
        }
        let low = smoothstep(-0.02, 0.25, in.at.y);
        return vec4<f32>(in.lit.rgb * exp(-far * 3.6) * fades * low * seen * 0.85, 0.0);
    }
    if kind < KIND_AURA + 0.5 {
        let off = abs(in.uv.x);
        let k = in.own.w;
        let veils = noise(vec3<f32>(in.uv.x * 0.30, in.at.y * 0.16 + t * 1.3, 0.3));
        let ends = smoothstep(0.0, 0.06, k) * (1.0 - smoothstep(0.72, 1.0, k));
        let light = in.lit.rgb * exp(-off * 4.2) * (1.0 - off) * (0.45 + 0.9 * veils) * ends;
        return vec4<f32>(light * seen, 0.0);
    }
    if kind < KIND_CRAWLS + 0.5 {
        let off = abs(in.uv.x);
        let core = exp(-off * off * 22.0);
        let light = mix(in.lit.rgb, vec3<f32>(3.0, 2.3, 1.2), core * 0.6) * core + in.lit.rgb * vec3<f32>(1.0, 0.55, 0.3) * exp(-off * 3.6) * 0.5 * (1.0 - off);
        return vec4<f32>(light * seen, 0.0);
    }
    if kind < KIND_RING + 0.5 {
        let since = blow.now.y;
        let front = 0.97 * (1.0 - exp(-5.5 * since));
        let rags = noise(vec3<f32>(in.uv * 0.75, since * 0.6)) - 0.5;
        let off = (far - front + rags * 0.10) / (0.045 + 0.10 * since);
        let line = exp(-off * off);
        // What it leaves behind it dies down.
        let behind = exp(min(off, 0.0) * 0.9) * step(off, 0.0) * 0.30;
        let light = in.lit.rgb * (line + behind) * (1.0 - smoothstep(0.90, 1.0, far));
        return vec4<f32>(light * seen, 0.0);
    }
    if far >= 1.0 {
        discard;
    }
    if kind > KIND_GOBS - 0.5 && kind < KIND_GOBS + 0.5 {
        // Round, and hides what is behind it: hot where it is turned to whoever looks, a crust about that.
        let up = sqrt(1.0 - far * far);
        let n = noise(vec3<f32>(in.uv * 0.28 + in.own.z, in.own.y));
        let heat = 1.06 - 0.66 * in.own.x - 0.55 * (1.0 - up) + 0.70 * (n - 0.5);
        let edge = 1.0 - smoothstep(0.80, 1.0, far);
        return vec4<f32>(glows(heat) * edge * seen, edge * seen);
    }
    let core = exp(-far * far * 7.0);
    let light = mix(in.lit.rgb, vec3<f32>(2.6, 1.7, 0.6), 0.30 * core) * (1.0 - smoothstep(0.15, 1.0, far));
    return vec4<f32>(light * seen, 0.0);
}
