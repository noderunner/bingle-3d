//! A jump drawn as an arc: one for each hop of the move being built (`Turn::hops`), from where
//! the piece left to where it landed, rising over what stands between and coming down on the
//! landing, in the highlight's light (`highlight::Glow::arc`). They last as long as the move
//! being built does; another seat's moves get none.
//!
//! **What a hand has put down has one too** ([`ByHand`]; `grasp.rs`, in a headset): from where it was to where
//! it is now, one for all that went the same way (`Turn::ways`), as soon as it is let go of. Only for a game
//! whose look has `[action_panel]`, where a move is made of many pieces: in any other the board shows the one
//! piece moved, and says all there is to say.
//!
//! An arc is two ribbons crossed along the same curve, one lying across it and one standing in
//! it, so it reads from over the board and from low across it alike; its light is added to the
//! picture, so where they cross is only a little brighter. The geometry (`apex`, `point`,
//! `ribbons`) has no systems in it.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;

use crate::appearance::Appearances;
use crate::board::{Footing, Heights, Layout};
use crate::drag::{Dragging, LetGoOf};
use crate::highlight::{self, Glow, GlowMaterial};
use crate::map_zoom;
use crate::net::WatchStatus;
use crate::scene::BloomOn;

pub struct ArcsPlugin;

impl Plugin for ArcsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Drawn>()
            .init_resource::<BloomOn>()
            .init_resource::<ByHand>()
            .add_message::<LetGoOf>()
            .add_systems(Update, (tune, by_hand, show_arcs).chain().after(Dragging));
    }
}

/// How high an arc rises over the tallest piece, as a share of that piece's height, and further
/// for each metre it spans, so a long jump is a long, low curve, not a hump.
const OVER_TALLEST: f32 = 1.5;
const RISE_PER_SPAN: f32 = 0.3;
/// Where a move is made of many pieces, of all sizes, how much of the tallest kind's height that is reckoned from:
/// over a small figure an arc as high as the largest asks is a tower.
const OF_MANY: f32 = 0.25;
/// How far over the board an arc starts and ends, so it is not lost in it.
const END_LIFT: f32 = 0.0005;
/// How wide each ribbon is, as a share of the pitch.
const WIDTH: f32 = 0.2;
/// How many pieces each ribbon is drawn in along its length.
const SEGMENTS: usize = 24;

/// How high over its ends an arc from `a` to `b` rises at its middle, over pieces at most
/// `tallest` high.
pub fn apex(a: Vec3, b: Vec3, tallest: f32) -> f32 {
    tallest * OVER_TALLEST + a.distance(b) * RISE_PER_SPAN
}

/// The point a share `t` of the way along the arc from `a` to `b` rising `height` over them:
/// a parabola, in the vertical plane through both.
pub fn point(a: Vec3, b: Vec3, height: f32, t: f32) -> Vec3 {
    a.lerp(b, t) + Vec3::Y * 4.0 * height * t * (1.0 - t)
}

/// Which way the arc goes at `t`.
fn tangent(a: Vec3, b: Vec3, height: f32, t: f32) -> Vec3 {
    ((b - a) + Vec3::Y * 4.0 * height * (1.0 - 2.0 * t)).normalize_or_zero()
}

/// A row of `highlight::mesh`: a position, its normal and its two texture coordinates.
type Row = (Vec3, Vec3, [f32; 2], [f32; 2]);

/// The two ribbons along the arc, `width` wide: the rows of `highlight::mesh` (a position, its
/// normal, `u` from 0 at `a` to 1 at `b` and `v` 0 to 1 across, and `u` again) and the indices
/// of their triangles. The first lies across the curve, level from side to side; the second
/// stands in its plane.
pub fn ribbons(a: Vec3, b: Vec3, height: f32, width: f32) -> (Vec<Row>, Vec<u32>) {
    let side = Vec3::Y.cross(b - a).normalize_or(Vec3::X);
    let mut rows = Vec::with_capacity(4 * (SEGMENTS + 1));
    for standing in [false, true] {
        for i in 0..=SEGMENTS {
            let t = i as f32 / SEGMENTS as f32;
            let at = point(a, b, height, t);
            let up = side.cross(tangent(a, b, height, t)).normalize_or(Vec3::Y);
            let (across, normal) = if standing { (up, side) } else { (side, up) };
            for v in [0.0, 1.0] {
                rows.push((at + across * (v - 0.5) * width, normal, [t, v], [t, 0.0]));
            }
        }
    }
    let one = highlight::strip(SEGMENTS + 1);
    let second = 2 * (SEGMENTS as u32 + 1);
    let indices = one
        .iter()
        .copied()
        .chain(one.iter().map(|i| i + second))
        .collect();
    (rows, indices)
}

