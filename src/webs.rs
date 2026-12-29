//! Areas of a picture board hung with spiders' webs, for a game whose look says `[board.areas.webs]`
//! (format 107): while the view marks an area with the look's badge, webs are stretched in it from one edge
//! to another, over a part of its ground and not the middle, where its pieces stand: wheels of silk round a
//! few hubs, threads from each to the next, and a thicker, ragged sheet of it along the edges. They are spun as
//! a move brings the badge, the spokes first and then the spiral out from each hub, and go the same way should
//! it be taken back. Which areas have webs is the server's; how those look is this client's (Bingle's ADR
//! 0124), and nothing here names a game.
//!
//! Each polygon of such an area has a sheet of its own lying just over what the area shows, under the last
//! move's line and the picture's layers, never picked, as the ice's is (`ice.rs`): its threads are drawn by a
//! shader of our own (`webs/webs.wesl`) as a `StandardMaterial` extended, each with the shadow it throws on
//! what lies under it, so that it is seen on snow as on a dark sea. Where the hubs are is found once
//! (`hubs`), from the picture of how far each point is from the outline that the ice has too (`ice::field`).
//!
//! An area that hangs over the board as a globe (`globe.rs`) has its webs round the ball, and they turn with it.
//!
//! `hubs` and `spun` have no Bevy in them.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

use crate::appearance::{Appearances, AreaWebs, AreasLook};
use crate::areas::Canvas;
use crate::board::{Footing, PICTURE_LIFT};
use crate::globe::Ball;
use crate::highlight::{Outline, Trace};
use crate::ice::{Field, field, field_image};
use crate::net::WatchStatus;
use crate::play::Spot;
use crate::relief;

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/webs.wesl";

/// A material of webs over an area.
pub type WebsMaterial = ExtendedMaterial<StandardMaterial, Webs>;

/// The most wheels of silk an area has.
const MOST: usize = 4;

/// What it adds to a `StandardMaterial`; lengths in metres, places on the area's own plane (x, z), which the
/// mesh's texture coordinates say.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, PartialEq)]
pub struct Webs {
    /// The deepest any point of the area lies from its outline, how far in from that the picture's ink
    /// reaches, how far the webs are spun (`spun`), and how many hubs there are.
    #[uniform(100)]
    pub size: Vec4,
    /// From a place to the field's texture coordinates: a scale and an offset.
    #[uniform(101)]
    pub place: Vec4,
    /// Each hub: where it is, how far out its spiral goes, and a number of its own (0 to 1).
    #[uniform(102)]
    pub hubs: [Vec4; MOST],
    #[texture(103)]
    #[sampler(104)]
    pub field: Handle<Image>,
}

impl MaterialExtension for Webs {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }
}

pub struct WebsPlugin;

impl Plugin for WebsPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("webs/webs.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<WebsMaterial>::default())
            .add_systems(crate::loading::Rehearse, rehearse)
            .init_resource::<Hung>()
            .add_systems(Update, (show, spin).chain());
    }
}

/// How far over what an area shows its webs lie: over its ice and its pit (`pit.rs`), under the last move's
/// line and the picture's layers.
const WEBS_LIFT: f32 = 0.00004;

/// Drawn before the picture's layers, and after the ice and the pit, wherever the camera is (`ice.rs` says
/// why a see-through sheet is reckoned to lie further back).
const SORTED_BACK: f32 = -0.98;

/// How long it takes to spin an area's webs, in seconds, and to be rid of them.
pub const SPINS: f32 = 3.0;
const GOES: f32 = 0.8;

/// How much of an area lies under the wheels of its webs, and how large one may be, in metres from its hub.
const COVERS: f32 = 0.52;
const WHEELS: std::ops::RangeInclusive<f32> = 0.009..=0.041;
/// As much ground as gives an area one more of them than two, in square metres.
const MORE: f32 = 0.006;
/// How large each is against the first, so that no two in an area are alike.
const LIKE: [f32; MOST] = [1.12, 0.92, 0.78, 1.0];

/// How far round a globe's ball its webs reach, from its top, in radians, how far over its ground they lie, in
/// metres, how far from the top their hubs are and how large they are, against its radius.
const ROUND: f32 = 2.3;
const OVER_BALL: f32 = 0.0008;
const BALL_HUBS: f32 = 1.15;
const BALL_WHEEL: f32 = 0.72;

/// How far webs are spun, `since` seconds after they began to go from `from` towards `to`.
pub fn spun(from: f32, to: f32, since: f32) -> f32 {
    let lasts = if to > from { SPINS } else { GOES };
    from + (to - from) * (since / lasts).clamp(0.0, 1.0)
}

