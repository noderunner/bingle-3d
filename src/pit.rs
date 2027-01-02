//! Areas of a picture board that burn away, for a game whose look says `[board.areas.pit]`
//! (format 75): while the view marks an area with the look's badge, **it is a pit eaten through
//! the board**, seen into from wherever the camera is. Its walls are broken rock cracked with
//! fire, below them there is nothing but a cloud of embers and the stars, pieces of the crust
//! hang in it, and the ground round its mouth is charred. It opens from the area's middle to its
//! rim as a move burns it (`sound`), the ground blackening ahead of its edge, and cools a little
//! once open; its light falls on what stands near. Which areas have burnt away is the server's;
//! how that looks is this client's (Bingle's ADR 0124), and nothing here names a game.
//!
//! Nothing is cut out of the board. Each polygon of such an area has a sheet of its own lying
//! just over what the area shows, under the last move's line and the picture's layers, never
//! picked, as the ice's is (`ice.rs`), and its shader (`pit/pit.wesl`) follows the line of sight
//! of each point of it down through a pit that is only there in the sums, by the picture of how
//! far each point is from the area's outline that the ice has too (`ice::field`). So a pit of
//! any outline costs two triangles a corner, and is right for each eye of a headset.
//!
//! `opened` and `heat` have no Bevy in them. Nothing flashes: the pit opens once, and its fire
//! only wavers.

use std::collections::HashMap;

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::light::NotShadowCaster;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

use crate::appearance::{Appearances, AreaPit};
use crate::badges::Told;
use crate::board::{Footing, PICTURE_LIFT};
use crate::highlight::{Outline, Trace};
use crate::ice::{Field, field, field_image};
use crate::net::WatchStatus;
use crate::play::Spot;
use crate::relief;
use crate::sounds::Own;

/// Where the shader is loaded from: compiled in, as every file the scene uses is.
const SHADER: &str = "shaders/pit.wesl";

/// A material of a pit where an area was.
pub type PitMaterial = ExtendedMaterial<StandardMaterial, Pit>;

/// What it adds to a `StandardMaterial`; lengths in metres.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, PartialEq)]
pub struct Pit {
    /// The deepest any point of the area lies from its outline, how deep the pit is, how far in
    /// from the outline the picture's ink reaches, and how wide the pit's charred rim is.
    #[uniform(100)]
    pub size: Vec4,
    /// How far it has opened (`opened`), its `heat`, and where its own noise begins.
    #[uniform(101)]
    pub now: Vec4,
    /// From the area's own (x, z) to the field's texture coordinates: a scale and an offset.
    #[uniform(102)]
    pub place: Vec4,
    #[texture(103)]
    #[sampler(104)]
    pub field: Handle<Image>,
}

impl MaterialExtension for Pit {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(crate::assets::path(SHADER).into())
    }
}

pub struct PitPlugin;

impl Plugin for PitPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut()
            .resource_mut::<EmbeddedAssetRegistry>()
            .insert_asset(
                std::path::PathBuf::new(),
                std::path::Path::new(SHADER),
                include_bytes!("pit/pit.wesl").as_slice(),
            );
        app.add_plugins(MaterialPlugin::<PitMaterial>::default())
            .add_systems(crate::loading::Rehearse, rehearse)
            .init_resource::<Burnt>()
            .add_systems(Update, (show, burn).chain());
    }
}

/// How far over what an area shows its pit lies: over the ice (`ice::ICE_LIFT`), under the last
/// move's line and the picture's layers.
const PIT_LIFT: f32 = 0.00003;

/// Drawn before the picture's layers, and after the ice, wherever the camera is (`ice.rs` says
/// why a see-through sheet is reckoned to lie further back).
const SORTED_BACK: f32 = -0.99;

/// How wide the charred rim is that is left inside an area's outline once its pit is open, in
/// metres, and the most of the way to an area's middle it may take.
const RIM: f32 = 0.0045;
const RIM_MOST: f32 = 0.2;

