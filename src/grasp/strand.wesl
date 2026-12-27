// The line between a hand and a figure it points at from afar, or a button of a panel (`grasp/strand.rs`): a strand
// of light in the paint of whoever's hand it is, bent up over the table from the fingertip to the figure. Beads of
// light run along it to the hand, the way the figure will come. With the figure taken hold of, or the button
// pressed, it is brighter and thicker and a second strand winds about it, and it trembles the more the tauter it is
// drawn.
//
// The mesh is a band: a vertex's position is how far along the strand it is (0 at the hand, 1 at the figure) and
// which side of it (-1 or 1). It is bent and turned to each eye here. Blended premultiplied, and nearly only
// added.

import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_view_bindings::{globals, view},
    view_transformations::position_world_to_clip,
};

struct Strand {
    // Where it begins, the point it is bent by, and where it ends, in the world.
    start: vec4<f32>,
    over: vec4<f32>,
    end: vec4<f32>,
    // Its light, linear.
    paint: vec4<f32>,
    // How far it is there (0 to 1), how far the figure is taken hold of (0 to 1), how taut it is (0 to 1), and
    // how far its beads have run, in the distance between two.
    now: vec4<f32>,
    // How many of the world's metres one of the player's own is, and how long the strand is in those.
    size: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> strand: Strand;

struct Band {
    @builtin(position) position: vec4<f32>,
    // How far along it is, in the player's metres and as a share of all, and how far off its middle in metres.
    @location(0) at: vec3<f32>,
}

const TAU: f32 = 6.28318530718;
// How far the band goes to each side, and how thick the strand is in it, in the player's metres.
const HALF: f32 = 0.013;
const CORE: f32 = 0.0011;
const HALO: f32 = 0.0045;
// How far apart the beads are, and how far the light about one goes.
const APART: f32 = 0.055;
const ABOUT: f32 = 0.0055;
// How far the second strand winds off the first, and how far it goes for one time round.
const WINDS: f32 = 0.0042;
const ROUND: f32 = 0.11;
// How far it trembles at the most.
const TREMBLES: f32 = 0.0035;

fn bend(t: f32) -> vec3<f32> {
    let a = mix(strand.start.xyz, strand.over.xyz, t);
    let b = mix(strand.over.xyz, strand.end.xyz, t);
    return mix(a, b, t);
}

@vertex
fn vertex(vertex_in: Vertex) -> Band {
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let t = vertex.position.x;
    let real = strand.size.x;
    let long = strand.size.y;
    var middle = bend(t);
    let ahead = normalize(bend(t + 0.01) - bend(t - 0.01) + vec3<f32>(0.0, 1e-6, 0.0));
    let eye = normalize(view.world_position - middle);
    let aside = normalize(cross(ahead, eye) + vec3<f32>(1e-6, 0.0, 0.0));
    // Held at both ends, as a string that is plucked.
    let held = sin(t * 3.14159265);
    let shakes = sin(t * long * 95.0 - globals.time * 61.0) + 0.6 * sin(t * long * 41.0 + globals.time * 83.0);
    middle += cross(aside, ahead) * shakes * held * TREMBLES * strand.now.z * strand.now.y * real;
    var out: Band;
    out.position = position_world_to_clip(middle + aside * vertex.position.y * HALF * real);
    out.at = vec3<f32>(t * long, t, vertex.position.y * HALF);
    return out;
}

@fragment
fn fragment(in: Band) -> @location(0) vec4<f32> {
    let along = in.at.x;
    let off = in.at.z;
    let holds = strand.now.y;
    // It comes out of the fingertip and goes into the figure softly.
    let ends = smoothstep(0.0, 0.03, along) * smoothstep(0.0, 0.03, strand.size.y - along);

    let thick = CORE * (1.0 + 0.7 * holds);
    let core = exp(-(off * off) / (thick * thick));
    let halo = exp(-abs(off) / (HALO * (1.0 + 0.35 * holds)));
    // Each bead is sharp ahead, where it goes, and trails off behind.
    let f = fract(along / APART + strand.now.w);
    let bead = (1.0 - smoothstep(0.0, 0.55, f)) * smoothstep(0.0, 0.05, f);
    // The light about it is round, or its sharp end would be seen across all of the band.
    let from_bead = vec2<f32>((f - 0.2) * APART, off);
    let about = exp(-dot(from_bead, from_bead) / (ABOUT * ABOUT));
    // The second strand, once there is hold of the figure.
    let winds = sin(along / ROUND * TAU + strand.now.w * TAU) * WINDS * holds;
    let second = exp(-pow((off - winds) / (CORE * 0.8), 2.0)) * holds;

    let line = core * (0.34 + 0.40 * holds + bead * (0.95 + 0.55 * holds));
    let glow = halo * (0.10 + 0.16 * holds) + 0.20 * about;
    // The band's own edge is never seen.
    let fades = 1.0 - smoothstep(0.6, 1.0, abs(off) / HALF);
    let there = strand.now.x * ends * fades;
    let light = (line + 0.55 * second + glow) * there;
    // The middle of what is brightest goes towards white, as a flame's does.
    let hot = core * (0.25 * bead + 0.45 * holds) * there;
    let covers = clamp(light * 0.35, 0.0, 0.5);
    return vec4<f32>(strand.paint.rgb * light * 1.5 + vec3<f32>(hot * 0.6), covers);
}
