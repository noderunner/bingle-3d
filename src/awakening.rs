//! What is made of a piece's awakening, beside the piece: the room's lights go down and take the color of
//! its seat, the camera comes back to the middle of the table, and the map is drawn larger, the piece's area
//! in the middle of what is seen though it is at the map's edge (`View::staged`; past that is the void,
//! `map_zoom/veil.rs`); then the piece awakens, and the lights, the map and the camera go back to how they
//! were.
//!
//! *Game Options* has it as *Atmospheric Awakening* ([`Atmospheric`], kept as `atmospheric_awakening` in
//! `config.toml`; on when nothing is kept). Off, a piece awakens as before: on the whole map, the camera
//! carried to it where it follows what others play (`follow.rs`). It has nothing to do with whether the
//! camera follows: the player's own pieces awaken so too.
//!
//! **What awakens** is what the board says does (`board.rs`): a piece whose look has a scene for it, and any
//! other that comes by an action such a piece awakens by, though it comes out of a portal. What is only
//! called up does not. Nothing here knows a game.
//!
//! **The stage** ([`Stage`]) is set in the frame the piece is laid in ([`Director::stage`]), and what it
//! does about each part is that part's own: `scene.rs` has the lights (`Weather`, which `sea.rs` tells),
//! `map_zoom.rs` the map, `follow.rs` the camera. The scene itself waits for [`LEAD`], so that it begins on
//! a map that is there already, and **is built as large as the map is then** (`sea::Rising::on`): its
//! shaders and its lamps work in the table's metres, and know nothing of the map's size.
//!
//! In a headset the player's head is their own: the lights and the map alone.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::appearance::{self, Appearances};
use crate::area_view::{Around, Outlines, part};
use crate::camera::OrbitCamera;
use crate::clearing;
use crate::graphics::HeadsetRun;
use crate::map_zoom::{MapZoom, View};
use crate::net::{MovePace, Paced, WatchStatus};
use crate::pace::Pace;
use crate::table::Table;
use crate::wormholes::Wormhole;

pub struct AwakeningPlugin;

impl Plugin for AwakeningPlugin {
    fn build(&self, app: &mut App) {
        let kept = app
            .world()
            .get_resource::<Kept>()
            .copied()
            .unwrap_or_default();
        app.insert_resource(Atmospheric(kept.0.unwrap_or(true)))
            .init_resource::<Awakening>()
            // After what the board began, or said goes on.
            .add_systems(Update, pass.after(crate::board::Laid));
    }
}

/// What `config.toml` keeps (`atmospheric_awakening`), put here by the network's plugin, which reads it.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct Kept(pub Option<bool>);

/// Whether a stage is set for what awakens: what *Game Options* changes.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Atmospheric(pub bool);

/// The row of *Game Options* that turns it on and off.
pub fn row(on: bool) -> &'static str {
    if on {
        "Atmospheric Awakening: On"
    } else {
        "Atmospheric Awakening: Off"
    }
}

/// How long the lights, the camera and the map have before the scene begins, in seconds: most of the way
/// there takes them half of it.
pub const LEAD: f32 = 1.3;
/// How long the lights take to go down, and to come back.
const FALLS: f32 = 1.1;
const COMES_BACK: f32 = 1.6;
/// How long the next move waits after the scene, while the map and the camera go back: it is seen there.
const GOES_BACK: f32 = 0.6;
/// How long it is still all there after a move that cuts the scene short, in seconds: until nothing of
/// it is left.
const CUT: f32 = crate::sea::CUT;

/// A piece's awakening, as it is staged.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stage {
    /// The moves played when it began: another cuts it short.
    pub seq: u64,
    /// How the map is seen, where it is one that zooms; and where from: the board as it is framed.
    pub view: Option<View>,
    pub from: Option<OrbitCamera>,
    /// How far it is, from when it was set.
    pub secs: f32,
    /// When the lights begin to come back, and when nothing of the scene is left.
    lights: f32,
    ends: f32,
}

impl Stage {
    #[cfg(test)]
    pub fn for_test(seq: u64, from: OrbitCamera) -> Self {
        Stage {
            seq,
            view: None,
            from: Some(from),
            secs: 0.0,
            lights: 5.0,
            ends: 7.0,
        }
    }

    /// Another move has been played: it ends as soon as the scene is gone.
    fn cut(&mut self) {
        self.lights = self.lights.min(self.secs);
        self.ends = self.ends.min(self.secs + CUT);
    }
}

/// The awakening that is staged now, and the light it leaves in the room.
#[derive(Resource, Debug, Default)]
pub struct Awakening {
    stage: Option<Stage>,
    /// How far the lights are down (0 to 1), and the paint they take, linear.
    down: f32,
    paint: Vec3,
}

impl Awakening {
    pub fn stage(&self) -> Option<&Stage> {
        self.stage.as_ref()
    }

    /// Whether the move after which so many were played is what awakened the piece.
    pub fn is_of(&self, moves: u64) -> bool {
        self.stage.is_some_and(|s| s.seq == moves)
    }

