//! A few models and nothing else (`--models NAME[,NAME...]`): each as its look draws it, side by
//! side in the light of the plain table, with nothing behind them. For pictures taken by a
//! script (`--frames`, `--screenshot`) to check a model by: where the showcase shows everything
//! small, this shows what was asked for as large as the window lets it.
//!
//! - **A name** is a piece's in a look (`pawn`), or a model's file (`models/chess/pawn.glb`,
//!   `pawn.glb`, `pawn`). `NAME@SEAT` is that piece as the seat `SEAT` of its look has it; with
//!   no seat, the first seat's. A model no look draws is shown in a plain grey. A name nothing
//!   answers to stops the run before it starts, with the names there are.
//! - **Drawn as its look draws it**: its materials and its seat's, its size, its line, and with
//!   a skeleton its clips, playing as it stands (`showcase::stand`).
//! - **The light is an environment's** (`Environment::bare`): the plain table's, or with
//!   `--environment` that one's, with no ground, no model and black behind.
//! - **The camera** frames them all, looking at their faces from the sun's side, and may come
//!   much nearer than a player does (`camera::Closest`). `--view` turns it: its distance (0 for
//!   the one that frames them) and its `X,Z,H`, measured from their middle.
//!
//! The interface stands aside, as in the showcase (and in a script's run the pointer's hand),
//! and nothing is kept in `config.toml`.

use std::f32::consts::FRAC_PI_8;

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;

use crate::appearance::Appearances;
use crate::camera::{Closest, OrbitCamera, StartView};
use crate::environment::{self, Chosen, Environments};
use crate::look::MaterialSpec;
use crate::rig::Rigs;
use crate::showcase::{self, Shown};
use crate::toon::Toons;
use crate::{assets, outline, props};

pub struct ModelViewPlugin {
    /// `--models`: what to show, in the order given.
    pub names: Vec<String>,
    /// `--view`, as it was written.
    pub view: Option<String>,
    /// `--environment`: whose light, in place of the plain table's.
    pub environment: Option<String>,
    /// Whether a script limits the run: time then goes on by a frame's worth each frame.
    pub scripted: bool,
}

/// How near the camera may come: a model is a few centimetres high.
pub const CLOSEST: f32 = 0.02;
/// Where the camera looks from, unless `--view` says: at the models' faces (which look to -Z,
/// across the board from their seat's side), a little from the side the sun is on and from above.
const YAW: f32 = 155.0;
const PITCH: f32 = 14.0;
/// The window's shape the models are framed for: no wider than this.
const ASPECT: f32 = 1.6;
/// How much more of the picture than the models there is, each way.
const MARGIN: f32 = 1.2;
/// Between two models, as a share of the widest of them, and at the least.
const APART: f32 = 0.2;
const LEAST_APART: f32 = 0.004;

/// What stands in the view, and where.
#[derive(Resource, Debug, Clone)]
struct Standing(Vec<(Shown, Transform)>);

/// The names of `--models` nothing answers to, and the names there are.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct Unknown {
    pub names: Vec<String>,
    pub known: Vec<String>,
}

impl std::fmt::Display for Unknown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "--models: nothing is called {}. A piece's name in a look, with @SEAT for one \
             seat's, or a model's file. The pieces there are: {}",
            self.names
                .iter()
                .map(|n| format!("{n:?}"))
                .collect::<Vec<_>>()
                .join(", "),
            self.known.join(", ")
        )
    }
}

