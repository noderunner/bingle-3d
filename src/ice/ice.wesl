// Ice over an area of a picture (`ice.rs`): a `StandardMaterial` lit as Bevy lights one, its
// paint and how much of the picture it hides made here. Its field (red: how far in from the
// area's outline a point lies, as a share of the deepest, `reach.x` metres) says where the
// ice is: everything nearer the outline than its front, a ragged line `reach.y` in from it
// while the area is only rimed (`reach.w` 0) and past its middle once it is iced over (1),
// creeping between the two. Just behind the front it is frost, a pale, speckled rime that lets
// the picture through; further behind it, ice: pale blue-white, mottled, cracked into plates
// with deeper blue between them, glinting here and there, shinier than the rime. Nothing lies
// within `reach.z` of the outline: the picture's ink between areas stays clear.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_functions,
    mesh_view_bindings as view_bindings,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> reach: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var field_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var field_sampler: sampler;

// The rime's paint and the ice's (linear), the ice's cracks and its brightest snow, how much of
// the picture each hides, and how rough each is.
const RIME: vec3<f32> = vec3<f32>(0.80, 0.90, 0.97);
const ICE_DEEP: vec3<f32> = vec3<f32>(0.42, 0.66, 0.86);
const ICE_PALE: vec3<f32> = vec3<f32>(0.76, 0.89, 0.98);
const CRACK: vec3<f32> = vec3<f32>(0.16, 0.38, 0.62);
const SNOW: vec3<f32> = vec3<f32>(0.95, 0.98, 1.0);
const RIME_HIDES: f32 = 0.62;
const ICE_HIDES: f32 = 0.88;
const RIME_ROUGH: f32 = 0.8;
const ICE_ROUGH: f32 = 0.22;
// How many features to a metre: the front's raggedness, the rime's grain, the ice's mottling,
// its plates and the finer cracks across them, and the glints.
const RAGGED: f32 = 120.0;
const GRAIN: f32 = 900.0;
const MOTTLE: f32 = 45.0;
const PLATES: f32 = 55.0;
const FINE_CRACKS: f32 = 150.0;
const GLINTS: f32 = 600.0;

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21));
    let r = q + dot(q, q + 45.32);
    return fract(r.x * r.y);
}

fn hash2(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(hash(p), hash(p + vec2<f32>(17.1, 31.7)));
}

// Smooth value noise, 0 to 1.
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let d = hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    var sum = 0.0;
    var amp = 0.5;
    var q = p;
    for (var i = 0; i < 4; i++) {
        sum += amp * noise(q);
        q = q * 2.03 + vec2<f32>(5.2, 1.3);
        amp *= 0.5;
    }
    return sum / 0.9375;
}

// How far a point is from the nearest edge between two cells of a Voronoi pattern, in cells.
fn cracks(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    var nearest = vec2<f32>(0.0);
    var cell = vec2<f32>(0.0);
    var best = 8.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let g = vec2<f32>(f32(x), f32(y));
            let r = g + hash2(i + g) - f;
            let d = dot(r, r);
            if d < best {
                best = d;
                nearest = r;
                cell = g;
            }
        }
    }
    var edge = 8.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let g = cell + vec2<f32>(f32(x), f32(y));
            let r = g + hash2(i + g) - f;
            let apart = r - nearest;
            if dot(apart, apart) > 1e-5 {
                edge = min(edge, dot(0.5 * (nearest + r), normalize(apart)));
            }
        }
    }
    return edge;
}

// A glint's light at a point, at time t: a few tiny points of the ice that flash now and then.
fn glint(p: vec2<f32>, t: f32) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let own = hash(i + vec2<f32>(7.0, 3.0));
    let at = hash2(i) * 0.6 + 0.2;
    let dot_size = 1.0 - smoothstep(0.04, 0.12, length(f - at));
    let flash = pow(max(sin(t * (1.1 + own) + own * 40.0), 0.0), 30.0);
    return dot_size * flash * step(0.8, own);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let deepest = reach.x;
    let rim = reach.y;
    let clear = reach.z;
    let cover = reach.w;
    let d = textureSample(field_texture, field_sampler, in.uv).r * deepest;
    // Where it is on the board, however large its map is drawn (`map_zoom.rs`).
    let m = mesh_functions::get_world_from_local(in.instance_index);
    let turned = transpose(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz));
    let w = (turned * (in.world_position.xyz - m[3].xyz) / dot(m[0].xyz, m[0].xyz)).xz;
    let t = view_bindings::globals.time;

    // The front: a ragged line `rim` in from the outline, or past the middle, as far as it has
    // crept; its edge feathered and grainy, as rime grows.
    let ragged = fbm(w * RAGGED) - 0.5;
    let grain = noise(w * GRAIN);
    let front = mix(rim, deepest + 2.0 * rim, cover) + ragged * rim * 0.9;
    let soft = rim * 0.45;
    let at = d + (grain - 0.5) * rim * 0.25;
    var amount = 1.0 - smoothstep(front - soft, front, at);
    amount *= smoothstep(clear, clear + 0.0004, d);

    // How far behind the front a point is: rime at the front, ice well behind it. Along the rim
    // alone there is a little ice at the outline; once it has crept in, ice nearly everywhere.
    let behind = clamp((front - at) / (rim * 1.6), 0.0, 1.0);
    let solid = smoothstep(0.35, 1.0, behind) * (0.4 + 0.6 * cover);

    // The rime: pale and speckled with its grain.
    let rime = RIME * (0.92 + 0.12 * grain);
    let rime_hides = RIME_HIDES * (0.55 + 0.45 * behind) * (0.7 + 0.3 * noise(w * GRAIN * 0.37));

    // The ice: mottled, cracked into plates, finer cracks across them, snow packed along the
    // outline, and the front a little brighter where it has just come.
    var ice = mix(ICE_DEEP, ICE_PALE, smoothstep(0.3, 0.85, fbm(w * MOTTLE)));
    let plate = cracks(w * PLATES + vec2<f32>(fbm(w * 30.0), fbm(w * 30.0 + 9.0)) * 0.6);
    let plate_line = 1.0 - smoothstep(0.015, 0.06, plate);
    let fine = cracks(w * FINE_CRACKS);
    let fine_line = (1.0 - smoothstep(0.01, 0.035, fine)) * smoothstep(0.45, 0.65, noise(w * 40.0));
    ice = mix(ice, CRACK, max(plate_line * 0.8, fine_line * 0.45));
    let packed = 1.0 - smoothstep(clear, clear + rim * 0.6, d);
    ice = mix(ice, SNOW, packed * 0.55);

    let paint = mix(rime, ice, solid);
    let hides = mix(rime_hides, ICE_HIDES, solid) * amount;
    pbr_input.material.base_color = vec4<f32>(paint, hides);
    pbr_input.material.perceptual_roughness = mix(RIME_ROUGH, ICE_ROUGH, solid);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    // The glints, over the light: a cold white that blooms where the camera blooms.
    let sparkle = glint(w * GLINTS, t) * amount * (0.3 + 0.7 * solid);
    out.color = vec4<f32>(out.color.rgb + SNOW * sparkle * 1.5, max(out.color.a, sparkle));
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
