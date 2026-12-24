// The sky that stands round the board as something awakens out of an abyss (`abyss.rs`): it hides the
// room. A far wall of stars and of clouds of light among them, all of it wheeling slowly round and
// drawn down toward the board; and thin shells of the same light within it, each seen from inside
// alone, so that nothing of them is before what awakens. The second texture coordinates are which
// wall this is (0 the far one, to 1) and how far up it; the first, how far round.

import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
};

struct Abyss {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how high the sky stands, and when it wakes.
    size: vec4<f32>,
    // The sky's middle (x, z) from that foot, and half how far it reaches (x, z).
    spread: vec4<f32>,
    // How far out the board has fallen away, how far it has closed again, how thick the sky stands,
    // and what is left of all of it (each 0 to 1).
    comes: vec4<f32>,
    // How brightly what falls in glows, how far it has wheeled round (radians), how what awakens
    // stirs it, and how bright its eyes burn.
    goes: vec4<f32>,
    // How bright the eyes far down are, how near they have come, how long after the first wave the
    // second runs out, and how many eyes there are.
    deep: vec4<f32>,
    // The light of what falls in, near and far off, and of its eyes, linear.
    hot: vec4<f32>,
    cold: vec4<f32>,
    gaze: vec4<f32>,
    // Where its eyes are from its foot, as it stands there.
    eyes: array<vec4<f32>, 3>,
    // Where the first corner (x, z) of its area's distances is from its foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place of it lies (0: it is not kept inside its area), and how far from
    // the foot the farthest is, in metres.
    keeps: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> abyss: Abyss;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

const TAU: f32 = 6.28318530718;
const VOID: vec3<f32> = vec3<f32>(0.0011, 0.0009, 0.0024);

// How far in from the walls the raised edge of the board reaches, in metres.
const RIM: f32 = 0.265;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// Two numbers of its own for each cell of a grid (0 to 1).
fn chances(cell: vec2<f32>) -> vec2<f32> {
    let n = vec2<f32>(dot(cell, vec2<f32>(127.1, 311.7)), dot(cell, vec2<f32>(269.5, 183.3)));
    return fract(sin(n) * 43758.547);
}

// The stars there, on a flat sky: one to a cell or none, each its own size, slowly breathing.
fn stars(p: vec2<f32>, few: f32) -> f32 {
    let cell = floor(p);
    let own = chances(cell);
    if own.x < few {
        return 0.0;
    }
    let other = chances(cell + 57.0);
    let d = fract(p) - (0.25 + 0.5 * other);
    let bright = (own.x - few) / (1.0 - few);
    let size = 0.050 + 0.085 * bright * bright;
    let breathes = 0.80 + 0.20 * sin(abyss.foot.w * (0.8 + own.y) + 40.0 * own.y);
    return exp(-dot(d, d) / (size * size)) * (0.25 + bright) * breathes;
}

// The two waves that run out as it wakes: how high each stands at so far from it, and how far out
// one that began `since` seconds ago has run, in how tall what awakens is.
const FAST: f32 = 2.6;

fn wave(r: f32, since: f32) -> f32 {
    if since <= 0.0 {
        return 0.0;
    }
    let d = (r - FAST * since) / 0.085;
    return exp(-d * d) * exp(-0.9 * since) * smoothstep(0.0, 0.10, since);
}

fn waves(r: f32) -> f32 {
    let since = abyss.foot.w - abyss.size.w;
    return wave(r, since) + 0.8 * wave(r, since - abyss.deep.z);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz - abyss.foot.xyz;
    let thick = abyss.comes.z;
    if thick <= 0.0 {
        discard;
    }
    let shell = in.uv_b.x;
    let up = in.uv_b.y;
    let far_wall = step(shell, 0.01);
    let turn = abyss.goes.y;
    let closes = abyss.comes.y;

    // Round and down: what is lower has wheeled farther.
    let falls = exp(-3.2 * up);
    let round = in.uv.x * TAU + turn * (0.10 + 0.20 * shell) + (0.55 + 1.6 * closes) * falls;
    let flat = vec2<f32>(cos(round), sin(round));
    let high = up + 0.03 * turn * (1.0 + shell);
    let great = noise(vec3<f32>(flat * 0.62, high * 0.55 + shell * 3.0));
    let middle = noise(vec3<f32>(flat * 1.45 + 0.3, high * 1.30 + shell * 2.0));
    let fine = noise(vec3<f32>(flat * 3.6 + 0.7, high * 3.4 + shell));
    let cloud = great * 0.52 + middle * 0.31 + fine * 0.17;

    let comes = clamp(thick * 1.6 - 0.6 * shell, 0.0, 1.0);
    let stands = mix(-0.6, 1.9, comes) - up * 0.7 + (great - 0.5) * 0.9;
    let wall = smoothstep(0.0, 0.40, stands);
    let wisps = smoothstep(0.50, 0.74, cloud) * (1.0 - smoothstep(0.35, 0.95, up));
    // Clouds of it stand before the edge of the board, which is higher.
    // It is hidden by what is between it and whoever looks: here, where the line of sight goes on
    // down to it.
    let along = normalize(in.world_position.xyz - view.world_position);
    let lands = p + along * (p.y / max(-along.y, 1e-3));
    let inside = abyss.spread.zw - abs(lands.xz - abyss.spread.xy);
    let here = abyss.spread.zw - abs(p.xz - abyss.spread.xy);
    let bank = (1.0 - smoothstep(RIM, RIM + 0.03, min(inside.x, inside.y) + (middle - 0.5) * 0.03)) * (1.0 - smoothstep(0.32, 0.42, min(here.x, here.y))) * step(along.y, 0.0) * smoothstep(0.55, 0.95, abyss.comes.x);
    let hides = wall * mix(max(0.16 * wisps * (1.0 - 0.6 * shell), 0.97 * bank), 1.0, far_wall);
    if hides <= 0.002 {
        discard;
    }

    let heat = abyss.goes.x;
    let ember = abyss.hot.rgb * vec3<f32>(0.95, 0.34, 0.16);
    var color = VOID;
    // Clouds of light: cold ones, and some that burn, the more the lower they are.
    let blue = abyss.cold.rgb.bgr * vec3<f32>(0.25, 0.75, 1.0);
    let hue = noise(vec3<f32>(flat * 0.34 + 0.5, high * 0.4));
    let cold = mix(abyss.cold.rgb, blue, smoothstep(0.42, 0.62, hue));
    let warm = smoothstep(0.56, 0.74, noise(vec3<f32>(flat * 0.50 + 0.2, high * 0.5 + 0.5)) + 0.14 * falls);
    let lit = smoothstep(0.40, 0.78, cloud);
    color += mix(cold * 0.42, mix(ember, abyss.hot.rgb, lit) * 0.42, warm) * lit * lit * (0.40 + 0.75 * falls);
    // Dark lanes through them.
    let lanes = smoothstep(0.02, 0.12, abs(noise(vec3<f32>(flat * 1.1 + 0.9, high * 1.1)) - 0.5));
    color *= 0.35 + 0.65 * lanes;
    if far_wall > 0.5 || bank > 0.0 {
        let on = vec2<f32>(round * 13.0, high * 14.0);
        let shine = stars(on, 0.45) + 0.8 * stars(on * 2.3 + 9.0, 0.50) + 1.3 * stars(on * 0.55 + 4.0, 0.80);
        color += mix(vec3<f32>(0.80, 0.86, 1.0), vec3<f32>(1.0, 0.82, 0.56), fine) * shine * 0.85 * (1.0 - 0.5 * lit);
    }
    // Just over the edge of the plain it is as dark as the plain there, so that the one runs into the other.
    let beyond = select(max(-min(inside.x, inside.y) - RIM, 0.0), 9.0, along.y > -1e-3);
    color = mix(color, VOID + abyss.cold.rgb * 0.035 + color * 0.25, exp(-beyond / 0.55));
    // All that falls in glows along the foot of it; and the waves light it as they pass.
    color += mix(ember, abyss.hot.rgb, 0.4) * 0.050 * heat * exp(-9.0 * up) * (0.4 + 1.2 * middle);
    let far = length(p.xz) / abyss.size.y;
    color += mix(abyss.hot.rgb, vec3<f32>(1.0), 0.3) * waves(far) * 0.12 * exp(-3.0 * up);
    return vec4<f32>(color * hides, hides);
}
