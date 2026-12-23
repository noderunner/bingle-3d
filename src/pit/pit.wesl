// An area of a picture that has burnt away (`pit.rs`): a pit eaten through the board, seen into
// from wherever the camera is. The sheet is flat; the pit is not there to be drawn, so each point
// of the sheet follows its own line of sight down through it (`trace`), by the picture of how far
// each point of the area lies from its outline (`field`, as the ice's), until it meets a wall or
// comes out at the bottom. The walls are broken rock, cracked with fire, molten where they end;
// below them there is nothing: a slow cloud of embers turning in the dark, and stars far under
// it. Pieces of the crust hang in the pit at three depths, lit along their edges, and sparks
// rise past them. Round its mouth the ground is charred, cracks of fire running out into it.
//
// It opens from the area's middle: `now.x` goes from 0, whole, to 1, open to its rim; ahead of
// the edge the ground blackens and cracks. `now.y` is its heat: 1 as it opens, less once open.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_view_bindings as view_bindings,
};

// How deep any point of the area lies from its outline at most, how deep the pit is, how far in
// from the outline it leaves the picture's ink alone, and how wide its charred rim is (metres).
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> size: vec4<f32>;
// How far it has opened, its heat, and where its own noise begins.
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<uniform> now: vec4<f32>;
// From the area's own (x, z) to the field's texture coordinates: a scale and an offset.
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<uniform> place: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var field_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var field_sampler: sampler;

// The rock (linear): its crust, the char round the mouth, and how rough it is.
const ROCK: vec3<f32> = vec3<f32>(0.085, 0.060, 0.050);
const CHAR: vec3<f32> = vec3<f32>(0.018, 0.013, 0.012);
const ROUGH: f32 = 0.92;
// The dark under everything, and the cloud's two colors in it.
const VOID: vec3<f32> = vec3<f32>(0.0025, 0.0015, 0.0050);
const CLOUD_WARM: vec3<f32> = vec3<f32>(0.62, 0.085, 0.012);
const CLOUD_COLD: vec3<f32> = vec3<f32>(0.060, 0.018, 0.120);
// How many features to a metre: the mouth's raggedness, the walls' ledges and cracks, the
// crust hanging in it, and the sparks.
const RAGGED: f32 = 95.0;
const CRACKS: f32 = 130.0;
const CHUNKS: f32 = 42.0;
const SPARKS: f32 = 85.0;
const STEPS: i32 = 26;
const TAU: f32 = 6.28318530718;

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21));
    let r = q + dot(q, q + 45.32);
    return fract(r.x * r.y);
}

fn hash2(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(hash(p), hash(p + vec2<f32>(17.1, 31.7)));
}

// Smooth value noise, 0 to 1.
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let d = hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    var sum = 0.0;
    var amp = 0.5;
    var q = p;
    for (var i = 0; i < 4; i++) {
        sum += amp * noise(q);
        q = q * 2.03 + vec2<f32>(5.2, 1.3);
        amp *= 0.5;
    }
    return sum / 0.9375;
}

// How far a point is from the nearest edge between two cells of a Voronoi pattern, in cells.
fn cracks(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    var nearest = vec2<f32>(0.0);
    var best = 8.0;
    var second = 8.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let g = vec2<f32>(f32(x), f32(y));
            let d = length(g + hash2(i + g) - f);
            if d < best {
                second = best;
                best = d;
            } else {
                second = min(second, d);
            }
        }
    }
    return second - best;
}

// What burns at a heat from 0 (dead) to 1 (white hot), linear and over 1 where it blooms.
fn fire(heat: f32) -> vec3<f32> {
    let h = clamp(heat, 0.0, 1.2);
    return vec3<f32>(3.4, 0.0, 0.0) * smoothstep(0.02, 0.55, h)
        + vec3<f32>(0.0, 1.15, 0.0) * pow(smoothstep(0.22, 0.95, h), 1.6)
        + vec3<f32>(0.0, 0.0, 0.42) * pow(smoothstep(0.62, 1.1, h), 2.0);
}

