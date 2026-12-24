// What is behind the curtain of a masque (`masque.rs`): another country, painted on nothing. Two dull
// suns stand low over a lake whose mist breaks in waves; stars hang over it that are black; and
// against the sky are towers no one could have built, which stand before the suns and behind them. It
// is one face in the stage's opening, what is farther off in it shifting the less as whoever looks at
// it moves.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Masque {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how high the house stands, and when the sign burns.
    size: vec4<f32>,
    // The house's middle (x, z) from that foot, and half how far it reaches (x, z).
    spread: vec4<f32>,
    // The way the stage is turned (x, z), how thick the house stands, and how much of the boards is
    // laid.
    front: vec4<f32>,
    // The opening the curtain hangs in: half how wide, how high, how far behind the foot; and how
    // far up the stage is.
    opening: vec4<f32>,
    // How far the curtain is parted, how far the trap is open, how much smoke there is, and what is
    // left of all of it.
    comes: vec4<f32>,
    // How bright the footlights are, the beams, the sign and the eyes.
    light: vec4<f32>,
    // The curtain's cloth, linear, and how far the house has looked up.
    cloth: vec4<f32>,
    // The sign's light, linear, and how far it reaches.
    sign: vec4<f32>,
    // Where the eyes of what awakens are from its foot (0 for the fourth: none).
    eyes: array<vec4<f32>, 2>,
    // The floor of the board inside its border: its middle (x, z) from the foot, and half its size.
    floor: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> masque: Masque;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

struct Pane {
    @builtin(position) position: vec4<f32>,
    // Where on the pane, in heights of what awakens, from the middle of its foot.
    @location(0) at: vec2<f32>,
    // From the eye to it, in the stage's own frame.
    @location(1) along: vec3<f32>,
}

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// A number of its own for each whole number (0 to 1).
fn chance(n: f32) -> f32 {
    return fract(sin(n * 78.233 + 11.7) * 43758.547);
}

// A place of the stage's own frame (x to the right of whoever looks at it, z toward them), from the
// foot in the world's.
fn placed(at: vec3<f32>) -> vec3<f32> {
    let front = masque.front.xy;
    return vec3<f32>(front.y * at.x + front.x * at.z, at.y, -front.x * at.x + front.y * at.z);
}

// A place from the foot in the world's frame, in the stage's own.
fn on_stage(p: vec3<f32>) -> vec3<f32> {
    let front = masque.front.xy;
    return vec3<f32>(front.y * p.x - front.x * p.z, p.y, front.x * p.x + front.y * p.z);
}

// How far inside the board's border a place is (x, z from the foot): less than nought past it.
fn inside_border(p: vec2<f32>) -> f32 {
    let to_edge = masque.floor.zw - abs(p - masque.floor.xy);
    return min(to_edge.x, to_edge.y);
}

@vertex
fn vertex(vertex_in: Vertex) -> Pane {
    var out: Pane;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let tall = masque.size.y;
    let half = masque.opening.x * 1.12;
    let high = masque.opening.y * 1.10;
    let corner = vertex.position.xy;
    let at = vec3<f32>((corner.x * 2.0 - 1.0) * half, corner.y * high, -masque.opening.z - 0.10 * tall);
    let sunk = vec3<f32>(at.x, at.y - (1.0 - masque.opening.w) * tall * 2.2, at.z);
    out.position = position_world_to_clip(masque.foot.xyz + placed(sunk));
    out.at = at.xy / tall;
    out.along = at - on_stage(view.world_position - masque.foot.xyz);
    if masque.opening.w <= 0.001 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    return out;
}

const HORIZON: f32 = 0.52;

// How much of a black star of four points is there, its points `far` long.
fn star(d: vec2<f32>, far: f32, turned: f32) -> f32 {
    let q = vec2<f32>(d.x * cos(turned) - d.y * sin(turned), d.x * sin(turned) + d.y * cos(turned)) / far;
    let a = sqrt(abs(q.x)) + sqrt(abs(q.y));
    return 1.0 - smoothstep(0.90, 1.02, a);
}

// How high the towers of one row stand at `x`: each a stack of narrowing stages, with a spire, some
// leaning, some with a stage wider than what bears it.
fn towers(x: f32, y: f32, many: f32, high: f32, seed: f32) -> f32 {
    var there = 0.0;
    for (var j = -1.0; j <= 1.0; j += 1.0) {
        let id = floor(x * many) + j;
        let one = chance(id + seed);
        let two = chance(id * 1.7 + seed + 3.0);
        let three = chance(id * 2.3 + seed + 8.0);
        let tall = high * (0.30 + 0.70 * one * one);
        let k = y / tall;
        if k > 1.0 || two < 0.18 {
            continue;
        }
        var d = x * many - (id + 0.5 + 0.4 * (two - 0.5));
        d -= (three - 0.5) * 0.45 * k;
        // Its stages: each its own width, the last a needle.
        let stage = floor(k * 5.0);
        let own = chance(id * 3.1 + stage * 5.7 + seed);
        let narrows = 0.36 * (1.0 - 0.17 * stage) * (0.62 + 0.75 * own);
        let needle = 0.20 * (1.0 - k) + 0.008;
        let wide = select(narrows, needle, stage > 3.5);
        there = max(there, 1.0 - smoothstep(wide - 0.02, wide, abs(d)));
    }
    return there;
}

