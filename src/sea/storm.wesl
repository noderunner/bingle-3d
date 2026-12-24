// What falls and flies in a storm over an area (`sea.rs`): rain and where it lands, the spray
// what rises throws up, the water that runs off it, and the drops it flings from it as it wakes. One mesh
// of quads, each placed here from numbers of its own and the scene's clock, turned to the eye. All of it
// lands in the area.
//
// A quad's position is three numbers of its own (0 to 1); its first texture coordinates which
// corner this is (0 or 1 each way); its second, what kind it is of (`KIND_...`) and a fourth
// number of its own.

import bevy_pbr::render::{
    mesh_functions,
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

struct Storm {
    // The clock in seconds; how hard it rains (0 to 1); and, last, the flash.
    now: vec4<f32>,
    // Half how far it rains (x, z), from how high, and how far the wind carries it falling.
    falls: vec4<f32>,
    // The rain's middle (x, z) from the foot of what rises; how far out that reaches; how tall
    // it is.
    middle: vec4<f32>,
    // How high the water stands; when it starts to rise, has risen, and wakes.
    rises: vec4<f32>,
    // Its light, linear; and the most the spray may be (0 once it is cut short).
    light: vec4<f32>,
    // Where the first corner (x, z) of its area's distances is from its foot, and how far they reach.
    lies: vec4<f32>,
    // How deep in the area any place of it lies, how far from the foot the farthest is, and how high over
    // that the air is clear of what stands beside it, in metres.
    keeps: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> storm: Storm;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var inside_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var inside_sampler: sampler;

// How far a place (x, z from the foot) is inside the area it is all kept inside, in metres: 0 outside.
fn inside_area(place: vec2<f32>) -> f32 {
    let at = (place - storm.lies.xy) / storm.lies.zw;
    return textureSampleLevel(inside_texture, inside_sampler, at, 0.0).r * storm.keeps.x;
}

// How much of what flies there is drawn: all of it over what stands beside the area, and lower only what
// is inside it.
fn kept(at: vec3<f32>) -> f32 {
    return max(smoothstep(0.75, 1.0, at.y / storm.keeps.z), smoothstep(0.0, 0.002, inside_area(at.xz)));
}

struct Drop {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // How much of it is seen, and its kind.
    @location(1) @interpolate(flat) seen: vec2<f32>,
}

const TAU: f32 = 6.28318530718;
const KIND_RAIN: f32 = 0.0;
const KIND_LANDS: f32 = 1.0;
const KIND_SPRAY: f32 = 2.0;
const KIND_RUNS: f32 = 3.0;
// How fast the rain falls: slower than it would here, as what is very large seems to. (What it
// throws up falls as slowly, all of it in proportion to how tall it is.)
const FALLS: f32 = 1.25;

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21));
    let r = q + dot(q, q + 45.32);
    return fract(r.x * r.y);
}