    /// The scene staged at `was` goes on though the table has gone on to `now`: that is of the same move.
    pub fn goes_on(&mut self, was: u64, now: u64) {
        if let Some(stage) = self.stage.as_mut().filter(|s| s.seq == was) {
            stage.seq = now;
        }
    }

    /// It is to be looked at for so long after all, and is gone after so long: more of its move has come.
    pub fn lasts(&mut self, seq: u64, (plays, ends): (f32, f32)) {
        if let Some(stage) = self.stage.as_mut().filter(|s| s.seq == seq) {
            (stage.lights, stage.ends) = (LEAD + plays, LEAD + ends);
        }
    }

    /// How the map is seen for it.
    pub fn view(&self) -> Option<View> {
        self.stage.and_then(|s| s.view)
    }

    /// How far the room's lights are down for it, eased (0 to 1), and the paint they take, linear.
    pub fn light(&self) -> (f32, Vec3) {
        (crate::sea::smooth(0.0, 1.0, self.down), self.paint)
    }

    fn step(&mut self, dt: f32, moves: Option<u64>) {
        if let Some(stage) = &mut self.stage {
            stage.secs += dt;
            if moves != Some(stage.seq) {
                stage.cut();
            }
        }
        let down = self.stage.is_some_and(|s| s.secs < s.lights);
        self.down = if down {
            (self.down + dt / FALLS).min(1.0)
        } else {
            (self.down - dt / COMES_BACK).max(0.0)
        };
        // Without a table there is nothing to go back to.
        if moves.is_none() || self.stage.is_some_and(|s| s.secs >= s.ends) {
            self.stage = None;
        }
    }

    #[cfg(test)]
    pub fn of(stage: Stage) -> Self {
        Awakening {
            stage: Some(stage),
            down: 1.0,
            paint: Vec3::X,
        }
    }
}

/// How a scene begins that is staged: how long after its piece was laid, and how the map is then seen; and, staged or
/// not, how far from where its foot lies on the board it is seen, on a globe that hangs over that (`globe.rs`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Staged {
    pub lead: f32,
    pub view: View,
    pub off: Vec3,
}

impl Default for Staged {
    /// At once, on the whole map: as without a stage.
    fn default() -> Self {
        Staged {
            lead: 0.0,
            view: View::WHOLE,
            off: Vec3::ZERO,
        }
    }
}

/// What sets the stage, as one system parameter.
#[derive(SystemParam)]
pub struct Director<'w, 's> {
    on: Option<Res<'w, Atmospheric>>,
    appearances: Option<Res<'w, Appearances>>,
    awakening: Option<ResMut<'w, Awakening>>,
    zoom: Option<Res<'w, MapZoom>>,
    outlines: Query<'w, 's, &'static Outlines>,
    wormholes: Query<'w, 's, &'static Wormhole>,
    around: Around<'w, 's>,
    headset: Option<Res<'w, HeadsetRun>>,
}

impl Director<'_, '_> {
    /// The polygons of an area, where the board draws one.
    pub fn area(&self, cell: &str) -> Option<&Vec<Vec<Vec2>>> {
        self.outlines.single().ok()?.0.get(cell)
    }

    /// What is staged at `was` goes on at `now`, the table still showing the same move ([`Awakening::goes_on`]);
    /// and lasts so long after all ([`Awakening::lasts`]).
    pub fn goes_on(&mut self, was: u64, now: u64) {
        if let Some(awakening) = &mut self.awakening {
            awakening.goes_on(was, now);
        }
    }

    pub fn lasts(&mut self, seq: u64, lasts: (f32, f32)) {
        if let Some(awakening) = &mut self.awakening {
            awakening.lasts(seq, lasts);
        }
    }

    /// Where a piece that reaches so far is on its stage, in the area `cell` that holds `foot`: about the
    /// middle of it, and not on a wormhole's mouth.
    pub fn middle(&self, cell: &str, foot: Vec2, reach: f32) -> Option<Vec2> {
        let mouths: Vec<(Vec2, f32)> = self
            .wormholes
            .iter()
            .flat_map(|w| w.ends.map(|at| (at.xz(), w.mouth + reach)))
            .collect();
        clearing::middle(self.area(cell)?, foot, &mouths)
    }

