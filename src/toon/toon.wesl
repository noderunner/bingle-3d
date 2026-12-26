// A material drawn flat, as a cel is inked (`toon.rs`): the sun's light on it cut into a few hard
// bands, in place of the smooth falloff a `StandardMaterial` has, over the soft light of the sky
// and the room, and no shine. Its textures and its shadows are a `StandardMaterial`'s, read by
// Bevy's own functions, so a band follows a shadow falling across the piece as it follows the
// piece's own curve.
//
// The light is measured on a plain white surface where the piece is (rough, not metal, nothing
// of its own): what the sun gives it, and what is left of the whole when that is taken away, the
// sky's and the room's. Only the sun's share is cut into bands; the rest changes too slowly over
// a piece to need it.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_view_bindings as view_bindings,
    mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_bindings::mesh,
    shadows,
};
import bevy_render::maths::PI;

struct Toon {
    // How many bands (x, at least 2), and how much of the sun's light the darkest still has (y).
    bands: vec4<f32>,
}

// Where this material's settings are, in the array of every toon material's.
struct ToonIndices {
    toon: u32,
}

// The bands of the material this instance is drawn in.
@if(BINDLESS) {
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<storage> toon_indices: array<ToonIndices>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<storage> toon_array: array<Toon>;

fn bands_of(instance_index: u32) -> vec4<f32> {
    let slot = mesh[instance_index].material_and_lightmap_bind_group_slot & 0xffffu;
    return toon_array[toon_indices[slot].toon].bands;
}
}
@else {
@group(constants::MATERIAL_BIND_GROUP) @binding(50) var<uniform> toon: Toon;

fn bands_of(instance_index: u32) -> vec4<f32> {
    return toon.bands;
}
}

// The band a share of the sun's light (0 to 1) falls in, as the share of it that band is drawn
// with: from `shade` in the darkest to all of it in the lightest. A band's edge is softened over
// a pixel or so, which keeps it from stepping along a line of pixels.
fn band(lit: f32, bands: vec4<f32>) -> f32 {
    let count = max(bands.x, 2.0);
    let shade = bands.y;
    let x = clamp(lit, 0.0, 1.0) * count;
    let soft = max(fwidth(x), 1e-4);
    let step = floor(x) + clamp((fract(x) - (1.0 - soft)) / soft, 0.0, 1.0);
    let k = min(step, count - 1.0);
    return mix(shade, 1.0, k / (count - 1.0));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );
    let albedo = pbr_input.material.base_color;

    // All the light that falls here, on white.
    var white = pbr_input;
    white.material.base_color = vec4<f32>(1.0, 1.0, 1.0, albedo.a);
    white.material.emissive = vec4<f32>(0.0);
    white.material.metallic = 0.0;
    white.material.perceptual_roughness = 1.0;
    white.material.reflectance = vec3<f32>(0.0);
    white.material.clearcoat = 0.0;
    white.material.diffuse_transmission = 0.0;
    white.material.specular_transmission = 0.0;
    let all = apply_pbr_lighting(white).rgb;

    // The sun's: all of it as it would be face on and in the open (`full`), and what reaches
    // here (`lit`).
    let exposure = view_bindings::view.exposure;
    let view_z = dot(vec4<f32>(
        view_bindings::view.view_from_world[0].z,
        view_bindings::view.view_from_world[1].z,
        view_bindings::view.view_from_world[2].z,
        view_bindings::view.view_from_world[3].z
    ), pbr_input.world_position);
    var full = vec3<f32>(0.0);
    var lit = vec3<f32>(0.0);
    for (var i: u32 = 0u; i < view_bindings::lights.n_directional_lights; i = i + 1u) {
        let light = &view_bindings::lights.directional_lights[i];
        var shadow = 1.0;
        if ((pbr_input.flags & MESH_FLAGS_SHADOW_RECEIVER_BIT) != 0u
                && ((*light).flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
            shadow = shadows::fetch_directional_shadow(
                i, pbr_input.world_position, pbr_input.world_normal, view_z, pbr_input.frag_coord.xy
            );
        }
        let facing = max(dot(pbr_input.N, (*light).direction_to_light), 0.0);
        let face_on = (*light).color.rgb * exposure / PI;
        full += face_on;
        lit += face_on * facing * shadow;
    }
    let room = max(all - lit, vec3<f32>(0.0));
    let weight = vec3<f32>(0.2126, 0.7152, 0.0722);
    let sun = dot(full, weight);
    var share = 0.0;
    if (sun > 0.0) {
        share = dot(lit, weight) / sun;
    }

    var out: FragmentOutput;
    let light = room + full * band(share, bands_of(in.instance_index));
    // Its glow as `apply_pbr_lighting` adds it, which `white` left out.
    let glow = pbr_input.material.emissive.rgb * mix(1.0, exposure, pbr_input.material.emissive.a);
    out.color = vec4<f32>(albedo.rgb * light + glow * albedo.a, albedo.a);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
