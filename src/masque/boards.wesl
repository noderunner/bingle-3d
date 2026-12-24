// The boards of the stage a masque is played on (`masque.rs`): old planks laid toward whoever looks, lit
// by the footlights and what falls through the opening; the trap in them, whose two leaves slide aside;
// and beyond the stage the dark of the pit, as far as its area reaches.

import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::view,
};

struct Masque {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, on the stage, and when the sign burns.
    size: vec4<f32>,
    // The way the stage is turned (x, z), how tall what awakens is by itself, and how much of the
    // boards is laid.
    front: vec4<f32>,
    // The opening the curtain hangs in: half how wide, how high, how far behind the foot; and how
    // far up the stage is.
    opening: vec4<f32>,
    // How far the curtain is parted, how far the trap is open, how much smoke there is, and what is
    // left of all of it.
    comes: vec4<f32>,
    // How bright the footlights are, the beams, the sign and the eyes.
    light: vec4<f32>,
    // The curtain's cloth, linear, and how bright the light is that what awakens grows in.
    cloth: vec4<f32>,
    // The sign's light, linear, and how far it reaches.
    sign: vec4<f32>,
    // Where the eyes of what awakens are from its foot (0 for the fourth: none).
    eyes: array<vec4<f32>, 2>,
    // Where the first corner (x, z) of its area's distances is from its foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place of it lies, how far from the foot the farthest is, and how high over
    // that the air is clear of what stands beside it, in metres.
    keeps: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> masque: Masque;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

// How far a place of the world (x, z) is inside the area it is all kept inside, in metres: 0 outside.
fn inside_area(place: vec2<f32>) -> f32 {
    let at = (place - masque.foot.xz - masque.lies.xy) / masque.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * masque.keeps.x;
}

const PIT: vec3<f32> = vec3<f32>(0.0022, 0.0015, 0.0013);
const WOOD: vec3<f32> = vec3<f32>(0.105, 0.052, 0.022);

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// A number of its own for each whole number (0 to 1).
fn chance(n: f32) -> f32 {
    return fract(sin(n * 78.233 + 11.7) * 43758.547);
}

// A place from the foot in the world's frame, in the stage's own.
fn on_stage(p: vec3<f32>) -> vec3<f32> {
    let front = masque.front.xy;
    return vec3<f32>(front.y * p.x - front.x * p.z, p.y, front.x * p.x + front.y * p.z);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let world = in.world_position.xyz - masque.foot.xyz;
    let within_area = inside_area(in.world_position.xz);
    if within_area <= 0.0 {
        discard;
    }
    let p = on_stage(world);
    let t = masque.foot.w;
    let reach = masque.size.x;
    let tall = masque.size.y;
    let laid = masque.front.w;
    let q = p.xz / tall;
    let r = length(q);
    let great = noise(vec3<f32>(world.xz * 2.2, 0.3));
    let fine = noise(vec3<f32>(world.xz * 9.0, 0.02 * t));
    // It runs out from the middle, and goes the same way.
    let far = max(masque.keeps.y / tall, 1.4);
    var hides = smoothstep(0.0, 0.10, laid * (far + 0.8) - r + (great - 0.5) * 1.2 - 0.4 * (1.0 - laid)) * smoothstep(0.0, 0.05, laid);
    // The pit thins out to the area's outline; the planks go on to it.
    let ends = 0.05 * max(abs(q.x) - 1.27, abs(q.y - 0.05) - 0.95) / 0.05;
    hides *= smoothstep(0.0, mix(0.0008, 0.006, smoothstep(-0.02, 0.05, ends)), within_area + 0.002 * (great - 0.5));
    if hides <= 0.002 {
        discard;
    }

    // The planks: narrow, toward the house, their ends not in line.
    let wide = 0.085;
    let row = floor(q.x / wide);
    let across = fract(q.x / wide);
    let long = 0.95;
    let along = q.y / long + chance(row) * 7.0;
    let plank = row * 17.0 + floor(along);
    let own = chance(plank);
    let grain = noise(vec3<f32>(q.x * 1.9 + own * 5.0, q.y * 0.16, own * 3.0));
    let streak = noise(vec3<f32>(q.x * 6.5, q.y * 0.35 + own * 9.0, own));
    let gap = min(min(across, 1.0 - across) * wide, min(fract(along), 1.0 - fract(along)) * long * 0.6);
    let seam = smoothstep(0.002, 0.007, gap);
    var wood = WOOD * (0.40 + 0.75 * own) * (0.45 + 0.8 * grain) * (0.72 + 0.5 * streak);
    // Rotten in places, and worn pale where the players stood.
    let rot = smoothstep(0.60, 0.74, noise(vec3<f32>(q * 0.62, 0.8)) + 0.12 * (streak - 0.5));
    wood = mix(wood, vec3<f32>(0.010, 0.012, 0.007), 0.85 * rot);
    wood *= mix(1.0, 1.5, exp(-r * r * 1.6));

    // What falls on them: the footlights, from a line before the stage; the suns through the
    // opening, a long pale shape between the curtain's edges; and the sign's.
    let half = masque.opening.x / tall;
    let behind = masque.opening.z / tall;
    let line = vec2<f32>(max(abs(q.x) - half, 0.0), q.y - 0.86);
    let inner = smoothstep(0.98, 0.84, q.y);
    let foot = vec3<f32>(1.0, 0.56, 0.22) * masque.light.x * (0.85 * inner / (0.22 + 4.5 * dot(line, line)) + 0.02);
    let parted = masque.comes.x * masque.opening.w;
    let spreads = half * parted + 0.22 * (q.y + behind);
    let shaft = smoothstep(0.10, -0.08, abs(q.x) - spreads) * smoothstep(-behind, -behind + 0.05, q.y) * exp(-0.85 * (q.y + behind));
    let suns = vec3<f32>(0.80, 0.62, 0.26) * shaft * parted * 0.75;
    let to_beam = q - vec2<f32>(0.0, 0.02);
    let beam = vec3<f32>(0.95, 0.92, 0.70) * masque.light.y * 0.95 * smoothstep(0.50, 0.36, length(to_beam * vec2<f32>(1.0, 1.15)));
    let sign = masque.sign.rgb * masque.light.z * (1.05 * exp(-0.9 * r) + 0.05);
    // The stage is only so wide: past it, the pit.
    let edge = vec2<f32>(abs(q.x) - half * 1.55, abs(q.y - 0.05) - 0.95);
    let on = 1.0 - smoothstep(0.0, 0.05, max(edge.x, edge.y) + 0.05 * (fine - 0.5));
    var light = foot + suns + beam + sign;
    // What stands on it keeps the footlights from what is behind it.
    let shadow = smoothstep(reach / tall * 1.1, reach / tall * 0.6, abs(q.x) + 0.05 * (fine - 0.5)) * smoothstep(0.1, -0.1, q.y) * smoothstep(masque.size.w - 2.4, masque.size.w - 1.0, t);
    light *= 1.0 - 0.55 * shadow;
    var color = PIT * (0.4 + great) + wood * seam * light * on;
    // Off the stage its light falls a little way, on the floor of the house.
    let spill = foot * 0.9 * exp(-0.5 * max(q.y - 0.9, 0.0)) + sign * 0.55 + vec3<f32>(0.30, 0.19, 0.09) * masque.light.x * exp(-0.55 * r);
    color += wood * seam * spill * (1.0 - on) * (0.35 + 0.65 * great);

    // The trap: two leaves that slide aside from its middle line, and light far down in it.
    let trap = max(reach * 1.32, tall * 0.26) / tall;
    let open = masque.comes.y;
    let box = max(abs(q.x), abs(q.y));
    let frame = 1.0 - smoothstep(0.008, 0.016, abs(box - trap));
    let shows = smoothstep(1.2, 2.0, t);
    color = mix(color, wood * light * 0.25, frame * shows * 0.8);
    let split = 1.0 - smoothstep(0.004, 0.009, abs(q.x));
    let within = step(box, trap);
    color *= 1.0 - 0.85 * split * within * shows * (1.0 - step(0.001, open));
    let gone = step(abs(q.x), trap * open) * within;
    if gone > 0.0 {
        let depth = 1.0 - (trap - box) / trap;
        color = PIT * 0.3 + masque.sign.rgb * 0.055 * depth * depth * (0.6 + 0.8 * fine);
        // The edge of each leaf, in the light.
        color += wood * light * 0.9 * smoothstep(trap * open - 0.018, trap * open - 0.004, abs(q.x));
    }
    return vec4<f32>(color * hides, hides);
}
