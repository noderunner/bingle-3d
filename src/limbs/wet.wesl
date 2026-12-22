// What is wet and alive about a seat (`limbs.rs`): a `StandardMaterial` lit as Bevy lights one,
// with a film of slime running down it. The film stands in rivulets that creep downwards: under
// them the skin is darker and as smooth as glass, and between them only damp. The room's lamps
// glint on it in hard-edged strokes, as a cel is inked, which break and join as the rivulets go
// and the limb moves; and its outline catches a little of the light. The slime that hangs about
// it is drawn by this too: seen through where it is thin, and not where it shines.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    mesh_view_bindings as view_bindings,
};

struct Wet {
    // The lamps that glint on it: where each is in the world, and how strongly.
    lamps: array<vec4<f32>, 4>,
    // What a glint looks like, linear, and how bright it is (w).
    light: vec4<f32>,
    // How fast the film runs (x: 1 as it is drawn, 0 still), how much of it there is (y, 0 to 1),
    // and whether this is slime itself (z, 0 or 1).
    film: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> wet: Wet;

// How many rivulets lie to a metre, how drawn out they are, and how fast they creep (metres a
// second); how proud of the skin they stand, in metres.
const ACROSS: f32 = 27.0;
const DRAWN: f32 = 0.22;
const CREEPS: f32 = 0.035;
const PROUD: f32 = 0.0085;

fn hash(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let e = vec2<f32>(0.0, 1.0);
    return mix(
        mix(mix(hash(i + e.xxx), hash(i + e.yxx), u.x), mix(hash(i + e.xyx), hash(i + e.yyx), u.x), u.y),
        mix(mix(hash(i + e.xxy), hash(i + e.yxy), u.x), mix(hash(i + e.xyy), hash(i + e.yyy), u.x), u.y),
        u.z
    );
}

// How thick the film is at a point of the world, from 0 to 1.
fn thick(at: vec3<f32>) -> f32 {
    let down = at.y + view_bindings::globals.time * wet.film.x * CREEPS;
    // Bent a little, so that no rivulet runs straight.
    let bent = at + vec3<f32>(sin(at.y * 23.0), 0.0, cos(at.y * 19.0)) * 0.006;
    let a = noise(vec3<f32>(bent.x, down * DRAWN, bent.z) * ACROSS);
    let b = noise(vec3<f32>(bent.x + 3.7, down * DRAWN * 1.7, bent.z) * ACROSS * 2.3);
    return smoothstep(0.40, 0.72, a * 0.72 + b * 0.28 + (wet.film.y - 0.5) * 0.4);
}

// A step from 0 to 1 at `edge`, softened over a pixel or so, as a cel's ink meets its paint.
fn inked(x: f32, edge: f32) -> f32 {
    let soft = max(fwidth(x) * 1.2, 1e-4);
    return clamp((x - edge) / soft + 0.5, 0.0, 1.0);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let slime = wet.film.z;
    let at = in.world_position.xyz;
    let skin = normalize(pbr_input.world_normal);

    // The film, and which way its surface looks: the skin's own fine grain is under it.
    let e = 0.0022;
    let side = normalize(cross(skin, select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(skin.y) > 0.9)));
    let up = cross(side, skin);
    let h = thick(at);
    let slope = vec2<f32>(thick(at + side * e) - h, thick(at + up * e) - h) / e * PROUD * mix(1.0, 0.45, slime);
    let film = normalize(mix(skin, pbr_input.N, 0.25) - side * slope.x - up * slope.y);
    let run = smoothstep(0.25, 0.6, h);

    let dry = pbr_input.material.base_color.rgb;
    pbr_input.material.base_color = vec4<f32>(
        mix(dry, dry * dry * 1.25 + dry * 0.28, run * 0.75 * (1.0 - slime)),
        pbr_input.material.base_color.a
    );
    pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, 0.12, run);
    pbr_input.N = normalize(mix(pbr_input.N, film, max(run, slime)));
    pbr_input.clearcoat_N = film;

    // The lamps' glints: a stroke, and a paler and broader one round it.
    let eye = normalize(view_bindings::view.world_position.xyz - at);
    var glint = 0.0;
    for (var i = 0; i < 4; i++) {
        let lamp = wet.lamps[i];
        if lamp.w <= 0.0 {
            continue;
        }
        let to = normalize(lamp.xyz - at);
        let half_way = normalize(to + eye);
        let shines = dot(film, half_way);
        let faces = smoothstep(0.0, 0.12, dot(skin, to));
        // A strand is thin and bends sharply: its glint is as much broader.
        glint += (inked(shines, mix(0.990, 0.955, slime)) * 0.90
            + inked(shines, mix(0.968, 0.88, slime)) * 0.16) * faces * lamp.w;
    }
    glint = min(glint, 1.3);
    let edge = 1.0 - max(dot(film, eye), 0.0);
    let rim = inked(edge, mix(0.80, 0.62, slime)) * mix(0.05, 0.10, slime);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color += vec4<f32>(wet.light.rgb * wet.light.w * (glint + rim), 0.0);
    // Clear in the middle, where it is looked through, and closing towards its outline.
    let seen = out.color.a * (0.45 + 1.3 * edge * edge + 0.35 * run) + glint * 0.9 + rim * 2.0;
    out.color.a = mix(out.color.a, clamp(seen, 0.0, 1.0), slime);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
