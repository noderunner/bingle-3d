// The dark that lies on the board as something awakens in it (`umbra.rs`): it creeps in from the
// edges in fingers, a cold light along them; black water stands in a pool where that is to rise,
// rings running out over it; as the great eye opens, a wave of its fire runs out through the
// veins of it; and at the last all of it is drawn in, turning, and down into the pool.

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
    // The floor of the board inside its border: its middle (x, z) from the foot, and half its size.
    floor: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> umbra: Umbra;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

const NIGHT: vec3<f32> = vec3<f32>(0.0012, 0.0012, 0.0034);

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// How far inside the board's border a place is (x, z from the foot): less than nought past it.
fn inside_border(p: vec2<f32>) -> f32 {
    let to_edge = umbra.floor.zw - abs(p - umbra.floor.xy);
    return min(to_edge.x, to_edge.y);
}

// Thin lines where a noise passes its middle.
fn veins(p: vec3<f32>, thin: f32) -> f32 {
    let n = abs(noise(p) - 0.5) * 2.0;
    return pow(max(1.0 - n, 0.0), thin);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xz - umbra.foot.xz;
    if inside_border(p) < 0.0 {
        discard;
    }
    let t = umbra.foot.w;
    let reach = umbra.size.x;
    let left = umbra.goes.w;
    let drains = umbra.goes.z;
    let r = max(length(p), 1e-4);
    var way = p / r;
    // How far out it is, against how far the dark reaches that way.
    let ends = (umbra.spread.xy + sign(way) * umbra.spread.zw) / select(way, vec2<f32>(1e-4), abs(way) < vec2<f32>(1e-4));
    let k = clamp(r / max(min(ends.x, ends.y), 1e-3), 0.0, 1.0);

    // As it drains it turns, the faster the nearer the pool.
    let turn = drains * drains * 5.0 * exp(-r / (reach * 5.0)) + 0.02 * t;
    // And it winds as it comes, never straight.
    let winds = turn + (noise(vec3<f32>(p * 2.2, 0.03 * t)) - 0.5) * 1.5 + (noise(vec3<f32>(p * 6.0, 0.05 * t)) - 0.5) * 0.45;
    way = vec2<f32>(way.x * cos(winds) - way.y * sin(winds), way.x * sin(winds) + way.y * cos(winds));

    // Fingers: long outward, narrow across.
    let great = noise(vec3<f32>(way * 0.55, r * 0.55 + 0.012 * t));
    let narrow = noise(vec3<f32>(way * 1.7, r * 1.3 + 0.02 * t + 0.37));
    let fine = noise(vec3<f32>(p * 9.0, 0.05 * t));
    let fingers = (great - 0.5) * 0.75 + (narrow - 0.5) * 0.65 + (fine - 0.5) * 0.10;

    let creeps = umbra.comes.x;
    let front = mix(1.45, -0.85, creeps);
    let over = k + fingers - front;
    let came = smoothstep(0.0, 0.055, over);
    // Drained, only what is near the pool is left, and then nothing.
    let back = mix(1.42, -0.30, drains);
    let stays = back - (k * 1.0 + fingers * 0.8 * smoothstep(0.0, 0.15, k));
    let kept = smoothstep(0.0, 0.09, stays);
    var dark = came * kept;

    // The pool, its edge never still.
    let wide = reach * 1.55 * umbra.comes.y * (1.0 - smoothstep(0.55, 1.0, drains));
    let laps = (noise(vec3<f32>(way * 0.8, 0.10 * t)) - 0.5) * 0.30 * reach;
    let inside = wide + laps * umbra.comes.y - r;
    let pool = smoothstep(0.0, reach * 0.05, inside) * step(0.001, wide);

    // What is under it is all but lost, and most of all by the pool.
    let deep = mix(0.982, 0.996, exp(-r / (reach * 4.0)));
    let smoke = noise(vec3<f32>(way * 0.9, r * 1.9 - 0.045 * t)) * 0.6 + noise(vec3<f32>(p * 5.0, 0.09 * t)) * 0.4;
    let hides = max(dark * mix(deep - 0.035, deep, smoothstep(0.35, 0.65, smoke)), pool) * left;
    if hides <= 0.002 {
        discard;
    }

    // The cold light along its edges as it creeps, and as it is drawn in.
    let rim = exp(-pow(over / 0.045, 2.0)) * (1.0 - smoothstep(0.92, 1.0, creeps)) * kept
        + exp(-pow((stays - 0.03) / 0.05, 2.0)) * smoothstep(0.03, 0.12, drains) * came * (1.0 - smoothstep(0.85, 1.0, drains));
    var light = umbra.rim.rgb * rim * 0.34;
    // Veins of it in the dark, that run to the pool.
    let runs = vec3<f32>(way * 1.25, r * 2.3 + 0.10 * t);
    let lines = veins(runs, 26.0) + 0.6 * veins(runs * 2.1 + vec3<f32>(0.4, 0.1, 0.7), 22.0);
    let form = umbra.goes.x;
    light += umbra.rim.rgb * lines * (0.012 + 0.10 * form * exp(-r / (reach * 3.5))) * dark * (1.0 - pool);

    // The wave of fire as the great eye opens, and what it leaves burning near.
    let since = t - umbra.size.w - 0.10;
    let burns = umbra.fire.w;
    if since > 0.0 && burns > 0.0 {
        let ran = 0.46 * since + 0.02;
        let wave = exp(-pow((r - ran) / (0.030 + 0.03 * since), 2.0)) * exp(-1.15 * since);
        let after = smoothstep(ran + 0.02, ran - 0.05, r) * exp(-r / (reach * 3.6)) * 0.30;
        light += umbra.fire.rgb * burns * dark * (lines * (wave * 2.6 + after * (1.0 - pool)) + wave * 0.10);
    }

    // The pool: black, with rings that run out over it, seen as the light behind falls on them.
    if pool > 0.0 {
        let eye = normalize(view.world_position - in.world_position.xyz);
        let rings = r / reach * 21.0 - 5.0 * t + 1.6 * (smoke - 0.5);
        let slope = cos(rings) * 0.16 * exp(-r / (reach * 1.3)) + (fine - 0.5) * 0.12;
        let normal = normalize(vec3<f32>(p.x / r * slope, 1.0, p.y / r * slope));
        let mirrored = reflect(-eye, normal);
        let to_light = normalize(umbra.eye.xyz - vec3<f32>(p.x, 0.0, p.y));
        let gleam = pow(max(dot(mirrored, to_light), 0.0), 22.0);
        let edge = exp(-pow(inside / (reach * 0.05), 2.0));
        light += (umbra.rim.rgb * (form * 0.55 + 0.10) * (gleam + 0.35 * edge) + umbra.fire.rgb * burns * (1.7 * gleam + 0.35 * edge)) * pool;
    }
    return vec4<f32>(NIGHT * (0.5 + smoke) * hides + light * left, hides);
}
