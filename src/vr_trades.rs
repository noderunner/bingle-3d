//! What a headset's picture gives up for speed: `--vr-trade figures=8000,cascades=2,lamps=4`, or
//! `vr_trade` in `config.toml`. Each is measured by itself and together with the others in
//! `docs/vr-performance.md`.
//!
//! - `figures=N`: a model of more triangles than `N` is drawn with about that many (`simplify.rs`), if it
//!   is drawn no larger than a piece on a board (`LARGEST`) wherever it is: not the furniture, nor who
//!   sits at it. The figures are made of tens of thousands, and one on a board a metre away is some sixty pixels tall in
//!   a headset: most of them are smaller than a pixel, and each is still worked out for each eye and again
//!   for every map of shadows. **The model stays the same asset with a shorter list of triangles**, so
//!   its skeleton, its pictures and all that knows it by its mesh go on as they were.
//! - `cascades=N`: the most maps the sun's shadows are drawn in, over the same distance.
//! - `lamps=N`: only the `N` strongest lamps of the place are lit. What a pixel costs goes by how many lamps
//!   reach it, far more than by anything drawn there.
//! - `lampshadows=off`: the lamps cast no shadows; the sun still does.
//! - `shadowedge=hard`: a shadow's edge is looked up in one place and not in nine.
//! - `shadows=N`: the width of each of the sun's maps.
//! - `msaa=N`: the samples of a pixel's edges: 4 as ever, 2 or 1.
//! - `pipelined=on`: the next frame's game is worked out while this one is drawn. A frame takes as long as
//!   the longer of the two and not as both; what the hands do is seen a frame later. The head is not: the
//!   eyes are placed as they are drawn.
//!
//! Reading them has no Bevy systems in it.

use std::collections::HashMap;
use std::fmt;

use bevy::asset::AssetId;
use bevy::light::{
    CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap,
    ShadowFilteringMethod,
};
use bevy::mesh::{Indices, VertexAttributeValues};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};

use crate::outline::Outlines;
use crate::scene::{Headset, LampLight};
use crate::simplify::simplify;

/// What `config.toml` keeps (`vr_trade`), put here by the network's plugin, which reads it.
#[derive(Resource, Debug, Default, Clone)]
pub struct Kept(pub Option<String>);

/// What is given up. Nothing by default.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Trades {
    pub figures: Option<usize>,
    pub cascades: Option<usize>,
    pub lamps: Option<usize>,
    pub no_lamp_shadows: bool,
    pub hard_edges: bool,
    pub shadows: Option<usize>,
    pub msaa: Option<u32>,
    /// Read as the client starts, before there is an app (`vr::with_headset`).
    pub pipelined: bool,
}

/// Reads a list such as `figures=8000,cascades=2`, or says which word it does not know.
pub fn parse(text: &str) -> Result<Trades, String> {
    let mut trades = Trades::default();
    for word in text.split(',').map(str::trim).filter(|w| !w.is_empty()) {
        let wrong = || {
            format!(
                "{word:?} is none of figures=N, cascades=N, lamps=N, lampshadows=off, shadowedge=hard, shadows=N, msaa=N, pipelined=on"
            )
        };
        let (what, value) = word.split_once('=').ok_or_else(wrong)?;
        let number = value.parse::<usize>().ok();
        match (what, number) {
            ("figures", Some(n)) if n >= 100 => trades.figures = Some(n),
            ("cascades", Some(n)) if (1..=4).contains(&n) => trades.cascades = Some(n),
            ("shadows", Some(n)) if n.is_power_of_two() && (256..=4096).contains(&n) => {
                trades.shadows = Some(n);
            }
            ("msaa", Some(n)) if [1, 2, 4].contains(&n) => trades.msaa = Some(n as u32),
            ("lamps", Some(n)) => trades.lamps = Some(n),
            ("lampshadows", None) if value == "off" => trades.no_lamp_shadows = true,
            ("shadowedge", None) if value == "hard" => trades.hard_edges = true,
            ("pipelined", None) if value == "on" => trades.pipelined = true,
            _ => return Err(wrong()),
        }
    }
    Ok(trades)
}

/// The list [`parse`] reads it from.
impl fmt::Display for Trades {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let number = |what: &str, n: Option<usize>| n.map(|n| format!("{what}={n}"));
        let word = |said: &str, on: bool| on.then(|| said.to_string());
        let all = [
            number("figures", self.figures),
            number("cascades", self.cascades),
            number("lamps", self.lamps),
            word("lampshadows=off", self.no_lamp_shadows),
            word("shadowedge=hard", self.hard_edges),
            number("shadows", self.shadows),
            number("msaa", self.msaa.map(|n| n as usize)),
            word("pipelined=on", self.pipelined),
        ];
        let all: Vec<String> = all.into_iter().flatten().collect();
        f.write_str(&all.join(","))
    }
}

