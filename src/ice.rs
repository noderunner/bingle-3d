//! Areas of a picture board that ice over, for a game whose look says `[board.areas.ice]`
//! (format 54): **frost along the inside of an area's edges** where the ice may come (the look's
//! `areas`), the rest of the area clear, and **the whole of an area ice** while the view marks it
//! with the look's badge, the ice creeping in from its edges to its middle as it comes (and
//! back out to its rim, should it go), heard as a move brings it (`sound`). Which areas are iced over is the server's; how ice looks
//! is this client's (Bingle's ADR 0124), and nothing here names a game.
//!
//! Each polygon of such an area has a sheet of its own lying just over what the area shows (the
//! picture, or a plate of its own), under the last move's line and the picture's layers, never
//! picked: its outline cut into triangles (`areas::flat`), drawn by a shader of our own
//! (`ice/ice.wesl`) as a `StandardMaterial` extended, so the table's lights shine on it. The
//! shader is told how far each point is from the area's outline by a picture of the distances
//! (`field`, made once as the sheet is), and how far in the ice reaches now (`Ice::reach`).
//! `field`, `reach` and `cover` have no Bevy in them.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::image::ImageSampler;
use bevy::light::NotShadowCaster;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;

use crate::appearance::{Appearances, AreaIce, AreasLook};
use crate::badges::Told;
use crate::board::{Footing, PICTURE_LIFT};
use crate::highlight::{Outline, Trace};
use crate::net::WatchStatus;
use crate::play::Spot;
use crate::relief;
use crate::sounds::Own;

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/ice.wesl";

/// A material of ice over an area.
pub type IceMaterial = ExtendedMaterial<StandardMaterial, Ice>;

/// What it adds to a `StandardMaterial`: how far each point of the sheet is from the area's
/// outline (`field`'s red, over the mesh's texture coordinates, as a share of `reach.x`), and
/// `reach`: (the deepest any point of the area lies from its outline, how far in its frost
/// reaches, how far in from the outline it is clear of the picture's ink, how far it has iced
/// over: 0 the rim alone, 1 the whole), the lengths in metres.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, PartialEq)]
pub struct Ice {
    #[uniform(100)]
    pub reach: Vec4,
    #[texture(101)]
    #[sampler(102)]
    pub field: Handle<Image>,
}

impl MaterialExtension for Ice {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }
}

pub struct IcePlugin;

impl Plugin for IcePlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("ice/ice.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<IceMaterial>::default())
            .init_resource::<Iced>()
            .add_systems(Update, (show, creep).chain());
    }
}

/// How far over what an area shows its ice lies: under the last move's line on the picture's
/// ink (`last_move.rs`), whose lowest half lies 0.00005 over it, and the picture's layers.
const ICE_LIFT: f32 = 0.00002;

/// Where see-through things are drawn in order of their middles' distance from the camera, how
/// much further back the ice is reckoned to lie: a metre, so it is drawn before the picture's
/// layers (whose middle is the picture's) wherever the camera is, and they lie over it, as
/// they do. Bevy adds a material's `depth_bias` to that distance, and gives it to the GPU as a
/// bias of the depth in its own units, where -1 is the least there is and leaves the ice in
/// front of the picture it lies just over.
const SORTED_BACK: f32 = -1.0;

/// How long the ice takes to creep in from an area's rim to its middle, or back, in seconds.
pub const CREEP: f32 = 2.5;

/// How fine the picture of an area's distances is: metres to a texel, and the most texels it
/// has either way (coarser where an area is larger than that holds).
const TEXEL: f32 = 0.0005;
const MOST_TEXELS: u32 = 1024;

/// How an area stands: frost along its rim, or iced over whole.
fn cover(iced: bool) -> f32 {
    if iced { 1.0 } else { 0.0 }
}

/// How far an area has iced over, `since` seconds after it began to go from `from` towards
/// `to`: there after `CREEP`, smoothly.
pub fn reach(from: f32, to: f32, since: f32) -> f32 {
    let t = (since / CREEP).clamp(0.0, 1.0);
    from + (to - from) * t * t * (3.0 - 2.0 * t)
}

/// An area's distances from its outline, as the shader reads them: its texels row by row (red:
/// how far a texel's middle is inside the polygon, as a share of the deepest; 0 outside), how
/// many either way, where its first corner is and how large a texel is (metres), and the deepest
/// any point of it lies (metres).
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub texels: Vec<u8>,
    pub size: [u32; 2],
    pub origin: Vec2,
    pub texel: f32,
    pub deepest: f32,
}

