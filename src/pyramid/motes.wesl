// What flies in a pyramid of light something awakens within (`pyramid.rs`): dust that hangs in it and drifts
// up; the embers its walls go up in as they burst; the beam its eye looks along; and the light of that eye
// itself, a slit that opens. One mesh of quads, each placed here from numbers of its own and the scene's
// clock, turned to whoever looks.
//
// A quad's position is three numbers of its own (0 to 1); its first texture coordinates which corner this is
// (0 or 1 each way); its second what kind it is of (`KIND_...`) and a fourth number of its own.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Pyramid {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far it reaches and how tall it is, and how far the pyramid reaches to each side at its foot and
    // how high it is.
    size: vec4<f32>,
    // How far in the lines have run over the ground, how much of the pyramid stands, how far cracked it is,
    // and how far what is on the ground has gone out again (each 0 to 1).
    comes: vec4<f32>,
    // The light within, how far open the eye is, how bright its beam, and what is left of all of it (each
    // 0 to 1).
    goes: vec4<f32>,
    // When it bursts, how long the blocks take to lock, how bright the burst is now, and how far the pyramid
    // is turned (radians).
    when: vec4<f32>,
    // The way it looks (1 long).
    way: vec4<f32>,
    // Where its eye is from the foot.
    eye: vec4<f32>,
    // The light of the stones and that of the eye, linear.
    stone: vec4<f32>,
    gaze: vec4<f32>,
    // Where the first corner (x, z) of the area's distances is from the foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place is, how far its farthest corner is from the foot, and how high over
    // that the air is clear of what stands beside it.
    keeps: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> pyramid: Pyramid;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

// How far inside the area a place is (x, z from the foot), in metres: nothing outside it.
fn inside_area(p: vec2<f32>) -> f32 {
    let at = (p - pyramid.lies.xy) / pyramid.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * pyramid.keeps.x;
}

struct Mote {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // Where it is from the foot, and what kind it is of.
    @location(1) at: vec4<f32>,
    // Its light, and how much of it is seen.
    @location(2) @interpolate(flat) lit: vec4<f32>,
}

const TAU: f32 = 6.28318530718;
const KIND_DUST: f32 = 0.0;
const KIND_EMBER: f32 = 1.0;
const KIND_BEAM: f32 = 2.0;

