// What flies in a blizzard (`blizzard.rs`): the flakes, which wheel round what awakens and up, drawn out
// along the way they go; and its two eyes, which burn through the snow before them. One mesh of quads,
// each placed here from numbers of its own and the scene's clock.
//
// A quad's position is three numbers of its own (0 to 1); its first texture coordinates which
// corner this is (0 or 1 each way); its second its kind (`KIND_...`) and a fourth number.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Drift {
    // Where the foot of what awakens is in the world, and the clock in seconds.
    foot: vec4<f32>,
    // How far that reaches and how tall it is, how far the column of snow does, and how high that is.
    size: vec4<f32>,
    // How much snow flies, how much lies, how far it is torn open, and how bright the eyes burn.
    level: vec4<f32>,
    // Where its eyes are from its foot, and whether each is there (1).
    eyes: array<vec4<f32>, 2>,
    // Their light, linear.
    glow: vec4<f32>,
    // Where the first corner (x, z) of its area's distances is from its foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place of it lies, how far from the foot the farthest is, and how high over
    // that the air is clear of what stands beside it, in metres.
    keeps: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> drift: Drift;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var noise_texture: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var noise_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var inside_sampler: sampler;

// How far a place of the world (x, z) is inside the area it is all kept inside, in metres: 0 outside.
fn inside_area(place: vec2<f32>) -> f32 {
    let at = (place - drift.foot.xz - drift.lies.xy) / drift.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * drift.keeps.x;
}

fn noise(p: vec3<f32>) -> f32 {
    return textureSampleLevel(noise_texture, noise_sampler, p, 0.0).r;
}

struct Flake {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // How much of it is seen, and its kind.
    @location(1) @interpolate(flat) seen: vec2<f32>,
}

const TAU: f32 = 6.28318530718;
const KIND_FLAKE: f32 = 0.0;
const LIGHT: vec3<f32> = vec3<f32>(0.80, 0.90, 1.0);

// How much of what flies there (in the world) is drawn: all of it over what stands beside the area, and
// lower only what is inside it.
fn kept(place: vec3<f32>) -> f32 {
    let over = smoothstep(0.75, 1.0, (place.y - drift.foot.y) / drift.keeps.z);
    return max(over, smoothstep(0.0, 0.003, inside_area(place.xz)));
}

@vertex
fn vertex(vertex_in: Vertex) -> Flake {
    var out: Flake;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let own = vertex.position;
    let kind = vertex.uv_b.x;
    let who = vertex.uv_b.y;
    let corner = vertex.uv * 2.0 - 1.0;
    let t = drift.foot.w;
    let tall = drift.size.y;
    let wide = drift.size.z;
    let high = drift.size.w;
    out.uv = corner;
    out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    out.seen = vec2<f32>(0.0, kind);

    if kind > KIND_FLAKE + 0.5 {
        // An eye, by which half of its row it is in; a little before the face.
        let eye = drift.eyes[i32(who * 2.0)];
        let burns = drift.level.w * eye.w;
        if burns <= 0.002 {
            return out;
        }
        let middle = drift.foot.xyz + eye.xyz;
        let to_view = normalize(view.world_position - middle);
        let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), to_view));
        let over = cross(to_view, side);
        let half = 0.42 * tall;
        out.position = position_world_to_clip(middle + to_view * 0.03 * tall + (side * corner.x + over * corner.y) * half);
        out.seen = vec2<f32>(burns, kind);
        return out;
    }

    // Round and up, each at its own pace, the nearer to the middle the faster; flung out as it is torn open.
    let round = sqrt(own.z);
    let out_to = wide * (0.25 + 1.15 * round) * (1.0 + 0.9 * drift.level.z * own.y);
    let turns = (2.9 - 1.3 * round) * (0.75 + 0.5 * who);
    let a = TAU * own.x + t * turns;
    let climbs = 0.10 + 0.22 * own.y;
    let k = fract(who * 7.31 + t * climbs);
    let heaves = 0.05 * tall * sin(t * 2.0 * who + 20.0 * own.x);
    let at = vec3<f32>(cos(a) * out_to, k * high * 1.1 + heaves + 0.002, sin(a) * out_to);
    let flies = vec3<f32>(-sin(a) * out_to * turns, high * climbs, cos(a) * out_to * turns);

    let centre = drift.foot.xyz + at;
    let apart = distance(view.world_position, centre);
    let to_eye = (view.world_position - centre) / apart;
    // Nothing right before the eye, nor at the ends of its way.
    var seen = step(own.y * 0.98 + 0.01, drift.level.x) * smoothstep(0.05, 0.16, apart);
    seen *= smoothstep(0.0, 0.06, k) * (1.0 - smoothstep(0.7, 1.0, k)) * kept(centre);
    let least = apart * 0.0006;
    let size = 0.00028 + 0.0005 * own.z * who;
    let broad = max(size, least);
    seen *= clamp(size / least, 0.3, 1.0);
    if seen <= 0.002 {
        return out;
    }
    // Drawn out by how far it flies while an eye takes it in.
    let long = broad + length(flies) * 0.026;
    let side = normalize(cross(flies, to_eye));
    out.position = position_world_to_clip(centre + side * corner.x * broad + normalize(flies) * corner.y * long);
    out.seen = vec2<f32>(seen, kind);
    return out;
}

@fragment
fn fragment(in: Flake) -> @location(0) vec4<f32> {
    if in.seen.y > KIND_FLAKE + 0.5 {
        // An ember, and what of its light the snow round it takes, which comes and goes with that.
        let r = length(in.uv);
        let veil = noise(vec3<f32>(in.uv * 0.22 + vec2<f32>(0.5 * drift.foot.w, 0.0), 0.1 * drift.foot.w));
        let ember = exp(-pow(r / 0.045, 2.0)) * mix(0.55, 1.1, veil);
        let halo = (0.75 / (1.0 + pow(r / 0.095, 2.0)) + 0.10 * exp(-2.5 * r)) * mix(0.6, 1.2, veil) * (1.0 - smoothstep(0.35, 1.0, r));
        let light = drift.glow.rgb * (ember * 2.6 + halo) + vec3<f32>(1.0, 0.75, 0.55) * ember * ember * 1.3;
        return vec4<f32>(light * in.seen.x, 0.0);
    }
    let shape = (1.0 - in.uv.x * in.uv.x) * smoothstep(1.0, 0.1, abs(in.uv.y));
    let hides = shape * in.seen.x * 0.50;
    return vec4<f32>(LIGHT * hides, hides);
}
