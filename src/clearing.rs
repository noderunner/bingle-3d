//! The ground cleared for a piece that awakens: whatever else stands in its area goes down through a
//! portal before its scene begins, the piece has the middle of the area to itself while the scene plays,
//! and then all of it comes up again through a portal, the piece gone back to its own place among it.
//!
//! The board makes a [`Clearing`] in the frame it lays the piece (`board.rs`), marks the piece
//! ([`OnStage`]) and has the scene begin so much later, in the middle; what is in the area is asked anew
//! each frame, so whatever is put there meanwhile is down as well.
//!
//! **Nothing is moved but as it is drawn.** Where a piece rests, and who carries it there, is the board's
//! and the hand's, and knows nothing of this: [`sink`] draws each lower, or the piece on its stage in the
//! middle, after all that puts something anywhere, and [`unsink`] puts it back before anything reads where
//! it is, as a breach has the pieces round it tremble. So there is nothing to restore as another move is
//! played: all of it is on its way back at once.
//!
//! The surface is opaque, so what goes down is cut off at it (`portal.rs`). Once it is wholly under it is
//! not drawn at all ([`hide`]): a scene may open the ground.
//!
//! The times ([`Clearing::down`], [`Clearing::off`]), the middle of an area ([`middle`]) and the shape of
//! the portal ([`mouth`]) have no systems in them.

use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::VisibilitySystems;
use bevy::prelude::*;

use crate::areas;
use crate::board::{BadgeAt, Leaving, PieceAt};
use crate::landmarks::Landmark;
use crate::map_zoom::{GoesWith, MapDrawn, MapZoom};
use crate::net::{MovePace, Paced, WatchStatus};
use crate::pace::Pace;
use crate::plot::{Plot, top};
use crate::portal::{self, Portal};
use crate::slab;
use crate::sounds::Cue;

pub struct ClearingPlugin;

impl Plugin for ClearingPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Cue>()
            .add_systems(
                First,
                unsink
                    .after(crate::map_zoom::unfit)
                    .before(crate::breach::unshake),
            )
            .add_systems(Update, go_on.after(crate::board::Laid))
            .add_systems(
                PostUpdate,
                (
                    sink.after(crate::breach::shake)
                        .before(crate::counts::follow)
                        .before(crate::tags::follow)
                        .before(MapDrawn)
                        .before(TransformSystems::Propagate),
                    hide.after(VisibilitySystems::VisibilityPropagate)
                        .before(VisibilitySystems::CheckVisibility),
                ),
            );
    }
}

/// How long after the move is shown the portal opens that everything goes down through, when it starts to
/// go, and how long it takes: whoever calls the piece up has raised a hand by then, and all of it is under
/// and the portal closed as the scene begins (`awakening::LEAD`).
const OPENS: f32 = 0.2;
const SINKS: f32 = OPENS + portal::OPENING;
const SINK: f32 = 0.5;

/// How long the piece takes from the middle to its own place once the scene is over; how long after that
/// the portal opens that everything comes up through, when it starts to, and how long it takes.
const GOES_HOME: f32 = 0.5;
const OPENS_AGAIN: f32 = 0.2;
const RISES: f32 = OPENS_AGAIN + portal::OPENING;
const RISE: f32 = 0.9;
/// How long all that is after the scene.
pub const RETURNS: f32 = RISES + RISE;

/// How long it takes to be back as another move is played.
const CUT: f32 = 0.25;

/// How far past its own height a thing goes down, and how far one whose size is not known yet does.
const UNDER: f32 = 0.002;
const DEPTH: f32 = 0.04;
/// How far round what comes through it a portal goes, how near the area's edge, and how wide a thing is
/// taken to be whose size is not known yet, its radius.
const ROOM: f32 = 0.004;
const EDGE: f32 = 0.0015;
const WIDE: f32 = 0.006;
/// How many corners it has.
const CORNERS: usize = 64;

