// The night that stands round the board as something awakens in a mire (`mire.rs`): it hides the
// room; a great moon hangs low in it behind what awakens, a dead wood stands black against its
// haze, and mist lies along the foot of it. A far wall, which has the moon and the wood on it, and
// shells of mist within it, each seen from inside alone, so that nothing of them is before what
// awakens. The second texture coordinates are which wall this is (0 the far one, to 1) and how far
// up it; the first, how far round.

import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
};

struct Mire {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how high the night stands, and when it bellows.
    size: vec4<f32>,
    // The night's middle (x, z) from that foot, and half how far it reaches (x, z).
    spread: vec4<f32>,
    // Half the board (x, z); how thick the night round it stands, and how much mist there is.
    board: vec4<f32>,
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
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> mire: Mire;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

const NIGHT: vec3<f32> = vec3<f32>(0.0011, 0.0020, 0.0018);

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// The moon's light where a line of sight passes `off` of its radii from its middle: its own, then
// the color of what burns in the throat of what awakens, closing in on it from its edge.
fn moonlight(off: f32) -> vec3<f32> {
    let turned = smoothstep(0.0, 0.45, mire.comes.w * 1.45 - (1.0 - min(off, 1.0)));
    return mix(mire.pale.rgb, mire.glow.rgb * 0.62, turned) * mire.comes.z;
}

// A number of its own for each whole number (0 to 1).
fn chance(n: f32) -> f32 {
    return fract(sin(n * 78.233 + 11.7) * 43758.547);
}

// How much of a row of dead trees is here: `round` along the row, a tree to each whole number of
// it, and `up` in shares of the wall's height.
fn wood(round: f32, up: f32, seed: f32) -> f32 {
    var there = 0.0;
    for (var j = -1.0; j <= 1.0; j += 1.0) {
        let id = floor(round) + j;
        let one = chance(id * 1.7 + seed);
        let two = chance(id * 3.1 + seed + 5.0);
        let three = chance(id * 5.3 + seed + 9.0);
        let tall = 0.20 + 0.30 * two * two + 0.08 * one;
        let y = up / tall;
        if y > 1.0 {
            continue;
        }
        // It leans, and is crooked.
        var x = round - (id + 0.5 + 0.5 * (one - 0.5));
        x -= (three - 0.5) * 0.55 * y * y + 0.05 * sin(y * 10.0 + 20.0 * one);
        let wide = 0.075 * (1.0 - y) + 0.045 * exp(-y * 12.0) + 0.006;
        there = max(there, 1.0 - smoothstep(wide * 0.75, wide, abs(x)));
        for (var k = 0.0; k < 5.0; k += 1.0) {
            let own = chance(id * 7.7 + k * 13.1 + seed);
            let leaves = 0.30 + 0.13 * k + 0.08 * own;
            let side = select(-1.0, 1.0, fract(k * 0.5 + one) < 0.5);
            let long = 0.20 + 0.34 * own * (1.15 - leaves);
            let out = x * side;
            if out < 0.0 || out > long {
                continue;
            }
            let run = out / long;
            let bends = leaves + out * (0.45 + 0.5 * own) + 0.05 * sin(run * 7.0 + 9.0 * own) * run;
            let thick = 0.024 * (1.0 - run) + 0.005;
            there = max(there, 1.0 - smoothstep(thick * 0.6, thick, abs(y - bends)));
        }
    }
    return there;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz - mire.foot.xyz;
    let thick = mire.board.z;
    if thick <= 0.0 {
        discard;
    }
    let t = mire.foot.w;
    let shell = in.uv_b.x;
    let up = in.uv_b.y;
    let far_wall = step(shell, 0.01);
    let eye = view.world_position - mire.foot.xyz;
    let along = normalize(p - eye);

    // Mist, drifting.
    let drift = vec3<f32>(p.x + 0.012 * t * (1.0 + shell), p.y - 0.006 * t, p.z + 3.0 * shell);
    let bend = noise(drift * 1.3 + vec3<f32>(0.0, 0.0, 0.015 * t)) - 0.5;
    let great = noise(drift * vec3<f32>(2.0, 5.0, 2.0) + bend * 0.5);
    let fine = noise(drift * vec3<f32>(6.0, 13.0, 6.0) + bend * 0.9 + vec3<f32>(0.3, -0.02 * t, 0.1));
    let mist = smoothstep(0.34, 0.76, great * 0.62 + fine * 0.38);

    // It comes up out of the ground, the far wall first, and goes the same way.
    let comes = clamp(thick * 1.6 - 0.6 * shell, 0.0, 1.0);
    let stands = mix(-0.6, 1.9, comes) - up * 0.7 + (great - 0.5) * 0.9;
    let wall = smoothstep(0.0, 0.40, stands);
    // A shell is mist along the ground alone.
    let lies = 1.0 - smoothstep(0.04, 0.46, up + (fine - 0.5) * 0.30);
    // Beyond the water a bank of it stands before the edge of the board, which is higher.
    let bank = (1.0 - smoothstep(0.044, 0.105, up * mire.size.z + (fine - 0.5) * 0.045)) * (1.0 - smoothstep(0.36, 0.66, shell));
    let hides = wall * mix(max(mix(0.06, 0.40, mist) * lies, 0.90 * bank) * mire.board.w, 1.0, far_wall);
    if hides <= 0.002 {
        discard;
    }

    // How the line of sight passes the moon.
    let to_moon = mire.moon.xyz - eye;
    let c = along * max(dot(to_moon, along), 0.0) - to_moon;
    let off = length(c) / mire.moon.w;
    let beyond = max(off - 1.0, 0.0);
    let light = moonlight(off);
    let halo = 0.030 * exp(-beyond * 1.1) + 0.085 * exp(-beyond * 4.5);

    var color = NIGHT * mix(0.6, 1.9, mist);
    if far_wall > 0.5 {
        // The moon: its seas and its craters, darker toward its edge, a wrack of cloud before it.
        let right = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), along));
        let over = cross(along, right);
        let q = vec2<f32>(dot(c, right), dot(c, over)) / mire.moon.w;
        let seas = noise(vec3<f32>(q * 0.21 + 0.4, 0.31)) * 0.65 + noise(vec3<f32>(q * 0.60, 0.77)) * 0.35;
        let pits = noise(vec3<f32>(q * 1.7, 0.13));
        let face = mix(1.0, 0.46, smoothstep(0.42, 0.62, seas)) * mix(0.80, 1.12, pits) * (1.0 - 0.32 * off * off);
        let wrack = noise(vec3<f32>(p.x * 1.6 + 0.02 * t, p.y * 9.0, p.z * 1.6));
        let cloud = smoothstep(0.46, 0.72, wrack * 0.7 + fine * 0.3);
        let disk = (1.0 - smoothstep(0.985, 1.0, off)) * face * mix(1.0, 0.40, cloud);
        color += light * (disk * 0.62 + halo * mix(0.7, 1.5, cloud));
        // The dead wood against it, its foot in the haze.
        let haze = exp(-up * 7.0);
        color += light * 0.022 * haze;
        let near = wood(in.uv.x * 74.0, up, 3.0);
        let far = wood(in.uv.x * 126.0 + 0.4, up * 1.5, 41.0);
        color = mix(color, NIGHT * 0.9 + light * 0.012 * (0.4 + haze), 0.75 * far);
        color = mix(color, NIGHT * 0.35 + light * 0.007 * haze, 0.95 * near);
    } else {
        color += light * (0.010 + halo * 0.62) * mix(0.35, 1.5, mist);
    }
    // What burns in its throat, in the mist about it.
    let s = max(dot(mire.maw.xyz - eye, along), 0.0);
    let by = length(eye + along * s - mire.maw.xyz) / mire.size.y;
    color += mire.glow.rgb * mire.goes.y * 0.030 * exp(-by * 1.9) * mix(0.3, 1.4, mist);
    return vec4<f32>(color * hides, hides);
}
