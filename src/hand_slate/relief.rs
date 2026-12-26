//! What is written on the slate in the hand stands out of it: the panel's frame is a raised rim, and within it
//! the tabs, the seats, the rows, the tiles and covers of a seat's card are plates of their own thickness, each
//! seat's medallion and the round buttons bosses on them.
//!
//! - **The interface says only what a part of it is** (`panel_art::Raised`): nothing of that is seen in the
//!   window, and nothing of the board is known here. Whatever else may be clicked is a plate.
//! - **A block is the face itself, standing higher**: its front shows the same picture of the interface as the
//!   face under it (`world_panel.rs`), at the same place, so that nothing is drawn twice and a word that changes
//!   changes on it. Its edges are rounded off and go on in what is drawn at the block's own edge, and a soft
//!   shadow lies about its foot. All of them are three meshes ([`Drawn`]), made again only where something
//!   moves ([`shape`]).
//! - **A panel over another hides it** ([`stand`]): a seat's card lies over the board, whose plates would stand
//!   up through it.
//! - **A beam ends on what stands there** (`ray_pointer::Relief`), and is on what it is seen to be on.
//! - What is pointed at comes up a little, and sinks as it is pressed, as a button on the board does.
//!
//! [`stand`], [`outline`] and [`Meshes`] have no Bevy systems in them.

use std::collections::HashMap;

use bevy::asset::{AssetEventSystems, RenderAssetUsages};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::ui::{CalculatedClip, ComputedStackIndex, UiGlobalTransform, UiSystems};
use bevy::ui_widgets::{Button, TextInput};

use super::touch::{Touched, on_face};
use super::{SHAPE, TheSlate};
use crate::panel_art::Raised;
use crate::ray_pointer::Relief;

/// How high each stands over what it lies on, in the face's pixels (`SHAPE.metres` each): a panel's rim, a
/// plate, a slip and a boss, and how much higher the middle of a boss is than its edge.
const RIM: f32 = 17.0;
const PLATE: f32 = 19.0;
const SLIP: f32 = 10.0;
const BOSS: f32 = 13.0;
const DOME: f32 = 6.0;
/// How far in a block's edge is rounded off, at the most.
const ROUNDED: f32 = 4.0;
/// How far one comes up that is pointed at, how far it goes down pressed, and how fast (a share of the way a
/// second).
const COMES_UP: f32 = 4.0;
const GOES_DOWN: f32 = 5.0;
const QUICK: f32 = 18.0;
/// The least of a part cut off by the edge of what scrolls it that is as high as ever: less of it is lower.
const LEAST: f32 = 16.0;
/// How far a shadow goes on from a block's foot, for each pixel it is high, and how dark it is there.
const SHADE: f32 = 1.1;
const DARK: f32 = 0.62;
/// How far over what it lies on a shadow is.
const OVER: f32 = 0.35;
/// How dark a block's side is at its foot and at its top, and how much lighter its edge is towards the light,
/// which is from the upper left, and darker away from it.
const FOOT: f32 = 0.22;
const HEAD: f32 = 0.7;
const LIT: f32 = 0.5;

/// A part of the interface that stands out: where it is on the face, what of it is seen, and what it lies on.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Part {
    node: Entity,
    /// The nearest it is in that stands out too.
    on: Option<Entity>,
    raised: Raised,
    whole: Rect,
    seen: Rect,
    /// What the interface lets be drawn of it and round it.
    room: Rect,
    round: f32,
    /// How wide a panel's rim is.
    rim: f32,
    stack: u32,
}

/// One as it stands: from how high to how high, in the face's pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Block {
    node: Entity,
    raised: Raised,
    seen: Rect,
    /// How round its corners are: the upper left, the upper right, the lower right, the lower left.
    round: [f32; 4],
    rim: f32,
    foot: f32,
    top: f32,
    /// Where its shadow may lie.
    room: Rect,
}