impl Plugin for ModelViewPlugin {
    fn build(&self, app: &mut App) {
        let (shown, unknown) = chosen(app.world().resource::<Appearances>(), &self.names);
        if !unknown.is_empty() {
            let known = known(app.world().resource::<Appearances>());
            app.insert_resource(Unknown {
                names: unknown,
                known,
            });
        }
        // The light, and nothing of where it is.
        let mut all = app.world_mut().resource_mut::<Environments>();
        let lit = self
            .environment
            .as_deref()
            .and_then(|id| all.get(id))
            .or_else(|| all.get(environment::DEFAULT))
            .map(environment::Environment::bare);
        if let Some(bare) = lit {
            all.0.push(bare);
            // The player's for this run, so no game's look takes the table elsewhere.
            app.insert_resource(Chosen(environment::BARE.into()))
                .insert_resource(environment::Own(Some(environment::BARE.into())));
        }
        let boxes: Vec<(Vec3, Vec3)> = shown.iter().map(bounds).collect();
        let (spots, size) = row(&boxes);
        let mut orbit = framed(size);
        if let Some(view) = &self.view {
            match StartView::numbers(view) {
                Ok(numbers) => orbit = turned(orbit, numbers),
                Err(e) => warn!("--view: {e}"),
            }
        }
        let standing = shown
            .into_iter()
            .zip(spots)
            .map(|(shown, spot)| {
                let at = Transform::from_translation(spot).with_scale(Vec3::splat(shown.size));
                (shown, at)
            })
            .collect();
        app.insert_resource(Standing(standing))
            .insert_resource(StartView(Some(orbit)))
            .insert_resource(Closest(CLOSEST))
            .init_resource::<Toons>()
            .add_systems(Startup, stand)
            .add_systems(Update, showcase::clear_the_view);
        if self.scripted {
            // The same picture on any machine, and no pointer in it.
            app.insert_resource(TimeUpdateStrategy::ManualDuration(showcase::FRAME))
                .insert_resource(crate::cursor::NoHand);
        }
    }
}

/// One name of `--models`: what is called so, and whose (`NAME@SEAT`).
fn wanted(text: &str) -> (&str, Option<&str>) {
    match text.rsplit_once('@') {
        Some((name, seat)) if !name.is_empty() => (name, Some(seat)),
        _ => (text, None),
    }
}

/// Whether a model's file is called `name`: by its whole path, its file's name, or that
/// without `.glb`.
fn file_called(file: &str, name: &str) -> bool {
    let last = file.rsplit('/').next().unwrap_or(file);
    file == name || last == name || last.strip_suffix(".glb") == Some(name)
}

/// What each of `names` shows, in their order, and those nothing answers to: a piece called so
/// in a look, else one drawn by a model called so, each as the seat named (else its look's
/// first) has it; else, with no seat named, a model of the client's that no look draws.
pub fn chosen(all: &Appearances, names: &[String]) -> (Vec<Shown>, Vec<String>) {
    let (mut shown, mut unknown) = (Vec::new(), Vec::new());
    for text in names {
        let (name, seat) = wanted(text);
        let of = |by_name: bool| {
            showcase::pieces_where(all, |piece, look, word| {
                seat.is_none_or(|s| s == word)
                    && if by_name {
                        piece == name
                    } else {
                        file_called(&look.model, name)
                    }
            })
            .into_iter()
            .next()
        };
        let plain = || {
            let file = assets::all().map(|(file, _)| file).find(|f| {
                f.starts_with("models/") && f.ends_with(".glb") && file_called(f, name)
            })?;
            Some(Shown {
                model: file.to_string(),
                material: MaterialSpec {
                    tint: Some([0.6, 0.6, 0.6]),
                    roughness: Some(0.6),
                    ..default()
                },
                stands: default(),
                size: 1.0,
                sides: None,
                parts: Vec::new(),
                clips: default(),
                outline: None,
            })
        };
        let found = of(true)
            .or_else(|| of(false))
            .or_else(|| seat.is_none().then(plain).flatten());
        match found {
            Some(found) => shown.push(found),
            None => unknown.push(text.clone()),
        }
    }
    (shown, unknown)
}

/// Every piece's name in the looks there are, once each, in order.
fn known(all: &Appearances) -> Vec<String> {
    let names: std::collections::BTreeSet<&String> =
        all.0.iter().flat_map(|look| look.pieces.keys()).collect();
    names.into_iter().cloned().collect()
}

/// The box a piece fills as it is stood (`showcase::stand`), about the place it is put: its
/// model's, at its look's size, turned over if it lies its other side up.
fn bounds(shown: &Shown) -> (Vec3, Vec3) {
    let Some((low, high)) = assets::model_bounds(&shown.model) else {
        return (Vec3::ZERO, Vec3::ZERO);
    };
    let turn = match &shown.sides {
        Some((_, turned)) => props::disc_shows(!turned),
        None => Quat::IDENTITY,
    };
    let (a, b) = (turn * low * shown.size, turn * high * shown.size);
    (a.min(b), a.max(b))
}

