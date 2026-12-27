// The columns of black rock a piece has slept under (`slumber.rs`), and the ground they came up out of, which
// burns. One mesh, solid, each column moved here up and down and leaned out by numbers of its own; lit as
// anything on the table is, with the light in the cracks between them its own.
//
// A corner is where it is from its column's middle (x, z) and from that one's top (y); its first texture
// coordinates are that middle, from the foot of what awakens; its second a number of the column's own (0 to 1; 2
// more at its foot, 4 more on the ground under them all) and how near the rim of its top it is.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT,
    mesh_view_bindings::view,
    pbr_functions::apply_pbr_lighting,
    pbr_types::pbr_input_new,
};

struct Slumber {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, how far out the columns go, and how high its seat carries it now.
    size: vec4<f32>,
    // The clock of what moves, which stops where the scene is cut short; what is left of all of it; how full of
    // breath the heap is; and how hard what awakens draws its breath (the last three 0 to 1).
    now: vec4<f32>,
    // The light in the cracks, the light as it breathes out, how far its eyes are open (each 0 to 1), and when
    // it lets its breath out.
    goes: vec4<f32>,
    // The way its mouth is from its middle (x, z).
    ahead: vec4<f32>,
    // The light in the cracks, and that of the eyes, linear.
    light: vec4<f32>,
    gaze: vec4<f32>,
    // Where its mouth is from the foot.
    mouth: vec4<f32>,
    // Where its eyes are (0 for the fourth: none).
    eyes: array<vec4<f32>, 2>,
    // Where the first corner (x, z) of the area's distances is from the foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place is, how far its farthest corner is from the foot, and how high over
    // that the air is clear of what stands beside it.
    keeps: vec4<f32>,
    // Of each that stands round it: where (x, z), how thick and how tall it is.
    spots: array<vec4<f32>, 6>,
    // And how much of it is there, how far it leans in, how it is drawn out, and how far its eyes are open.
    oozes: array<vec4<f32>, 6>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> slumber: Slumber;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

const TAU: f32 = 6.28318530718;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// How far inside the area a place is (x, z from the foot), in metres: nothing outside it.
fn inside_area(p: vec2<f32>) -> f32 {
    let at = (p - slumber.lies.xy) / slumber.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * slumber.keeps.x;
}

// When they come up, when they heap themselves up, when the heap opens and when they go (`slumber.rs`).
const GROWS: vec2<f32> = vec2<f32>(0.15, 1.9);
const HEAPS: vec2<f32> = vec2<f32>(0.9, 2.3);
const OPENS: f32 = 4.7;
const CLOSES: f32 = 11.0;
const DOWN: f32 = 1.2;
// How far out the heap goes, against how far what is in it reaches.
const HEAP: f32 = 1.85;

struct Rock {
    @builtin(position) position: vec4<f32>,
    // Where it is from the foot, and how near the rim of its column's top.
    @location(0) at: vec4<f32>,
    @location(1) normal: vec3<f32>,
    // Of its column: where the middle is, a number of its own, and how high its top is.
    @location(2) @interpolate(flat) whose: vec4<f32>,
    // How far under its top it is, how it lies on its column's top (x, z), and 1 on the ground under them all.
    @location(3) own: vec4<f32>,
}

// How far something has come that is let go: all the way, a little too far, and back.
fn springs(since: f32) -> f32 {
    let x = max(since, 0.0) / 0.24;
    return 1.0 - exp(-3.4 * x) * cos(3.3 * x);
}

fn hash(n: f32, k: f32) -> f32 {
    return fract(sin(n * 91.345 + k * 47.853) * 43758.547);
}

// How high the wind of its breath lifts what it goes by, as it goes by there.
fn gust(r: f32) -> f32 {
    let since = slumber.foot.w - slumber.goes.w;
    if since < 0.0 {
        return 0.0;
    }
    let off = (r - since * slumber.size.y * 2.1) / (slumber.size.y * 0.24);
    return exp(-off * off) * exp(-0.9 * since);
}

// How high a column's top is, and how far it leans out for each metre of that.
fn stands(middle: vec2<f32>, own: f32) -> vec2<f32> {
    let reach = slumber.size.x;
    let tall = slumber.size.y;
    let t = slumber.now.x;
    let r = length(middle);
    let k = r / slumber.size.z;
    // It comes up out of the ground, those in the middle first, ragged where they end.
    let starts = GROWS.x + (GROWS.y - GROWS.x - 0.5) * min(k, 1.0) + 0.22 * own;
    let ends = smoothstep(1.02, 0.70, k + 0.30 * (hash(own, 1.0) - 0.5));
    let up = springs(t - starts);
    let low = tall * (0.016 + 0.060 * hash(own, 2.0) * hash(own, 2.0)) * ends;
    // They heap themselves up, and the heap breathes; and before it opens it shakes.
    let far = r / (reach * HEAP);
    // Lower towards the area's outline: heaped up right to it, it would be a wall there.
    let dome = pow(max(1.0 - far * far, 0.0), 0.85) * smoothstep(-tall * 0.03, tall * 0.44, inside_area(middle));
    let heaps = smoothstep(HEAPS.x + 0.35 * own, HEAPS.y - 0.35 + 0.35 * own, t);
    let shakes = smoothstep(OPENS - 0.55, OPENS, t) * (1.0 - smoothstep(OPENS + 0.2, OPENS + 0.9, t));
    let shake = sin(t * 71.0 + own * 90.0) * shakes * 0.010;
    var asleep = low + tall * dome * (0.66 * heaps + 0.17 * (own - 0.5) * heaps + 0.085 * slumber.now.z + shake);
    // It opens, from the middle out: the middle goes down to carry what comes, the rest lean out and sink to
    // steps about it.
    let near = r / reach;
    let opens = smoothstep(OPENS + 0.42 * min(far, 1.0), OPENS + 0.42 * min(far, 1.0) + 0.95, t);
    let lift = slumber.size.w;
    let crown = smoothstep(0.74, 0.95, near) * smoothstep(1.75, 1.12, near);
    let jags = crown * (0.35 + 0.65 * hash(own, 3.0)) * step(0.42, hash(own, 4.0));
    let steps = tall * smoothstep(HEAP + 0.5, 0.9, near) * (0.045 + 0.055 * hash(own, 5.0));
    var awake = low + steps + tall * 0.115 * jags;
    let seat = smoothstep(0.86, 0.70, near);
    awake = mix(awake, lift - 0.0012, seat);
    var high = mix(asleep, awake, opens) * up;
    high += tall * 0.075 * gust(r) * (1.0 - seat) * (0.5 + own) * ends;
    var lean = 0.62 * sin(3.14159 * opens) * exp(-pow((near - 1.35) / 0.6, 2.0)) + 0.16 * opens * crown;
    lean *= (1.0 - seat) * smoothstep(0.004, 0.018, inside_area(middle));
    // They go again, those farthest out first; its seat sinks with it.
    let goes = smoothstep(0.0, 0.85, t - CLOSES - 0.75 * (1.0 - min(k, 1.0)) - 0.15 * own) * (1.0 - seat);
    // What is half under it is the last, once that is down.
    let last = smoothstep(DOWN, DOWN + 0.5, t - CLOSES);
    let gone = max(max(goes, last), 1.0 - slumber.now.y);
    high = mix(high, -0.004, gone);
    return vec2<f32>(high, lean);
}

@vertex
fn vertex(vertex_in: Vertex) -> Rock {
    var out: Rock;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let number = vertex.uv_b.x;
    if number > 3.5 {
        let at = vec3<f32>(vertex.position.x, 0.0007, vertex.position.z);
        out.position = position_world_to_clip(slumber.foot.xyz + at);
        out.at = vec4<f32>(at, 0.0);
        out.normal = vec3<f32>(0.0, 1.0, 0.0);
        out.whose = vec4<f32>(0.0);
        out.own = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        return out;
    }
    let foot = step(1.5, number);
    let own = number - 2.0 * foot;
    let middle = vertex.uv;
    let is = stands(middle, own);
    let y = mix(is.x + vertex.position.y, -0.006, foot);
    let way = middle / max(length(middle), 1e-5);
    var at = vec3<f32>(middle.x + vertex.position.x, y, middle.y + vertex.position.z);
    let over = way * is.y * max(y, 0.0);
    at += vec3<f32>(over.x, 0.0, over.y);
    // Leaned out, its top faces out a little too.
    out.normal = normalize(vertex.normal + vec3<f32>(way.x, 0.0, way.y) * is.y * vertex.normal.y - vec3<f32>(0.0, 1.0, 0.0) * is.y * dot(way, vertex.normal.xz));
    out.position = position_world_to_clip(slumber.foot.xyz + at);
    if is.x < -0.001 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.at = vec4<f32>(at, vertex.uv_b.y);
    out.whose = vec4<f32>(middle, own, is.x);
    out.own = vec4<f32>(is.x - y, vertex.position.x, vertex.position.z, 0.0);
    return out;
}

@fragment
fn fragment(in: Rock) -> @location(0) vec4<f32> {
    let at = in.at.xyz;
    let t = slumber.foot.w;
    let tall = slumber.size.y;
    let r = length(at.xz);
    let light = slumber.light.rgb;
    let glow = slumber.goes.x;
    let passes = gust(r);
    if in.own.w > 0.5 {
        // The ground under them: rock that runs, crusted over; seen only where they have come up.
        let k = r / slumber.size.z;
        let there = smoothstep(0.0002, 0.0015, inside_area(at.xz)) * smoothstep(0.80, 0.62, k)
            * smoothstep(0.05, 0.4, slumber.now.x - GROWS.x - (GROWS.y - GROWS.x - 0.5) * k)
            * (1.0 - smoothstep(0.0, 0.8, slumber.now.x - CLOSES - 0.75 * (1.0 - k))) * slumber.now.y;
        if there < 0.01 {
            discard;
        }
        let runs = noise(vec3<f32>(at.x * 9.0, at.z * 9.0, t * 0.03));
        let crust = noise(vec3<f32>(at.x * 23.0 + 0.4, at.z * 23.0, 0.7 - t * 0.02));
        let hot = 0.35 + 1.5 * smoothstep(0.35, 0.75, runs) * smoothstep(0.75, 0.4, crust);
        let color = (light * hot * 1.6 + vec3<f32>(0.5, 0.22, 0.03) * hot * hot * 0.5) * (glow + 0.8 * passes) + vec3<f32>(0.004);
        return vec4<f32>(color * there, there);
    }
    let own = in.whose.z;
    let below = in.own.x;
    let up = clamp(in.normal.y, 0.0, 1.0);
    // Where it is in its own column, so that what is painted there goes up and down with it.
    let grain = vec3<f32>(in.own.y + own, below, in.own.z + own * 0.7);
    let coarse = noise(grain * 16.0);
    let fine = noise(grain * 61.0);
    // Black rock, paler and browner where the air has had its top; pits in it; no two quite alike.
    var paint = mix(vec3<f32>(0.0085, 0.0105, 0.0150), vec3<f32>(0.020, 0.023, 0.030), coarse) * (0.70 + 0.65 * own);
    let worn = smoothstep(0.55, 0.95, up) * smoothstep(0.30, 0.65, coarse + 0.35 * fine);
    paint = mix(paint, vec3<f32>(0.036, 0.042, 0.052) * (0.6 + 0.7 * own), worn * 0.75);
    paint *= 1.0 - 0.60 * smoothstep(0.60, 0.72, fine) * (0.4 + 0.6 * up);
    // Its edges have been knocked pale.
    let rim = in.at.w;
    let near_top = smoothstep(0.0016, 0.0004, below) * step(up, 0.95);
    paint = mix(paint, vec3<f32>(0.100, 0.112, 0.130), near_top * smoothstep(0.30, 0.55, fine + 0.25 * coarse) * 0.8);
    // It is broken across every so often, as such columns are.
    let joint = fract(below / (tall * 0.085) + own * 7.0 + 0.10 * coarse);
    let split = (1.0 - smoothstep(0.02, 0.06, abs(joint - 0.5))) * (1.0 - up);
    paint *= 1.0 - 0.75 * split;

    var input = pbr_input_new();
    let normal = normalize(in.normal + (vec3<f32>(noise(grain * 47.0), noise(grain * 47.0 + 0.37), noise(grain * 47.0 + 0.71)) - 0.5) * 0.55);
    let world = slumber.foot.xyz + at;
    input.flags = MESH_FLAGS_SHADOW_RECEIVER_BIT;
    input.frag_coord = in.position;
    input.world_position = vec4<f32>(world, 1.0);
    input.world_normal = normalize(in.normal);
    input.N = normal;
    input.V = normalize(view.world_position - world);
    input.material.base_color = vec4<f32>(paint, 1.0);
    input.material.perceptual_roughness = 0.62 - 0.18 * worn;
    input.material.reflectance = vec3<f32>(0.35);
    // Little light comes down between them.
    let deep = smoothstep(0.0, tall * 0.16, below);
    input.diffuse_occlusion = vec3<f32>(1.0 - 0.82 * deep);
    input.specular_occlusion = 1.0 - 0.8 * deep;
    var color = apply_pbr_lighting(input).rgb;

    // The light from under them: up their sides, more the farther down, uneven and stirring; and the rock is
    // hot where it is broken across.
    let stirs = 0.70 + 0.60 * noise(vec3<f32>(at.x * 7.0, at.y * 5.0 - t * 0.10, at.z * 7.0));
    let climbs = smoothstep(tall * 0.02, tall * 0.23, below) * (1.0 - up);
    let deeper = pow(climbs, 2.6) * 0.95 + 0.06 * climbs;
    // Red where there is little of it, as what cools is.
    let hue = light * mix(vec3<f32>(1.0, 0.55, 0.30), vec3<f32>(1.0, 1.0, 1.0), climbs * climbs);
    let lit = (glow * stirs + 0.75 * passes) * smoothstep(1.0, 0.55, r / slumber.size.z)
        // Less where they end at the outline: nothing stands before them there to keep it in.
        * mix(0.22, 1.0, smoothstep(tall * 0.01, tall * 0.13, inside_area(at.xz)));
    color += hue * lit * (deeper + 0.7 * split * smoothstep(0.0, tall * 0.05, below) * climbs);
    // And a little of it on their tops' rims, from the cracks beside them.
    color += light * lit * 0.045 * smoothstep(0.80, 1.0, rim) * up;
    return vec4<f32>(color, 1.0);
}
