// The border of the area a controller's player has chosen (`border.rs`): lying on the area, dashes
// of light running round its edge on a dark seat, which tells them from a bright map, with light
// falling inwards from them and a wave running in as the area is chosen; and standing on its edge,
// a low curtain of light, brighter over the dashes.
//
// Each mesh's second texture coordinates run once round the outline (`x`, 0 to 1); its first's `y`
// runs across the border from its outer side to its inner one, or up the curtain from its foot.
// The output is premultiplied: what is light alone has no alpha, and the dark seat only alpha.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::globals;

struct Border {
    // The dashes' light, linear, and how many of them run round the outline.
    line: vec4<f32>,
    // The light round them, and when the area was chosen, by `globals.time`.
    glow: vec4<f32>,
    // How far out over the edge the border reaches, and how far in, in metres.
    reach: vec4<f32>,
    // 0 for what lies on the area, 1 for the curtain.
    part: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> border: Border;

const TAU: f32 = 6.28318530718;
// The clock goes round after an hour, as Bevy's does.
const HOUR: f32 = 3600.0;
// The middle of the dashes, in from the edge, and half their width, in metres.
const LINE_AT: f32 = 0.0012;
const LINE_HALF: f32 = 0.0021;
// How many dashes pass a place in a second, and how much of its room a dash takes.
const PACE: f32 = 0.9;
const FILLED: f32 = 0.66;
// How long the wave takes to run in, in seconds.
const WAVE: f32 = 0.45;

// How much of a dash there is at a share `round` of the way round: 0 between two, soft-ended.
fn dash(round: f32) -> f32 {
    let place = fract(round * border.line.w - globals.time * PACE);
    return smoothstep(0.0, 0.07, place) * smoothstep(FILLED + 0.07, FILLED, place);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let round = in.uv_b.x;
    let v = clamp(in.uv.y, 0.0, 1.0);
    let age = fract((globals.time - border.glow.w) / HOUR) * HOUR;
    let fresh = exp(-age * 3.5);
    let on = dash(round);
    let breath = 0.88 + 0.12 * sin(globals.time * TAU * 0.6);

    if border.part.x > 0.5 {
        // The curtain: gone well before its top, and higher for a moment as the area is chosen.
        let fall = pow(1.0 - v, 2.6 - 1.4 * fresh);
        let light = border.glow.rgb * (0.2 + 0.6 * on + 0.7 * fresh) * fall * breath;
        return vec4<f32>(light, 0.0);
    }

    // How far in from the edge this is, in metres.
    let d = mix(-border.reach.x, border.reach.y, v);
    // Out at either side of the border, whatever is on it.
    let sides = smoothstep(-border.reach.x, -border.reach.x * 0.4, d) * smoothstep(1.0, 0.8, v);
    let line = smoothstep(LINE_HALF, LINE_HALF * 0.45, abs(d - LINE_AT));
    let seat = smoothstep(0.0055, 0.0018, abs(d - LINE_AT));
    let inwards = exp(-max(d, 0.0) / (border.reach.y * 0.3));
    // The wave: a soft crest running in from the edge once.
    let crest = clamp(age / WAVE, 0.0, 1.0);
    let wave = exp(-pow((v - crest) * 5.0, 2.0)) * (1.0 - crest);

    var light = border.line.rgb * line * (0.16 + 0.84 * on);
    light += border.glow.rgb * (inwards * 0.5 * breath + wave * 1.1) * step(0.0, d);
    // The light inwards lies in a shade of its own, or a bright map would drown it.
    let shade = 0.5 * exp(-max(d, 0.0) / (border.reach.y * 0.45)) * step(0.0, d);
    let dark = max(0.85 * seat, shade) * (1.0 - line * on);
    return vec4<f32>(light * sides, dark * sides);
}