/// How long a pit takes to open from the area's middle to its rim (or to close, should it), and
/// how long after that its fire has died down to what it stays at, in seconds.
pub const OPENS: f32 = 3.2;
const COOLS: f32 = 5.0;

/// How hot an open pit stays, where 1 is as it opens.
const EMBERS: f32 = 0.35;

/// The color of a pit's light, how bright it is as it opens (lumens, for an area whose middle is
/// 1 m from its outline: it goes by the square of that), how high over the board it hangs and
/// how far it reaches (shares of the same).
const GLOW: Color = Color::srgb(1.0, 0.36, 0.08);
const LUMENS: f32 = 26_000.0;
const HANGS: f32 = 0.55;
const REACHES: f32 = 4.0;

/// How far a pit has opened, `since` seconds after it began to go from `from` towards `to`:
/// there after `OPENS`, breaking out quickly and slowing as it nears the rim.
pub fn opened(from: f32, to: f32, since: f32) -> f32 {
    let t = (since / OPENS).clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - t).powf(2.2);
    from + (to - from) * eased
}

/// How hot a pit is, `since` seconds after it began to open: 1 until it is open, then down to
/// `EMBERS`.
pub fn heat(since: f32) -> f32 {
    let t = ((since - OPENS) / COOLS).clamp(0.0, 1.0);
    1.0 + (EMBERS - 1.0) * t * t * (3.0 - 2.0 * t)
}

/// Where an area's own noise begins, by its position's name and which of its polygons it is, so
/// that no two pits are alike and each is the same on any machine.
fn seed(spot: &str, nth: usize) -> Vec2 {
    let mut h: u32 = 2_166_136_261;
    for b in spot.bytes().chain([nth as u8]) {
        h = (h ^ u32::from(b)).wrapping_mul(16_777_619);
    }
    Vec2::new((h & 0xffff) as f32, (h >> 16) as f32) / 65_536.0 * 2.0
}

/// From an area's own (x, z) to its field's texture coordinates.
fn place(field: &Field) -> Vec4 {
    let span = UVec2::from(field.size).as_vec2() * field.texel;
    let offset = -field.origin / span;
    Vec4::new(1.0 / span.x, 1.0 / span.y, offset.x, offset.y)
}

/// A sheet a pit is seen through, over an area's polygon (named `Pit <position>`).
#[derive(Component, Debug, Clone)]
pub struct Mouth {
    /// How far it has opened now, and where it is going, from where, and since when (seconds of
    /// `Time`'s).
    pub now: f32,
    pub to: f32,
    from: f32,
    began: f32,
}

impl Mouth {
    fn at(&self, now: f32) -> f32 {
        opened(self.from, self.to, now - self.began)
    }

    /// Set off towards `to` from where it is at `now`.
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

/// A pit's light, and how bright it is at its hottest.
#[derive(Component)]
struct Lamp(f32);

/// The pits drawn, by the area's entity each lies on, and the board they were made for.
#[derive(Resource, Default)]
struct Burnt {
    root: Option<Entity>,
    mouths: HashMap<Entity, (Entity, Handle<PitMaterial>)>,
}

/// The look's pits, where the watched game's has some, with its picture's scale (metres to a
/// unit of the canvas) and how far in from an outline its ink reaches, in metres.
fn pit_of<'a>(
    watch: &WatchStatus,
    appearances: &'a Appearances,
) -> Option<(&'a AreaPit, f32, f32)> {
    let table = watch.table.as_ref()?;
    let areas = appearances.for_game(&table.info.id)?.board.areas()?;
    let ink = areas.line_width().map_or(0.0, |w| w / 2.0);
    Some((areas.pit.as_ref()?, areas.size[0] / areas.canvas[0], ink))
}