/// The ground of an area cleared for what awakens there, on the board's root.
#[derive(Component, Debug, Clone)]
pub struct Clearing {
    /// The area, and its polygons (x, z on the root); none where the board draws none.
    pub cell: String,
    pub area: Vec<Vec<Vec2>>,
    /// The moves played when it began: another ends it.
    pub seq: u64,
    /// How far the middle is from where the piece is to stand.
    pub by: Vec3,
    /// How high the ground is, on the root.
    pub ground: f32,
    /// When the scene is over, from when the move was shown.
    pub over: f32,
    secs: f32,
    /// When another move was played, and how far down things were and how far off the piece.
    cut: Option<(f32, f32, f32)>,
    /// The portals opened.
    opened: usize,
}

/// A piece on its stage: which moves had been played when it was put there.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct OnStage(pub u64);

/// Eased in and out.
fn ease(f: f32) -> f32 {
    crate::sea::smooth(0.0, 1.0, f)
}

impl Clearing {
    pub fn new(cell: String, area: Vec<Vec<Vec2>>, seq: u64, by: Vec3, ground: f32) -> Clearing {
        Clearing {
            cell,
            area,
            seq,
            by,
            ground,
            over: 0.0,
            secs: 0.0,
            cut: None,
            opened: 0,
        }
    }

    /// For a scene that begins so long after the move is shown, and is over after so long.
    pub fn for_scene(self, lead: f32, lasts: f32) -> Clearing {
        Clearing {
            over: lead + lasts,
            ..self
        }
    }

    /// How far down everything is: 0 where it stands, 1 wholly under.
    pub fn down(&self) -> f32 {
        if let Some((at, down, _)) = self.cut {
            return down * (1.0 - ease((self.secs - at) / CUT));
        }
        ease((self.secs - SINKS) / SINK) * (1.0 - ease((self.secs - self.over - RISES) / RISE))
    }

    /// How far the piece is off its own place: 1 in the middle of the area, 0 there.
    pub fn off(&self) -> f32 {
        match self.cut {
            Some((at, _, off)) => off * (1.0 - ease((self.secs - at) / CUT)),
            None => 1.0 - ease((self.secs - self.over) / GOES_HOME),
        }
    }

    /// How long it still is, in seconds.
    fn left(&self) -> f32 {
        let ends = self.cut.map_or(self.over + RETURNS, |(at, ..)| at + CUT);
        ends - self.secs
    }

    /// The portal due by now, if one is that was not opened yet: how long it stays.
    fn due(&self) -> Option<f32> {
        if self.cut.is_some() {
            return None;
        }
        match self.opened {
            0 if self.secs >= OPENS => Some(SINK),
            1 if self.secs >= self.over + OPENS_AGAIN => Some(RISE),
            _ => None,
        }
    }
}

/// Where a piece stands to be looked at in an area that is one of these polygons, the one that holds
/// `foot`: of the places with about the most room round them, the nearest to the middle of it all, and none
/// within a circle that is `taken` (its middle and how wide it is, with the piece's own reach). None where
/// there is no such place.
pub fn middle(area: &[Vec<Vec2>], foot: Vec2, taken: &[(Vec2, f32)]) -> Option<Vec2> {
    const ACROSS: usize = 48;
    /// How much of the most room there is will do.
    const ENOUGH: f32 = 0.8;
    let part = area
        .iter()
        .find(|p| areas::holds(std::slice::from_ref(p), foot))?;
    let one = std::slice::from_ref(part);
    let first = Rect::from_center_size(*part.first()?, Vec2::ZERO);
    let bounds = part.iter().fold(first, |r, p| r.union_point(*p));
    let places: Vec<(Vec2, f32)> = (0..ACROSS * ACROSS)
        .map(|i| Vec2::new((i % ACROSS) as f32, (i / ACROSS) as f32))
        .map(|at| bounds.min + bounds.size() * (at + 0.5) / ACROSS as f32)
        .filter(|p| areas::holds(one, *p))
        .map(|p| (p, areas::room(one, p)))
        .collect();
    let heart = places.iter().map(|(p, _)| *p).sum::<Vec2>() / places.len().max(1) as f32;
    let free = |p: Vec2| taken.iter().all(|(at, wide)| p.distance(*at) >= *wide);
    let free: Vec<_> = places.into_iter().filter(|(p, _)| free(*p)).collect();
    let most = free.iter().map(|(_, room)| *room).fold(0.0, f32::max);
    free.into_iter()
        .filter(|(_, room)| *room >= most * ENOUGH)
        .map(|(p, _)| p)
        .min_by(|a, b| a.distance(heart).total_cmp(&b.distance(heart)))
}