/// Where an area's webs hang: the hubs of its wheels (x, z), how far out each goes, and its own number. They
/// are as far from where its pieces stand (`stand`; its middle, where that is not in it) and from one another
/// as there is room for, and each has some ground all round its hub.
pub fn hubs(field: &Field, stand: Vec2, own: f32) -> Vec<Vec4> {
    let [wide, high] = field.size;
    let at = |i: u32| field.origin + (UVec2::new(i % wide, i / wide).as_vec2() + 0.5) * field.texel;
    let deep = |i: u32| f32::from(field.texels[i as usize]) / 255.0 * field.deepest;
    let ground = field.texels.iter().filter(|t| **t > 0).count() as f32 * field.texel.powi(2);
    let many = (2 + (ground / MORE) as usize).min(MOST);
    let wheel = (ground * COVERS / (PI * many as f32)).sqrt();
    let wheel = wheel.clamp(*WHEELS.start(), *WHEELS.end());
    // Not every texel: a place is as good as the next one.
    let step = ((0.0015 / field.texel) as u32).max(1);
    let room = (wheel * 0.45).min(field.deepest * 0.7);
    let places: Vec<Vec2> = (0..high)
        .step_by(step as usize)
        .flat_map(|row| {
            (0..wide)
                .step_by(step as usize)
                .map(move |col| row * wide + col)
        })
        .filter(|i| deep(*i) >= room)
        .map(at)
        .collect();
    let stands = {
        let on = ((stand - field.origin) / field.texel).floor();
        let inside = on.cmpge(Vec2::ZERO).all() && on.x < wide as f32 && on.y < high as f32;
        inside && deep(on.y as u32 * wide + on.x as u32) > 0.0
    };
    let middle = places.iter().sum::<Vec2>() / places.len().max(1) as f32;
    let mut apart = vec![if stands { stand } else { middle }];
    let mut out = Vec::new();
    for (nth, like) in LIKE.iter().enumerate().take(many) {
        let clear = |p: &Vec2| {
            let nearest = apart.iter().map(|q| p.distance(*q));
            nearest.fold(f32::INFINITY, f32::min)
        };
        let farthest = places
            .iter()
            .max_by(|a, b| clear(a).total_cmp(&clear(b)))
            .copied();
        let Some(hub) = farthest.filter(|p| nth == 0 || clear(p) > wheel * 0.8) else {
            break;
        };
        apart.push(hub);
        out.push(
            hub.extend(wheel * like)
                .extend((own + nth as f32 * 0.377).fract()),
        );
    }
    out
}

/// The hubs of the webs on a globe's ball of this radius, on the flat place it is laid out as, from the
/// middle of that: at its top there are none.
fn round_a_ball(radius: f32, own: f32) -> Vec<Vec4> {
    (0..MOST)
        .map(|i| {
            let way = Vec2::from_angle(TAU * (i as f32 / MOST as f32 + own));
            let hub = way * radius * BALL_HUBS * LIKE[i].sqrt();
            let wheel = radius * BALL_WHEEL * LIKE[(i + 1) % MOST];
            hub.extend(wheel).extend((own + i as f32 * 0.377).fract())
        })
        .collect()
}

/// A number of an area's own, 0 to 1, by its position's name and which of its polygons it is, so that no two
/// have the same webs and each has the same on any machine.
fn seed(spot: &str, nth: usize) -> f32 {
    let mut h: u32 = 2_166_136_261;
    for b in spot.bytes().chain([nth as u8]) {
        h = (h ^ u32::from(b)).wrapping_mul(16_777_619);
    }
    (h >> 12) as f32 / (1 << 20) as f32
}

/// What the shader is told of webs over the ground a field is of, spun this far.
fn over(field: &Field, image: Handle<Image>, ink: f32, hubs: &[Vec4], spun: f32) -> WebsMaterial {
    let span = UVec2::from(field.size).as_vec2() * field.texel;
    let offset = -field.origin / span;
    let mut all = [Vec4::ZERO; MOST];
    all.iter_mut().zip(hubs).for_each(|(to, hub)| *to = *hub);
    WebsMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.55,
            reflectance: 0.35,
            depth_bias: SORTED_BACK,
            ..default()
        },
        extension: Webs {
            size: Vec4::new(field.deepest, ink, spun, hubs.len() as f32),
            place: Vec4::new(1.0 / span.x, 1.0 / span.y, offset.x, offset.y),
            hubs: all,
            field: image,
        },
    }
}