/// A pit in each area the view marks burnt away, opening as that comes; on the board first
/// built (or built again) those there are stand open. One the view marks no longer (an earlier
/// position is looked at, a move is taken back) closes, and its sheet goes.
#[allow(clippy::too_many_arguments)]
fn show(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    time: Res<Time>,
    roots: Query<Entity, With<Footing>>,
    areas: Query<(Entity, &Spot, &Outline, &ChildOf)>,
    mut mouths: Query<&mut Mouth>,
    (mut burnt, mut built): (ResMut<Burnt>, Local<bool>),
    (mut told, mut heard): (Local<Told>, MessageWriter<Own>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<PitMaterial>>,
) {
    let root = roots.single().ok();
    let said = appearances
        .as_deref()
        .and_then(|a| pit_of(&watch, a))
        .filter(|_| root.is_some());
    if burnt.root != root || said.is_none() {
        for (_, (mouth, _)) in burnt.mouths.drain() {
            if let Ok(mut e) = commands.get_entity(mouth) {
                e.despawn();
            }
        }
        burnt.root = root;
        *built = false;
    }
    let (Some(root), Some((pit, scale, ink)), Some(table)) = (root, said, watch.table.as_ref())
    else {
        return;
    };
    // Heard where a move brings it, once however many areas it burns; not as the table is read,
    // nor while an earlier position is shown.
    let tick = table.tick().filter(|_| table.again.is_none());
    let played = told.just_played(&table.room_code, tick);
    let badges = table.state.state.badges();
    let gone = |spot: &str| badges.get(spot).is_some_and(|b| b.contains(&pit.badge));
    let now = time.elapsed_secs();
    let mut comes = false;
    let mut kept = Vec::new();
    let mut nth: HashMap<&str, usize> = HashMap::new();
    let mut any = false;
    for (area, spot, outline, parent) in &areas {
        if parent.parent() != root || outline.trace != Trace::Area {
            continue;
        }
        any = true;
        let which = nth.entry(&spot.0).or_default();
        *which += 1;
        let is = gone(&spot.0);
        let to = if is { 1.0 } else { 0.0 };
        if let Some((mouth, _)) = burnt.mouths.get(&area) {
            if let Ok(mut m) = mouths.get_mut(*mouth) {
                if m.to != to {
                    comes |= is;
                    m.towards(to, now);
                }
                if is || m.at(now) > 0.0 {
                    kept.push(area);
                }
            } else {
                kept.push(area);
            }
            continue;
        }
        if !is {
            continue;
        }
        kept.push(area);
        comes |= *built;
        // What the area shows: the picture, or a plate of its own at its top, as the ice's has it.
        let look = appearances
            .as_deref()
            .and_then(|a| a.for_game(&table.info.id))
            .and_then(|l| l.board.areas());
        let plate = look
            .and_then(|p| p.at.get(&spot.0))
            .is_some_and(|a| a.plate.is_some());
        let shown = if plate { outline.top } else { PICTURE_LIFT };
        // In one that stands higher (`relief.rs`) it is eaten down from its flat top.
        let high = look.map_or(0.0, |a| a.height(&spot.0));
        let corners = relief::crown(&outline.corners, high);
        let ink = (ink - relief::lip(high)).max(0.0);
        let field = field(&corners);
        let (from, began) = if *built {
            (0.0, now)
        } else {
            // Long since open, and cooled.
            (1.0, now - OPENS - COOLS)
        };
        let seed = seed(&spot.0, *which);
        let material = materials.add(PitMaterial {
            base: base(),
            extension: Pit {
                size: Vec4::new(
                    field.deepest,
                    pit.deep_metres(scale),
                    ink,
                    RIM.min(field.deepest * RIM_MOST),
                ),
                now: Vec4::new(from, heat(now - began), seed.x, seed.y),
                place: place(&field),
                field: images.add(field_image(&field)),
            },
        });
        let mouth = commands
            .spawn((
                Name::new(format!("Pit {}", spot.0)),
                Mouth {
                    now: from,
                    to,
                    from,
                    began,
                },
                Mesh3d(meshes.add(crate::areas::flat(
                    std::slice::from_ref(&corners),
                    shown + PIT_LIFT,
                ))),
                MeshMaterial3d(material.clone()),
                Transform::default(),
                NotShadowCaster,
                Pickable::IGNORE,
                ChildOf(area),
            ))
            .id();
        let middle = middle(&field);
        commands.spawn((
            Name::new("The pit's light"),
            Lamp(LUMENS * field.deepest * field.deepest),
            PointLight {
                color: GLOW,
                intensity: 0.0,
                range: field.deepest * REACHES,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(middle.x, shown + field.deepest * HANGS, middle.y),
            ChildOf(mouth),
        ));
        burnt.mouths.insert(area, (mouth, material));
    }
    *built |= any;
    if played && comes {
        heard.write_batch(pit.sound.clone().map(Own));
    }
    burnt.mouths.retain(|area, (mouth, _)| {
        let keep = kept.contains(area);
        if !keep && let Ok(mut e) = commands.get_entity(*mouth) {
            e.despawn();
        }
        keep
    });
}

/// What the sheet over an area is, apart from what is seen through it.
fn base() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::WHITE,
        alpha_mode: AlphaMode::Blend,
        reflectance: 0.2,
        depth_bias: SORTED_BACK,
        ..default()
    }
}