// How far in from the area's outline a point of it lies, in metres.
fn inside(p: vec2<f32>) -> f32 {
    return textureSampleLevel(field_texture, field_sampler, p * place.xy + place.zw, 0.0).r * size.x;
}

// How far inside the pit's mouth a point is, metres: below nothing on the ground still there.
fn mouth(p: vec2<f32>) -> f32 {
    let rim = size.z + size.w;
    let ragged = (fbm((p + now.zw) * RAGGED) - 0.5) * size.w * 1.7;
    // Open, its edge lies a rim's width in from the outline; before, further in still, past the
    // area's middle at first.
    let edge = mix(size.x + 2.0 * size.w, rim, now.x);
    return inside(p) - edge + ragged;
}

// The same `down` metres below the ground, where ledges stand out of the wall and it draws in a
// little.
fn wall(p: vec2<f32>, down: f32) -> f32 {
    let share = down / size.y;
    let ledge = (noise(vec2<f32>(share * 9.0, dot(p + now.zw, vec2<f32>(37.0, 53.0)))) - 0.45) * size.w * 1.1;
    return mouth(p) + ledge * smoothstep(0.0, 0.12, share) - share * size.w * 0.6;
}

struct Seen {
    // Where the line of sight ended (the area's x and z), how far down, and whether at a wall.
    at: vec2<f32>,
    down: f32,
    wall: bool,
}

// Follows a line of sight from a point of the sheet, `run` metres across for each one down.
fn trace(start: vec2<f32>, run: vec2<f32>) -> Seen {
    let pace = length(run) + 0.02;
    var down = 0.0;
    for (var i = 0; i < STEPS; i++) {
        let p = start + run * down;
        let clear = wall(p, down);
        if clear < 0.00025 {
            return Seen(p, down, true);
        }
        down += clamp(clear * 0.75 / pace, size.y * 0.004, size.y * 0.12);
        if down >= size.y {
            break;
        }
    }
    return Seen(start + run * size.y, size.y, down < size.y);
}

// A piece of the crust in its cell: how far inside its outline a point is, in cells (below
// nothing outside it, and where the cell has none), and how it is lit from there.
fn chunk(q: vec2<f32>, layer: f32, t: f32) -> vec2<f32> {
    let i = floor(q);
    var best = vec2<f32>(-1.0, 0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let cell = i + vec2<f32>(f32(x), f32(y));
            let own = hash2(cell + layer * 7.7);
            if own.x > 0.52 {
                continue;
            }
            let sway = vec2<f32>(sin(t * 0.21 + own.y * TAU), cos(t * 0.17 + own.x * 11.0)) * 0.10;
            let turn = t * (own.y - 0.5) * 0.22 + own.y * TAU;
            let r = q - cell - 0.5 - (hash2(cell + 3.1) - 0.5) * 0.5 - sway;
            let s = vec2<f32>(r.x * cos(turn) - r.y * sin(turn), r.x * sin(turn) + r.y * cos(turn));
            let big = 0.16 + 0.24 * hash(cell + 9.4);
            var d = big;
            for (var k = 0; k < 6; k++) {
                let a = (f32(k) + 0.7 * hash(cell + f32(k) * 1.7)) * TAU / 6.0;
                let side = big * (0.62 + 0.38 * hash(cell + f32(k) * 2.9 + 5.0));
                d = min(d, side - dot(s, vec2<f32>(cos(a), sin(a))));
            }
            if d > best.x {
                best = vec2<f32>(d, hash(cell + 21.0));
            }
        }
    }
    return best;
}