/// What is drawn: the board it is on, the hops it shows, and the material, made on first use.
#[derive(Resource, Default)]
struct Drawn {
    root: Option<Entity>,
    hops: Vec<(String, String)>,
    /// The top of the globe that one goes to or from (`globe.rs`), if one does.
    top: Option<Vec3>,
    material: Option<Handle<GlowMaterial>>,
}

/// An arc drawn over the board.
#[derive(Component)]
struct JumpArc;

/// Whether a hand has put something down in the move being built.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
struct ByHand(bool);

fn by_hand(
    watch: Res<WatchStatus>,
    mut let_go: MessageReader<LetGoOf>,
    mut by_hand: ResMut<ByHand>,
) {
    let put_down = let_go.read().filter(|l| l.to.is_some()).count() > 0;
    let building = watch.turn.as_ref().is_some_and(|t| !t.made.is_empty());
    by_hand.set_if_neq(ByHand(building && (by_hand.0 || put_down)));
}

/// Keeps the arcs' material tuned to whether the camera blooms.
fn tune(
    bloom: Res<BloomOn>,
    mut drawn: ResMut<Drawn>,
    materials: Option<ResMut<Assets<GlowMaterial>>>,
) {
    let Some(mut materials) = materials else {
        return;
    };
    match &drawn.material {
        None => {
            drawn.material = Some(materials.add(GlowMaterial {
                glow: Glow::arc(bloom.0),
            }))
        }
        Some(handle) if bloom.is_changed() => {
            if let Some(mut m) = materials.get_mut(handle) {
                m.glow = Glow::arc(bloom.0);
            }
        }
        Some(_) => {}
    }
}