/// Opens one too small to be seen behind the loading screen, for its shader (`loading.rs`).
fn rehearse(
    mut commands: Commands,
    stage: crate::loading::Stage,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<PitMaterial>>,
) {
    let burns = stage.look().and_then(|l| l.board.areas());
    if burns.is_none_or(|areas| areas.pit.is_none()) {
        return;
    }
    let corners = crate::portal::round(0.05);
    let field = field(&corners);
    let material = materials.add(PitMaterial {
        base: base(),
        extension: Pit {
            size: Vec4::new(field.deepest, 0.05, 0.0, RIM),
            now: Vec4::new(1.0, 0.0, 0.0, 0.0),
            place: place(&field),
            field: images.add(field_image(&field)),
        },
    });
    let on = crate::loading::speck(&mut commands);
    let sheet = crate::areas::flat(std::slice::from_ref(&corners), 0.0);
    commands.spawn((
        Mesh3d(meshes.add(sheet)),
        MeshMaterial3d(material),
        Transform::default(),
        NotShadowCaster,
        Pickable::IGNORE,
        ChildOf(on),
    ));
}

/// The point of an area furthest from its outline (x, z), where its pit opens: of several as far,
/// as along the middle of a long one, the nearest to the middle of them all.
pub(crate) fn middle(field: &Field) -> Vec2 {
    let most = field.texels.iter().copied().max().unwrap_or(0);
    let deepest: Vec<Vec2> = (0..field.texels.len() as u32)
        .filter(|i| field.texels[*i as usize] == most)
        .map(|i| UVec2::new(i % field.size[0], i / field.size[0]).as_vec2() + 0.5)
        .collect();
    let mean = deepest.iter().sum::<Vec2>() / deepest.len().max(1) as f32;
    let nearest = deepest.into_iter().min_by(|a, b| {
        a.distance_squared(mean)
            .total_cmp(&b.distance_squared(mean))
    });
    field.origin + nearest.unwrap_or_default() * field.texel
}

/// Each pit opening and cooling, its material and its light told while they change.
fn burn(
    time: Res<Time>,
    burnt: Res<Burnt>,
    mut mouths: Query<&mut Mouth>,
    mut lamps: Query<(&Lamp, &ChildOf, &mut PointLight)>,
    mut materials: ResMut<Assets<PitMaterial>>,
) {
    let now = time.elapsed_secs();
    let mut lit: HashMap<Entity, f32> = HashMap::new();
    for (mouth, material) in burnt.mouths.values() {
        let Ok(mut m) = mouths.get_mut(*mouth) else {
            continue;
        };
        let at = m.at(now);
        let hot = heat(now - m.began);
        lit.insert(*mouth, at * hot);
        if m.now != at {
            m.now = at;
        }
        let told = materials
            .get(material)
            .map(|m| (m.extension.now.x, m.extension.now.y));
        if told != Some((at, hot))
            && let Some(mut m) = materials.get_mut(material)
        {
            m.extension.now.x = at;
            m.extension.now.y = hot;
        }
    }
    for (lamp, of, mut light) in &mut lamps {
        if let Some(share) = lit.get(&of.parent()) {
            // It wavers, slowly: two waves out of step.
            let waver = 1.0 + 0.05 * (now * 1.7).sin() + 0.04 * (now * 2.9 + 1.0).sin();
            light.intensity = lamp.0 * share * waver;
        }
    }
}

