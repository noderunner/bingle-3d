// The air over the board in a blizzard (`blizzard.rs`): a box of it marched through from the
// camera down to the board, thick with snow driven by on the wind, drawn over whatever stands in
// it. In it two eyes burn before what they belong to is seen; then it is torn open round that.
// Drawn on the box's far sides, so the camera may be inside it.

import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
};

struct Air {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // The box's middle (x, z) from that foot, and half how far it reaches (x, z), in metres.
    spread: vec4<f32>,
    // How white it is, how far it is torn open (0 to 1), and how high it stands.
    level: vec4<f32>,
    // How far out what awakens reaches and how tall it is; half the board (x, z).
    keeps: vec4<f32>,
    // Its eyes, from that foot, and whether each is there (1).
    left: vec4<f32>,
    right: vec4<f32>,
    // Their light, linear, and how bright they burn.
    glow: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> air: Air;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

const STEPS: i32 = 26;
const SHADE: vec3<f32> = vec3<f32>(0.010, 0.016, 0.027);
const LIT: vec3<f32> = vec3<f32>(0.23, 0.30, 0.40);
// The way the wind blows over the board, and across it.
const WIND: vec2<f32> = vec2<f32>(0.951, 0.309);
const ACROSS: vec2<f32> = vec2<f32>(-0.309, 0.951);

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21));
    let r = q + dot(q, q + 45.32);
    return fract(r.x * r.y);
}

// The snow at a place: great gusts, and finer streaks driven through them faster.
fn gusts(p: vec3<f32>) -> f32 {
    let t = air.foot.w;
    let along = dot(p.xz, WIND);
    let over = dot(p.xz, ACROSS);
    let heaves = 0.03 * sin(along * 9.0 - t * 2.3);
    let great = noise(vec3<f32>(along * 0.9 - t * 0.55, (p.y + heaves) * 2.2, over * 2.0 + t * 0.05));
    let fine = noise(vec3<f32>(along * 2.2 - t * 1.9, (p.y + heaves) * 8.0, over * 7.0 - t * 0.12));
    return great * 0.55 + fine * 0.45;
}

// How far apart a ray and the upright line what awakens stands on are at their nearest.
fn passes(eye: vec3<f32>, along: vec3<f32>, tall: f32) -> f32 {
    let flat_way = max(dot(along.xz, along.xz), 1e-5);
    let s = max(-dot(eye.xz, along.xz) / flat_way, 0.0);
    let p = eye + along * s;
    let up = max(max(p.y - tall, -p.y), 0.0);
    return length(vec3<f32>(p.x, up, p.z));
}

// An eye's light along a ray: its ember, and what of it the snow round it takes.
fn burning(eye_at: vec4<f32>, eye: vec3<f32>, along: vec3<f32>) -> f32 {
    let to_it = eye_at.xyz - eye;
    let s = dot(to_it, along);
    if eye_at.w < 0.5 || s <= 0.0 {
        return 0.0;
    }
    let tall = air.keeps.y;
    let off = (to_it - along * s) / tall;
    let d = length(off);
    // The snow before it comes and goes.
    let veil = smoothstep(0.75, 0.25, gusts(eye_at.xyz - along * tall * 0.4 + off * tall));
    let ember = exp(-pow(d / 0.017, 2.0)) * 5.0;
    let halo = 0.80 / (1.0 + pow(d / 0.045, 2.0)) + 0.16 / (1.0 + pow(d / 0.24, 2.0));
    return ember * mix(0.45, 1.0, veil) + halo * mix(0.55, 1.15, veil);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let eye = view.world_position - air.foot.xyz;
    let far = in.world_position.xyz - air.foot.xyz;
    let along = normalize(far - eye);
    let white = air.level.x;
    if white <= 0.0 {
        discard;
    }
    let middle = air.spread.xy;
    let half = air.spread.zw;
    let high = air.level.z;
    let lo = vec3<f32>(middle.x - half.x, 0.0, middle.y - half.y);
    let hi = vec3<f32>(middle.x + half.x, high, middle.y + half.y);
    let inverse = 1.0 / (along + vec3<f32>(1e-6));
    let a = (lo - eye) * inverse;
    let b = (hi - eye) * inverse;
    let near_side = min(a, b);
    let far_side = max(a, b);
    let enters = max(max(max(near_side.x, near_side.y), near_side.z), 0.0);
    let leaves = min(min(far_side.x, far_side.y), far_side.z);
    if leaves <= enters {
        discard;
    }

    let step_length = (leaves - enters) / f32(STEPS);
    var s = enters + step_length * hash(in.position.xy + fract(air.foot.w) * 61.0);
    var through = 1.0;
    var color = vec3<f32>(0.0);
    for (var i = 0; i < STEPS; i++) {
        let p = eye + along * s;
        let snow = gusts(p);
        let out = max(abs(p.x - middle.x) / half.x, abs(p.z - middle.y) / half.y);
        let rim = 1.0 - smoothstep(0.70, 1.0, out + (snow - 0.5) * 0.35);
        let top = 1.0 - smoothstep(0.55, 1.0, p.y / high + (snow - 0.5) * 0.5);
        // It comes as gusts, which close up into white; it goes as gusts too.
        let least = mix(0.80, -0.15, white);
        let thick = smoothstep(least, least + 0.55, snow) * rim * top * white;
        if thick > 0.002 {
            let lit = mix(0.12, 1.0, smoothstep(0.36, 0.70, snow)) * mix(0.45, 1.0, p.y / high);
            let hides = 1.0 - exp(-thick * step_length * 46.0);
            color += through * hides * (SHADE + LIT * lit);
            through *= 1.0 - hides;
        }
        s += step_length;
    }

    // Torn open round what awakens, from it outward, its rim ragged.
    let d = passes(eye, along, air.keeps.y * 0.9) / max(air.keeps.x, 0.4 * air.keeps.y);
    let ragged = (gusts(eye + along * length(eye)) - 0.5) * 5.0;
    let torn = air.level.y * 7.0;
    let stays = mix(1.0, smoothstep(torn - 2.6, torn + 1.6, d + ragged), smoothstep(0.0, 0.35, air.level.y));
    let burns = burning(air.left, eye, along) + burning(air.right, eye, along);
    // Sheets of it driven across, near and farther off, which so much air between would blend away.
    let sheets = gusts(eye + along * 0.10) * 0.5 + gusts(eye + along * 0.20 + vec3<f32>(0.3, 0.1, 0.7)) * 0.5;
    color = color * stays * mix(0.50, 1.55, smoothstep(0.32, 0.68, sheets));
    let hides = (1.0 - through) * stays;
    // An ember burns white at its heart.
    let light = air.glow.rgb * burns + vec3<f32>(1.0, 0.75, 0.55) * max(burns - 3.2, 0.0) * 0.5;
    return vec4<f32>(color + light * air.glow.w, hides);
}