/// What is given up in this run: what `--vr-trade` asks, else what `config.toml` keeps.
pub fn chosen(asked: Option<Trades>, kept: Option<&str>) -> Trades {
    let kept = || {
        parse(kept?)
            .inspect_err(|e| warn!("config.toml: vr_trade: {e}"))
            .ok()
    };
    asked.or_else(kept).unwrap_or_default()
}

/// For a run in a headset.
pub struct VrTradesPlugin {
    /// `--vr-trade`, in place of what is kept.
    pub asked: Option<Trades>,
}

impl Plugin for VrTradesPlugin {
    fn build(&self, app: &mut App) {
        let kept = app.world().get_resource::<Kept>();
        let trades = chosen(self.asked, kept.and_then(|kept| kept.0.as_deref()));
        if trades == Trades::default() {
            return;
        }
        info!("the headset's picture gives up: {trades:?}");
        app.insert_resource(trades)
            .init_resource::<Thinning>()
            .add_systems(Update, (no_lamp_shadows, fewer_lamps, fewer_cascades, eyes))
            .add_systems(PostUpdate, thin.after(TransformSystems::Propagate));
        if let Some(size) = trades.shadows {
            app.insert_resource(DirectionalLightShadowMap { size });
        }
    }
}

/// The models of too many triangles.
#[derive(Resource, Default)]
struct Thinning {
    models: HashMap<AssetId<Mesh>, Model>,
    tasks: HashMap<AssetId<Mesh>, Task<Vec<u32>>>,
}

struct Model {
    /// Its triangles as they were read, to be put back.
    whole: Vec<u32>,
    /// Those it is drawn with instead, once they are worked out.
    fewer: Vec<u32>,
    /// How far it reaches from its middle, before it is made larger or smaller to be drawn.
    reach: f32,
    size: Size,
}

/// How large a model is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Size {
    /// It is not drawn yet.
    Unknown,
    /// Each of it is no larger than a piece on a board.
    Piece,
    /// One of it is, or was, larger: a figure that stands on the floor too, or that rises over the table.
    /// It stays whole from then on.
    Large,
}

impl Size {
    /// What it is with one more of it drawn, reaching this far.
    fn with(self, reach: f32) -> Size {
        if self == Size::Large || reach > LARGEST {
            Size::Large
        } else {
            Size::Piece
        }
    }
}

/// The farthest a model may reach from its middle, as it is drawn, to be a piece on a board, in metres.
const LARGEST: f32 = 0.2;

/// How far these corners reach from their middle.
fn reach(places: &[[f32; 3]]) -> f32 {
    let (least, most) = places
        .iter()
        .map(|p| Vec3::from(*p))
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), p| {
            (a.min(p), b.max(p))
        });
    (most - least).max(Vec3::ZERO).length() / 2.0
}

/// A mesh's corners and triangles, if it is made of triangles and still here to be read.
fn read(mesh: &Mesh) -> Option<(Vec<[f32; 3]>, Vec<u32>)> {
    let Ok(VertexAttributeValues::Float32x3(places)) = mesh.try_attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return None;
    };
    let triangles = mesh.try_indices().ok()?.iter().map(|i| i as u32).collect();
    Some((places.clone(), triangles))
}