@vertex
fn vertex(vertex_in: Vertex) -> Drop {
    var out: Drop;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    let own = vertex.position;
    let kind = vertex.uv_b.x;
    let who = vertex.uv_b.y;
    let corner = vertex.uv * 2.0 - 1.0;
    let t = storm.now.x;

    // Its middle, which way it is long, how long and how wide, and how much of it is seen.
    var at = vec3<f32>(0.0);
    var along = vec3<f32>(0.0, 1.0, 0.0);
    var long = 0.001;
    var wide = 0.001;
    var seen = 0.0;
    var flat_down = false;

    let reach = storm.middle.z;
    let tall = storm.middle.w;
    let water = storm.rises.x;
    if kind < KIND_LANDS + 0.5 {
        let takes = storm.falls.z / FALLS;
        let turns = t / takes + own.y;
        let round = floor(turns);
        let f = fract(turns);
        let x = fract(own.x + hash(vec2<f32>(round, who)) * 7.0) * 2.0 - 1.0;
        let z = fract(own.z + hash(vec2<f32>(who, round)) * 7.0) * 2.0 - 1.0;
        at = vec3<f32>(storm.middle.x + x * storm.falls.x, 0.0, storm.middle.y + z * storm.falls.y);
        seen = step(who, storm.now.y) * step(0.0006, inside_area(at.xz));
        if kind < 0.5 {
            let gust = storm.falls.w * (0.8 + 0.4 * own.x);
            at.y = storm.falls.z * (1.0 - f);
            at.x += gust * (f - 1.0);
            along = normalize(vec3<f32>(gust, -storm.falls.z, 0.0));
            long = 0.011 + 0.012 * own.z;
            wide = 0.00032;
            seen *= 0.5 * smoothstep(0.0, 0.12, f);
        } else {
            // A ring where a drop lands, spreading.
            at.y = 0.0006;
            flat_down = true;
            let ring = fract(turns * 2.0);
            long = mix(0.0006, 0.0045, ring);
            wide = long;
            seen *= 0.55 * (1.0 - ring) * (1.0 - ring);
        }
    } else {
        var born = 0.0;
        var life = 0.0;
        var start = vec3<f32>(0.0);
        var speed = vec3<f32>(0.0);
        if kind < KIND_SPRAY + 0.5 {
            life = 0.55 + 0.35 * own.y;
            let round = floor(t / life + who);
            born = (round - who) * life;
            let a = TAU * fract(own.x + round * 0.618);
            let far = hash(vec2<f32>(round, own.z));
            let way = vec3<f32>(cos(a), 0.0, sin(a));
            // Hardest as it breaks the water, and again as the last of it comes clear.
            let much = smoothstep(storm.rises.y - 0.1, storm.rises.y + 0.35, born)
                * (1.0 - smoothstep(storm.rises.z - 0.2, storm.rises.z + 0.5, born));
            start = way * reach * (0.55 + 0.5 * far) + vec3<f32>(0.0, water, 0.0);
            speed = (way * (0.5 + 1.7 * far) + vec3<f32>(0.0, 2.2 + 3.6 * own.z * much, 0.0)) * tall;
            seen = 0.8 * step(who, much) * storm.light.w;
        } else if kind < KIND_RUNS + 0.5 {
            life = 0.42 + 0.3 * own.y;
            let round = floor(t / life + who);
            born = (round - who) * life;
            let up = clamp((born - storm.rises.y) / (storm.rises.z - storm.rises.y), 0.0, 1.0);
            let a = TAU * fract(own.x + round * 0.618);
            let h = hash(vec2<f32>(round, own.x)) * tall * up;
            start = vec3<f32>(cos(a), 0.0, sin(a)) * reach * (0.25 + 0.6 * own.z) + vec3<f32>(0.0, h, 0.0);
            speed = vec3<f32>(0.0, -0.5 * tall, 0.0);
            let much = up * (1.0 - smoothstep(storm.rises.w + 0.3, storm.rises.w + 2.0, born));
            seen = 0.6 * step(who, much) * storm.light.w;
        } else {
            // Flung from it all at once as it wakes.
            life = 0.7 + 0.5 * own.y;
            born = storm.rises.w + 0.06 * who;
            let a = TAU * own.x;
            let way = vec3<f32>(cos(a), 0.0, sin(a));
            start = way * reach * (0.3 + 0.6 * who) + vec3<f32>(0.0, tall * (0.35 + 0.6 * own.z), 0.0);
            speed = (way * (3.2 + 5.2 * who) + vec3<f32>(0.0, 1.2 + 3.2 * own.y, 0.0)) * tall;
            seen = 0.85 * step(born, t) * step(t, born + life) * storm.light.w;
        }
        let age = max(t - born, 0.0);
        let pull = 15.0 * tall;
        at = start + speed * age - vec3<f32>(0.0, 0.5 * pull * age * age, 0.0);
        let now = speed - vec3<f32>(0.0, pull * age, 0.0);
        along = normalize(now + vec3<f32>(0.0, 1e-4, 0.0));
        wide = tall * (0.0030 + 0.0065 * who * who);
        long = wide * (1.0 + length(now) / tall * 0.32);
        seen *= 1.0 - smoothstep(0.6, 1.0, age / life);
        seen *= step(0.0004, at.y) * kept(at);
    }

    let centre = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(at, 1.0)).xyz;
    let to_eye = normalize(view.world_position - centre);
    // Nothing right before the eye.
    seen *= smoothstep(0.07, 0.17, distance(view.world_position, centre));
    var world = centre;
    if flat_down {
        world += vec3<f32>(corner.x * wide, 0.0, corner.y * long);
    } else {
        // Never thinner than the eye can make out: a line a pixel wide, fainter instead.
        let apart = length(view.world_position - centre);
        let least = apart * 0.00045;
        seen *= clamp(wide / least, 0.35, 1.0);
        let side = normalize(cross(along, to_eye));
        world += side * corner.x * max(wide, least) + along * corner.y * max(long, least);
    }
    out.position = position_world_to_clip(world);
    if seen <= 0.001 {
        // Nothing of it: behind the eye, where nothing is drawn.
        out.position = vec4<f32>(0.0, 0.0, -1.0, 0.0);
    }
    out.uv = corner;
    out.seen = vec2<f32>(seen, kind);
    return out;
}

@fragment
fn fragment(in: Drop) -> @location(0) vec4<f32> {
    let kind = in.seen.y;
    let r = length(in.uv);
    var shape = 0.0;
    var light = 1.0;
    if kind < 0.5 {
        shape = (1.0 - in.uv.x * in.uv.x) * smoothstep(1.0, 0.2, abs(in.uv.y));
        light = 0.75;
    } else if kind < KIND_LANDS + 0.5 {
        shape = smoothstep(0.55, 0.8, r) * smoothstep(1.0, 0.85, r);
        light = 0.85;
    } else {
        shape = smoothstep(1.0, 0.35, r);
    }
    let hides = shape * in.seen.x;
    let color = storm.light.rgb * light * (1.0 + storm.now.w * 1.8);
    return vec4<f32>(color * hides, hides * 0.8);
}