/// The outline of a portal round these (where each stands and how wide it is), and its middle: no farther
/// than the area goes. None with nothing to come through it.
pub fn mouth(things: &[(Vec2, f32)], area: &[Vec<Vec2>]) -> Option<(Vec2, Vec<Vec2>)> {
    let round: Vec<Vec2> = things
        .iter()
        .flat_map(|(at, wide)| {
            (0..16).map(move |i| {
                *at + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16.0) * (wide + ROOM)
            })
        })
        .collect();
    if things.is_empty() {
        return None;
    }
    let heart = things.iter().map(|(at, _)| *at).sum::<Vec2>() / things.len() as f32;
    // In the area: else about one of them that is.
    let inside = |p: Vec2| area.is_empty() || areas::holds(area, p);
    let heart = std::iter::once(heart)
        .chain(things.iter().map(|(at, _)| *at))
        .find(|p| inside(*p))?;
    let about = |polygon: &[Vec2]| -> Vec<Vec2> { polygon.iter().map(|p| *p - heart).collect() };
    let hull = Plot {
        polygons: vec![about(&slab::hull(&round))],
        ..default()
    };
    let area = Plot {
        polygons: area.iter().map(|p| about(p)).collect(),
        ..default()
    };
    let corners = (0..CORNERS)
        .map(|i| {
            let way = Vec2::from_angle(i as f32 * std::f32::consts::TAU / CORNERS as f32);
            let wide = hull.ends(way);
            let far = match area.polygons.is_empty() {
                true => wide,
                false => wide.min(area.ends(way) - EDGE),
            };
            way * far.max(EDGE)
        })
        .collect();
    Some((heart, corners))
}

/// The portals these go through: one round all of them, or, on a globe, which no flat one goes round, one
/// under each.
fn mouths(things: &[(Vec2, f32)], area: &[Vec<Vec2>], globe: bool) -> Vec<(Vec2, Vec<Vec2>)> {
    if globe {
        let each = things.iter().filter_map(|thing| mouth(&[*thing], area));
        each.collect()
    } else {
        mouth(things, area).into_iter().collect()
    }
}

/// What is in an area, and goes down: a piece, a badge's piece, one that was just taken off it, or what
/// stands there on the map.
type Thing = (
    Option<&'static PieceAt>,
    Option<&'static BadgeAt>,
    Option<&'static Leaving>,
    Option<&'static Landmark>,
);

/// Any of them.
type Things = Or<(With<PieceAt>, With<BadgeAt>, With<Leaving>, With<Landmark>)>;

/// The area a thing is in.
fn cell_of<'a>(
    (piece, badge, leaving, landmark): (
        Option<&'a PieceAt>,
        Option<&'a BadgeAt>,
        Option<&'a Leaving>,
        Option<&'a Landmark>,
    ),
) -> Option<&'a str> {
    piece
        .map(|p| p.cell.as_str())
        .or(badge.map(|b| b.cell.as_str()))
        .or(leaving.map(|l| l.from.as_str()))
        .or(landmark.map(|l| l.cell.as_str()))
}

/// What comes through a portal: where it stands, how wide it is, and which area it is in.
type Through = (Thing, &'static Transform, Option<&'static Aabb>);