/// Has each piece's model that is made of too many triangles drawn with fewer, once it is loaded and drawn.
/// Worked out off the main thread: until it is ready the model is drawn whole.
///
/// - **One model is drawn at several sizes**, on the board and as something of the room's: it goes by the
///   largest, and is put back whole when a larger one comes.
/// - **A file is read again, and its models put back whole, whenever a part of it that nothing held is asked
///   for**: that is told as a change to the model, so changes are looked at too, and what was worked out is
///   put in again.
fn thin(
    trades: Res<Trades>,
    server: Res<AssetServer>,
    mut loaded: MessageReader<AssetEvent<Mesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut thinning: ResMut<Thinning>,
    drawn: Query<(Ref<Mesh3d>, Ref<GlobalTransform>)>,
    outlines: Option<Res<Outlines>>,
) {
    let Some(most) = trades.figures else {
        return;
    };
    let Thinning { models, tasks } = &mut *thinning;
    let mut put: Vec<AssetId<Mesh>> = Vec::new();
    for event in loaded.read() {
        match event {
            AssetEvent::Added { id } | AssetEvent::Modified { id } => {
                // Only what is read from a file: what the client makes itself is as fine as it means to be.
                if server.get_path(*id).is_none() {
                    continue;
                }
                let corners = meshes
                    .get(*id)
                    .and_then(|m| Some(m.try_indices().ok()?.len()));
                let Some(corners) = corners.filter(|n| n / 3 > most) else {
                    continue;
                };
                match models.get(id) {
                    Some(model) if model.whole.len() == corners => put.push(*id),
                    // As few as it could be made, and still more than was asked.
                    Some(model) if model.fewer.len() == corners => {}
                    _ => {
                        let Some((places, whole)) = meshes.get(*id).and_then(read) else {
                            continue;
                        };
                        tasks.remove(id);
                        let model = Model {
                            whole,
                            fewer: Vec::new(),
                            reach: reach(&places),
                            size: Size::Unknown,
                        };
                        models.insert(*id, model);
                    }
                }
            }
            AssetEvent::Removed { id } => {
                models.remove(id);
                tasks.remove(id);
            }
            _ => {}
        }
    }
    // A model is loaded after the thing that is drawn with it is there, which does not change for it.
    let new = models.values().any(|m| m.size == Size::Unknown);
    for (mesh, at) in &drawn {
        if !(new || at.is_changed() || mesh.is_changed()) {
            continue;
        }
        let Some(model) = models.get_mut(&mesh.id()) else {
            continue;
        };
        let was = model.size;
        model.size = was.with(model.reach * at.scale().max_element());
        if model.size == was {
            continue;
        }
        if model.size == Size::Large {
            tasks.remove(&mesh.id());
            put.push(mesh.id());
        } else if let Some((places, _)) = meshes.get(mesh.id()).and_then(read) {
            let whole = model.whole.clone();
            let task =
                AsyncComputeTaskPool::get().spawn(async move { simplify(&places, &whole, most) });
            tasks.insert(mesh.id(), task);
        }
    }
    tasks.retain(|id, task| {
        let Some(fewer) = block_on(poll_once(task)) else {
            return true;
        };
        if let Some(model) = models.get_mut(id) {
            model.fewer = fewer;
            put.push(*id);
        }
        false
    });
    for id in put {
        let Some(model) = models.get(&id) else {
            continue;
        };
        // Nothing was worked out, so nothing was put in.
        if model.fewer.is_empty() || model.fewer.len() >= model.whole.len() {
            continue;
        }
        let triangles = if model.size == Size::Large {
            &model.whole
        } else {
            &model.fewer
        };
        // The line round it is a copy of it, corner for corner, and is made of the same triangles: one made
        // from here on is copied from what is there now.
        let line = outlines.as_ref().and_then(|o| o.shell(id)).map(Handle::id);
        for id in line.into_iter().chain([id]) {
            let there = meshes
                .get(id)
                .and_then(|m| Some(m.try_indices().ok()?.len()));
            if there == Some(triangles.len()) {
                continue;
            }
            if let Some(mut mesh) = meshes.get_mut(id) {
                mesh.insert_indices(Indices::U32(triangles.clone()));
            }
        }
    }
}

fn no_lamp_shadows(
    trades: Res<Trades>,
    mut spots: Query<&mut SpotLight, Changed<SpotLight>>,
    mut points: Query<&mut PointLight, Changed<PointLight>>,
) {
    if !trades.no_lamp_shadows {
        return;
    }
    for mut lamp in spots.iter_mut().filter(|l| l.shadow_maps_enabled) {
        lamp.shadow_maps_enabled = false;
    }
    for mut lamp in points.iter_mut().filter(|l| l.shadow_maps_enabled) {
        lamp.shadow_maps_enabled = false;
    }
}

/// Puts out all but the strongest lamps, whenever a place's lamps are set up.
fn fewer_lamps(
    trades: Res<Trades>,
    mut lamps: Query<(Entity, &LampLight, &mut Visibility)>,
    new: Query<(), Added<LampLight>>,
) {
    let Some(most) = trades.lamps else {
        return;
    };
    if new.is_empty() {
        return;
    }
    let mut strongest: Vec<(Entity, f32)> = lamps.iter().map(|(e, l, _)| (e, l.lumens)).collect();
    strongest.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (lamp, _) in strongest.into_iter().skip(most) {
        if let Ok((_, _, mut seen)) = lamps.get_mut(lamp) {
            *seen = Visibility::Hidden;
        }
    }
}

/// The same distance in fewer maps.
fn fewer_cascades(
    trades: Res<Trades>,
    mut suns: Query<&mut CascadeShadowConfig, Added<CascadeShadowConfig>>,
) {
    let Some(most) = trades.cascades else {
        return;
    };
    for mut config in &mut suns {
        if config.bounds.len() <= most {
            continue;
        }
        let far = config.bounds[config.bounds.len() - 1];
        // The first map is over the table, where the shadows are looked at.
        let first = config.bounds[0].max(1.3).min(far);
        *config = CascadeShadowConfigBuilder {
            num_cascades: most,
            minimum_distance: config.minimum_distance,
            first_cascade_far_bound: first,
            maximum_distance: far,
            ..default()
        }
        .build();
    }
}

