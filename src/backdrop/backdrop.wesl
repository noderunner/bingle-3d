// The sky for a camera whose colors are toned as they are painted (`backdrop.rs`): one triangle over the whole
// picture, behind everything, that looks the sky's cubemap up along each pixel's line of sight.

import bevy_pbr::render::mesh_view_bindings::view;
@if(TONEMAP_IN_SHADER) import bevy_core_pipeline::tonemapping::tone_mapping;

struct Behind {
    // Turns a line of sight to where the sky's cubemap has it.
    turned: mat4x4<f32>,
    // The sky's brightness, in `x`.
    bright: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> behind: Behind;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var sky: texture_cube<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var sky_sampler: sampler;

struct Sight {
    @builtin(position) position: vec4<f32>,
    @location(0) way: vec3<f32>,
}

@vertex
fn vertex(@location(0) corner: vec3<f32>) -> Sight {
    var out: Sight;
    // A camera whose picture is toned afterwards has the sky from Bevy: here all three corners are one point,
    // and nothing is drawn.
    out.position = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    out.way = vec3<f32>(0.0, 0.0, 1.0);
    @if(TONEMAP_IN_SHADER) {
        // At the far plane, which is at nought.
        out.position = vec4<f32>(corner.xy, 0.0, 1.0);
        // On the near plane: the far one is at no distance that can be told.
        let near = view.view_from_clip * vec4<f32>(corner.xy, 1.0, 1.0);
        let way = view.world_from_view * vec4<f32>(near.xyz / near.w, 0.0);
        out.way = (behind.turned * vec4<f32>(way.xyz, 0.0)).xyz;
    }
    return out;
}

@fragment
fn fragment(in: Sight) -> @location(0) vec4<f32> {
    // A cubemap is left-handed.
    let seen = textureSample(sky, sky_sampler, normalize(in.way) * vec3<f32>(1.0, 1.0, -1.0));
    var color = vec4<f32>(seen.rgb * behind.bright.x * view.exposure, 1.0);
    @if(TONEMAP_IN_SHADER) {
        color = tone_mapping(color, view.color_grading);
    }
    return color;
}