/// Goes on with each: opens its portals as they are due, holds the next move back until all of it is back,
/// and is done as it is, or soon after another move is played.
#[allow(clippy::too_many_arguments)]
fn go_on(
    mut commands: Commands,
    time: Res<Time>,
    watch: Res<WatchStatus>,
    (pace, mut paced): (Option<Res<MovePace>>, Option<ResMut<Paced>>),
    mut clearings: Query<(Entity, &mut Clearing, &ChildOf)>,
    things: Query<Through, (Things, Without<OnStage>)>,
    staged: Query<(Entity, &OnStage)>,
    zoom: Option<Res<MapZoom>>,
    mut cues: MessageWriter<Cue>,
) {
    let seq = watch.table.as_ref().map(|t| t.state.move_seq);
    for (entity, mut clearing, root) in &mut clearings {
        clearing.secs += time.delta_secs();
        if Some(clearing.seq) != seq && clearing.cut.is_none() {
            clearing.cut = Some((clearing.secs, clearing.down(), clearing.off()));
        }
        let left = clearing.left();
        if left <= 0.0 {
            commands.entity(entity).despawn();
            for (piece, on) in &staged {
                if on.0 == clearing.seq {
                    commands.entity(piece).remove::<OnStage>();
                }
            }
            continue;
        }
        if clearing.cut.is_none()
            && pace.as_ref().map_or(Pace::Normal, |p| p.0) != Pace::Off
            && let Some(paced) = &mut paced
        {
            paced.hold(left);
        }
        let Some(stays) = clearing.due() else {
            continue;
        };
        clearing.opened += 1;
        let there: Vec<(Vec2, f32)> = things
            .iter()
            .filter(|(thing, ..)| cell_of(*thing) == Some(clearing.cell.as_str()))
            .map(|(_, at, size)| {
                let wide = size.map_or(WIDE, |s| {
                    let reach = s.center.abs() + s.half_extents;
                    reach.x.max(reach.z) * at.scale.x.max(at.scale.z)
                });
                (at.translation.xz(), wide)
            })
            .collect();
        let globe = (zoom.as_ref())
            .and_then(|z| z.globe())
            .is_some_and(|(globe, _)| globe.cell == clearing.cell);
        let mouths = mouths(&there, &clearing.area, globe);
        if !mouths.is_empty() {
            cues.write(Cue::Rise);
        }
        for (heart, corners) in mouths {
            let at = Vec3::new(heart.x, clearing.ground + portal::LIFT, heart.y);
            commands.spawn((
                Name::new(format!("Portal under {}", clearing.cell)),
                Portal::new(corners, 0.0, stays),
                crate::board::PassagePortal(clearing.seq),
                Transform::from_translation(at),
                ChildOf(root.0),
            ));
        }
    }
}

/// How something stands but for being drawn lower, or on its stage, while it is.
#[derive(Component, Debug, Default)]
pub struct Sunk(Option<Transform>);

/// Draws what is in an area that is cleared as far down as it is, and what awakens there on its stage.
#[allow(clippy::type_complexity)]
fn sink(
    mut commands: Commands,
    clearings: Query<&Clearing>,
    mut things: Query<
        (
            Entity,
            Thing,
            &mut Transform,
            Option<&Aabb>,
            Option<&OnStage>,
            Option<&mut Sunk>,
        ),
        Things,
    >,
) {
    for clearing in &clearings {
        let (down, off) = (clearing.down(), clearing.off());
        // All of it as one, as deep as the tallest is high.
        let deep = things
            .iter()
            .filter(|(_, thing, .., on, _)| {
                on.is_none() && cell_of(*thing) == Some(clearing.cell.as_str())
            })
            .map(|(_, _, at, size, ..)| {
                size.map_or(DEPTH, |s| top(&(*at).into(), s) - clearing.ground)
            })
            .fold(0.0, f32::max)
            + UNDER;
        for (entity, thing, mut at, _, on, sunk) in &mut things {
            if cell_of(thing) != Some(clearing.cell.as_str()) {
                continue;
            }
            let by = match on {
                Some(on) if on.0 == clearing.seq => clearing.by * off,
                _ => Vec3::NEG_Y * deep * down,
            };
            if by == Vec3::ZERO {
                continue;
            }
            let own = *at;
            at.translation += by;
            match sunk {
                Some(mut sunk) => {
                    sunk.0.get_or_insert(own);
                }
                None => {
                    commands.entity(entity).insert(Sunk(Some(own)));
                }
            }
        }
    }
}