/// Where each of these boxes goes, side by side from left to right as the camera sees them
/// (which looks from -Z: the first is at the greatest x), each on its foot and the whole about
/// the middle; and how wide, high and deep the whole is.
pub fn row(boxes: &[(Vec3, Vec3)]) -> (Vec<Vec3>, Vec3) {
    let widest = boxes
        .iter()
        .map(|(low, high)| high.x - low.x)
        .fold(0.0, f32::max);
    let apart = (widest * APART).max(LEAST_APART);
    let across: f32 = boxes.iter().map(|(low, high)| high.x - low.x).sum::<f32>()
        + apart * boxes.len().saturating_sub(1) as f32;
    let mut right = across / 2.0;
    let mut spots = Vec::new();
    let mut size = Vec3::new(across, 0.0, 0.0);
    for (low, high) in boxes {
        spots.push(Vec3::new(right - high.x, -low.y, -(low.z + high.z) / 2.0));
        right -= high.x - low.x + apart;
        size.y = size.y.max(high.y - low.y);
        size.z = size.z.max(high.z - low.z);
    }
    (spots, size)
}

/// The camera that sees the whole of what is this wide, high and deep, standing about the
/// middle: looking at its middle, from far enough for all of it with a little round it.
pub fn framed(size: Vec3) -> OrbitCamera {
    // Seen from the side a little: some of its depth goes across the picture, and some of its
    // width comes towards the camera.
    let (sin, cos) = (180.0 - YAW).to_radians().sin_cos();
    let across = size.x * cos + size.z * sin;
    let nearer = (size.x * sin + size.z * cos) / 2.0;
    let half = (size.y / 2.0).max(across / 2.0 / ASPECT);
    // Bevy's camera sees an eighth of a turn either side of where it looks, up and down.
    let radius = half * MARGIN / FRAC_PI_8.tan() + nearer;
    OrbitCamera {
        focus: Vec3::new(0.0, size.y / 2.0, 0.0),
        radius: radius.clamp(CLOSEST, OrbitCamera::MAX_RADIUS),
        yaw: YAW.to_radians(),
        pitch: PITCH.to_radians(),
    }
}

/// `framed` as `--view` turns it (`StartView::numbers`): from its angles, at its distance (0
/// keeps the one that frames them), looking at the place its `X,Z,H` are from the middle.
pub fn turned(
    framed: OrbitCamera,
    (yaw, pitch, radius, aside): (f32, f32, f32, Vec3),
) -> OrbitCamera {
    let mut orbit = OrbitCamera {
        focus: framed.focus + aside,
        radius: if radius > 0.0 { radius } else { framed.radius },
        yaw: 0.0,
        pitch: 0.0,
    };
    orbit.orbit_within(
        yaw.to_radians(),
        pitch.to_radians(),
        1.0,
        CLOSEST,
        OrbitCamera::MAX_RADIUS,
    );
    orbit
}