    /// Sets the stage for a piece of this color laid at `foot` on the position `cell` (on the board as it
    /// lies whole), whose scene is to be looked at for so long and gone after so long; and says how that
    /// begins. Where the player has none of it, as ever.
    pub fn stage(
        &mut self,
        table: &Table,
        (cell, foot): (&str, Vec3),
        color: &str,
        (plays, ends): (f32, f32),
    ) -> Staged {
        let seq = table.state.move_seq;
        let globe = (self.zoom.as_ref())
            .and_then(|zoom| zoom.globe())
            .filter(|globe| globe.hung.cell == cell);
        let off = globe.map_or(Vec3::ZERO, |globe| globe.top() - globe.hung.flat);
        let (true, Some(awakening)) = (
            self.on.as_ref().is_some_and(|on| on.0),
            self.awakening.as_mut(),
        ) else {
            return Staged { off, ..default() };
        };
        // Another piece of the same move stands on the stage that is set.
        if let Some(stage) = awakening.stage.filter(|s| s.seq == seq && s.secs == 0.0) {
            return Staged {
                lead: LEAD,
                view: stage.view.unwrap_or_default(),
                off,
            };
        }
        let home = self.around.home();
        // What hangs over the map is as large however that is drawn: the camera goes to it.
        let from = home.map(|home| globe.map_or(home, |globe| globe.seen_from(home)));
        let view = self.zoom.as_ref().filter(|_| globe.is_none());
        let view = view.and_then(|zoom| {
            let (map, _) = zoom.window()?;
            let area = self.outlines.single().ok()?.0.get(cell)?;
            let area = part(area, Some(foot.xz()))?;
            // Who wears a headset sees all of it.
            let from = from.filter(|_| self.headset.is_none());
            let seen = from.and_then(|from| self.around.sees(from));
            Some(View::staged(area, foot.xz(), seen.unwrap_or(map), map))
        });
        awakening.stage = Some(Stage {
            seq,
            view,
            from,
            secs: 0.0,
            lights: LEAD + plays,
            ends: LEAD + ends,
        });
        let seat = table.info.seats.iter().find(|s| s.color == color);
        let look = (self.appearances.as_ref()).and_then(|all| all.for_game(&table.info.id));
        let paint = appearance::seat_paint(look, color, seat.map_or(1, |s| s.seat));
        awakening.paint = paint.to_linear().to_vec3();
        Staged {
            lead: LEAD,
            view: view.unwrap_or_default(),
            off,
        }
    }
}

/// Goes on with it, and has the next move wait until it is over and the board seen whole again.
fn pass(
    time: Res<Time>,
    watch: Res<WatchStatus>,
    mut awakening: ResMut<Awakening>,
    pace: Option<Res<MovePace>>,
    paced: Option<ResMut<Paced>>,
) {
    let awakening = awakening.bypass_change_detection();
    let moves = watch.table.as_ref().map(|t| t.state.move_seq);
    awakening.step(time.delta_secs(), moves);
    if let Some(stage) = &awakening.stage
        && moves == Some(stage.seq)
        && pace.map_or(Pace::Normal, |p| p.0) != Pace::Off
        && let Some(mut paced) = paced
    {
        paced.hold(stage.ends - stage.secs + GOES_BACK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(seq: u64) -> Awakening {
        Awakening {
            stage: Some(Stage {
                seq,
                view: Some(View {
                    scale: 3.0,
                    shift: Vec2::ZERO,
                }),
                from: None,
                secs: 0.0,
                lights: LEAD + 5.0,
                ends: LEAD + 7.0,
            }),
            down: 0.0,
            paint: Vec3::X,
        }
    }

    /// So many seconds of it, in frames, that many moves played.
    fn go(on: &mut Awakening, secs: f32, moves: Option<u64>) {
        for _ in 0..(secs * 50.0).round() as u32 {
            on.step(0.02, moves);
        }
    }

    #[test]
    fn the_lights_are_down_before_the_scene_begins_and_back_after_it() {
        let mut on = set(4);
        assert_eq!(on.light().0, 0.0);
        go(&mut on, LEAD, Some(4));
        assert_eq!(on.light(), (1.0, Vec3::X), "before anything of it is seen");
        go(&mut on, 5.0 - 0.1, Some(4));
        assert_eq!(on.light().0, 1.0);
        go(&mut on, 0.1 + COMES_BACK / 2.0, Some(4));
        let half = on.light().0;
        assert!(half > 0.3 && half < 0.7, "{half}: they come back slowly");
        assert!(on.view().is_some(), "the map is as it was until it is over");
        go(&mut on, 2.0 - COMES_BACK / 2.0 + 0.1, Some(4));
        assert_eq!(on.view(), None);
        go(&mut on, 0.5, Some(4));
        assert_eq!(on.light().0, 0.0);
    }

    #[test]
    fn another_move_ends_it_once_what_is_left_of_the_scene_is_gone() {
        let mut on = set(4);
        go(&mut on, 3.0, Some(4));
        assert!(on.is_of(4) && !on.is_of(5));
        go(&mut on, CUT / 2.0, Some(5));
        assert!(on.light().0 < 1.0, "the lights come back at once");
        assert!(on.view().is_some(), "what is left of it is still there");
        go(&mut on, CUT / 2.0 + 0.1, Some(5));
        assert_eq!(on.stage(), None);
    }

    #[test]
    fn a_table_left_leaves_nothing_of_it_but_the_lights_which_come_back() {
        let mut on = set(4);
        go(&mut on, 2.0, Some(4));
        on.step(0.02, None);
        assert_eq!(on.stage(), None);
        assert!(on.light().0 > 0.0);
        go(&mut on, COMES_BACK + 0.1, None);
        assert_eq!(on.light().0, 0.0);
    }
}
