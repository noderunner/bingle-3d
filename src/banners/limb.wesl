// A banner's top edge in a look's art (`banners/art.rs`): a picture drawn in greys, its middle
// where the banner's emblem lies, reaching out to either side. Each grey is a step of the seat's
// paint, from its ink to its shine, so one picture is drawn in any seat's; it comes out from
// behind the emblem as the banner shows, each half its far end first, and then it writhes: the
// further from the middle, the more.

import bevy_ui_render::ui_vertex_output::UiVertexOutput;
import bevy_render::globals::Globals;

struct Limb {
    // The seat's paint in five steps, sRGB: what black, the three greys between and white are.
    tones: array<vec4<f32>, 5>,
    // How far out it has come (0 to 1), how shown it is (0 to 1), how far its ends sway (a
    // share of the node's height).
    motion: vec4<f32>,
}

@group(0) @binding(1) var<uniform> globals: Globals;
@group(1) @binding(0) var<uniform> limb: Limb;
@group(1) @binding(1) var picture: texture_2d<f32>;
@group(1) @binding(2) var picture_sampler: sampler;

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

fn to_srgb(c: f32) -> f32 {
    return select(1.055 * pow(max(c, 0.0), 1.0 / 2.4) - 0.055, c * 12.92, c <= 0.0031308);
}

// A grey's paint, linear.
fn painted(grey: f32) -> vec3<f32> {
    let at = clamp(to_srgb(grey), 0.0, 1.0) * 4.0;
    let i = min(u32(at), 3u);
    return to_linear(mix(limb.tones[i].rgb, limb.tones[i + 1u].rgb, at - f32(i)));
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    var light = vec3<f32>(0.0);
    var cover = 0.0;
    // Four samples across the pixel: the picture is made larger than it is drawn, and has no
    // mipmaps.
    for (var k = 0; k < 4; k = k + 1) {
        let off = vec2<f32>(f32(k & 1) - 0.5, f32(k >> 1u) - 0.5) * 0.5 / in.size;
        let p = in.uv + off;
        let side = select(-1.0, 1.0, p.x >= 0.5);
        // How far out of the middle this is on the picture: beyond where it lies while the limb
        // is still coming out.
        let out = abs(p.x - 0.5) * 2.0 + (1.0 - limb.motion.x);
        if (out > 1.0) {
            continue;
        }
        let loose = pow(out, 1.5);
        let sway = sin(out * 6.5 - t * 1.5 + side * 0.8) + 0.35 * sin(out * 14.0 - t * 2.7 - side);
        let at = vec2<f32>(
            0.5 + side * out * 0.5 + 0.0022 * loose * sin(t * 1.1 + side * 1.7),
            p.y - limb.motion.z * loose * sway,
        );
        let c = textureSampleLevel(picture, picture_sampler, at, 0.0);
        light = light + painted(c.r) * c.a;
        cover = cover + c.a;
    }
    if (cover <= 0.0) {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(light / cover, cover * 0.25 * limb.motion.y);
}
