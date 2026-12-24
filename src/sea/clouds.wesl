// Storm clouds over the area something rises in (`sea.rs`): a box of air marched through from the camera,
// thick where a volume of noise says, dark underneath and paler where light comes in from above, lit
// from inside where lightning is. They hang well over what stands on the board, no wider than the area
// asks for, and are the same heap of cloud from every side. Drawn on the box's far sides, so the camera
// may be inside it.
//
// They never hide the game: a ray that passes what rises is left clear, and one that comes down
// on the board is veiled only in part.

import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
};

struct Clouds {
    // Where the foot of what rises is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How high its underside and its top are over the board, how much of it has gathered
    // (0 to 1), and the most it hides of the board.
    deck: vec4<f32>,
    // How far out what rises reaches and how tall it is, and how far the storm reaches, in metres.
    keeps: vec4<f32>,
    // Where the lightning is from that foot, and how bright it is.
    flash: vec4<f32>,
    // The clouds' color in light, linear; and whether they are looked at from above (1).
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
    let out = length(p.xz) / clouds.keeps.z;
    let t = clouds.foot.w;
    // The storm turns slowly about its middle, and boils as it does.
    let a = t * 0.22 + (1.0 - out) * 0.9;
    let turned = vec2<f32>(p.x * cos(a) - p.z * sin(a), p.x * sin(a) + p.z * cos(a));
    let q = vec3<f32>(turned.x, p.y, turned.y);
    let great = noise(q * vec3<f32>(3.6, 4.6, 3.6) + vec3<f32>(0.0, -t * 0.05, 0.0));
    let small = noise(q * vec3<f32>(13.0, 16.0, 13.0) + vec3<f32>(t * 0.06, -t * 0.10, 0.31));
    let body = great * 0.66 + small * 0.34;
    // Flat underneath, heaped on top; torn at its rim.
    let heap = 1.0 - smoothstep(0.30, 1.0, high + (small - 0.5) * 0.6 + (great - 0.5) * 0.5);
    let floor = smoothstep(0.0, 0.16, high + (small - 0.5) * 0.22);
    let rim = 1.0 - smoothstep(0.52, 1.0, out + (great - 0.5) * 0.7 + (small - 0.5) * 0.3 + 0.18 * high);
    let least = mix(0.88, 0.36, clouds.deck.z * rim);
    return smoothstep(least, least + 0.24, body) * heap * floor * smoothstep(0.0, 0.3, rim);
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

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let eye = view.world_position - clouds.foot.xyz;
    let far = in.world_position.xyz - clouds.foot.xyz;
    let along = normalize(far - eye);
    // Where the ray goes into the box and out of it.
    let lo = vec3<f32>(-clouds.keeps.z, clouds.deck.x, -clouds.keeps.z);
    let hi = vec3<f32>(clouds.keeps.z, clouds.deck.y, clouds.keeps.z);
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
    let clear = smoothstep(clouds.keeps.x * 0.8, clouds.keeps.x * 2.1, passes(eye, along, clouds.keeps.y));
    var most = mix(0.97, clouds.deck.w, smoothstep(0.05, 0.40, -along.y));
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
            let above = density(p + vec3<f32>(0.006, 0.016, 0.004));
            let lit = exp(-above * 2.4) * mix(0.35, 1.0, (p.y - clouds.deck.x) / (clouds.deck.y - clouds.deck.x));
            let to_flash = p - clouds.flash.xyz;
            let flash = clouds.flash.w / (1.0 + dot(to_flash, to_flash) * 240.0);
            let here = SHADE + clouds.light.rgb * lit + FLASH * flash * (0.35 + 0.9 * (1.0 - thick));
            let hides = 1.0 - exp(-thick * step_length * 95.0);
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