/// Stands each model where the row has it, with its look's line round each of its parts.
fn stand(
    mut commands: Commands,
    server: Res<AssetServer>,
    standing: Res<Standing>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    (mut toons, mut rigs): (ResMut<Toons>, ResMut<Rigs>),
) {
    let root = commands
        .spawn((
            Name::new("Models"),
            Transform::default(),
            Visibility::default(),
        ))
        .id();
    let mut lined = Vec::new();
    for (shown, at) in &standing.0 {
        let whole = showcase::stand(
            &mut commands,
            &server,
            &mut materials,
            &mut toons,
            &mut rigs,
            shown,
            *at,
            root,
        );
        if let Some(line) = shown.outline {
            lined.push((whole, line));
        }
    }
    // Its parts are its children, and with a skeleton its first part is the piece itself.
    commands.queue(move |world: &mut World| {
        for (whole, line) in lined {
            let mut parts: Vec<Entity> = world
                .get::<Children>(whole)
                .map(|c| c.iter().collect())
                .unwrap_or_default();
            parts.push(whole);
            for part in parts {
                if world.get::<Mesh3d>(part).is_some() {
                    world.entity_mut(part).insert(outline::Line(line));
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(of: &[&str]) -> Vec<String> {
        of.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn a_name_is_a_piece_s_or_a_model_s_file_and_may_say_whose() {
        let all = Appearances::built_in();
        let chess = all.for_game("chess").expect("chess has a look");
        let model = chess.pieces["knight"].model.clone();
        let file = model.rsplit('/').next().unwrap().to_string();
        let stem = file.strip_suffix(".glb").unwrap().to_string();
        // By the piece's name, and by its model's file each way it may be written.
        for name in ["knight", model.as_str(), file.as_str(), stem.as_str()] {
            let (shown, unknown) = chosen(&all, &names(&[name]));
            assert!(unknown.is_empty(), "{name}: {unknown:?}");
            assert_eq!(shown.len(), 1, "{name}");
            assert_eq!(shown[0].model, model, "{name}");
        }
        // Whose: each seat's is its own, and with none named it is the first seat's.
        let (shown, unknown) = chosen(&all, &names(&["knight@white", "knight@black", "knight"]));
        assert!(unknown.is_empty(), "{unknown:?}");
        assert_eq!(shown.len(), 3, "one each, in the order asked for");
        assert_ne!(shown[0].material, shown[1].material);
        let first = chess.seats.keys().next().unwrap();
        let theirs = if first == "white" {
            &shown[0]
        } else {
            &shown[1]
        };
        assert_eq!(&shown[2], theirs);
    }

    #[test]
    fn a_model_no_look_draws_is_shown_plain_and_what_nothing_answers_to_is_said() {
        let all = Appearances::built_in();
        // A model of the client's that is no piece of a look: the card.
        assert!(
            all.0
                .iter()
                .all(|look| look.pieces.values().all(|p| p.model != props::CARD)),
            "the card is a piece of a look now: pick another"
        );
        let (shown, unknown) = chosen(&all, &names(&[props::CARD]));
        assert!(unknown.is_empty());
        assert_eq!(shown[0].model, props::CARD);
        assert!(shown[0].parts.is_empty() && shown[0].outline.is_none());
        // Nothing of the name, no seat of the name, and no seat's of a model no look draws.
        let asked = names(&[
            "no-such",
            "knight@nobody",
            &format!("{}@white", props::CARD),
        ]);
        let (shown, unknown) = chosen(&all, &asked);
        assert!(shown.is_empty());
        assert_eq!(unknown, asked);
        // And the names there are, to choose from.
        let known = known(&all);
        assert!(known.contains(&"knight".to_string()));
        assert!(known.windows(2).all(|w| w[0] < w[1]), "once each, in order");
        let said = Unknown {
            names: unknown,
            known,
        }
        .to_string();
        assert!(
            said.contains("\"no-such\"") && said.contains("knight"),
            "{said}"
        );
    }

    #[test]
    fn the_row_is_side_by_side_on_the_ground_about_the_middle() {
        // A thin one, a wide one whose model is off its own middle, and a thin one again.
        let boxes = [
            (Vec3::new(-0.01, 0.0, -0.01), Vec3::new(0.01, 0.04, 0.01)),
            (Vec3::new(0.0, -0.005, 0.0), Vec3::new(0.04, 0.025, 0.02)),
            (Vec3::new(-0.01, 0.0, -0.01), Vec3::new(0.01, 0.03, 0.01)),
        ];
        let (spots, size) = row(&boxes);
        assert_eq!(spots.len(), 3);
        let stood: Vec<(Vec3, Vec3)> = boxes
            .iter()
            .zip(&spots)
            .map(|((low, high), at)| (*low + *at, *high + *at))
            .collect();
        for (low, high) in &stood {
            assert!(low.y.abs() < 1e-6, "on its foot: {low}");
            assert!((low.z + high.z).abs() < 1e-6, "in the row: {low} {high}");
        }
        // The first is at the camera's left, which looks from -Z: the greatest x.
        let apart = 0.04 * APART;
        for pair in stood.windows(2) {
            let gap = pair[0].0.x - pair[1].1.x;
            assert!((gap - apart).abs() < 1e-6, "{gap}");
        }
        let (left, right) = (stood[0].1.x, stood[2].0.x);
        assert!((left + right).abs() < 1e-6, "about the middle");
        assert!(
            (size - Vec3::new(left - right, 0.04, 0.02)).length() < 1e-6,
            "{size}"
        );
        // One alone stands in the middle, and none is nothing.
        let (spots, size) = row(&boxes[1..2]);
        assert!((spots[0] - Vec3::new(-0.02, 0.005, -0.01)).length() < 1e-6);
        assert!((size - Vec3::new(0.04, 0.03, 0.02)).length() < 1e-6);
        assert_eq!(row(&[]), (Vec::new(), Vec3::ZERO));
    }

    /// Whether a camera sees the whole of a box of this size standing about the middle, in a
    /// window of this shape.
    fn sees(orbit: &OrbitCamera, size: Vec3, aspect: f32) -> bool {
        let view = orbit.transform().to_matrix().inverse();
        let up = FRAC_PI_8.tan();
        let half = Vec3::new(size.x / 2.0, 0.0, size.z / 2.0);
        (0..8).all(|corner| {
            let at = Vec3::new(
                if corner & 1 == 0 { -half.x } else { half.x },
                if corner & 2 == 0 { 0.0 } else { size.y },
                if corner & 4 == 0 { -half.z } else { half.z },
            );
            let seen = view.transform_point3(at);
            let away = -seen.z;
            away > 0.01 && seen.y.abs() <= away * up && seen.x.abs() <= away * up * aspect
        })
    }

    #[test]
    fn the_camera_sees_all_of_them_from_in_front_and_near() {
        for size in [
            Vec3::new(0.02, 0.04, 0.02),
            Vec3::new(0.3, 0.04, 0.03),
            Vec3::new(0.03, 0.002, 0.03),
            Vec3::new(0.01, 0.012, 0.05),
        ] {
            let orbit = framed(size);
            assert!(sees(&orbit, size, 16.0 / 9.0), "{size}: {orbit:?}");
            assert!(sees(&orbit, size, ASPECT), "{size}: {orbit:?}");
            // Near: nothing twice as near would do.
            let nearer = OrbitCamera {
                radius: orbit.radius / 2.0,
                ..orbit
            };
            assert!(!sees(&nearer, size, 16.0 / 9.0), "{size}: {orbit:?}");
            // From in front (the faces look to -Z) and a little above.
            let eye = orbit.transform().translation;
            assert!(eye.z < 0.0 && eye.y > orbit.focus.y, "{eye}");
            assert_eq!(orbit.focus, Vec3::new(0.0, size.y / 2.0, 0.0));
        }
        // A figure is nearer than a player comes to a board.
        assert!(framed(Vec3::new(0.02, 0.04, 0.02)).radius < OrbitCamera::MIN_RADIUS);
    }

    #[test]
    fn a_view_turns_the_camera_about_the_middle_of_them() {
        let was = framed(Vec3::new(0.02, 0.04, 0.02));
        // The angles alone: at the distance that frames them, looking at their middle.
        let front = turned(was, StartView::numbers("180,10,0").unwrap());
        assert_eq!((front.focus, front.radius), (was.focus, was.radius));
        assert!((front.yaw.to_degrees() - 180.0).abs() < 1e-3);
        assert!((front.pitch.to_degrees() - 10.0).abs() < 1e-3);
        // A distance, and a place measured from the middle: a face, say.
        let face = turned(
            was,
            StartView::numbers("180,10,0.03,0.001,0,0.015").unwrap(),
        );
        assert_eq!(face.radius, 0.03);
        assert!((face.focus - (was.focus + Vec3::new(0.001, 0.015, 0.0))).length() < 1e-7);
        // No nearer than the view lets a camera come.
        let touching = turned(was, StartView::numbers("0,10,0.001").unwrap());
        assert_eq!(touching.radius, CLOSEST);
    }

    fn app(of: &[&str], environment: Option<&str>) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>()
            .init_asset::<AnimationClip>()
            .init_asset::<AnimationGraph>()
            .init_asset::<bevy::mesh::skinning::SkinnedMeshInverseBindposes>()
            .insert_resource(Appearances::built_in())
            .insert_resource(Environments::built_in())
            .init_resource::<Chosen>()
            .init_resource::<Rigs>()
            .add_plugins(ModelViewPlugin {
                names: names(of),
                view: None,
                environment: environment.map(String::from),
                scripted: true,
            });
        app
    }

    #[test]
    fn the_models_asked_for_stand_alone_in_the_light_of_the_plain_table() {
        let mut app = app(&["king", "pawn@black"], None);
        assert!(app.world().get_resource::<Unknown>().is_none());
        // The plain table's light and nothing of it, whatever is kept; and the camera on them.
        assert_eq!(app.world().resource::<Chosen>().0, environment::BARE);
        let all = app.world().resource::<Environments>();
        let (bare, room) = (
            all.get(environment::BARE).unwrap(),
            all.get(environment::DEFAULT).unwrap(),
        );
        assert_eq!(bare.sun, room.sun);
        assert!(bare.ground.is_none() && bare.background == [0.0; 3]);
        assert_eq!(app.world().resource::<Closest>().0, CLOSEST);
        // A script's run: no pointer in the picture.
        assert!(
            app.world()
                .get_resource::<crate::cursor::NoHand>()
                .is_some()
        );
        let orbit = app.world().resource::<StartView>().0.expect("framed");
        assert!(orbit.radius < OrbitCamera::MIN_RADIUS, "{orbit:?}");
        app.update();
        // Two models and their parts, and nothing else drawn.
        let looks = Appearances::built_in();
        let chess = looks.for_game("chess").unwrap();
        let world = app.world_mut();
        let wholes: Vec<(String, Transform)> = world
            .query::<(&Name, &Transform, &ChildOf)>()
            .iter(world)
            .map(|(name, at, _)| (name.to_string(), *at))
            .collect();
        assert_eq!(wholes.len(), 2, "{wholes:?}");
        assert_eq!(wholes[0].0, chess.pieces["king"].model);
        assert_eq!(wholes[1].0, chess.pieces["pawn"].model);
        assert!(wholes[0].1.translation.x > wholes[1].1.translation.x);
        let drawn = world.query::<&Mesh3d>().iter(world).count();
        let parts = |piece: &str| assets::model_parts(&chess.pieces[piece].model).len();
        assert_eq!(drawn, parts("king") + parts("pawn"));
    }

    #[test]
    fn another_environment_s_light_is_used_when_it_is_asked_for() {
        let all = Environments::built_in();
        let Some(other) = all.0.iter().find(|e| e.id != environment::DEFAULT) else {
            return;
        };
        let app = app(&["king"], Some(&other.id));
        let bare = app.world().resource::<Environments>();
        assert_eq!(bare.get(environment::BARE).unwrap().sun, other.sun);
    }

    #[test]
    fn a_piece_with_a_line_in_its_look_is_lined_part_by_part() {
        let looks = Appearances::built_in();
        // Any piece of a built-in look that has a line.
        let Some((name, word)) = looks.0.iter().find_map(|look| {
            let (name, _) = look.pieces.iter().find(|(_, p)| p.outline.is_some())?;
            let word = look.seats.iter().find(|(_, s)| s.pieces.is_some())?.0;
            Some((name.clone(), word.clone()))
        }) else {
            return;
        };
        let mut app = app(&[&format!("{name}@{word}")], None);
        let (shown, _) = chosen(&looks, &names(&[&format!("{name}@{word}")]));
        if shown[0].outline.is_none() {
            // Another look's piece of the name came first, with no line.
            return;
        }
        app.update();
        let world = app.world_mut();
        let drawn = world.query::<&Mesh3d>().iter(world).count();
        let lined = world
            .query::<(&Mesh3d, &outline::Line)>()
            .iter(world)
            .count();
        assert!(drawn > 0 && lined == drawn, "{lined} of {drawn}");
    }

    #[test]
    fn a_name_nothing_answers_to_is_kept_to_stop_the_run() {
        let app = app(&["king", "no-such"], None);
        let unknown = app.world().resource::<Unknown>();
        assert_eq!(unknown.names, ["no-such"]);
        assert!(unknown.known.contains(&"king".to_string()));
    }
}
