// What the player in a headset sees, over the whole window (`eye_mirror.rs`). The picture is an eye's: about
// as high as it is wide, and more than twice as many pixels across as a window has. It has no smaller copies of
// itself (it is copied anew every frame), so one sample of it for each pixel would skip most of it, and every
// edge would shimmer as the head moves: each pixel is the mean of a grid of samples of what it covers.

import bevy_ui_render::ui_vertex_output::UiVertexOutput;

@group(1) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(1) var picture_sampler: sampler;

// How many samples a pixel takes across and down.
const TAPS: i32 = 4;

// How much of the picture is shown, across and down: as much as fills the window without stretching it.
fn shown(window: vec2<f32>, whole: vec2<f32>) -> vec2<f32> {
    let by = window / whole;
    return by / max(by.x, by.y);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let part = shown(in.size, vec2<f32>(textureDimensions(picture)));
    let at = 0.5 + (in.uv - 0.5) * part;
    let across = dpdx(at);
    let down = dpdy(at);
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < TAPS; i++) {
        for (var j = 0; j < TAPS; j++) {
            let o = (vec2<f32>(f32(i), f32(j)) + 0.5) / f32(TAPS) - 0.5;
            sum += textureSampleLevel(picture, picture_sampler, at + o.x * across + o.y * down, 0.0).rgb;
        }
    }
    return vec4<f32>(sum / f32(TAPS * TAPS), 1.0);
}