/// A headset's eyes whose samples were just told.
type NewEyes = (With<Headset>, Changed<Msaa>);

/// The eyes' edges, which `scene.rs` smooths as it lights them, and how they look shadows up.
fn eyes(mut commands: Commands, trades: Res<Trades>, eyes: Query<(Entity, &Msaa), NewEyes>) {
    if trades.hard_edges {
        for (eye, _) in &eyes {
            commands
                .entity(eye)
                .insert(ShadowFilteringMethod::Hardware2x2);
        }
    }
    let wanted = match trades.msaa {
        Some(1) => Msaa::Off,
        Some(2) => Msaa::Sample2,
        _ => return,
    };
    for (eye, _) in eyes.iter().filter(|(_, now)| **now != wanted) {
        commands.entity(eye).insert(wanted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_of_trades_is_read_and_a_wrong_word_is_said() {
        let all = parse(
            "figures=8000, cascades=2,lamps=4,lampshadows=off,shadowedge=hard,shadows=1024,msaa=2,pipelined=on",
        );
        let wanted = Trades {
            figures: Some(8000),
            cascades: Some(2),
            lamps: Some(4),
            no_lamp_shadows: true,
            hard_edges: true,
            shadows: Some(1024),
            msaa: Some(2),
            pipelined: true,
        };
        assert_eq!(all, Ok(wanted));
        assert_eq!(parse(&wanted.to_string()), Ok(wanted));
        assert_eq!(Trades::default().to_string(), "");
        assert_eq!(parse(""), Ok(Trades::default()));
        for wrong in [
            "figures",
            "figures=ten",
            "msaa=3",
            "lamps=off",
            "shadows=1000",
            "x=1",
        ] {
            assert!(parse(wrong).unwrap_err().contains(wrong), "{wrong}");
        }
    }

    #[test]
    fn what_is_asked_goes_before_what_is_kept() {
        let kept = Some("msaa=2,pipelined=on");
        assert!(chosen(None, kept).pipelined);
        assert_eq!(chosen(None, kept).msaa, Some(2));
        // The whole list and not a word of it: one asked for alone leaves the others as they are.
        let asked = parse("lamps=4").unwrap();
        assert_eq!(chosen(Some(asked), kept), asked);
        assert_eq!(chosen(None, None), Trades::default());
        assert_eq!(chosen(None, Some("msaa=3")), Trades::default());
    }

    #[test]
    fn a_models_reach_is_from_its_middle() {
        assert_eq!(reach(&[[1.0, 0.0, 0.0], [4.0, 4.0, 0.0]]), 2.5);
        assert_eq!(reach(&[]), 0.0);
    }

    #[test]
    fn a_model_goes_by_the_largest_of_it() {
        let piece = Size::Unknown.with(0.03);
        assert_eq!(piece, Size::Piece);
        assert_eq!(piece.with(0.04), Size::Piece);
        let both = piece.with(1.0);
        assert_eq!(both, Size::Large);
        assert_eq!(both.with(0.03), Size::Large);
    }

    #[test]
    fn the_strongest_lamps_stay_lit() {
        let mut app = App::new();
        app.insert_resource(Trades {
            lamps: Some(2),
            ..default()
        })
        .add_systems(Update, fewer_lamps);
        let lamps = [3.0, 1.0, 2.0].map(|lumens| {
            let lamp = LampLight::of(lumens);
            app.world_mut().spawn((lamp, Visibility::Inherited)).id()
        });
        app.update();
        let lit = lamps.map(|l| app.world().get::<Visibility>(l) != Some(&Visibility::Hidden));
        assert_eq!(lit, [true, false, true]);
    }

    #[test]
    fn a_sun_of_four_maps_is_given_two_over_the_same_distance() {
        let mut app = App::new();
        let trades = Trades {
            cascades: Some(2),
            ..default()
        };
        app.insert_resource(trades)
            .add_systems(Update, fewer_cascades);
        let config = CascadeShadowConfigBuilder {
            num_cascades: 4,
            maximum_distance: 14.0,
            ..default()
        };
        let sun = app.world_mut().spawn(config.build()).id();
        app.update();
        let bounds = &app.world().get::<CascadeShadowConfig>(sun).unwrap().bounds;
        assert_eq!(bounds.len(), 2);
        assert!((bounds[1] - 14.0).abs() < 1e-3);
    }
}
