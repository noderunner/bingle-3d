// Storm clouds over the board (`sea.rs`): a box of air marched through from the camera, thick
// where a volume of noise says, dark underneath and paler where light comes in from above, lit
// from inside where lightning is. Drawn on the box's far sides, so the camera may be inside it.
//
// Beyond the board the rain hangs as a curtain, drawn by the same shader on the far walls of a box
// that goes down to the table: what stands on the board stands against it.
//
// They never hide the game: a ray that passes what rises is left clear, and one that comes down
// on the board is veiled only thinly.

import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
};

struct Clouds {
    // Where the foot of what rises is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // The storm's middle (x, z) from that foot, and half how far it reaches (x, z), in metres.
    spread: vec4<f32>,
    // How high its underside and its top are over the board, how much of it has gathered
    // (0 to 1), and the most it hides of the board.
    deck: vec4<f32>,
    // How far out what rises reaches and how tall it is; half the board (x, z).
    keeps: vec4<f32>,
    // Where the lightning is from that foot, and how bright it is.
    flash: vec4<f32>,
    // The clouds' color in light, linear; and whether this is the curtain (1) or the clouds (0).
    light: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> clouds: Clouds;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

const STEPS: i32 = 22;
const SHADE: vec3<f32> = vec3<f32>(0.012, 0.016, 0.022);
const FLASH: vec3<f32> = vec3<f32>(0.62, 0.78, 1.0);

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21));
    let r = q + dot(q, q + 45.32);
    return fract(r.x * r.y);
}

fn density(p: vec3<f32>) -> f32 {
    let high = (p.y - clouds.deck.x) / (clouds.deck.y - clouds.deck.x);
    let out = length((p.xz - clouds.spread.xy) / clouds.spread.zw);
    let t = clouds.foot.w;
    // The storm turns slowly about its middle, and boils as it does.
    let a = t * 0.10 + (1.0 - out) * 0.35;
    let c = p.xz - clouds.spread.xy;
    let turned = vec2<f32>(c.x * cos(a) - c.y * sin(a), c.x * sin(a) + c.y * cos(a));
    let q = vec3<f32>(turned.x, p.y, turned.y);
    let great = noise(q * vec3<f32>(1.5, 2.2, 1.5) + vec3<f32>(0.0, -t * 0.03, 0.0));
    let small = noise(q * vec3<f32>(5.2, 7.0, 5.2) + vec3<f32>(t * 0.04, -t * 0.07, 0.31));
    let body = great * 0.66 + small * 0.34;
    // Flat underneath, heaped on top; torn at its rim.
    let heap = 1.0 - smoothstep(0.35, 1.0, high + (small - 0.5) * 0.5);
    let floor = smoothstep(0.0, 0.16, high + (small - 0.5) * 0.22);
    let rim = 1.0 - smoothstep(0.55, 1.0, out + (great - 0.5) * 0.5);
    let least = mix(0.86, 0.34, clouds.deck.z * rim);
    return smoothstep(least, least + 0.2, body) * heap * floor * rim;
}

// How far apart a ray and the upright line what rises stands on are at their nearest.
fn passes(eye: vec3<f32>, along: vec3<f32>, tall: f32) -> f32 {
    var nearest = 1e3;
    for (var i = 0; i < 4; i++) {
        let p = vec3<f32>(0.0, tall * f32(i) / 3.0, 0.0);
        let s = max(dot(p - eye, along), 0.0);
        nearest = min(nearest, length(eye + along * s - p));
    }
    return nearest;
}