// Sparks in one layer of them: small, soft, each fading in and out as its layer rises.
fn sparks(p: vec2<f32>, layer: f32, t: f32) -> f32 {
    let q = p * SPARKS + vec2<f32>(sin(t * 0.7 + layer * 2.0), cos(t * 0.6 + layer)) * 0.35;
    let cell = floor(q + layer * 13.0);
    let f = fract(q + layer * 13.0);
    let own = hash(cell + layer * 3.3);
    let at = hash2(cell + layer) * 0.7 + 0.15;
    let big = 0.045 + 0.05 * own;
    return (1.0 - smoothstep(big * 0.35, big, length(f - at))) * step(0.62, own);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let t = view_bindings::globals.time;
    let opened = now.x;
    let heat = now.y;

    // The point and its line of sight in the area's own space, wherever the board lies.
    let m = mesh_functions::get_world_from_local(in.instance_index);
    let turned = transpose(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz));
    let scale = dot(m[0].xyz, m[0].xyz);
    let here = (turned * (in.world_position.xyz - m[3].xyz) / scale).xz;
    let sight = turned * (in.world_position.xyz - view_bindings::view.world_position);
    let run = sight.xz / max(-sight.y, length(sight) * 0.12);

    let open = mouth(here);
    let into = smoothstep(-0.0002, 0.0002, open);

    // The ground round the mouth: blackened out to the ink, cracks of fire running into it, and
    // the edge itself alight. While the pit opens, the black goes ahead of its edge.
    let ink = smoothstep(size.z, size.z + 0.0006, inside(here));
    let ahead = size.w * mix(3.2, 1.6, smoothstep(0.7, 1.0, opened));
    let burnt = smoothstep(-ahead, -ahead * 0.35, open) * smoothstep(0.0, 0.03, opened);
    let split = cracks((here + now.zw) * CRACKS + fbm((here + now.zw) * 60.0) * 1.2);
    let line = 1.0 - smoothstep(0.02, 0.13, split);
    let near = smoothstep(-ahead, 0.0, open);
    let pulse = 0.82 + 0.18 * sin(t * 0.9 + noise((here + now.zw) * 40.0) * TAU);
    var glow = fire(line * near * (0.35 + 0.55 * heat) * pulse) * 0.8;
    glow += fire((1.0 - smoothstep(0.0, 0.0011, -open)) * (0.45 + 0.6 * heat) * pulse) * 0.9;

    var rock = CHAR * (0.7 + 0.7 * noise((here + now.zw) * 700.0));
    var lit = 1.0;
    var beyond = vec3<f32>(0.0);
    if into > 0.0 {
        let seen = trace(here, run);
        let share = clamp(seen.down / size.y, 0.0, 1.0);
        var inner = vec3<f32>(0.0);
        if seen.wall {
            // Rock in layers, cracked, the cracks hotter the deeper, molten at the bottom.
            let across = dot(seen.at + now.zw, vec2<f32>(0.77, 0.64)) + dot(seen.at, vec2<f32>(-0.52, 0.85)) * 0.6;
            let on = vec2<f32>(across * 105.0, seen.down * 95.0);
            let layers = noise(vec2<f32>(seen.down * 420.0 + fbm(on * 0.4) * 5.0, across * 9.0));
            rock = ROCK * (0.45 + 0.9 * layers) * (0.7 + 0.6 * noise(on * 6.0));
            lit = mix(0.85, 0.04, smoothstep(0.0, 0.55, share));
            let vein = 1.0 - smoothstep(0.02, 0.16, cracks(on + fbm(on * 0.7) * 0.9));
            let deep = smoothstep(0.05, 0.75, share);
            let melt = smoothstep(0.55, 1.0, share + (fbm(on * 0.8 + vec2<f32>(0.0, t * 0.10)) - 0.5) * 0.45);
            inner = fire((vein * (0.18 + 0.62 * deep) + melt * 0.72) * (0.72 + 0.28 * heat) * pulse) * 0.75;
            // What the molten foot of the wall throws up it.
            inner += vec3<f32>(0.34, 0.055, 0.010) * deep * deep * (0.5 + 0.5 * layers) * (0.5 + 0.5 * heat);
        } else {
            // Nothing: a cloud of embers turning far down, and stars further still.
            lit = 0.0;
            let q = seen.at + run * size.y * 0.5;
            let r = length(q) / size.x;
            let turn = 1.9 / (0.35 + r) + t * 0.035;
            let spun = vec2<f32>(q.x * cos(turn) - q.y * sin(turn), q.x * sin(turn) + q.y * cos(turn));
            let cloud = fbm(spun * 52.0 + now.zw * 9.0);
            let wisp = fbm(spun * 110.0 - now.zw * 5.0 + cloud * 1.6);
            let arms = smoothstep(0.42, 0.85, cloud) * (0.35 + 0.65 * wisp);
            let warm = smoothstep(1.3, 0.1, r);
            inner = VOID + CLOUD_COLD * smoothstep(0.35, 0.9, wisp) * 0.55
                + mix(CLOUD_COLD, CLOUD_WARM, warm) * arms * (0.75 + 0.5 * heat);
            let s = (here + run * size.y * 4.0 + now.zw) * 170.0;
            let star = hash(floor(s) + 2.0);
            let away = length(fract(s) - 0.2 - 0.6 * hash2(floor(s)));
            inner += vec3<f32>(0.85, 0.9, 1.0) * (1.0 - smoothstep(0.03, 0.13, away)) * step(0.86, star)
                * (0.5 + 0.35 * sin(t * (0.4 + star) + star * 90.0)) * (1.0 - arms);
        }

        // The crust still hanging in it, the nearest over the rest.
        for (var k = 2; k >= 0; k--) {
            let layer = f32(k);
            let down = size.y * (0.20 + 0.25 * layer);
            if down > seen.down {
                continue;
            }
            let p = here + run * down;
            let cell = CHUNKS * (1.0 + 0.35 * layer);
            let c = chunk((p + now.zw * (1.0 + layer)) * cell, layer, t);
            // None where the wall is, nor before the pit has room for it.
            let room = smoothstep(0.10, 0.30, wall(p, down) * cell);
            let edge = c.x * room - 0.10 * (1.0 - room);
            let solid = smoothstep(0.0, 0.018, edge);
            if solid <= 0.0 {
                continue;
            }
            let grain = noise((p + now.zw) * 520.0);
            rock = mix(rock, ROCK * (0.55 + 0.7 * c.y) * (0.6 + 0.8 * grain), solid);
            lit = mix(lit, mix(0.9, 0.30, layer * 0.5), solid);
            let hot = 1.0 - smoothstep(0.0, 0.055, edge);
            let crack = 1.0 - smoothstep(0.02, 0.10, cracks(p * 300.0 + c.y * 40.0));
            inner = mix(inner, fire((hot * 0.75 + crack * 0.35) * (0.62 + 0.38 * heat) * pulse) * 0.7, solid);
        }

        // Sparks rising up it, over all of that.
        for (var k = 0; k < 4; k++) {
            let layer = f32(k);
            let rise = fract(t * 0.11 * (1.0 + heat * 0.6) + layer * 0.25);
            let down = size.y * (1.0 - rise) * 0.95;
            if down < seen.down {
                let p = here + run * down + now.zw;
                let turnover = floor(t * 0.11 * (1.0 + heat * 0.6) + layer * 0.25);
                inner += fire(0.85) * sparks(p, layer + 4.0 * fract(turnover * 0.37), t)
                    * smoothstep(0.0, 0.15, rise) * smoothstep(1.0, 0.75, rise) * 1.1;
            }
        }
        glow = mix(glow, inner, into);
        beyond = vec3<f32>(into);
    }

    let hides = max(burnt * 0.94, into) * ink;
    pbr_input.material.base_color = vec4<f32>(rock * lit, hides);
    pbr_input.material.perceptual_roughness = ROUGH;
    var out: FragmentOutput;
    // The room's light on the rock, less of it the deeper it lies, and the fire's own.
    let rest = apply_pbr_lighting(pbr_input).rgb * mix(1.0, smoothstep(0.0, 0.3, lit), beyond.x);
    out.color = vec4<f32>(rest + glow * hides, hides);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
