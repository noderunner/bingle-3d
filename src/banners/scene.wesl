// A phase's scene along the top of its banner (`banners/art.rs`): a picture in its own paints, and
// over it lights that move, from a second picture as large: its red glows and breathes, its green
// streams along with sparks in it, the way its blue says (black to the left, white to the right).
// The scene comes out of its middle to either side, its lights flaring as it does.

import bevy_ui_render::ui_vertex_output::UiVertexOutput;
import bevy_render::globals::Globals;

struct Scene {
    // What the lights shine in, linear.
    light: vec4<f32>,
    // How far it has come (0 to 1), how shown it is (0 to 1), whether it has lights.
    motion: vec4<f32>,
}

@group(0) @binding(1) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> scene: Scene;
@group(1) @binding(1) var picture: texture_2d<f32>;
@group(1) @binding(2) var picture_sampler: sampler;
@group(1) @binding(3) var lights: texture_2d<f32>;
@group(1) @binding(4) var lights_sampler: sampler;

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x);
    let b = mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x);
    return mix(a, b, u.y);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    var color = vec3<f32>(0.0);
    var cover = 0.0;
    var shine = vec3<f32>(0.0);
    // Four samples across the pixel: the pictures are larger than they are drawn.
    for (var k = 0; k < 4; k = k + 1) {
        let off = vec2<f32>(f32(k & 1) - 0.5, f32(k >> 1u) - 0.5) * 0.5 / in.size;
        let c = textureSampleLevel(picture, picture_sampler, in.uv + off, 0.0);
        color = color + c.rgb * c.a;
        cover = cover + c.a;
        shine = shine + textureSampleLevel(lights, lights_sampler, in.uv + off, 0.0).rgb;
    }
    if (cover > 0.0) {
        color = color / cover;
    }
    cover = cover * 0.25;
    shine = shine * 0.25 * scene.motion.z;

    // How far out of the middle it has come.
    let out = abs(in.uv.x - 0.5) * 2.0;
    let come = smoothstep(out - 0.25, out + 0.02, scene.motion.x * 1.27);
    let flare = 1.0 + 1.6 * (1.0 - scene.motion.x);

    let px = in.uv * in.size / max(in.size.y, 1.0);
    let breath = 0.80 + 0.13 * sin(t * 2.1) + 0.07 * sin(t * 5.3 + 1.0);
    let way = select(-1.0, 1.0, shine.b >= 0.5 * shine.g);
    let flow = vec2<f32>(px.x * 5.0 - way * t * 1.9, px.y * 17.0 + 0.5 * sin(px.x * 7.0 + t));
    let threads = noise(flow) * 0.65 + noise(flow * 2.3 + 11.0) * 0.35;
    let spark = smoothstep(0.86, 0.96, noise(vec2<f32>(px.x * 26.0 - way * t * 9.0, px.y * 30.0)));
    let glow = shine.r * breath + shine.g * (0.25 + 1.25 * threads * threads + 1.5 * spark);
    let lit = clamp(glow * flare, 0.0, 2.0);
    let white = vec3<f32>(1.0) * smoothstep(0.75, 1.9, lit) * 0.7;
    let light = (scene.light.rgb + white) * lit;

    // Light over what is drawn adds to it; where nothing is, it hides as much as it is bright.
    let alpha = clamp(cover + (1.0 - cover) * min(lit, 1.0), 0.0, 1.0);
    if (alpha <= 0.0) {
        return vec4<f32>(0.0);
    }
    let sum = color * cover + light * mix(1.0, 0.75, cover);
    return vec4<f32>(sum / alpha, alpha * come * scene.motion.y);
}