// The curtain of rain beyond the board, seen along `along` where it hangs at `at`.
fn curtain(at: vec3<f32>, along: vec3<f32>) -> vec4<f32> {
    let t = clouds.foot.w;
    let round = at.x + at.z;
    let high = clamp(at.y / clouds.deck.x, 0.0, 1.0);
    // Sheets of it, slanting as it falls.
    let sheets = noise(vec3<f32>(round * 3.1 + at.y * 0.9 + t * 0.05, at.y * 0.7 + t * 0.35, 0.21));
    let streaks = noise(vec3<f32>(round * 17.0 + at.y * 5.0, at.y * 1.1 + t * 1.1, 0.63));
    // Thinnest at the table, and into the clouds at the top; not there at all from above, where
    // it would only hide the room.
    let thick = mix(0.55, 0.96, high) * mix(0.72, 1.0, sheets);
    let tops = 1.0 - smoothstep(clouds.deck.x * 1.1, clouds.deck.y, at.y + (sheets - 0.5) * 0.06);
    let level = smoothstep(-0.5, -0.14, along.y);
    let hides = clouds.deck.z * thick * tops * level;
    let to_flash = at - clouds.flash.xyz;
    let flash = clouds.flash.w * (0.05 + 0.5 / (1.0 + dot(to_flash, to_flash) * 30.0));
    let color = SHADE * 1.6 + clouds.light.rgb * mix(0.16, 0.42, high) * mix(0.5, 1.25, sheets * 0.6 + streaks * 0.4)
        + FLASH * flash;
    return vec4<f32>(color * hides, hides);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let eye = view.world_position - clouds.foot.xyz;
    let far = in.world_position.xyz - clouds.foot.xyz;
    let along = normalize(far - eye);
    if clouds.light.w > 0.5 {
        if far.y < 0.004 || clouds.deck.z <= 0.0 {
            discard;
        }
        return curtain(far, along);
    }

    // Where the ray goes into the box and out of it.
    let lo = vec3<f32>(clouds.spread.x - clouds.spread.z, clouds.deck.x, clouds.spread.y - clouds.spread.w);
    let hi = vec3<f32>(clouds.spread.x + clouds.spread.z, clouds.deck.y, clouds.spread.y + clouds.spread.w);
    let inverse = 1.0 / (along + vec3<f32>(1e-6));
    let a = (lo - eye) * inverse;
    let b = (hi - eye) * inverse;
    let near_side = min(a, b);
    let far_side = max(a, b);
    // Nothing so close to the eye that it would be a wall of grey.
    let enters = max(max(max(near_side.x, near_side.y), near_side.z), 0.10);
    let leaves = min(min(far_side.x, far_side.y), far_side.z);
    if leaves <= enters || clouds.deck.z <= 0.0 {
        discard;
    }

    // How much of what is behind it may be hidden along this ray.
    let clear = smoothstep(clouds.keeps.x * 1.1, clouds.keeps.x * 3.4, passes(eye, along, clouds.keeps.y));
    var most = 0.97;
    if along.y < -0.01 {
        let lands = eye.xz + along.xz * (-eye.y / along.y) - clouds.spread.xy;
        let off = max(abs(lands.x) - clouds.keeps.z, abs(lands.y) - clouds.keeps.w);
        most = mix(clouds.deck.w, 0.97, smoothstep(-0.02, 0.16, off));
    }
    most *= mix(0.05, 1.0, clear);

    let step_length = (leaves - enters) / f32(STEPS);
    var s = enters + step_length * hash(in.position.xy + fract(clouds.foot.w) * 61.0);
    var through = 1.0;
    var color = vec3<f32>(0.0);
    for (var i = 0; i < STEPS; i++) {
        let p = eye + along * s;
        let thick = density(p) * smoothstep(0.10, 0.30, s);
        if thick > 0.003 {
            // Paler where there is less cloud above it for the light to come through.
            let above = density(p + vec3<f32>(0.012, 0.030, 0.008));
            let lit = exp(-above * 2.4) * mix(0.35, 1.0, (p.y - clouds.deck.x) / (clouds.deck.y - clouds.deck.x));
            let to_flash = p - clouds.flash.xyz;
            let flash = clouds.flash.w / (1.0 + dot(to_flash, to_flash) * 95.0);
            let here = SHADE + clouds.light.rgb * lit + FLASH * flash * (0.35 + 0.9 * (1.0 - thick));
            let hides = 1.0 - exp(-thick * step_length * 58.0);
            color += through * hides * here;
            through *= 1.0 - hides;
            if through < 0.02 {
                break;
            }
        }
        s += step_length;
    }
    return vec4<f32>(color * most, (1.0 - through) * most);
}