/// Draws an arc for each hop of the move being built, over the board, when they change.
fn show_arcs(
    mut commands: Commands,
    watch: Res<WatchStatus>,
    mut drawn: ResMut<Drawn>,
    roots: Query<(Entity, &Footing, &Heights, Option<&map_zoom::Zooms>)>,
    arcs: Query<Entity, With<JumpArc>>,
    mut meshes: ResMut<Assets<Mesh>>,
    (appearances, by_hand, zoom): (
        Option<Res<Appearances>>,
        Res<ByHand>,
        Option<Res<map_zoom::MapZoom>>,
    ),
) {
    let board = roots.single().ok();
    let look =
        (watch.table.as_ref()).and_then(|table| appearances.as_ref()?.for_game(&table.info.id));
    let of_many = look.is_some_and(|l| l.action_panel.is_some());
    let turn = watch.turn.as_ref().filter(|_| board.is_some());
    let mut hops = turn.map(|t| t.hops()).unwrap_or_default();
    if by_hand.0 && of_many {
        for way in turn.map(|t| t.ways()).unwrap_or_default() {
            if !hops.contains(&way) {
                hops.push(way);
            }
        }
    }
    let hops: Vec<(String, String)> = hops
        .into_iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    let root = board.map(|(e, ..)| e);
    let globe = zoom.as_ref().and_then(|z| z.globe());
    let globe = globe.filter(|g| hops.iter().any(|(a, b)| [a, b].contains(&&g.hung.cell)));
    let top = globe.map(|g| g.top());
    if drawn.root == root && drawn.hops == hops && drawn.top == top {
        return;
    }
    for arc in &arcs {
        commands.entity(arc).despawn();
    }
    drawn.root = root;
    drawn.hops = hops;
    drawn.top = top;
    let (Some((root, footing, heights, map)), Some(table), Some(material)) =
        (board, &watch.table, drawn.material.clone())
    else {
        return;
    };
    if drawn.hops.is_empty() {
        return;
    }
    let layout = Layout::of(&table.info.board, look);
    let y = |cell: &str| Vec3::Y * (footing.surface + END_LIFT + heights.of(cell));
    // On a globe over the board it is where that hangs, not where its pieces are laid.
    let on_globe = |cell: &str| globe.filter(|g| g.hung.cell == cell).and(top);
    for (from, to) in &drawn.hops {
        let (Some(a), Some(b)) = (layout.centres.get(from), layout.centres.get(to)) else {
            continue;
        };
        let end = |cell: &str, at: Vec3| match on_globe(cell) {
            Some(top) => top + Vec3::Y * END_LIFT,
            None => at + y(cell),
        };
        let (a, b) = (end(from, *a), end(to, *b));
        // On a map drawn larger its ends stand no higher than their areas do (`map_zoom.rs`).
        let up = [from, to].map(|c| heights.of(c));
        let tallest = footing.tallest * if of_many { OF_MANY } else { 1.0 };
        let wide = footing.pitch * WIDTH;
        // To a globe over a map, which is not drawn larger with that, there is one on the whole map alone.
        let globe = map.and_then(|m| m.globe.as_ref());
        let hangs = globe.is_some_and(|g| [from, to].contains(&&g.cell));
        let arc = move |scale: f32| {
            let [a, b] = [(a, up[0]), (b, up[1])]
                .map(|(end, up)| end - Vec3::Y * (up - map_zoom::on_raised(up, scale)));
            let (rows, indices) = ribbons(a, b, apex(a, b, tallest), wide);
            highlight::mesh(rows, indices)
        };
        commands.spawn((
            Name::new(format!("Arc {from} to {to}")),
            JumpArc,
            Mesh3d(meshes.add(arc(1.0))),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            NotShadowCaster,
            Pickable::IGNORE,
            (
                map_zoom::Ground,
                map_zoom::Aloft,
                map_zoom::Shaped::by(move |scale| (!hangs || scale == 1.0).then(|| arc(scale))),
            ),
            ChildOf(root),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::appearance::Appearance;
    use crate::net::api::{Gesture, LegalSelection};
    use crate::play::{Stage, Turn};
    use bevy::picking::pointer::PointerId;

    const PITCH: f32 = 0.028;
    /// A draughtsman's height, about.
    const TALL: f32 = 0.007;

    #[test]
    fn an_arc_starts_and_ends_on_its_spaces_and_clears_the_piece_jumped() {
        let (a, b) = (Vec3::ZERO, Vec3::new(2.0 * PITCH, 0.0, 2.0 * PITCH));
        let h = apex(a, b, TALL);
        assert!(point(a, b, h, 0.0).distance(a) < 1e-6);
        assert!(point(a, b, h, 1.0).distance(b) < 1e-6);
        let middle = point(a, b, h, 0.5);
        assert!(
            middle.y > TALL * 1.4,
            "over the piece between: {}",
            middle.y
        );
        assert!(middle.y < 4.0 * PITCH, "not a tower: {}", middle.y);
        assert!((Vec2::new(middle.x, middle.z) - Vec2::splat(PITCH)).length() < 1e-6);
    }

    #[test]
    fn a_long_jump_still_clears_a_piece_one_space_short_of_its_landing() {
        // A flying king's jump over seven diagonals, the piece jumped next to where it lands.
        let (a, b) = (Vec3::ZERO, Vec3::new(7.0 * PITCH, 0.0, 7.0 * PITCH));
        let h = apex(a, b, TALL);
        let over = point(a, b, h, 6.0 / 7.0);
        assert!(over.y > TALL, "{}", over.y);
    }

    #[test]
    fn the_ribbons_follow_the_curve_one_lying_and_one_standing() {
        let (a, b) = (Vec3::ZERO, Vec3::new(0.0, 0.0, 2.0 * PITCH));
        let h = apex(a, b, TALL);
        let width = PITCH * WIDTH;
        let (rows, indices) = ribbons(a, b, h, width);
        assert_eq!(rows.len(), 4 * (SEGMENTS + 1));
        assert_eq!(indices.len(), 2 * 6 * SEGMENTS);
        assert!(indices.iter().all(|i| (*i as usize) < rows.len()));
        let half = rows.len() / 2;
        for (k, (p, _, [u, v], _)) in rows.iter().enumerate() {
            let on = point(a, b, h, *u);
            assert!(
                (p.distance(on) - width / 2.0).abs() < 1e-6,
                "half its width off"
            );
            assert!(*v == 0.0 || *v == 1.0);
            if k < half {
                // Lying: level from side to side, across the jump.
                assert!((p.y - on.y).abs() < 1e-6 && p.z == on.z);
            } else {
                // Standing: in the plane of the jump.
                assert!(p.x.abs() < 1e-6);
            }
        }
        // `u` runs from where the piece left to where it landed.
        assert_eq!(rows[0].2[0], 0.0);
        assert_eq!(rows[half - 1].2[0], 1.0);
    }

    /// What a hand puts down has an arc from where it was, one each way, for as long as the move is built.
    #[test]
    fn what_a_hand_puts_down_has_an_arc_from_where_it_was() {
        let drive = |from: &str, to: &str| LegalSelection {
            notation: format!("drive@{from}>{to}"),
            action: "drive".into(),
            from: Some(from.into()),
            to: Some(to.into()),
            gestures: vec![Gesture::pos(from), Gesture::pos(to)],
            ..Default::default()
        };
        let mut look = Appearance::parse("games = [\"g\"]\n").unwrap();
        look.action_panel = Some(Default::default());
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), ArcsPlugin))
            .init_asset::<Mesh>()
            .init_asset::<GlowMaterial>()
            .init_resource::<WatchStatus>()
            .insert_resource(Appearances(vec![look]));
        app.world_mut().spawn(Footing {
            surface: 0.03,
            tallest: TALL,
            pitch: PITCH,
        });
        let mut table = crate::table::tests::table(0);
        let [a, b, c] = ["a1", "b2", "c3"];
        table.info.board.positions = serde_json::from_value(serde_json::json!([
            {"id": a, "x": 0, "y": 0}, {"id": b, "x": 1, "y": 0}, {"id": c, "x": 2, "y": 0},
        ]))
        .unwrap();
        let build = |app: &mut App, made: Vec<LegalSelection>, stage: Stage| {
            let mut turn = Turn::new(0);
            (turn.made, turn.stage) = (made, stage);
            app.world_mut().resource_mut::<WatchStatus>().turn = Some(turn);
        };
        let put_down = |app: &mut App, to: Option<&str>| {
            app.world_mut().write_message(LetGoOf {
                pointer: PointerId::Mouse,
                to: to.map(String::from),
            });
        };
        let shown = |app: &mut App| {
            app.update();
            let mut all: Vec<String> = (app.world_mut())
                .query_filtered::<&Name, With<JumpArc>>()
                .iter(app.world())
                .map(|n| n.to_string())
                .collect();
            all.sort();
            all
        };
        let highest = |app: &mut App| {
            let mut arcs = app.world_mut().query_filtered::<&Mesh3d, With<JumpArc>>();
            let mesh = arcs.iter(app.world()).next().unwrap().0.clone();
            let meshes = app.world().resource::<Assets<Mesh>>();
            let places = meshes
                .get(&mesh)
                .unwrap()
                .attribute(Mesh::ATTRIBUTE_POSITION);
            let places = places.unwrap().as_float3().unwrap();
            places.iter().map(|p| p[1]).fold(0.0, f32::max) - 0.03
        };
        let arc = |a: &str, b: &str| format!("Arc {a} to {b}");
        app.world_mut().resource_mut::<WatchStatus>().table = Some(table);

        // Clicked there: none. Let go of where it may not go: none.
        build(&mut app, vec![drive(a, b)], Stage::Choosing);
        assert_eq!(shown(&mut app), Vec::<String>::new());
        put_down(&mut app, None);
        assert_eq!(shown(&mut app), Vec::<String>::new());
        // Put down by a hand, at once, also while the server is asked.
        put_down(&mut app, Some(b));
        build(&mut app, vec![drive(a, b)], Stage::Asking);
        assert_eq!(shown(&mut app), [arc(a, b)]);
        // Over figures of all sizes it is a low one, not as high as the largest of them asks for.
        let high = highest(&mut app);
        let as_high_as = |tallest: f32| apex(Vec3::ZERO, Vec3::X * PITCH, tallest);
        assert!(
            (as_high_as(TALL * OF_MANY)..as_high_as(TALL)).contains(&high),
            "{high}"
        );
        // Two that went the same way, and one on from there.
        let three = vec![drive(a, b), drive(a, b), drive(b, c)];
        build(&mut app, three, Stage::Choosing);
        assert_eq!(shown(&mut app), [arc(a, b), arc(b, c)]);
        // Taken back, its arc is gone; and all of them once the move is sent, or another is begun by a click.
        build(&mut app, vec![drive(a, b)], Stage::Choosing);
        assert_eq!(shown(&mut app), [arc(a, b)]);
        build(&mut app, vec![drive(a, b)], Stage::Sending);
        assert_eq!(shown(&mut app), Vec::<String>::new());
        build(&mut app, vec![], Stage::Choosing);
        assert_eq!(shown(&mut app), Vec::<String>::new());
        build(&mut app, vec![drive(a, b)], Stage::Choosing);
        assert_eq!(shown(&mut app), Vec::<String>::new());
        // A game whose look has no action panel tells it by the board alone.
        app.world_mut().resource_mut::<Appearances>().0[0].action_panel = None;
        put_down(&mut app, Some(b));
        assert_eq!(shown(&mut app), Vec::<String>::new());
    }
}
