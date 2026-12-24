// The mire something awakens out of (`mire.rs`): black water that wells up over its area in
// fingers, scum lying on it in rafts; it is raised here, in the vertex shader: swollen over what is
// to rise, thrown out in a ring by each of its heaves and in a greater one as its hooves come down,
// and trembling as it bellows. The moon lies on it, and the trees that stand in it, and what burns
// in their eyes. It ends at the outline of the area. At the last it is drawn in, turning, and gone.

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
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

struct Water {
    @builtin(position) position: vec4<f32>,
    // Where it is from the foot of what awakens.
    @location(0) at: vec3<f32>,
}

const NIGHT: vec3<f32> = vec3<f32>(0.0009, 0.0019, 0.0013);
const SCUM: vec3<f32> = vec3<f32>(0.115, 0.170, 0.030);
const YOUNG: i32 = 11;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// How far inside the area a place is (x, z from the foot), in metres: nothing outside it.
fn inside_area(p: vec2<f32>) -> f32 {
    let at = (p - mire.lies.xy) / mire.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * mire.keeps.x;
}

// The moon's light where a line of sight passes `off` of its radii from its middle: its own, then
// the color of what burns in the throat of what awakens, closing in on it from its edge.
fn moonlight(off: f32) -> vec3<f32> {
    let turned = smoothstep(0.0, 0.45, mire.comes.w * 1.45 - (1.0 - min(off, 1.0)));
    return mix(mire.pale.rgb, mire.glow.rgb * 0.62, turned) * mire.comes.z;
}

// A ring that ran out from what awakens `since` seconds ago, so fast, so high and so wide.
fn ring(r: f32, since: f32, fast: f32, high: f32, wide: f32) -> f32 {
    if since <= 0.0 {
        return 0.0;
    }
    let d = (r - fast * since) / wide;
    return high * smoothstep(0.0, 0.12, since) * exp(-1.25 * since - d * d) * cos(2.0 * d);
}

// How high the water stands there.
fn stands(p: vec2<f32>) -> f32 {
    let t = mire.foot.w;
    let reach = mire.size.x;
    let r = length(p);
    let since = t - mire.pale.w;
    var h = 0.0012 + reach * 0.075 * mire.comes.x * (1.0 - mire.goes.z);
    // Swollen, and heaving.
    let bulk = r / (reach * 1.25);
    h += reach * 0.62 * mire.comes.y * exp(-bulk * bulk) * (1.0 + 0.10 * sin(t * 9.0));
    h += ring(r, since - mire.heaves.x, 0.19, reach * 0.17, reach * 0.42);
    h += ring(r, since - mire.heaves.y, 0.19, reach * 0.20, reach * 0.42);
    h += ring(r, since - mire.heaves.z, 0.21, reach * 0.22, reach * 0.45);
    h += ring(r, t - mire.glow.w, 0.40, reach * 0.36, reach * 0.60);
    // What lies on it always.
    h += reach * 0.030 * (noise(vec3<f32>(p * 2.6, 0.05 * t)) - 0.5) * mire.comes.x;
    // It comes down to the board where its area ends.
    let edge = smoothstep(0.0, reach * 0.22, inside_area(p));
    return max(h * edge, 0.0008) * mire.goes.w + 0.0004;
}

@vertex
fn vertex(vertex_in: Vertex) -> Water {
    var out: Water;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let p = vertex.position.xz;
    let at = vec3<f32>(p.x, stands(p), p.y);
    out.position = position_world_to_clip(mire.foot.xyz + at);
    out.at = at;
    return out;
}