@vertex
fn vertex(vertex_in: Vertex) -> Mote {
    var out: Mote;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let own = vertex.position;
    let kind = vertex.uv_b.x;
    let who = vertex.uv_b.y;
    let corner = vertex.uv * 2.0 - 1.0;
    let t = pyramid.foot.w;
    let reach = pyramid.size.x;
    let tall = pyramid.size.y;
    let half = pyramid.size.z;
    let high = pyramid.size.w;
    let stone = pyramid.stone.rgb;
    let left = pyramid.goes.w;
    let eye = pyramid.eye.xyz;

    if kind > KIND_EMBER + 0.5 {
        let way = pyramid.way.xyz;
        let start = pyramid.foot.xyz + eye;
        let to_eye = normalize(view.world_position - start);
        let square = dot(way, to_eye);
        var world = start;
        var seen = 0.0;
        if kind < KIND_BEAM + 0.5 {
            // The beam: a fan of light, thin at the eye, turned to whoever looks.
            let long = tall * 2.6;
            let along = vertex.uv.x;
            let side = normalize(cross(way, to_eye) + vec3<f32>(0.0, 1e-4, 0.0));
            world = start + way * long * along + side * corner.y * tall * (0.035 + 0.34 * along);
            // Looked down along it, there is no side of it to see.
            seen = pyramid.goes.z * (1.0 - smoothstep(0.80, 0.98, abs(square)));
        } else {
            // The eye: brighter the nearer it looks at whoever looks.
            let opens = pyramid.goes.y;
            let meets = pow(max(square, 0.0), 6.0);
            let large = tall * (0.20 + 0.20 * meets);
            let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye));
            let over = cross(to_eye, side);
            world = start + to_eye * reach * 0.12 + (side * corner.x + over * corner.y) * large;
            seen = opens * (0.35 + 0.65 * meets) * smoothstep(-0.25, 0.25, square);
        }
        out.position = position_world_to_clip(world);
        out.at = vec4<f32>(world - pyramid.foot.xyz, kind);
        out.uv = vec2<f32>(corner.x, corner.y);
        out.lit = vec4<f32>(pyramid.gaze.rgb, seen);
        if seen <= 0.002 {
            out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
        }
        return out;
    }

    let a = TAU * own.x;
    var at = vec3<f32>(0.0);
    var goes = vec3<f32>(0.0);
    var size = 0.0;
    var seen = 0.0;
    var lit = vec3<f32>(0.0);
    if kind < KIND_DUST + 0.5 {
        // Within its walls, slowly up and round.
        let k = fract(t * (0.05 + 0.05 * who) + own.z);
        let room = half * (1.0 - k) * 0.9;
        let turned = a + 0.4 * t * (0.3 + own.y);
        at = vec3<f32>(cos(turned) * room * sqrt(own.y), high * k * 0.96, sin(turned) * room * sqrt(own.y));
        size = 0.00030 + 0.00055 * who * who;
        seen = pyramid.goes.x * smoothstep(0.0, 0.1, k) * (1.0 - smoothstep(0.85, 1.0, k)) * (1.0 - smoothstep(-0.1, 0.4, t - pyramid.when.x));
        lit = stone * (0.5 + 0.9 * who);
    } else {
        // From all over the walls, thrown out, slowed, and up on the heat of it.
        let up = own.y * 0.85;
        let wall = floor(own.x * 4.0) * TAU / 4.0 + pyramid.when.w;
        let along = (fract(own.x * 4.0) * 2.0 - 1.0) * (1.0 - up);
        let faces = vec3<f32>(cos(wall), 0.0, sin(wall));
        let start = (faces * (1.0 - up) + vec3<f32>(-faces.z, 0.0, faces.x) * along) * half + vec3<f32>(0.0, up * high, 0.0);
        let since = t - pyramid.when.x - 0.25 * own.z * own.z;
        let s = max(since, 0.0);
        let slowed = (1.0 - exp(-2.2 * s)) / 2.2;
        let fast = tall * (0.5 + 1.9 * who * own.z);
        let whirls = vec3<f32>(sin(t * 1.9 + 30.0 * own.z), 0.0, cos(t * 1.6 + 30.0 * own.y)) * 0.006 * s;
        at = start + (faces + vec3<f32>(0.0, 0.35, 0.0)) * fast * slowed + whirls + vec3<f32>(0.0, 0.011 * s * s, 0.0);
        goes = faces * fast * exp(-2.2 * s) * 0.018 + vec3<f32>(0.0, 0.0007, 0.0);
        size = 0.00065 + 0.00180 * who * own.y;
        let lives = 1.2 + 2.0 * who;
        let cools = clamp(s / lives, 0.0, 1.0);
        seen = step(0.0, since) * (1.0 - smoothstep(0.55, 1.0, cools)) * left;
        lit = mix(vec3<f32>(1.2, 2.4, 1.3), stone * 1.1, smoothstep(0.0, 0.45, cools));
    }

    // Low down none is past the outline of the area.
    seen *= max(smoothstep(0.0, reach * 0.12, inside_area(at.xz)), smoothstep(pyramid.keeps.z, pyramid.keeps.z + reach * 0.3, at.y));
    let centre = pyramid.foot.xyz + at;
    let apart = distance(view.world_position, centre);
    let to_eye = (view.world_position - centre) / apart;
    // Never smaller than can be drawn steadily; and nothing right before the eye.
    let least = apart * 0.0006;
    let drawn = max(size, least);
    seen *= clamp(size / least, 0.3, 1.0) * smoothstep(0.05, 0.14, apart);
    var side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_eye));
    var over = cross(to_eye, side);
    var long = drawn;
    // What flies is drawn out along its way.
    let flies = goes - to_eye * dot(goes, to_eye);
    if length(flies) > drawn * 0.5 {
        over = normalize(flies);
        side = normalize(cross(over, to_eye));
        long = drawn + length(flies);
    }
    out.position = position_world_to_clip(centre + side * corner.x * drawn + over * corner.y * long);
    if seen <= 0.002 {
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.at = vec4<f32>(at, kind);
    out.uv = corner;
    out.lit = vec4<f32>(lit, seen);
    return out;
}

@fragment
fn fragment(in: Mote) -> @location(0) vec4<f32> {
    let kind = in.at.w;
    if kind < KIND_EMBER + 0.5 {
        let shape = 1.0 - smoothstep(0.35, 1.0, length(in.uv));
        return vec4<f32>(in.lit.rgb * shape * in.lit.w, 0.0);
    }
    let t = pyramid.foot.w;
    if kind < KIND_BEAM + 0.5 {
        let along = in.uv.x * 0.5 + 0.5;
        let across = abs(in.uv.y);
        // Smoke drifts through it, and it ends in none.
        let smoke = noise(in.at.xyz * 9.0 + vec3<f32>(0.0, -t * 0.12, t * 0.05)) * 0.6 + noise(in.at.xyz * 23.0 + vec3<f32>(t * 0.10, 0.0, 0.0)) * 0.4;
        let body = pow(1.0 - across, 1.6) * (0.55 + 0.9 * smoke) * pow(1.0 - along, 1.5) * smoothstep(0.0, 0.03, along);
        let keeps = max(smoothstep(0.0, 0.004, inside_area(in.at.xz)), smoothstep(pyramid.keeps.z, pyramid.keeps.z + pyramid.size.x * 0.3, in.at.y));
        return vec4<f32>(in.lit.rgb * body * keeps * in.lit.w * 0.75, 0.0);
    }
    // A slit of light that widens as the eye opens, and the glow about it.
    let opens = pyramid.goes.y;
    let p = in.uv;
    let glow = exp(-dot(p, p) * 7.0) * (1.0 - smoothstep(0.7, 1.0, length(p)));
    let slit = exp(-pow(p.x / 0.05, 2.0) - pow(p.y / mix(0.05, 0.30, opens), 2.0));
    let rays = exp(-abs(p.y) * 26.0) * exp(-abs(p.x) * 3.6) * (1.0 - smoothstep(0.7, 1.0, abs(p.x)));
    return vec4<f32>(in.lit.rgb * (glow * 0.42 + rays * 0.45 + slit * 0.5) * in.lit.w, 0.0);
}