/// The blocks of these parts, each on what it is in, but for those a panel over them hides. `rise` is how much
/// higher one is just now.
fn stand(mut parts: Vec<Part>, rise: impl Fn(Entity) -> f32) -> Vec<Block> {
    parts.sort_by_key(|p| p.stack);
    let sheets: Vec<(u32, Option<Entity>, Rect)> = (parts.iter())
        .filter(|p| p.raised == Raised::Sheet)
        .map(|p| (p.stack, p.on, p.seen.inflate(-1.0)))
        .collect();
    parts.retain(|p| {
        // Not the panel it is itself a part of.
        !sheets.iter().any(|(stack, of, at)| {
            *stack > p.stack && *of != Some(p.node) && !at.intersect(p.seen).is_empty()
        })
    });
    let mut done: HashMap<Entity, Block> = HashMap::new();
    let mut blocks: Vec<Block> = Vec::with_capacity(parts.len());
    for part in &parts {
        // It lies on what it is in, or on what else it is drawn over. One that reaches out over the edge of that
        // has its foot under it.
        let within = |b: &Block| {
            let all = b.seen.inflate(0.5);
            all.contains(part.seen.min) && all.contains(part.seen.max)
        };
        let on = part.on.and_then(|on| done.get(&on));
        let under = (blocks.iter())
            .filter(|b| b.raised != Raised::Sheet && within(b))
            .max_by(|a, b| a.top.total_cmp(&b.top));
        let (lies_at, foot, room) = match (under, on) {
            (Some(under), _) => (under.top, under.top, under.seen),
            (None, Some(on)) if on.raised == Raised::Sheet => (on.foot, on.foot, on.seen),
            (None, Some(on)) => (on.top, on.foot, on.room),
            (None, None) => (0.0, 0.0, part.room),
        };
        let cut = [
            part.seen.min.x - part.whole.min.x,
            part.seen.min.y - part.whole.min.y,
            part.whole.max.x - part.seen.max.x,
            part.whole.max.y - part.seen.max.y,
        ]
        .map(|by| by > 0.5);
        let least = part.seen.size().min_element();
        let share = if cut.contains(&true) {
            (least / LEAST).min(1.0)
        } else {
            1.0
        };
        let high = match part.raised {
            Raised::Sheet => RIM,
            Raised::Plate => PLATE,
            Raised::Slip => SLIP,
            Raised::Boss => BOSS,
            Raised::Flat => continue,
        };
        let round = if part.raised == Raised::Boss {
            least / 2.0
        } else {
            part.round.min(least / 2.0)
        };
        let [left, top, right, bottom] = cut;
        let corner = |cut: bool| if cut { 0.0 } else { round };
        let block = Block {
            node: part.node,
            raised: part.raised,
            seen: part.seen,
            round: [
                corner(left || top),
                corner(right || top),
                corner(right || bottom),
                corner(left || bottom),
            ],
            rim: part.rim,
            foot,
            top: lies_at + ((high + rise(part.node)) * share).max(0.5),
            room: room.intersect(part.room),
        };
        done.insert(part.node, block);
        blocks.push(block);
    }
    blocks
}

/// The outline of a rectangle with round corners, `inset` in from it, the way round the hands of a clock go:
/// each point and which way is out there. `steps` to a corner.
fn outline(rect: Rect, round: [f32; 4], inset: f32, steps: usize) -> Vec<(Vec2, Vec2)> {
    let corners = [
        (rect.min, Vec2::new(-1.0, -1.0), 180.0),
        (
            Vec2::new(rect.max.x, rect.min.y),
            Vec2::new(1.0, -1.0),
            270.0,
        ),
        (rect.max, Vec2::ONE, 0.0),
        (
            Vec2::new(rect.min.x, rect.max.y),
            Vec2::new(-1.0, 1.0),
            90.0,
        ),
    ];
    (corners.iter().zip(round))
        .flat_map(|((corner, way, from), round)| {
            let middle = *corner - *way * round.max(inset);
            (0..=steps).map(move |i| {
                let angle = (*from as f32 + 90.0 * i as f32 / steps as f32).to_radians();
                let out = Vec2::from_angle(angle);
                (middle + out * (round - inset).max(0.0), out)
            })
        })
        .collect()
}