/// Draws the pits in a headless test's app, without the shader (`MaterialPlugin`).
#[cfg(test)]
pub fn draw_in_test(app: &mut App) {
    app.init_asset::<PitMaterial>()
        .init_resource::<Burnt>()
        .add_message::<Own>()
        .add_systems(Update, (show, burn).chain());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pit_opens_quickly_at_first_and_slows_to_its_rim() {
        assert_eq!(opened(0.0, 1.0, 0.0), 0.0);
        assert_eq!(opened(0.0, 1.0, OPENS), 1.0);
        assert_eq!(opened(0.0, 1.0, OPENS * 3.0), 1.0);
        let step = OPENS / 10.0;
        let each: Vec<f32> = (0..10)
            .map(|i| opened(0.0, 1.0, step * (i + 1) as f32) - opened(0.0, 1.0, step * i as f32))
            .collect();
        assert!(each.windows(2).all(|w| w[0] > w[1]), "{each:?}");
        // Closed again the same way, and from part of the way where it is turned back.
        assert_eq!(opened(1.0, 0.0, OPENS), 0.0);
        let mut mouth = Mouth {
            now: 0.0,
            to: 1.0,
            from: 0.0,
            began: 10.0,
        };
        let half = mouth.at(10.0 + OPENS / 4.0);
        mouth.towards(0.0, 10.0 + OPENS / 4.0);
        assert_eq!(mouth.at(10.0 + OPENS / 4.0), half);
        assert!(half > 0.0 && half < 1.0);
    }

    /// Nothing flashes: it is hottest as it opens and only cools after, a little at a time.
    #[test]
    fn a_pit_cools_once_it_is_open_and_never_flares_again() {
        assert_eq!(heat(0.0), 1.0);
        assert_eq!(heat(OPENS), 1.0);
        assert!((heat(OPENS + COOLS) - EMBERS).abs() < 1e-6);
        let frames: Vec<f32> = (0..900).map(|i| heat(i as f32 / 60.0)).collect();
        for w in frames.windows(2) {
            assert!(w[1] <= w[0] && w[0] - w[1] < 0.01, "{w:?}");
        }
    }

    #[test]
    fn every_pit_has_a_noise_of_its_own_and_the_same_one_each_time() {
        assert_eq!(seed("hook", 1), seed("hook", 1));
        assert_ne!(seed("hook", 1), seed("isles", 1));
        assert_ne!(seed("isles", 1), seed("isles", 2));
        let s = seed("hook", 1);
        assert!((0.0..=2.0).contains(&s.x) && (0.0..=2.0).contains(&s.y));
    }

    #[test]
    fn the_shader_finds_a_point_of_the_area_on_its_field_as_the_field_does() {
        let corners = [
            Vec2::new(-0.02, -0.03),
            Vec2::new(0.05, -0.03),
            Vec2::new(0.05, 0.01),
            Vec2::new(-0.02, 0.01),
        ];
        let f = field(&corners);
        let to = place(&f);
        for p in [corners[0], corners[2], Vec2::new(0.01, -0.02)] {
            let [u, v] = f.uv(p);
            assert!((p.x * to.x + to.z - u).abs() < 1e-5, "{p}");
            assert!((p.y * to.y + to.w - v).abs() < 1e-5, "{p}");
        }
        // Its middle is as far from its outline as any point: half its shorter side.
        let m = middle(&f);
        assert!((m.y + 0.01).abs() < 0.001, "{m}");
        assert!((m.x - 0.015).abs() < 0.001, "{m}");
    }
}