impl Field {
    /// Where a point of the polygon's plane lies on the picture (its texture coordinates).
    pub fn uv(&self, p: Vec2) -> [f32; 2] {
        let span = Vec2::new(self.size[0] as f32, self.size[1] as f32) * self.texel;
        ((p - self.origin) / span).to_array()
    }
}

/// The distances of a polygon (x, z on the table, either way round): a texel of margin round
/// it, every texel outside it 0. Exact on the texels' middles to half a texel, which is as fine
/// as the frost's edge needs (`TEXEL`).
pub fn field(polygon: &[Vec2]) -> Field {
    field_over(&[polygon])
}

/// The same of all of an area's polygons at once, which do not lie over each other.
pub fn field_over(polygons: &[&[Vec2]]) -> Field {
    let (lo, hi) = polygons.iter().copied().flatten().fold(
        (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    let span = (hi - lo).max(Vec2::splat(1e-6));
    let texel = TEXEL.max(span.max_element() / (MOST_TEXELS - 2) as f32);
    let size = [
        (span.x / texel).ceil() as u32 + 2,
        (span.y / texel).ceil() as u32 + 2,
    ];
    let origin = lo - Vec2::splat(texel);
    let (w, h) = (size[0] as usize, size[1] as usize);
    // Inside: each row's middle crossed by the polygon's sides, filled between pairs.
    let mut inside = vec![false; w * h];
    for row in 0..h {
        let z = origin.y + (row as f32 + 0.5) * texel;
        let mut crossings: Vec<f32> = polygons
            .iter()
            .flat_map(|polygon| {
                let n = polygon.len();
                (0..n).map(move |i| (polygon[i], polygon[(i + 1) % n]))
            })
            .filter(|(a, b)| (a.y > z) != (b.y > z))
            .map(|(a, b)| a.x + (z - a.y) / (b.y - a.y) * (b.x - a.x))
            .collect();
        crossings.sort_by(f32::total_cmp);
        for pair in crossings.as_chunks::<2>().0 {
            let from = ((pair[0] - origin.x) / texel - 0.5).ceil().max(0.0) as usize;
            let to = ((pair[1] - origin.x) / texel - 0.5)
                .floor()
                .min(w as f32 - 1.0);
            if to < 0.0 {
                continue;
            }
            for col in from..=to as usize {
                inside[row * w + col] = true;
            }
        }
    }
    let squared = distances(&inside, w, h);
    let metres: Vec<f32> = squared
        .iter()
        .map(|d| ((d.sqrt() - 0.5).max(0.0)) * texel)
        .collect();
    let deepest = metres.iter().copied().fold(0.0, f32::max).max(texel);
    let texels = metres
        .iter()
        .map(|m| (m / deepest * 255.0).round() as u8)
        .collect();
    Field {
        texels,
        size,
        origin,
        texel,
        deepest,
    }
}

/// How far, squared and in texels, each texel inside is from the nearest outside (0 for those
/// outside): Felzenszwalb and Huttenlocher's transform, down each column and then along each
/// row.
fn distances(inside: &[bool], w: usize, h: usize) -> Vec<f32> {
    const FAR: f32 = 1e20;
    let mut d: Vec<f32> = inside.iter().map(|&i| if i { FAR } else { 0.0 }).collect();
    let mut line = Vec::new();
    for col in 0..w {
        line.clear();
        line.extend((0..h).map(|row| d[row * w + col]));
        let out = across(&line);
        for (row, v) in out.into_iter().enumerate() {
            d[row * w + col] = v;
        }
    }
    for row in 0..h {
        let out = across(&d[row * w..(row + 1) * w]);
        d[row * w..(row + 1) * w].copy_from_slice(&out);
    }
    d
}

/// The lower envelope of the parabolas rooted at each of `f`: one line's squared distances.
fn across(f: &[f32]) -> Vec<f32> {
    let n = f.len();
    let mut out = vec![0.0; n];
    if n == 0 {
        return out;
    }
    let mut v = vec![0usize; n];
    let mut z = vec![0f32; n + 1];
    let mut k = 0;
    z[0] = f32::NEG_INFINITY;
    z[1] = f32::INFINITY;
    let meet = |q: usize, p: usize| {
        let (q2, p2) = ((q * q) as f32, (p * p) as f32);
        ((f[q] + q2) - (f[p] + p2)) / (2.0 * (q as f32 - p as f32))
    };
    for q in 1..n {
        let mut s = meet(q, v[k]);
        while s <= z[k] {
            k -= 1;
            s = meet(q, v[k]);
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f32::INFINITY;
    }
    k = 0;
    for (q, slot) in out.iter_mut().enumerate() {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        let dq = q as f32 - v[k] as f32;
        *slot = dq * dq + f[v[k]];
    }
    out
}

/// The picture of a field's distances, sampled smoothly.
pub fn field_image(field: &Field) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: field.size[0],
            height: field.size[1],
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        field.texels.clone(),
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    image
}

/// A sheet of ice over an area's polygon (named `Ice <position>`).
#[derive(Component, Debug, Clone)]
pub struct Sheet {
    /// How far it has iced over now, and where it is going (`cover`), from where, and since when
    /// (seconds of `Time`'s).
    pub now: f32,
    pub to: f32,
    from: f32,
    began: f32,
}

impl Sheet {
    /// How far it has iced over at `now` (seconds of `Time`'s), going on as it was set off.
    fn at(&self, now: f32) -> f32 {
        reach(self.from, self.to, now - self.began)
    }

    /// Set off towards `to` from where it is at `now`.
    fn towards(&mut self, to: f32, now: f32) {
        self.from = self.at(now);
        self.to = to;
        self.began = now;
    }

    /// Makes `since` seconds of its creep pass at once: a test's.
    #[cfg(test)]
    pub fn hurry(&mut self, since: f32) {
        self.began -= since;
    }
}

/// The sheets drawn, by the area's entity they lie on, so each is made once, and the board they
/// were made for.
#[derive(Resource, Default)]
struct Iced {
    root: Option<Entity>,
    sheets: HashMap<Entity, (Entity, Handle<IceMaterial>)>,
}

/// The look's ice, where the watched game's has some, with its picture's scale (metres to a
/// unit of the canvas) and how far in from an outline its ink reaches, in metres.
fn ice_of<'a>(
    watch: &WatchStatus,
    appearances: &'a Appearances,
) -> Option<(&'a AreaIce, f32, f32)> {
    let table = watch.table.as_ref()?;
    let areas: &AreasLook = appearances.for_game(&table.info.id)?.board.areas()?;
    let ice = areas.ice.as_ref()?;
    let ink = areas.line_width().map_or(0.0, |w| w / 2.0);
    Some((ice, areas.size[0] / areas.canvas[0], ink))
}

/// A sheet of ice over each area the look says it may come to, and each the view marks iced
/// over: frost along its rim, or ice over the whole of it, creeping as that changes. On the
/// board first built (or built again) each is as the position has it, with no creeping.
#[allow(clippy::too_many_arguments)]
fn show(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    time: Res<Time>,
    roots: Query<Entity, With<Footing>>,
    areas: Query<(Entity, &Spot, &Outline, &ChildOf)>,
    mut sheets: Query<&mut Sheet>,
    mut iced: ResMut<Iced>,
    (mut told, mut heard): (Local<Told>, MessageWriter<Own>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<IceMaterial>>,
) {
    let root = roots.single().ok();
    let said = appearances
        .as_deref()
        .and_then(|a| ice_of(&watch, a))
        .filter(|_| root.is_some());
    let fresh = iced.root != root;
    if fresh || said.is_none() {
        for (_, (sheet, _)) in iced.sheets.drain() {
            if let Ok(mut e) = commands.get_entity(sheet) {
                e.despawn();
            }
        }
        iced.root = root;
    }
    let (Some(root), Some((ice, scale, ink)), Some(table)) = (root, said, watch.table.as_ref())
    else {
        return;
    };
    // Heard where a move brings it, once however many areas it comes to; not as the table is read,
    // nor while an earlier position is shown.
    let tick = table.tick().filter(|_| table.again.is_none());
    let played = told.just_played(&table.room_code, tick);
    let mut comes = false;
    let badges = table.state.state.badges();
    let iced_over = |spot: &str| badges.get(spot).is_some_and(|b| b.contains(&ice.badge));
    let rim = ice.rim_metres(scale);
    let now = time.elapsed_secs();
    let first = iced.sheets.is_empty();
    let mut kept = Vec::new();
    for (area, spot, outline, parent) in &areas {
        if parent.parent() != root || outline.trace != Trace::Area {
            continue;
        }
        let covered = iced_over(&spot.0);
        if !covered && !ice.areas.contains(&spot.0) {
            continue;
        }
        kept.push(area);
        let to = cover(covered);
        if let Some((sheet, _)) = iced.sheets.get(&area) {
            if let Ok(mut s) = sheets.get_mut(*sheet)
                && s.to != to
            {
                comes |= covered;
                s.towards(to, now);
            }
            continue;
        }
        // What the area shows: the picture, a little over its entity, or a plate of its own at
        // its top (`board.rs`), as the last move's line has it.
        let look = appearances
            .as_deref()
            .and_then(|a| a.for_game(&table.info.id))
            .and_then(|l| l.board.areas());
        let plate = look
            .and_then(|p| p.at.get(&spot.0))
            .is_some_and(|a| a.plate.is_some());
        let shown = if plate { outline.top } else { PICTURE_LIFT };
        // Of one that stands higher (`relief.rs`), its flat top: the ink is on the lip round that.
        let high = look.map_or(0.0, |a| a.height(&spot.0));
        let corners = relief::crown(&outline.corners, high);
        let ink = (ink - relief::lip(high)).max(0.0);
        let field = field(&corners);
        let mesh = crate::areas::flat(std::slice::from_ref(&corners), shown + ICE_LIFT);
        let uvs: Vec<[f32; 2]> = corners.iter().map(|p| field.uv(*p)).collect();
        let mesh = mesh.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
        // On the board as built, as the position has it; after, creeping from frost alone.
        let start = if first || !covered { to } else { 0.0 };
        comes |= covered && !first;
        let material = materials.add(IceMaterial {
            base: StandardMaterial {
                base_color: Color::WHITE,
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 0.3,
                reflectance: 0.6,
                depth_bias: SORTED_BACK,
                ..default()
            },
            extension: Ice {
                reach: Vec4::new(field.deepest, rim, ink, start),
                field: images.add(field_image(&field)),
            },
        });
        let sheet = commands
            .spawn((
                Name::new(format!("Ice {}", spot.0)),
                Sheet {
                    now: start,
                    to,
                    from: start,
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
        iced.sheets.insert(area, (sheet, material));
    }
    if played && comes {
        heard.write_batch(ice.sound.clone().map(Own));
    }
    iced.sheets.retain(|area, (sheet, _)| {
        let keep = kept.contains(area);
        if !keep && let Ok(mut e) = commands.get_entity(*sheet) {
            e.despawn();
        }
        keep
    });
}

/// Draws the ice in a headless test's app, without the shader (`MaterialPlugin`).
#[cfg(test)]
pub fn draw_in_test(app: &mut App) {
    app.init_asset::<IceMaterial>()
        .init_resource::<Iced>()
        .add_message::<Own>()
        .add_systems(Update, (show, creep).chain());
}

/// Each sheet's ice creeping on, its material told while it moves.
fn creep(
    time: Res<Time>,
    iced: Res<Iced>,
    mut sheets: Query<&mut Sheet>,
    mut materials: ResMut<Assets<IceMaterial>>,
) {
    let now = time.elapsed_secs();
    for (sheet, material) in iced.sheets.values() {
        let Ok(mut s) = sheets.get_mut(*sheet) else {
            continue;
        };
        let at = s.at(now);
        if at == s.now {
            continue;
        }
        s.now = at;
        if let Some(mut m) = materials.get_mut(material) {
            m.extension.reach.w = at;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(side: f32) -> Vec<Vec2> {
        vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(side, 0.0),
            Vec2::new(side, side),
            Vec2::new(0.0, side),
        ]
    }

    /// The field's distance at a point of the plane, in metres, by the texel there.
    fn depth_at(f: &Field, p: Vec2) -> f32 {
        let [u, v] = f.uv(p);
        let (col, row) = (
            (u * f.size[0] as f32) as usize,
            (v * f.size[1] as f32) as usize,
        );
        f.texels[row * f.size[0] as usize + col] as f32 / 255.0 * f.deepest
    }

    #[test]
    fn an_areas_field_is_how_far_in_each_point_lies_from_its_outline() {
        // A square 40 mm across: its middle 20 mm from every side.
        let f = field(&square(0.04));
        assert!((f.deepest - 0.02).abs() < TEXEL, "{}", f.deepest);
        let close = |p: Vec2, want: f32| {
            let got = depth_at(&f, p);
            assert!((got - want).abs() <= TEXEL, "at {p}: {got} for {want}");
        };
        close(Vec2::new(0.02, 0.02), 0.02);
        close(Vec2::new(0.005, 0.02), 0.005);
        close(Vec2::new(0.02, 0.0375), 0.0025);
        close(Vec2::new(0.003, 0.003), 0.003);
        // A margin of a texel all round, nothing in it.
        let [w, h] = f.size;
        assert_eq!((w, h), (82, 82));
        for i in 0..w as usize {
            assert_eq!(f.texels[i], 0);
            assert_eq!(f.texels[(h as usize - 1) * w as usize + i], 0);
        }
        // Its corners are the picture's, as its texture coordinates say.
        assert_eq!(f.uv(f.origin), [0.0, 0.0]);
        let far = f.origin + Vec2::new(w as f32, h as f32) * f.texel;
        let [u, v] = f.uv(far);
        assert!((u - 1.0).abs() < 1e-5 && (v - 1.0).abs() < 1e-5);
    }

    #[test]
    fn a_hollow_areas_field_is_clear_outside_it_and_measured_round_its_hollow() {
        // An L: its notch (the near right quarter) is outside it.
        let l = [
            Vec2::new(0.0, 0.0),
            Vec2::new(0.04, 0.0),
            Vec2::new(0.04, 0.02),
            Vec2::new(0.02, 0.02),
            Vec2::new(0.02, 0.04),
            Vec2::new(0.0, 0.04),
        ];
        // Written the other way round, the same.
        let f = field(&l);
        let mut back = l.to_vec();
        back.reverse();
        assert_eq!(field(&back), f);
        assert_eq!(depth_at(&f, Vec2::new(0.03, 0.03)), 0.0, "the notch");
        // Beside the notch's corner, as far as from it.
        let got = depth_at(&f, Vec2::new(0.015, 0.025));
        assert!((got - 0.005).abs() <= TEXEL, "{got}");
    }

    #[test]
    fn the_polygons_of_one_area_are_measured_as_one_with_nothing_between_them() {
        let one = square(0.04);
        let other: Vec<Vec2> = one.iter().map(|p| *p + Vec2::new(0.06, 0.0)).collect();
        let f = field_over(&[&one, &other]);
        assert_eq!(field_over(&[&one]), field(&one));
        for middle in [0.02, 0.08] {
            let got = depth_at(&f, Vec2::new(middle, 0.02));
            assert!((got - 0.02).abs() <= TEXEL, "{got} at {middle}");
        }
        assert_eq!(depth_at(&f, Vec2::new(0.05, 0.02)), 0.0, "between them");
    }

    #[test]
    fn a_large_area_is_measured_more_coarsely_never_in_more_texels_than_the_most() {
        let f = field(&square(1.2));
        assert!(f.size[0] <= MOST_TEXELS && f.size[1] <= MOST_TEXELS);
        assert!(f.texel > TEXEL);
        assert!((f.deepest - 0.6).abs() <= f.texel);
    }

    #[test]
    fn the_ice_creeps_in_smoothly_and_stops_where_it_is_going() {
        assert_eq!(reach(0.0, 1.0, 0.0), 0.0);
        assert_eq!(reach(0.0, 1.0, CREEP), 1.0);
        assert_eq!(reach(0.0, 1.0, CREEP * 4.0), 1.0);
        assert!((reach(0.0, 1.0, CREEP / 2.0) - 0.5).abs() < 1e-6);
        // Slow at either end, faster between.
        let step = CREEP / 10.0;
        let first = reach(0.0, 1.0, step);
        let middle =
            reach(0.0, 1.0, CREEP / 2.0 + step / 2.0) - reach(0.0, 1.0, CREEP / 2.0 - step / 2.0);
        assert!(first < middle / 2.0);
        // Back out to the rim the same way.
        assert_eq!(reach(1.0, 0.0, CREEP), 0.0);
        // Turned back part of the way, from where it was.
        let mut sheet = Sheet {
            now: 0.0,
            to: 1.0,
            from: 0.0,
            began: 10.0,
        };
        let halfway = sheet.at(10.0 + CREEP / 2.0);
        sheet.towards(0.0, 10.0 + CREEP / 2.0);
        assert_eq!(sheet.at(10.0 + CREEP / 2.0), halfway);
        assert_eq!(sheet.at(10.0 + CREEP * 2.0), 0.0);
        assert_eq!((cover(false), cover(true)), (0.0, 1.0));
    }
}
