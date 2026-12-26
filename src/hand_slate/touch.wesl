// The light round what a beam may click on the slate in the hand (`hand_slate/touch.rs`), drawn just over the
// slate's face: a line of light round its edge with two brighter stretches running along it, a halo outside
// that, a wash over it that is brightest under the beam, and a band of light that goes across it once as the
// beam comes onto it. Its light is added to the face (`AlphaMode::Add`), whose words stay readable under it.
//
// The quad's texture coordinates run over what is lit and a margin round it, from its upper left.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::globals;

struct Touch {
    // The light's color, linear.
    paint: vec4<f32>,
    // In the face's pixels: how large what is lit is, how round its corners are, and the margin.
    size: vec4<f32>,
    // Where the beam is on it, from its middle, in pixels (y down).
    beam: vec4<f32>,
    // How far the light has come (0 to 1), how long ago the beam came, in seconds, and how bright a press
    // has it still (0 to 1).
    now: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> touch_light: Touch;

const TAU: f32 = 6.28318530718;
// How wide the line is and how far the halo goes, in pixels.
const LINE: f32 = 1.5;
const HALO: f32 = 3.6;
// How far the light under the beam goes, in pixels.
const POOL: f32 = 46.0;
// How long the band takes to go across, in seconds, and how wide it is, in pixels.
const CROSSES: f32 = 0.42;
const BAND: f32 = 20.0;

// How far `p` is outside a box of this half size with round corners.
fn outside(p: vec2<f32>, half_size: vec2<f32>, round: f32) -> f32 {
    let q = abs(p) - half_size + round;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - round;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let size = touch_light.size.xy;
    let p = (in.uv - 0.5) * (size + 2.0 * touch_light.size.w);
    let off = outside(p, size * 0.5, touch_light.size.z);
    let within = 1.0 - smoothstep(-1.0, 0.5, off);
    let come = touch_light.now.x;
    let press = touch_light.now.z;

    // Two stretches of the edge are brighter, and go round it.
    let round = atan2(p.y / size.y, p.x / size.x) / TAU;
    let runs = 0.62 + 0.38 * cos((round * 2.0 - globals.time * 0.55) * TAU);
    let line = exp(-pow((off + LINE) / LINE, 2.0)) * (0.7 + 0.9 * runs);
    // Nothing of it is left at the quad's own edge.
    let ends = 1.0 - smoothstep(0.55, 1.0, max(off, 0.0) / touch_light.size.w);
    let halo = exp(-max(off, 0.0) / HALO) * (1.0 - within) * 0.5 * ends;

    let from_beam = p - touch_light.beam.xy;
    let pool = exp(-dot(from_beam, from_beam) / (POOL * POOL));
    let wash = within * (0.035 + 0.13 * pool + 0.22 * press);

    // Aslant across it, from its left to its right.
    let gone = touch_light.now.y / CROSSES;
    let reach = size.x + size.y * 0.5 + 4.0 * BAND;
    let at = (p.x + 0.5 * p.y) + reach * 0.5 - gone * reach;
    let band = within * exp(-at * at / (BAND * BAND)) * 0.3 * (1.0 - smoothstep(0.75, 1.0, gone));

    let light = (line * (1.0 + 0.8 * press) + halo + wash + band) * come;
    return vec4<f32>(touch_light.paint.rgb * light, 0.0);
}