@fragment
fn fragment(in: Pane) -> @location(0) vec4<f32> {
    let pane = vec3<f32>(in.at.x * masque.size.y, 0.0, -masque.opening.z - 0.10 * masque.size.y);
    if inside_border(placed(pane).xz) < 0.0 {
        discard;
    }
    let t = masque.foot.w;
    let left = masque.comes.w;
    let along = in.along / max(-in.along.z, 1e-4);
    // How a thing so far behind the pane is shifted as it is looked at from aside. From over it, less:
    // the country is laid so that its horizon stands behind the breast of what awakens.
    let shift = vec2<f32>(along.x, 0.35 * (along.y + 0.20));
    let sky = in.at + shift * 0.42;
    let mid = in.at + shift * 0.30;
    let near = in.at + shift * 0.16;

    // The sky: sick yellow at its foot, bruised above.
    let h = sky.y - HORIZON;
    let clouds = noise(vec3<f32>(sky.x * 0.42 + 0.008 * t, sky.y * 1.5, 0.2)) * 0.62 + noise(vec3<f32>(sky.x * 1.1 - 0.012 * t, sky.y * 3.9, 0.6)) * 0.38;
    let low = vec3<f32>(0.60, 0.40, 0.085);
    let middle = vec3<f32>(0.205, 0.135, 0.050);
    let top = vec3<f32>(0.030, 0.022, 0.034);
    var color = mix(low, middle, smoothstep(0.0, 0.42, h));
    color = mix(color, top, smoothstep(0.30, 1.05, h));
    color *= mix(0.55, 1.35, smoothstep(0.32, 0.68, clouds));

    // The two suns, swollen and dull, the lesser before the greater.
    let great = sky - vec2<f32>(-0.40, HORIZON + 0.24);
    let small = sky - vec2<f32>(0.44, HORIZON + 0.12);
    let glow = 0.42 * exp(-length(great) * 4.2) + 0.30 * exp(-length(small) * 5.5);
    let disks = (1.0 - smoothstep(0.158, 0.164, length(great))) * (0.80 + 0.35 * smoothstep(-0.16, 0.16, great.y))
        + (1.0 - smoothstep(0.094, 0.099, length(small))) * 0.90;
    let streaked = mix(1.0, 0.55, smoothstep(0.50, 0.70, clouds));
    color += vec3<f32>(1.0, 0.74, 0.27) * (glow + disks * 0.95 * streaked);

    // Black stars: they are there before the clouds, with a thin light round each.
    for (var i = 0.0; i < 11.0; i += 1.0) {
        let at = vec2<f32>((fract(i * 0.381 + 0.13) - 0.5) * 2.0, HORIZON + 0.44 + 0.62 * chance(i + 2.0));
        let far = (0.045 + 0.070 * chance(i + 21.0)) * (1.0 + 0.10 * sin(t * 1.1 + i * 2.0));
        let d = sky - at;
        let black = star(d, far, 0.10 * sin(i * 4.0));
        color += vec3<f32>(0.30, 0.20, 0.07) * 0.55 * exp(-length(d) / far * 2.2);
        color = mix(color, vec3<f32>(0.0004), black);
    }

    // Towers: the far ones in the haze, some of them behind the suns; the near ones black.
    let far_row = towers(sky.x + 0.3, sky.y - HORIZON, 6.0, 0.36, 11.0) * step(HORIZON, sky.y);
    color = mix(color, vec3<f32>(0.20, 0.125, 0.040) + vec3<f32>(1.0, 0.74, 0.27) * glow * 0.25, 0.80 * far_row);
    let near_row = towers(mid.x + 0.1, mid.y - HORIZON + 0.02, 3.1, 0.78, 37.0) * step(HORIZON - 0.02, mid.y) * smoothstep(0.10, 0.42, abs(mid.x));
    color = mix(color, vec3<f32>(0.0075, 0.0052, 0.0048), 0.97 * near_row);

    // The lake, and the suns in it; its mist comes to the shore in waves.
    if sky.y < HORIZON {
        let down = HORIZON - sky.y;
        let ripple = noise(vec3<f32>(sky.x * 1.3, down * 11.0 - 0.10 * t, 0.05 * t)) - 0.5;
        let g = abs(sky.x + 0.40 + ripple * 0.16) / (0.12 + 0.18 * down);
        let s = abs(sky.x - 0.44 + ripple * 0.12) / (0.07 + 0.14 * down);
        var water = vec3<f32>(0.062, 0.043, 0.020) * (0.8 + 1.4 * ripple);
        water += vec3<f32>(1.0, 0.72, 0.25) * (0.42 * exp(-g * g) + 0.30 * exp(-s * s)) * smoothstep(-0.18, 0.22, ripple);
        color = water;
    }
    for (var i = 0.0; i < 3.0; i += 1.0) {
        let base = HORIZON - 0.03 - 0.115 * i - 0.018 * i * i;
        let at = near.x * (0.9 - 0.12 * i) + 0.035 * t * (1.0 + i) * select(-1.0, 1.0, i == 1.0) + 2.7 * i;
        let crest = base + 0.062 * (noise(vec3<f32>(at * 0.62, 0.03 * t, 0.3 * i)) - 0.5) + 0.020 * abs(sin(at * 5.0 + 1.3 * i));
        let mist = noise(vec3<f32>(at * 1.6, near.y * 3.2, 0.05 * t + 0.4 * i));
        let bank = smoothstep(0.012, -0.020, near.y - crest) * smoothstep(-0.20, -0.02, near.y - crest);
        color = mix(color, vec3<f32>(0.40, 0.285, 0.105) * (0.50 + 0.75 * mist) * (1.0 - 0.16 * i), bank * (0.55 + 0.35 * mist));
    }

    // Seen only through the curtain; and it burns less as the sign does, which is before it.
    let dim = 0.70 * (1.0 - 0.45 * masque.light.z);
    return vec4<f32>(color * dim * left, 1.0);
}
