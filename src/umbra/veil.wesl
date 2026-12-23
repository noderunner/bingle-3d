// The dark that stands round the board as something awakens in it (`umbra.rs`): it hides the
// room, a slow smoke turning in it, lit from behind what awakens, coldly until the great eye
// opens and by its fire then. A far wall, and shells of smoke within it, each seen from inside
// alone: what stands behind what awakens is lost in them, the more the farther off, and nothing
// is before it. The second texture coordinates are which wall this is (0 the far one, to 1) and
// how far up it.

import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
};

struct Umbra {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how high the dark stands, and when the great eye
    // opens.
    size: vec4<f32>,
    // The dark's middle (x, z) from that foot, and half how far it reaches (x, z).
    spread: vec4<f32>,
    // Half the board (x, z); how thick the dark round it is, and how much smoke there is.
    board: vec4<f32>,
    // How far the shadow has crept in, how wide the pool is, how far the crown of arms has stood
    // up, and how far the crawling ones have come (each 0 to 1).
    comes: vec4<f32>,
    // The cold light, how far open the great eye is, how far the dark has drained, and what is
    // left of all of it (each 0 to 1).
    goes: vec4<f32>,
    // Where the great eye is from the foot, and how far its lobes reach.
    eye: vec4<f32>,
    // Its light, linear, and how bright it burns.
    fire: vec4<f32>,
    // The light along the shadow's edges, linear, and how far the great eye has sunk.
    rim: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> umbra: Umbra;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

const NIGHT: vec3<f32> = vec3<f32>(0.0016, 0.0016, 0.0044);

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz - umbra.foot.xyz;
    let thick = umbra.board.z;
    if thick <= 0.0 {
        discard;
    }
    let t = umbra.foot.w;
    let tall = umbra.size.y;
    let shell = in.uv_b.x;
    let up = in.uv_b.y;
    let far_wall = step(shell, 0.01);
    let eye = view.world_position - umbra.foot.xyz;
    let along = normalize(p - eye);

    // Smoke, turning slowly round what awakens and rising, each shell at its own pace.
    let a = t * (0.05 + 0.07 * shell) + 9.0 * shell;
    let turned = vec3<f32>(p.x * cos(a) - p.z * sin(a), p.y - 0.02 * t, p.x * sin(a) + p.z * cos(a));
    let bend = noise(turned * 1.5 + vec3<f32>(0.0, 0.0, 0.02 * t)) - 0.5;
    let great = noise(turned * 2.6 + bend * 0.5);
    let fine = noise(turned * 7.5 + bend * 1.1 + vec3<f32>(0.3, -0.03 * t, 0.1));
    let smoke = smoothstep(0.36, 0.78, great * 0.62 + fine * 0.38);

    // It comes up out of the ground in tongues, the far wall first, and goes the same way.
    let comes = clamp(thick * 1.6 - 0.6 * shell, 0.0, 1.0);
    let stands = mix(-0.6, 1.9, comes) - up * 0.7 + (great - 0.5) * 1.0;
    let wall = smoothstep(0.0, 0.40, stands);
    // A shell thins out toward its top.
    let veil = mix(0.30, 0.66, smoke) * (1.0 - smoothstep(0.35, 1.0, up + (fine - 0.5) * 0.5));
    let hides = wall * mix(veil, 1.0, far_wall);
    if hides <= 0.002 {
        discard;
    }

    // How near the line of sight passes to the light behind what awakens.
    let light_at = umbra.eye.xyz;
    let s = max(dot(light_at - eye, along), 0.0);
    let off = length(eye + along * s - light_at) / tall;
    let halo = exp(-off * 1.35);
    let close = exp(-off * 3.0);
    let lit = mix(0.45, 1.0, far_wall) * mix(0.25, 2.0, smoke);
    let cold = umbra.rim.rgb * umbra.goes.x * (0.050 * halo + 0.170 * close);
    // Its fire, in rays between the smoke.
    let out = normalize(eye + along * s - light_at + vec3<f32>(1e-5));
    let rays = smoothstep(0.44, 0.70, noise(out * 0.62 + vec3<f32>(0.0, 0.0, 0.035 * t)));
    let burns = umbra.fire.w * (1.0 - umbra.rim.w * 0.85);
    let warm = umbra.fire.rgb * vec3<f32>(1.0, 0.62, 0.6) * burns * (0.045 * halo + 0.13 * close + 0.09 * halo * rays);
    let edge = umbra.rim.rgb * 0.030 * wall * (1.0 - wall) * 4.0;
    let color = (NIGHT * mix(0.5, 2.4, smoke) + (cold + warm) * lit) * hides + edge;
    return vec4<f32>(color, hides);
}