@fragment
fn fragment(in: Water) -> @location(0) vec4<f32> {
    let p = in.at.xz;
    let depth = inside_area(p);
    let ends = smoothstep(0.0003, 0.0012, depth);
    if ends <= 0.0 {
        discard;
    }
    let t = mire.foot.w;
    let reach = mire.size.x;
    let tall = mire.size.y;
    let left = mire.goes.w;
    let drains = mire.goes.z;
    let r = max(length(p), 1e-4);
    let straight = p / r;
    // How near the outline it is, against how deep in the area any place is: 1 on it.
    let k = 1.0 - clamp(depth / max(mire.keeps.x * 0.95, 1e-3), 0.0, 1.0);

    // As it drains it turns, the faster the nearer; and it winds as it comes, never straight.
    let turn = drains * drains * 5.0 * exp(-r / (reach * 5.0)) + 0.012 * t;
    let winds = turn + (noise(vec3<f32>(p * 5.0, 0.03 * t)) - 0.5) * 1.5 + (noise(vec3<f32>(p.yx * 13.0, 0.05 * t)) - 0.5) * 0.45;
    let way = vec2<f32>(straight.x * cos(winds) - straight.y * sin(winds), straight.x * sin(winds) + straight.y * cos(winds));
    let great = noise(vec3<f32>(way * 0.55, r * 1.4 + 0.012 * t));
    let narrow = noise(vec3<f32>(way * 1.7, r * 3.0 + 0.02 * t + 0.37));
    let fine = noise(vec3<f32>(p * 19.0, 0.05 * t));
    let fingers = (great - 0.5) * 0.70 + (narrow - 0.5) * 0.60 + (fine - 0.5) * 0.22;

    // It wells up at the foot of what is to rise as it comes in from the edges.
    let comes = mire.comes.x;
    let over = max(k + fingers - mix(1.45, -0.85, comes), 0.55 * smoothstep(0.25, 0.75, comes) - k * 1.6 + fingers * 0.5);
    let came = smoothstep(0.0, 0.030, over);
    let back = mix(1.42, -0.55, drains);
    let stays = back - (k + fingers * 0.8 * smoothstep(0.0, 0.15, k));
    let hides = came * smoothstep(0.0, 0.05, stays) * left * ends;
    if hides <= 0.01 {
        discard;
    }

    // Which way it faces: its swell, small ripples, and a shiver as what awakens bellows.
    let e = 0.0012;
    let here = stands(p);
    var slope = vec2<f32>(stands(p + vec2<f32>(e, 0.0)) - here, stands(p + vec2<f32>(0.0, e)) - here) / e;
    let small = vec3<f32>(p * 11.0, 0.16 * t);
    slope += 0.16 * vec2<f32>(noise(small) - 0.5, noise(small + vec3<f32>(0.37, 0.71, 0.2)) - 0.5);
    let tiny = vec3<f32>(p * 37.0, 0.42 * t);
    slope += 0.07 * vec2<f32>(noise(tiny) - 0.5, noise(tiny + vec3<f32>(0.53, 0.11, 0.6)) - 0.5);
    let bellows = mire.goes.y * (1.0 - smoothstep(0.7, 1.7, t - mire.size.w));
    slope += straight * 0.20 * bellows * sin(r / reach * 34.0 - t * 40.0) * exp(-r / (reach * 5.0));

    // Rafts of scum: they part before what rises and each ring it throws out.
    let rafts = noise(vec3<f32>(p * 6.5 + way * 0.02, 0.012 * t + 0.5)) * 0.62 + noise(vec3<f32>(p.yx * 17.0, 0.2)) * 0.38;
    // Two of them, turned from each other and of no common length: one alone would be seen to
    // repeat.
    let bent = p + 0.010 * vec2<f32>(great - 0.5, narrow - 0.5);
    let leaves = noise(vec3<f32>(bent.x * 38.0 + bent.y * 21.0, bent.y * 38.0 - bent.x * 21.0, 0.4)) * 0.55
        + noise(vec3<f32>(bent.x * 71.0 - bent.y * 44.0, bent.y * 71.0 + bent.x * 44.0, 0.7)) * 0.45;
    let clear = smoothstep(reach * 1.0, reach * 2.6, r + reach * 2.0 * (rafts - 0.5)) + 1.0 - smoothstep(mire.pale.w - 0.4, mire.pale.w + 0.9, t);
    let scum = smoothstep(0.515, 0.545, rafts + 0.10 * (leaves - 0.5)) * smoothstep(0.34, 0.44, leaves) * clamp(clear, 0.0, 1.0);

    // Round each tree, what it stirs; and its image, and its eyes', on the water.
    let eye = normalize(view.world_position - mire.foot.xyz - in.at);
    var shaded = 1.0;
    var eyes = 0.0;
    var normal = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
    let seen_in = reflect(-eye, normal);
    let level = max(length(seen_in.xz), 1e-3);
    for (var i = 0; i < YOUNG; i++) {
        let one = mire.young[i];
        if one.z <= 0.0 {
            continue;
        }
        let grown = smoothstep(0.7, 2.6, t - one.w) * (1.0 - smoothstep(0.0, 0.45, drains));
        let gap = one.xy - p;
        let apart = length(gap);
        let foot = apart / one.z;
        slope += gap / max(apart, 1e-4) * 0.16 * grown * exp(-foot * 6.0) * sin(foot * 60.0 - t * 5.0);
        let ahead = dot(gap, seen_in.xz) / level;
        let aside = abs(gap.x * seen_in.z - gap.y * seen_in.x) / level;
        let up = seen_in.y / level * ahead;
        let share = up / (one.z * grown + 1e-4);
        let trunk = one.z * mix(0.13, 0.06, share) ;
        shaded *= 1.0 - 0.80 * grown * step(0.0, ahead) * (1.0 - smoothstep(trunk * 0.7, trunk, aside)) * (1.0 - smoothstep(0.55, 1.0, share));
        let woken = smoothstep(0.05, 0.6, t - mire.size.w - one.w) * (1.0 - smoothstep(0.0, 0.25, drains));
        let miss = vec2<f32>(aside, up - one.z * 0.44) / (one.z * 0.075);
        eyes += woken * step(0.0, ahead) * exp(-dot(miss, miss));
    }
    normal = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
    let mirrored = reflect(-eye, normal);
    let glance = pow(1.0 - clamp(dot(normal, eye), 0.0, 1.0), 4.0);
    let shows = 0.05 + 0.95 * glance;

    // The moon on it.
    let to_moon = mire.moon.xyz - in.at;
    let ahead = dot(to_moon, mirrored);
    let off = select(9.0, length(mirrored * ahead - to_moon) / mire.moon.w, ahead > 0.0);
    let light = moonlight(min(off, 1.0));
    let disk = 1.0 - smoothstep(0.75, 1.12, off);
    let haze = 0.055 * exp(-max(off - 1.0, 0.0) * 1.4) + 0.010;
    var color = NIGHT * (0.6 + great);
    color += light * (disk * 0.95 + haze) * shows * shaded;
    // Where a swell of it turns to the moon, its edge is lit.
    let to_light = normalize(to_moon);
    color += light * 0.035 * pow(max(dot(normal, normalize(to_light + eye)), 0.0), 60.0);
    // What burns in its throat, and in the eyes round it.
    let to_maw = mire.maw.xyz + normalize(vec3<f32>(mire.maw.x, 0.0, mire.maw.z) + vec3<f32>(0.0, 0.0, 1e-4)) * reach * 0.3 - in.at;
    let burns = mire.glow.rgb * mire.goes.y;
    let near = length(to_maw) / tall;
    color += burns * (0.65 * pow(max(dot(mirrored, normalize(to_maw)), 0.0), 26.0) * (0.2 + shows) + 0.012 * exp(-near * 1.6));
    color += vec3<f32>(1.0, 0.22, 0.05) * eyes * shows * 0.55;
    // The scum takes the light as it falls, and has nothing on it.
    let lit = 0.045 + 0.11 * max(dot(normal, to_light), 0.0);
    let green = SCUM * mix(0.45, 1.25, leaves) * (light * lit * 2.2 + burns * 0.10 * exp(-near * 1.4) + 0.004);
    color = mix(color, green, 0.92 * scum);
    // Its lip as it comes in, wet.
    let lip = exp(-pow((over - 0.015) / 0.020, 2.0)) * (1.0 - smoothstep(0.90, 1.0, comes));
    color += (light + mire.pale.rgb * 0.25) * lip * 0.035;
    return vec4<f32>(color * hides, hides);
}