/// Puts each back where it stands, before anything reads that.
pub fn unsink(mut things: Query<(&mut Transform, &mut Sunk)>) {
    for (mut at, mut sunk) in &mut things {
        if sunk.0.is_some()
            && let Some(own) = sunk.0.take()
        {
            *at = own;
        }
    }
}

/// What is wholly under the ground is not drawn, whatever else shows or hides it, nor what goes with it
/// (its number), as pieces whose layer is hidden are not (`board::hide_pieces`).
#[allow(clippy::type_complexity)]
fn hide(
    clearings: Query<&Clearing>,
    things: Query<(Entity, Thing), (Things, Without<OnStage>)>,
    with: Query<(Entity, &GoesWith)>,
    children: Query<&Children>,
    mut seen: Query<(&mut Visibility, &mut InheritedVisibility)>,
    mut under: Local<Vec<Entity>>,
) {
    let was = std::mem::take(&mut *under);
    for clearing in clearings.iter().filter(|c| c.down() >= 1.0) {
        for (entity, thing) in &things {
            if cell_of(thing) == Some(clearing.cell.as_str()) {
                under.push(entity);
                under.extend(with.iter().filter(|(_, w)| w.0 == entity).map(|(e, _)| e));
            }
        }
    }
    for entity in &under {
        for part in std::iter::once(*entity).chain(children.iter_descendants(*entity)) {
            if let Ok((_, mut seen)) = seen.get_mut(part) {
                seen.set_if_neq(InheritedVisibility::HIDDEN);
            }
        }
    }
    // Bevy works out again whether what is up again is seen.
    for entity in was.iter().filter(|e| !under.contains(e)) {
        if let Ok((mut visibility, _)) = seen.get_mut(*entity) {
            visibility.set_changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cleared(lead: f32, lasts: f32) -> Clearing {
        Clearing::new("a".into(), Vec::new(), 1, Vec3::X, 0.0).for_scene(lead, lasts)
    }

    fn at(of: &Clearing, secs: f32) -> Clearing {
        Clearing { secs, ..of.clone() }
    }

    #[test]
    fn all_is_under_before_the_scene_begins_and_up_again_only_after_it() {
        use crate::awakening::LEAD;
        let on = cleared(LEAD, 7.0);
        assert_eq!((at(&on, 0.0).down(), at(&on, 0.0).off()), (0.0, 1.0));
        assert!(at(&on, SINKS + SINK / 2.0).down() > 0.4);
        for secs in [LEAD, LEAD + 3.0, LEAD + 7.0] {
            assert_eq!((at(&on, secs).down(), at(&on, secs).off()), (1.0, 1.0));
        }
        // The piece is at its own place before the first of them is up.
        let home = at(&on, LEAD + 7.0 + GOES_HOME);
        assert!(home.off() == 0.0 && home.down() > 0.98, "{}", home.down());
        let done = at(&on, LEAD + 7.0 + RETURNS);
        assert_eq!((done.down(), done.left()), (0.0, 0.0));
    }

    #[test]
    fn another_move_has_it_all_back_soon_from_where_it_was() {
        let mut on = at(&cleared(1.0, 7.0), 4.0);
        on.cut = Some((4.0, on.down(), on.off()));
        assert_eq!((on.down(), on.off(), on.left()), (1.0, 1.0, CUT));
        assert_eq!(on.due(), None);
        let half = at(&on, 4.0 + CUT / 2.0);
        assert!((half.down() - 0.5).abs() < 1e-4 && (half.off() - 0.5).abs() < 1e-4);
        let done = at(&on, 4.0 + CUT);
        assert_eq!((done.down(), done.off(), done.left()), (0.0, 0.0, 0.0));
    }

    #[test]
    fn its_portals_open_before_anything_goes_through_and_close_behind_it() {
        let mut on = at(&cleared(1.3, 7.0), OPENS - 0.01);
        assert_eq!(on.due(), None);
        on.secs = OPENS;
        let stays = on.due().unwrap();
        assert_eq!(OPENS + portal::OPENING + stays, SINKS + SINK);
        const { assert!(SINKS + SINK + portal::CLOSING < crate::awakening::LEAD) };
        on.opened = 1;
        on.secs = on.over;
        assert_eq!(on.due(), None);
        on.secs = on.over + OPENS_AGAIN;
        assert_eq!(on.due(), Some(RISE));
        on.opened = 2;
        assert_eq!(on.due(), None);
    }

    /// An L, 8 long and 6 deep, its arms 4 and 3 wide.
    fn hook() -> Vec<Vec2> {
        [(0, 0), (8, 0), (8, 3), (4, 3), (4, 6), (0, 6)]
            .map(|(x, y)| Vec2::new(x as f32, y as f32) * 0.01)
            .into()
    }

    #[test]
    fn it_stands_in_the_middle_where_there_is_room_and_off_what_is_taken() {
        let square = [(0, 0), (4, 0), (4, 4), (0, 4)]
            .map(|(x, y)| Vec2::new(x as f32, y as f32) * 0.01)
            .to_vec();
        let far: Vec<Vec2> = square.iter().map(|p| *p + Vec2::X).collect();
        let area = vec![square, far];
        // In the part it is in.
        let at = middle(&area, Vec2::splat(0.005), &[]).unwrap();
        assert!(at.distance(Vec2::splat(0.02)) < 0.001, "{at}");
        let at = middle(&area, Vec2::new(1.005, 0.005), &[]).unwrap();
        assert!(at.distance(Vec2::new(1.02, 0.02)) < 0.001, "{at}");
        let taken = [(Vec2::splat(0.02), 0.012)];
        let at = middle(&area, Vec2::splat(0.005), &taken).unwrap();
        assert!(at.distance(taken[0].0) >= taken[0].1);
        assert_eq!(middle(&area, Vec2::splat(0.5), &[]), None);
        // Of an area that turns a corner, in it and with room.
        let at = middle(&[hook()], Vec2::splat(0.005), &[]).unwrap();
        assert!(areas::holds(&[hook()], at) && areas::room(&[hook()], at) > 0.014);
    }

    #[test]
    fn a_portal_is_round_all_that_comes_through_it_and_not_past_the_area() {
        let things = [
            (Vec2::new(0.01, 0.05), 0.004),
            (Vec2::new(0.07, 0.01), 0.004),
        ];
        // With nothing drawn there, all round them.
        let (heart, open) = mouth(&things, &[]).unwrap();
        let about: Vec<Vec2> = open.iter().map(|c| *c + heart).collect();
        for (at, wide) in things {
            for way in 0..8 {
                let edge = at + Vec2::from_angle(way as f32 * 0.785) * wide;
                assert!(areas::holds(std::slice::from_ref(&about), edge), "{edge}");
            }
        }
        let (heart, open) = mouth(&things, &[hook()]).unwrap();
        assert!(areas::holds(&[hook()], heart));
        for corner in open {
            assert!(areas::holds(&[hook()], heart + corner), "{corner}");
        }
        assert!(mouth(&[], &[hook()]).is_none());
    }

    #[test]
    fn on_a_globe_a_portal_opens_under_each_and_elsewhere_one_under_all() {
        let things = [(Vec2::new(0.0, 0.0), 0.004), (Vec2::new(0.1, 0.0), 0.004)];
        let one = mouths(&things, &[], false);
        assert_eq!(one.len(), 1);
        let each = mouths(&things, &[], true);
        assert_eq!(each.len(), 2);
        for ((heart, open), (at, wide)) in each.iter().zip(things) {
            assert!(heart.distance(at) < 1e-6);
            assert!(open.iter().all(|c| c.length() > wide && c.length() < 0.01));
        }
        assert!(mouths(&[], &[], true).is_empty() && mouths(&[], &[], false).is_empty());
    }
}