/// A mesh as it is made: in the face's pixels from its middle, y up and z out of it.
#[derive(Default)]
struct Making {
    points: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Making {
    /// A point at `at` on the face, `up` over it, that shows what is drawn at `shows`.
    fn point(&mut self, at: Vec2, up: f32, normal: Vec3, shows: Vec2, color: [f32; 4]) -> u32 {
        let face = SHAPE.pixels.as_vec2();
        let from_middle = (at - face / 2.0) * Vec2::new(1.0, -1.0);
        self.points.push(from_middle.extend(up).to_array());
        // The face's y is down.
        let normal = Vec3::new(normal.x, -normal.y, normal.z).normalize_or(Vec3::Z);
        self.normals.push(normal.to_array());
        self.uvs.push((shows / face).to_array());
        self.colors.push(color);
        self.points.len() as u32 - 1
    }

    /// The band between two rings of as many points, the second further in or further up.
    fn band(&mut self, one: &[u32], other: &[u32]) {
        for i in 0..one.len() {
            let j = (i + 1) % one.len();
            let [a, b, c, d] = [one[i], one[j], other[j], other[i]];
            // On the face the points go round as a clock's hands do.
            self.indices.extend([a, c, b, a, d, c]);
        }
    }

    fn fan(&mut self, ring: &[u32], middle: u32) {
        for i in 0..ring.len() {
            let j = (i + 1) % ring.len();
            self.indices.extend([ring[i], middle, ring[j]]);
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// The three meshes all the blocks are: their fronts, their sides, and their shadows.
#[derive(Default)]
struct Meshes {
    fronts: Making,
    sides: Making,
    shadows: Making,
}

const WHITE: [f32; 4] = [1.0; 4];

impl Meshes {
    fn of(blocks: &[Block]) -> Self {
        let mut made = Meshes::default();
        for block in blocks {
            made.add(block);
        }
        made
    }

    fn add(&mut self, block: &Block) {
        let least = block.seen.size().min_element();
        let high = block.top - block.foot;
        let edge = ROUNDED.min(high * 0.6).min(least / 4.0);
        let steps = if block.raised == Raised::Boss {
            8
        } else if block.round.iter().any(|r| *r > 1.0) {
            4
        } else {
            1
        };
        let ring = |inset: f32| outline(block.seen, block.round, inset, steps);
        self.shadow(block, &ring(0.0));
        // Up its side, and over its edge.
        let mut rings = vec![
            (0.0, block.foot, 0.0, FOOT),
            (0.0, block.top - edge, 0.0, HEAD),
        ];
        rings.extend([30.0_f32, 60.0, 90.0].map(|angle| {
            let (sin, cos) = angle.to_radians().sin_cos();
            (edge * (1.0 - cos), block.top - edge * (1.0 - sin), sin, 1.0)
        }));
        self.around(block, &rings, &ring, 1.0);
        if block.raised == Raised::Sheet {
            // A rim: flat on top, and down again within, to what the panel is on.
            let wide = block.rim.min(least / 4.0).max(2.0 * edge);
            let [out, within] = [edge, wide - edge].map(|inset| {
                (ring(inset).iter())
                    .map(|(at, _)| self.fronts.point(*at, block.top, Vec3::Z, *at, WHITE))
                    .collect::<Vec<_>>()
            });
            self.fronts.band(&out, &within);
            let mut rings: Vec<_> = [90.0_f32, 60.0, 30.0]
                .map(|angle| {
                    let (sin, cos) = angle.to_radians().sin_cos();
                    (
                        wide - edge * (1.0 - cos),
                        block.top - edge * (1.0 - sin),
                        sin,
                        1.0,
                    )
                })
                .into();
            rings.extend([
                (wide, block.top - edge, 0.0, HEAD),
                (wide, block.foot, 0.0, FOOT),
            ]);
            self.around(block, &rings, &ring, -1.0);
            return;
        }
        let front = ring(edge);
        let middle = block.seen.center();
        if block.raised != Raised::Boss {
            let ring: Vec<u32> = (front.iter())
                .map(|(at, _)| self.fronts.point(*at, block.top, Vec3::Z, *at, WHITE))
                .collect();
            let middle = self.fronts.point(middle, block.top, Vec3::Z, middle, WHITE);
            self.fronts.fan(&ring, middle);
            return;
        }
        // A boss is a little higher in its middle.
        let far = (least / 2.0 - edge).max(0.1);
        let dome = DOME.min(far * 0.3);
        let mut last: Option<Vec<u32>> = None;
        for i in 0..4 {
            let out = 1.0 - i as f32 / 4.0;
            let up = block.top + dome * (1.0 - out * out);
            let slope = 2.0 * dome * out / far;
            let ring: Vec<u32> = (front.iter())
                .map(|(at, way)| {
                    let at = middle + (*at - middle) * out;
                    (self.fronts).point(at, up, (*way * slope).extend(1.0), at, WHITE)
                })
                .collect();
            if let Some(last) = &last {
                self.fronts.band(last, &ring);
            }
            last = Some(ring);
        }
        let top = (self.fronts).point(middle, block.top + dome, Vec3::Z, middle, WHITE);
        self.fronts.fan(&last.unwrap_or_default(), top);
    }

    /// Bands of a block's side, each of `rings` so far in, so high, leaning so far up, and so light; `way` is
    /// 1 where they look out, -1 where they look in.
    fn around(
        &mut self,
        block: &Block,
        rings: &[(f32, f32, f32, f32)],
        ring: &impl Fn(f32) -> Vec<(Vec2, Vec2)>,
        way: f32,
    ) {
        let light = Vec2::new(-0.5, -0.866);
        let mut last: Option<Vec<u32>> = None;
        for (inset, up, lean, shade) in rings {
            // What is drawn just within its edge is what its side is of.
            let shown = ring(inset.max(1.0));
            let points: Vec<u32> = (ring(*inset).iter().zip(shown))
                .map(|((at, out), (shows, _))| {
                    let out = *out * way;
                    let flat = (1.0 - lean * lean).max(0.0).sqrt();
                    let lit = shade * (1.0 + LIT * flat * out.dot(light));
                    let shows = shows.clamp(block.seen.min, block.seen.max);
                    (self.sides).point(
                        *at,
                        *up,
                        (out * flat).extend(*lean),
                        shows,
                        [lit, lit, lit, 1.0],
                    )
                })
                .collect();
            if let Some(last) = &last {
                self.sides.band(last, &points);
            }
            last = Some(points);
        }
    }

    /// The shadow about a block's foot, a little below it, for the light is above.
    fn shadow(&mut self, block: &Block, ring: &[(Vec2, Vec2)]) {
        let far = (block.top - block.foot) * SHADE;
        let up = block.foot + OVER;
        let within = block.room;
        let mut points = |by: f32, dark: f32| -> Vec<u32> {
            (ring.iter())
                .map(|(at, out)| {
                    let at = (*at + *out * by + Vec2::Y * by.max(0.0) * 0.35)
                        .clamp(within.min, within.max);
                    (self.shadows).point(at, up, Vec3::Z, at, [0.0, 0.0, 0.0, dark])
                })
                .collect()
        };
        let rings = [
            points(-0.5, DARK),
            points(far * 0.4, DARK * 0.42),
            points(far, 0.0),
        ];
        for pair in rings.windows(2) {
            self.shadows.band(&pair[1], &pair[0]);
        }
    }
}

/// The blocks' fronts, their sides and their shadows, in that order.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Drawn {
    Fronts,
    Sides,
    Shadows,
}

/// How it stands now, and how much higher what is pointed at is: which it is, where, and how much.
#[derive(Resource, Debug, Default)]
pub(super) struct Standing {
    blocks: Vec<Block>,
    risen: Vec<(Entity, Rect, f32)>,
}

impl Standing {
    /// How high the top of this block is over the face, in metres.
    pub(super) fn top(&self, node: Entity) -> Option<f32> {
        let block = self.blocks.iter().find(|b| b.node == node)?;
        Some(block.top * SHAPE.metres)
    }
}

pub(super) fn add(app: &mut App) {
    app.init_resource::<Standing>()
        .add_systems(Update, lay)
        .add_systems(
            PostUpdate,
            // Once the interface is laid out, and in time for this frame's picture of it.
            shape
                .after(UiSystems::PostLayout)
                .after(UiSystems::Stack)
                .before(AssetEventSystems),
        );
}

/// Lays the three on the slate's face, once it is there.
fn lay(
    mut commands: Commands,
    slate: Option<Res<TheSlate>>,
    laid: Query<(), With<Drawn>>,
    faces: Query<&MeshMaterial3d<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(slate) = slate.filter(|_| laid.is_empty()) else {
        return;
    };
    let face = slate.made.hung.quad;
    let Ok(front) = faces.get(face).map(|m| m.0.clone()) else {
        return;
    };
    let shown = (materials.get(&front)).and_then(|m| m.base_color_texture.clone());
    let sides = materials.add(StandardMaterial {
        base_color_texture: shown.clone(),
        emissive: LinearRgba::gray(0.12),
        emissive_texture: shown,
        perceptual_roughness: 0.45,
        reflectance: 0.4,
        ..default()
    });
    let shadows = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        fog_enabled: false,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    commands.entity(face).insert(Relief::default());
    for (what, material) in [
        (Drawn::Fronts, front),
        (Drawn::Sides, sides),
        (Drawn::Shadows, shadows),
    ] {
        commands.spawn((
            Name::new(format!("What stands out of the slate: {what:?}")),
            what,
            Mesh3d(meshes.add(Rectangle::from_size(Vec2::ONE))),
            MeshMaterial3d(material),
            Transform::from_scale(Vec3::splat(SHAPE.metres)),
            Visibility::Hidden,
            (NoFrustumCulling, NotShadowCaster, NotShadowReceiver),
            Pickable::IGNORE,
            ChildOf(face),
        ));
    }
}

/// What of the interface may stand out.
type Standable = Or<(With<Raised>, With<Button>)>;

type Placed = (
    Entity,
    &'static ComputedNode,
    &'static UiGlobalTransform,
    Option<&'static CalculatedClip>,
    Option<&'static InheritedVisibility>,
    &'static ComputedStackIndex,
    Option<&'static Raised>,
    Has<TextInput>,
);

/// Makes the meshes again where what is written on the slate has moved, or what is pointed at.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn shape(
    slate: Option<Res<TheSlate>>,
    cameras: Query<&Camera>,
    placed: Query<Placed, Standable>,
    (parents, targets): (Query<&ChildOf>, Query<&UiTargetCamera>),
    (touched, time): (Res<Touched>, Res<Time>),
    mut standing: ResMut<Standing>,
    mut faces: Query<&mut Relief>,
    mut drawn: Query<(&Drawn, &Mesh3d, &mut Visibility)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(slate) = slate else {
        return;
    };
    let hung = slate.made.hung;
    if drawn.is_empty() || !cameras.get(hung.camera).is_ok_and(|c| c.is_active) {
        return;
    }
    let mut parts = Vec::new();
    for (node, computed, at, clip, shown, stack, raised, typed) in &placed {
        if computed.is_empty() || shown.is_some_and(|s| !s.get()) {
            continue;
        }
        let mut on = None;
        let mut root = node;
        for above in parents.iter_ancestors(node) {
            if on.is_none() && placed.contains(above) {
                on = Some(above);
            }
            root = above;
        }
        if !targets.get(root).is_ok_and(|t| t.0 == hung.camera) {
            continue;
        }
        let clips = match clip {
            Some(CalculatedClip::FullyClipped) => continue,
            Some(CalculatedClip::Rects(clips)) => clips.as_slice(),
            None => &[],
        };
        let clips = || clips.iter().map(|c| (c.rect, c.world_to_clip_local));
        let face = SHAPE.pixels.as_vec2();
        let (scale, _, middle) = at.to_scale_angle_translation();
        let size = computed.size() * scale.abs();
        let (Some(whole), Some(seen), Some(room)) = (
            on_face(size, middle, std::iter::empty(), SHAPE.scale),
            on_face(size, middle, clips(), SHAPE.scale),
            on_face(
                face * SHAPE.scale,
                face * SHAPE.scale / 2.0,
                clips(),
                SHAPE.scale,
            ),
        ) else {
            continue;
        };
        let round = computed.border_radius().top_left.max_element() / SHAPE.scale * scale.x.abs();
        let least = whole.size().min_element();
        let raised = match raised {
            Some(raised) => *raised,
            None if typed => Raised::Flat,
            None if round > least * 0.45 && whole.size().max_element() < least * 1.2 => {
                Raised::Boss
            }
            None => Raised::Plate,
        };
        parts.push(Part {
            node,
            on,
            raised,
            whole,
            seen: seen.intersect(room),
            room,
            round,
            rim: computed.padding().min_inset.x / SHAPE.scale,
            stack: stack.0,
        });
    }
    parts.retain(|p| !p.seen.is_empty());

    // What is pointed at comes up, and is still up as the board is laid again.
    let share = 1.0 - (-QUICK * time.delta_secs()).exp();
    let before = std::mem::take(&mut standing.risen);
    for part in &parts {
        let was = (before.iter())
            .find(|(node, at, _)| {
                *node == part.node
                    || at.min.distance(part.whole.min) < 1.0
                        && at.max.distance(part.whole.max) < 1.0
            })
            .map_or(0.0, |(.., by)| *by);
        let wanted = match touched.on(part.node) {
            Some(true) => -GOES_DOWN,
            Some(false) => COMES_UP,
            None => 0.0,
        };
        let mut by = was + (wanted - was) * share;
        if (wanted - by).abs() < 0.05 {
            by = wanted;
        }
        if by != 0.0 {
            standing.risen.push((part.node, part.whole, by));
        }
    }
    let risen: HashMap<Entity, f32> = (standing.risen.iter())
        .map(|(e, _, by)| (*e, *by))
        .collect();
    let blocks = stand(parts, |node| risen.get(&node).copied().unwrap_or(0.0));
    if standing.blocks == blocks {
        return;
    }
    if let Ok(mut relief) = faces.get_mut(hung.quad) {
        relief.0 = (blocks.iter())
            .filter(|b| b.raised != Raised::Sheet)
            .map(|b| (b.seen, b.top * SHAPE.metres))
            .collect();
    }
    let made = Meshes::of(&blocks);
    let wanted = if blocks.is_empty() {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    let mut made = [Some(made.fronts), Some(made.sides), Some(made.shadows)];
    for (what, mesh, mut visibility) in &mut drawn {
        visibility.set_if_neq(wanted);
        if let Some(making) = made[*what as usize].take()
            && !blocks.is_empty()
            && let Some(mut mesh) = meshes.get_mut(&mesh.0)
        {
            *mesh = making.mesh();
        }
    }
    standing.blocks = blocks;
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    fn node(n: u32) -> Entity {
        Entity::from_raw_u32(n).unwrap()
    }

    fn part(n: u32, on: Option<u32>, raised: Raised, seen: Rect) -> Part {
        Part {
            node: node(n),
            on: on.map(node),
            raised,
            whole: seen,
            seen,
            room: Rect::from_corners(Vec2::ZERO, SHAPE.pixels.as_vec2()),
            round: 6.0,
            rim: 12.0,
            stack: n,
        }
    }

    fn rect(x: f32, y: f32, wide: f32, high: f32) -> Rect {
        Rect::new(x, y, x + wide, y + high)
    }

    /// A panel with a plate on it, a boss on that, and a mark that reaches out over the plate's corner.
    fn board() -> Vec<Part> {
        vec![
            part(1, None, Raised::Sheet, rect(100.0, 100.0, 400.0, 600.0)),
            part(2, Some(1), Raised::Plate, rect(120.0, 200.0, 360.0, 100.0)),
            part(3, Some(2), Raised::Boss, rect(130.0, 220.0, 60.0, 60.0)),
            part(4, Some(2), Raised::Boss, rect(460.0, 190.0, 30.0, 30.0)),
        ]
    }

    #[test]
    fn each_stands_on_what_it_is_on() {
        let blocks = stand(board(), |_| 0.0);
        let heights: Vec<_> = blocks.iter().map(|b| (b.foot, b.top)).collect();
        assert_eq!(
            heights,
            [
                (0.0, RIM),
                // Within the panel's rim, on what that is on.
                (0.0, PLATE),
                (PLATE, PLATE + BOSS),
                // It goes down past the plate's edge to what the plate is on.
                (0.0, PLATE + BOSS),
            ]
        );
        assert_eq!(blocks[2].round, [30.0; 4], "a boss is round");
    }

    #[test]
    fn what_is_drawn_over_a_plate_stands_on_it_though_it_is_no_part_of_it() {
        let mut parts = board();
        parts.push(part(
            5,
            Some(1),
            Raised::Boss,
            rect(400.0, 230.0, 30.0, 30.0),
        ));
        let blocks = stand(parts, |_| 0.0);
        assert_eq!((blocks[4].foot, blocks[4].top), (PLATE, PLATE + BOSS));
    }

    #[test]
    fn a_panel_over_another_hides_what_stands_on_that_and_not_what_it_is_in() {
        let mut parts = board();
        parts.push(part(8, None, Raised::Sheet, rect(80.0, 80.0, 300.0, 700.0)));
        parts.push(part(
            9,
            Some(8),
            Raised::Slip,
            rect(100.0, 100.0, 200.0, 30.0),
        ));
        parts.push(part(7, None, Raised::Boss, rect(200.0, 800.0, 40.0, 40.0)));
        let shown: Vec<_> = stand(parts, |_| 0.0).iter().map(|b| b.node).collect();
        // The mark at the far corner is past its edge.
        assert_eq!(shown, [4, 7, 8, 9].map(node));
        let mut parts = board();
        parts.push(part(
            8,
            Some(1),
            Raised::Sheet,
            rect(110.0, 180.0, 380.0, 200.0),
        ));
        let shown: Vec<_> = stand(parts, |_| 0.0).iter().map(|b| b.node).collect();
        assert_eq!(shown, [1, 8].map(node), "the panel it is a part of stays");
    }

    #[test]
    fn what_scrolls_away_sinks_and_what_is_pointed_at_rises() {
        let mut cut = part(2, None, Raised::Plate, rect(100.0, 100.0, 200.0, 4.0));
        cut.whole = rect(100.0, 60.0, 200.0, 44.0);
        let block = stand(vec![cut], |_| 0.0)[0];
        assert!((block.top - PLATE / 4.0).abs() < 1e-4, "{}", block.top);
        assert_eq!(
            block.round,
            [0.0, 0.0, 2.0, 2.0],
            "straight where it is cut"
        );
        let up = stand(board(), |n| if n == node(2) { COMES_UP } else { 0.0 });
        assert_eq!(up[1].top, PLATE + COMES_UP);
        assert_eq!(
            up[2].top,
            PLATE + COMES_UP + BOSS,
            "and what is on it with it"
        );
    }

    #[test]
    fn a_block_shows_what_is_drawn_where_it_stands_and_looks_outwards() {
        let blocks = stand(board(), |_| 0.0);
        let made = Meshes::of(&blocks);
        let face = SHAPE.pixels.as_vec2();
        for (what, making, up) in [("fronts", made.fronts, true), ("sides", made.sides, false)] {
            for (at, uv) in making.points.iter().zip(&making.uvs) {
                let drawn = Vec2::from(*uv) * face - face / 2.0;
                let off = (drawn * Vec2::new(1.0, -1.0)).distance(Vec2::new(at[0], at[1]));
                // A side shows what is a pixel in from its edge.
                assert!(off < 1.5, "{what}: {at:?} shows {drawn}");
            }
            for tri in making.indices.chunks(3) {
                let [a, b, c] =
                    [tri[0], tri[1], tri[2]].map(|i| Vec3::from(making.points[i as usize]));
                let way = (b - a).cross(c - a);
                let normal: Vec3 = (tri.iter())
                    .map(|i| Vec3::from(making.normals[*i as usize]))
                    .sum();
                assert!(
                    way.dot(normal) >= -1e-3,
                    "{what}: a face is seen from behind"
                );
                assert!(!up || way.z >= -1e-3, "{what}: it lies face up");
            }
            assert!(making.points.iter().flatten().all(|v| v.is_finite()));
        }
        assert!(!made.shadows.indices.is_empty());
    }

    #[test]
    fn it_is_made_of_what_is_on_the_slate_and_again_only_as_that_changes() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Touched>()
            .init_resource::<Standing>()
            .add_systems(Update, (lay, shape).chain());
        let camera = app.world_mut().spawn(Camera::default()).id();
        let skin = (app.world_mut())
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial::default());
        let quad = app.world_mut().spawn(MeshMaterial3d(skin)).id();
        let made = crate::stone_slate::Made {
            node: quad,
            hung: crate::world_panel::Hung { camera, quad },
            stone: quad,
            trim: quad,
        };
        app.insert_resource(TheSlate {
            made,
            foot: quad,
            over: made,
            asks: quad,
        });
        let root = app.world_mut().spawn(UiTargetCamera(camera)).id();
        let mut put = |raised: Option<Raised>, typed: bool, middle: Vec2| {
            let place = (
                ComputedNode {
                    size: Vec2::new(150.0, 60.0),
                    ..default()
                },
                UiGlobalTransform::from_translation(middle),
                ComputedStackIndex(1),
                ChildOf(root),
            );
            let mut node = app.world_mut().spawn((place, Button));
            if let Some(raised) = raised {
                node.insert(raised);
            }
            if typed {
                node.insert(TextInput);
            }
            node.id()
        };
        let plate = put(None, false, Vec2::new(300.0, 300.0));
        let field = put(None, true, Vec2::new(300.0, 500.0));
        let flat = put(Some(Raised::Flat), false, Vec2::new(300.0, 700.0));
        app.update();
        app.update();
        let standing = app.world().resource::<Standing>();
        assert_eq!(standing.top(plate), Some(PLATE * SHAPE.metres));
        assert_eq!((standing.top(field), standing.top(flat)), (None, None));
        let relief = app.world().get::<Relief>(quad).unwrap().clone();
        // The picture's pixels are more than the interface's.
        let at = Rect::from_center_size(Vec2::splat(200.0), Vec2::new(100.0, 40.0));
        assert_eq!(relief.0.len(), 1);
        assert!(relief.0[0].0.min.distance(at.min) < 1e-3);
        let points = |app: &mut App| {
            let world = app.world_mut();
            let mut drawn = world.query::<(&Drawn, &Mesh3d)>();
            let (_, mesh) = (drawn.iter(world))
                .find(|(d, _)| **d == Drawn::Fronts)
                .unwrap();
            let mesh = mesh.0.clone();
            let meshes = world.resource::<Assets<Mesh>>();
            match meshes
                .get(&mesh)
                .unwrap()
                .attribute(Mesh::ATTRIBUTE_POSITION)
            {
                Some(VertexAttributeValues::Float32x3(points)) => points.clone(),
                _ => panic!("no points"),
            }
        };
        let before = points(&mut app);
        app.update();
        assert_eq!(points(&mut app), before);
        app.world_mut().despawn(plate);
        app.update();
        let world = app.world_mut();
        let mut drawn = world.query::<(&Drawn, &Visibility)>();
        assert!(drawn.iter(world).all(|(_, v)| *v == Visibility::Hidden));
        assert_eq!(world.get::<Relief>(quad), Some(&Relief::default()));
    }
}
