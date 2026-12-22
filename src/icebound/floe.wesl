// The ice a piece awakens out of (`icebound.rs`): blocks and splinters of it, a
// `StandardMaterial` lit as Bevy lights one, its paint made here. Where a point lies in the ice
// as it grew comes with the mesh, so that what is painted stays with a block that is thrown.
//
// It is deep blue at its foot and paler toward its top, snow on what faces up, seams of trapped
// air running through it, a pale line along every edge. Cracks run through it from its middle
// out, dark at first and then bright with the light inside; that light shows in the heap too,
// and between its blocks as they come apart.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_view_bindings::view,
};

struct Ice {
    // The clock in seconds, how far it has cracked, how bright its light is, and how far what is
    // left of it has thawed (0 to 1 each).
    now: vec4<f32>,
    // How far the piece in it reaches and how tall it is, how far the area's farthest corner is,
    // and how high over the world's floor the ice stands (metres).
    size: vec4<f32>,
    // Its light, linear.
    glow: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> ice: Ice;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var noise_sampler: sampler;

// Its paint, linear: in its depths, in its body, near its top, and the snow on it.
const DEEP: vec3<f32> = vec3<f32>(0.012, 0.085, 0.21);
const BODY: vec3<f32> = vec3<f32>(0.09, 0.32, 0.52);
const PALE: vec3<f32> = vec3<f32>(0.42, 0.70, 0.84);
const SNOW: vec3<f32> = vec3<f32>(0.74, 0.88, 0.97);
const LUMA: vec3<f32> = vec3<f32>(0.2126, 0.7152, 0.0722);

fn hash3(p: vec3<f32>) -> vec3<f32> {
    let q = vec3<f32>(
        dot(p, vec3<f32>(127.1, 311.7, 74.7)),
        dot(p, vec3<f32>(269.5, 183.3, 246.1)),
        dot(p, vec3<f32>(113.5, 271.9, 124.6)),
    );
    return fract(sin(q) * 43758.5453);
}

// How far a point is from the nearest wall between two cells strewn through space, in cells.
fn walls(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    var first = 8.0;
    var second = 8.0;
    for (var z = -1; z <= 1; z++) {
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                let g = vec3<f32>(f32(x), f32(y), f32(z));
                let d = length(g + hash3(i + g) - f);
                if d < first {
                    second = first;
                    first = d;
                } else if d < second {
                    second = d;
                }
            }
        }
    }
    return second - first;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let at = vec3<f32>(in.uv.x, in.uv_b.x, in.uv.y);
    let edge = in.uv_b.y;
    let reach = ice.size.x;
    let tall = ice.size.y;
    let off = length(at.xz);
    let cracks = ice.now.y;
    let light = ice.now.z;

    let mottle = textureSample(noise_texture, noise_sampler, at * 11.0).r;
    let fine = textureSample(noise_texture, noise_sampler, at * 37.0 + 0.3).r;
    let up = clamp(pbr_input.N.y, 0.0, 1.0);

    // Its depth, told by bands with a soft edge, as the pieces are painted.
    let high = at.y / (0.7 * tall) + 0.5 * (mottle - 0.5) + 0.34 * up;
    var paint = mix(DEEP, BODY, smoothstep(-0.02, 0.26, high));
    paint = mix(paint, PALE, smoothstep(0.52, 0.86, high));
    // Seams of air in it, and planes where it froze to itself.
    let seam = 1.0 - smoothstep(0.012, 0.035, abs(fine - 0.52));
    paint = mix(paint, PALE, 0.55 * seam * smoothstep(0.35, 0.65, mottle));
    // Snow on what faces up, in drifts.
    let snow = smoothstep(0.70, 0.92, up) * smoothstep(0.53, 0.60, mottle + 0.22 * (fine - 0.5));
    paint = mix(paint, SNOW, 0.75 * snow);
    // Its edges catch the light.
    let width = max(fwidth(edge), 1e-4);
    let rim = smoothstep(1.0 - 2.2 * width - 0.05, 1.0 - 0.6 * width, edge) * step(edge, 0.9999);
    paint = mix(paint, SNOW, 0.75 * rim * up);

    // The cracks: each to a wall of its cells once they have run so far, wider toward the middle.
    let runs = cracks * (reach * 3.4) * (0.75 + 0.5 * mottle);
    let there = 1.0 - smoothstep(runs - 0.25 * reach, runs, off);
    let wide = there * (0.035 + 0.11 * cracks * exp(-off / reach));
    let coarse = walls(at / (0.30 * reach) + 0.35 * (vec3<f32>(mottle, fine, mottle) - 0.5));
    let line = there * (1.0 - smoothstep(0.55 * wide, wide, coarse));
    let split = there * (1.0 - smoothstep(0.0, 0.05 + wide, coarse));
    paint = mix(paint, DEEP * 0.35, 0.9 * line);

    pbr_input.material.base_color = vec4<f32>(paint, 1.0);
    pbr_input.material.perceptual_roughness = mix(0.16, 0.7, max(snow, 0.6 * line));

    var out: FragmentOutput;
    let lit = apply_pbr_lighting(pbr_input);
    // Cold in any light: as bright as the room makes it, and in its own color, not a candle's.
    let bright = dot(lit.rgb, LUMA) / (dot(paint, LUMA) + 0.02);
    out.color = vec4<f32>(mix(lit.rgb, paint * bright, 0.85), lit.a);
    // What light comes through it: cold and faint in its depths, whatever the light in it.
    let to_eye = normalize(view.world_position - in.world_position.xyz);
    let thin = pow(1.0 - clamp(dot(pbr_input.N, to_eye), 0.0, 1.0), 3.0);
    var shines = PALE * 0.10 * thin;
    // The light inside: along the cracks, down the walls of the blocks where they come apart,
    // and dimly through the heap, stirring.
    let stirs = 0.82 + 0.18 * sin(ice.now.x * 2.1 + 9.0 * mottle);
    let near = exp(-off * off / (reach * reach * 1.6));
    let inside = near * (1.0 - snow) * (0.4 + 0.6 * mottle);
    let sides = (1.0 - up) * smoothstep(0.5, 0.0, at.y / (0.6 * tall)) * near;
    shines += ice.glow.rgb * light * stirs * (2.6 * line * (0.25 + near) + 0.35 * split * near + 0.22 * inside + 0.8 * sides);
    out.color = vec4<f32>(out.color.rgb + shines, 1.0);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