/// A sheet over an area's flat top, its texture coordinates the places on it.
fn sheet(corners: &[Vec2], height: f32) -> Mesh {
    let places: Vec<[f32; 2]> = corners.iter().map(|p| p.to_array()).collect();
    crate::areas::flat(std::slice::from_ref(&corners.to_vec()), height)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, places)
}

/// The same round a ball, from its top down: a place as far from the middle of the flat one as it is from the
/// top over the ball's ground (`globe::Globe::wraps`).
fn cap(radius: f32) -> Mesh {
    const DOWN: u32 = 24;
    const ALONG: u32 = 48;
    let mut positions = vec![[0.0, radius + OVER_BALL, 0.0]];
    let mut normals = vec![[0.0, 1.0, 0.0]];
    let mut places = vec![[0.0, 0.0]];
    for row in 1..=DOWN {
        let round = ROUND * row as f32 / DOWN as f32;
        for col in 0..ALONG {
            let way = Vec2::from_angle(TAU * col as f32 / ALONG as f32);
            let out = (way * round.sin()).extend(round.cos()).xzy();
            positions.push((out * (radius + OVER_BALL)).to_array());
            normals.push(out.to_array());
            places.push((way * round * radius).to_array());
        }
    }
    let of = |row: u32, col: u32| 1 + (row - 1) * ALONG + col % ALONG;
    let mut indices = Vec::new();
    for col in 0..ALONG {
        indices.extend([0, of(1, col + 1), of(1, col)]);
        for row in 1..DOWN {
            let [a, b] = [of(row, col), of(row, col + 1)];
            let [c, d] = [of(row + 1, col), of(row + 1, col + 1)];
            indices.extend([a, b, c, b, d, c]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, places)
    .with_inserted_indices(Indices::U32(indices))
}

/// The webs over an area's polygon (named `Webs <position>`).
#[derive(Component, Debug, Clone)]
pub struct Spun {
    /// How far they are spun now, and where that is going, from where, and since when (seconds of `Time`'s).
    pub now: f32,
    pub to: f32,
    from: f32,
    began: f32,
}

impl Spun {
    fn at(&self, now: f32) -> f32 {
        spun(self.from, self.to, now - self.began)
    }

    /// Set off towards `to` from where they are at `now`.
    fn towards(&mut self, to: f32, now: f32) {
        self.from = self.at(now);
        self.to = to;
        self.began = now;
    }

    /// Makes `since` seconds pass at once: a test's.
    #[cfg(test)]
    pub fn hurry(&mut self, since: f32) {
        self.began -= since;
    }
}

/// The webs drawn, by the area's entity each lies on, and the board they were made for.
#[derive(Resource, Default)]
struct Hung {
    root: Option<Entity>,
    webs: HashMap<Entity, (Entity, Handle<WebsMaterial>)>,
}

fn webs_of<'a>(
    watch: &WatchStatus,
    appearances: &'a Appearances,
) -> Option<(&'a AreaWebs, &'a AreasLook)> {
    let table = watch.table.as_ref()?;
    let areas = appearances.for_game(&table.info.id)?.board.areas()?;
    Some((areas.webs.as_ref()?, areas))
}

/// Webs in each area the view marks with the look's badge, spun as that comes; on the board first built (or
/// built again) those there are hang there. Where the mark goes they go, and then their sheet.
#[allow(clippy::too_many_arguments)]
fn show(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    time: Res<Time>,
    roots: Query<Entity, With<Footing>>,
    areas: Query<(Entity, &Spot, &Outline, &ChildOf)>,
    balls: Query<(Entity, &Spot), With<Ball>>,
    mut webs: Query<&mut Spun>,
    (mut hung, mut built): (ResMut<Hung>, Local<bool>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<WebsMaterial>>,
) {
    let root = roots.single().ok();
    let said = appearances
        .as_deref()
        .and_then(|a| webs_of(&watch, a))
        .filter(|_| root.is_some());
    if hung.root != root || said.is_none() {
        for (_, (sheet, _)) in hung.webs.drain() {
            if let Ok(mut e) = commands.get_entity(sheet) {
                e.despawn();
            }
        }
        hung.root = root;
        *built = false;
    }
    let (Some(root), Some((look, on)), Some(table)) = (root, said, watch.table.as_ref()) else {
        return;
    };
    let badges = table.state.state.badges();
    let marked = |spot: &str| badges.get(spot).is_some_and(|b| b.contains(&look.badge));
    let now = time.elapsed_secs();
    let canvas = Canvas::of(on);
    let flat = areas
        .iter()
        .filter(|(_, _, outline, of)| of.parent() == root && outline.trace == Trace::Area)
        .map(|(area, spot, outline, _)| (area, spot, Some(outline)));
    let round = balls.iter().map(|(ball, spot)| (ball, spot, None));
    let mut nth: HashMap<&str, usize> = HashMap::new();
    let mut kept = Vec::new();
    let mut any = false;
    for (area, spot, outline) in flat.chain(round) {
        any = true;
        let which = nth.entry(&spot.0).or_default();
        *which += 1;
        let is = marked(&spot.0);
        let to = if is { 1.0 } else { 0.0 };
        if let Some((sheet, _)) = hung.webs.get(&area) {
            // One spawned this frame is not there to be asked yet.
            let there = webs.get_mut(*sheet).map(|mut w| {
                if w.to != to {
                    w.towards(to, now);
                }
                w.at(now) > 0.0
            });
            if is || there.unwrap_or(true) {
                kept.push(area);
            }
            continue;
        }
        if !is {
            continue;
        }
        kept.push(area);
        let own = seed(&spot.0, *which);
        let from = if *built { 0.0 } else { 1.0 };
        let (mesh, material) = if let Some(outline) = outline {
            // What the area shows, as the ice's sheet has it: the picture, or a plate of its own at its
            // top; of one that stands higher (`relief.rs`), its flat top.
            let at = on.at.get(&spot.0);
            let plate = at.is_some_and(|a| a.plate.is_some());
            let shown = if plate { outline.top } else { PICTURE_LIFT };
            let high = on.height(&spot.0);
            let corners = relief::crown(&outline.corners, high);
            let ink = on.line_width().map_or(0.0, |w| w / 2.0) - relief::lip(high);
            let field = field(&corners);
            let stand = at.map_or(Vec2::INFINITY, |a| canvas.at(a.stand));
            let hubs = hubs(&field, stand, own);
            let image = images.add(field_image(&field));
            (
                sheet(&corners, shown + WEBS_LIFT),
                over(&field, image, ink.max(0.0), &hubs, from),
            )
        } else if let Some(globe) = on.hung() {
            let field = field(&crate::portal::round(ROUND * globe.radius));
            let hubs = round_a_ball(globe.radius, own);
            let image = images.add(field_image(&field));
            (cap(globe.radius), over(&field, image, 0.0, &hubs, from))
        } else {
            continue;
        };
        let material = materials.add(material);
        let sheet = commands
            .spawn((
                Name::new(format!("Webs {}", spot.0)),
                Spun {
                    now: from,
                    to,
                    from,
                    began: now,
                },
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material.clone()),
                Transform::default(),
                NotShadowCaster,
                Pickable::IGNORE,
                ChildOf(area),
            ))
            .id();
        hung.webs.insert(area, (sheet, material));
    }
    *built |= any;
    hung.webs.retain(|area, (sheet, _)| {
        let keep = kept.contains(area);
        if !keep && let Ok(mut e) = commands.get_entity(*sheet) {
            e.despawn();
        }
        keep
    });
}

/// Each area's webs going on being spun, their material told while they are.
fn spin(
    time: Res<Time>,
    hung: Res<Hung>,
    mut webs: Query<&mut Spun>,
    mut materials: ResMut<Assets<WebsMaterial>>,
) {
    let now = time.elapsed_secs();
    for (sheet, material) in hung.webs.values() {
        let Ok(mut w) = webs.get_mut(*sheet) else {
            continue;
        };
        let at = w.at(now);
        if at == w.now {
            continue;
        }
        w.now = at;
        if let Some(mut m) = materials.get_mut(material) {
            m.extension.size.z = at;
        }
    }
}

/// Hangs some too small to be seen behind the loading screen, for their shader (`loading.rs`).
fn rehearse(
    mut commands: Commands,
    stage: crate::loading::Stage,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<WebsMaterial>>,
) {
    let areas = stage.look().and_then(|l| l.board.areas());
    if areas.is_none_or(|a| a.webs.is_none()) {
        return;
    }
    let corners = crate::portal::round(0.05);
    let field = field(&corners);
    let image = images.add(field_image(&field));
    let material = over(&field, image, 0.0, &hubs(&field, Vec2::ZERO, 0.0), 1.0);
    let on = crate::loading::speck(&mut commands);
    commands.spawn((
        Mesh3d(meshes.add(sheet(&corners, 0.0))),
        MeshMaterial3d(materials.add(material)),
        Transform::default(),
        NotShadowCaster,
        Pickable::IGNORE,
        ChildOf(on),
    ));
}

/// Draws the webs in a headless test's app, without the shader (`MaterialPlugin`).
#[cfg(test)]
pub fn draw_in_test(app: &mut App) {
    app.init_asset::<WebsMaterial>()
        .init_resource::<Hung>()
        .add_systems(Update, (show, spin).chain());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(wide: f32, deep: f32) -> Vec<Vec2> {
        [(0.0, 0.0), (wide, 0.0), (wide, deep), (0.0, deep)]
            .map(Vec2::from)
            .to_vec()
    }

    #[test]
    fn webs_hang_round_where_the_pieces_stand_over_a_part_of_the_area() {
        for (wide, deep) in [(0.1, 0.09), (0.2, 0.16), (0.24, 0.05), (0.04, 0.045)] {
            let ground = field(&block(wide, deep));
            let stand = Vec2::new(wide, deep) / 2.0;
            let found = hubs(&ground, stand, 0.3);
            assert!((2..=MOST).contains(&found.len()), "{wide}: {found:?}");
            for hub in &found {
                let at = hub.truncate().truncate();
                assert!(at.x > 0.0 && at.x < wide && at.y > 0.0 && at.y < deep);
                assert!(at.distance(stand) > hub.z * 0.6, "{wide}: over the pieces");
                assert!((0.0..1.0).contains(&hub.w));
            }
            // Of the ground, a good part and not all of it.
            let (mut under, mut all) = (0, 0);
            for i in 0..100 {
                for j in 0..100 {
                    let p = Vec2::new(wide * (i as f32 + 0.5), deep * (j as f32 + 0.5)) / 100.0;
                    all += 1;
                    let near = |h: &Vec4| p.distance(h.truncate().truncate()) < h.z;
                    under += usize::from(found.iter().any(near));
                }
            }
            let share = under as f32 / all as f32;
            assert!((0.15..0.75).contains(&share), "{wide} by {deep}: {share}");
        }
    }

    #[test]
    fn where_no_piece_stands_they_hang_round_its_middle_and_a_sliver_has_one_at_the_least() {
        let ground = field(&block(0.12, 0.08));
        let elsewhere = hubs(&ground, Vec2::INFINITY, 0.0);
        assert!(elsewhere.len() >= 2);
        let middle = Vec2::new(0.06, 0.04);
        for hub in &elsewhere {
            assert!(hub.truncate().truncate().distance(middle) > 0.02);
        }
        let sliver = field(&block(0.05, 0.004));
        assert!(!hubs(&sliver, Vec2::INFINITY, 0.0).is_empty());
    }

    #[test]
    fn they_are_spun_and_are_gone_more_quickly() {
        assert_eq!(spun(0.0, 1.0, 0.0), 0.0);
        assert_eq!(spun(0.0, 1.0, SPINS), 1.0);
        assert_eq!(spun(0.0, 1.0, SPINS * 9.0), 1.0);
        assert_eq!(spun(1.0, 0.0, GOES), 0.0);
        // Taken back part of the way, from where they were.
        let mut webs = Spun {
            now: 0.0,
            to: 1.0,
            from: 0.0,
            began: 10.0,
        };
        let halfway = webs.at(10.0 + SPINS / 2.0);
        webs.towards(0.0, 10.0 + SPINS / 2.0);
        assert_eq!(webs.at(10.0 + SPINS / 2.0), halfway);
        assert_eq!(webs.at(10.0 + SPINS / 2.0 + GOES), 0.0);
    }

    #[test]
    fn a_globes_webs_lie_just_over_its_ground_and_face_out() {
        use bevy::mesh::VertexAttributeValues;
        const RADIUS: f32 = 0.05;
        let mesh = cap(RADIUS);
        let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("no positions")
        };
        let at: Vec<Vec3> = at.iter().map(|p| Vec3::from_array(*p)).collect();
        assert!(
            at.iter()
                .all(|p| (p.length() - RADIUS - OVER_BALL).abs() < 1e-6)
        );
        let corners: Vec<usize> = mesh.indices().unwrap().iter().collect();
        for [a, b, c] in corners.as_chunks::<3>().0 {
            let out = (at[*b] - at[*a]).cross(at[*c] - at[*a]);
            assert!(out.dot(at[*a] + at[*b] + at[*c]) > 0.0);
        }
        for hub in round_a_ball(RADIUS, 0.2) {
            let off = hub.truncate().truncate().length();
            assert!(off > hub.z && off + hub.z < ROUND * RADIUS, "{hub}");
        }
    }

    #[test]
    fn no_two_areas_have_the_same_webs() {
        assert_ne!(seed("hook", 1), seed("isles", 1));
        assert_ne!(seed("isles", 1), seed("isles", 2));
        assert!((0.0..1.0).contains(&seed("hook", 1)));
    }
}
