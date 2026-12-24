// The ring of light round the head of a piece that was sent where it is (`daze.rs`): a flat sheet with
// the tail each star draws after it, a thread of light all the way round, and sparks between them.
//
// The sheet's texture coordinates say how far a place is from its middle, the stars being 1 from it.

import bevy_pbr::render::{
    forward_io::VertexOutput,
};

struct Whirl {
    // How far round it is (radians), the clock in seconds, how strong it is, and how many stars there are.
    now: vec4<f32>,
    // Its paint, linear.
    paint: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> whirl: Whirl;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;

const TAU: f32 = 6.28318530718;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.uv;
    let r = length(p);
    let round = atan2(p.y, p.x);
    let t = whirl.now.y;
    let stars = whirl.now.w;
    let way = vec2<f32>(cos(round), sin(round));
    // How far behind the star before it a place is, from 0 at the star to 1 at the next: they go round
    // the way the angle falls.
    let behind = fract((round + whirl.now.x) / TAU * stars);
    // Its tail: broad and bright at the star, thin and torn at its end.
    let torn = noise(vec3<f32>(way * 0.9 * r, 0.7 * t));
    let bent = r - 1.0 - 0.10 * (torn - 0.5) * (0.4 + behind);
    let broad = mix(0.20, 0.03, sqrt(behind));
    let tail = exp(-pow(bent / broad, 2.0)) * pow(1.0 - behind, 1.6) * (0.65 + 0.7 * torn);
    // Its light, round the star itself.
    let to_star = vec2<f32>(r - 1.0, min(behind, 1.0 - behind) * TAU / stars);
    let halo = exp(-dot(to_star, to_star) / 0.045);
    // A thread that runs all the way round, never quite still.
    let shakes = 0.13 * (noise(vec3<f32>(way * 1.6, 2.3 * t)) - 0.5);
    let thread = exp(-pow((r - 0.98 - shakes) / 0.022, 2.0)) * (0.35 + 0.65 * noise(vec3<f32>(way * 2.4, 1.7 * t + 3.0)));
    let second = exp(-pow((r - 1.16 + 1.4 * shakes) / 0.016, 2.0)) * smoothstep(0.45, 0.75, noise(vec3<f32>(way * 1.3, 1.1 * t + 7.0)));
    // Sparks: a few points of a turning net, each lit for a while.
    let net = vec2<f32>((round + 0.55 * whirl.now.x) / TAU * 26.0, r * 7.0);
    let own = fract(sin(dot(floor(net), vec2<f32>(127.1, 311.7))) * 43758.5);
    let lit = 0.5 + 0.5 * sin(5.0 * t + TAU * own);
    let off = fract(net) - vec2<f32>(0.3 + 0.4 * own, 0.3 + 0.4 * fract(own * 7.3));
    let spark = exp(-dot(off, off) * 60.0) * step(0.62, own) * lit * lit * smoothstep(0.62, 0.8, r) * (1.0 - smoothstep(1.22, 1.44, r));
    // Within the ring only a breath of light.
    let mist = 0.10 * smoothstep(0.25, 0.95, r) * (1.0 - smoothstep(1.0, 1.42, r)) * (0.5 + torn);

    let glow = 0.95 * tail + 0.75 * halo + 0.80 * thread + 0.45 * second + 1.1 * spark + mist;
    let white = clamp(0.55 * tail * (1.0 - behind) + 0.45 * thread + 0.6 * spark, 0.0, 1.0);
    let edge = 1.0 - smoothstep(1.36, 1.48, r);
    let color = mix(whirl.paint.rgb, vec3<f32>(1.0), 0.65 * white) * 2.1 * glow * edge * whirl.now.z;
    // Light added to what is behind it, with a little of that hidden so that it is seen on a bright board.
    let hides = clamp(0.55 * glow * edge, 0.0, 0.75) * whirl.now.z;
    return vec4<f32>(color, hides);
}
