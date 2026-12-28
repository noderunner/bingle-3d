//! What a side rolled, given out by hand: while the player says whom each result of a battle falls to
//! (`BattleLook::assign`), the enemy's dice that show it lie there to be picked up, with the mouse or a
//! headset's hand, and put down on one of the units it may fall to. That is the click on that unit
//! (`play::click_at` with its `Picked`), which goes on doing the same; no rule is here, nor what a result does.
//!
//! - **Which dice** ([`showing`]): those of the side against the one whose units may be chosen that show
//!   what the part under way gives out (`faces` of the look). They glow in the player's paint, as the
//!   units do.
//! - **A result given out is off the table**: as many dice are left as the view says there still are to give
//!   ([`spend`]), the one put down gone first, whoever's click it was; and back as the choice is taken back.
//! - **Whom it falls to** is the nearest of the units that may take it, within reach of the die, or the one the
//!   mouse is on: a line is round it meanwhile ([`Falls`]). Let go of anywhere else, the die goes back to where
//!   it fell.
//! - **A die in the hand is a drag** as any other: `drag::Drag` knows of it ([`DiePress`]), and a hand's is
//!   `grasp.rs`'s to carry.
//!
//! [`showing`], [`spend`] and [`falls_to`] have no Bevy systems in them.

use bevy::picking::Pickable;
use bevy::picking::events::PointerPress;
use bevy::picking::hover::HoverMap;
use bevy::picking::pointer::{PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;

use super::{Battle, Follow, THROW, Thrown};
use crate::appearance::{Appearances, BattleLook};
use crate::aura::{self, Aura};
use crate::board::{BoardRoot, Footing, Laid, Picked, PieceAt, Places};
use crate::cursor::Under;
use crate::drag::{Drag, Dragging, LetGoOf, Opened, still_over};
use crate::escape_menu::{self, EscapeMenu};
use crate::grasp::{self, Graspable, InHand, Lifts};
use crate::hand::{Held, LIFT};
use crate::map_zoom::MapZoom;
use crate::net::{Net, WatchStatus};
use crate::outline::{Marked, OutlineLook};
use crate::play::{self, LineAim, Outcome, PieceAim, SideAim, Stage};
use crate::props;

/// A die of a battle on the table: the side that rolled it, by its place among the battle's, its own place in
/// that side's row, and how large it is against its model.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Rolled {
    pub side: usize,
    pub nth: usize,
    pub size: f32,
}

/// A die whose result has been given out.
#[derive(Component, Debug, Clone, Copy)]
pub struct Spent;

/// A die that may be picked up.
#[derive(Component, Debug, Clone, Copy)]
struct Offered;

/// The unit the die in hand would fall to, let go of now.
#[derive(Component, Debug, Clone, Copy)]
pub struct Falls;

/// A die taken hold of: by the pointer whose button is down, or by a hand (`grasp.rs`).
#[derive(Debug, Clone, PartialEq)]
pub struct DiePress {
    pub pointer: PointerId,
    pub die: Entity,
    /// The move the turn was asked at: another one, and there is nothing to give out any more.
    asked_at: Option<u64>,
    /// Whether the pointer has left it with the button down, so that it is carried.
    pub left: bool,
    pub grasped: bool,
}

impl DiePress {
    /// The die a hand has picked up.
    pub fn grasped(pointer: PointerId, die: Entity, watch: &WatchStatus) -> Self {
        DiePress {
            pointer,
            die,
            asked_at: asked_at(watch),
            left: true,
            grasped: true,
        }
    }
}

fn asked_at(watch: &WatchStatus) -> Option<u64> {
    watch.turn.as_ref().map(|t| t.asked_at)
}

/// The dice that show what is given out now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Showing {
    /// The side that rolled them, by its place among the battle's.
    pub side: usize,
    /// Each by its place in that side's row.
    pub dice: Vec<usize>,
    /// How many are still to be given out: as many as there are, where the view does not say.
    pub left: usize,
}

/// The dice that show what the part of `battle` under way gives out to the units of `to`; none where it gives
/// out nothing, or no die shows it.
pub fn showing(battle: &Battle, look: &BattleLook, to: u32) -> Option<Showing> {
    let assign = look.assign.as_ref()?;
    let gives = assign.parts.get(battle.part.as_deref()?)?;
    let theirs = battle.sides.iter().position(|s| s.seat == to)?;
    let side = (0..battle.sides.len()).find(|s| *s != theirs)?;
    let dice: Vec<usize> = (battle.sides[side].dice.iter().enumerate())
        .filter(|(_, face)| look.face(**face).is_some_and(|(_, said)| said == gives))
        .map(|(nth, _)| nth)
        .collect();
    let left = battle.sides[theirs]
        .left
        .map_or(dice.len(), |n| dice.len().min(n as usize));
    (!dice.is_empty()).then_some(Showing { side, dice, left })
}

/// Which of the dice are spent with `left` results still to give out, of those that `spent` are now: the first
/// of the others go, and the last of those come back.
pub fn spend(spent: &[bool], left: usize) -> Vec<bool> {
    let mut now = spent.to_vec();
    let there = |now: &[bool]| now.iter().filter(|s| !**s).count();
    while there(&now) > left
        && let Some(first) = now.iter().position(|s| !s)
    {
        now[first] = true;
    }
    while there(&now) < left
        && let Some(last) = now.iter().rposition(|s| *s)
    {
        now[last] = false;
    }
    now
}

/// The nearest of `units` to a die at `at`, on the board: none further off than `reach`.
pub fn falls_to(at: Vec2, units: &[(Entity, Vec2)], reach: f32) -> Option<Entity> {
    let off = |unit: &(Entity, Vec2)| unit.1.distance(at);
    (units.iter())
        .filter(|unit| off(unit) <= reach)
        .min_by(|a, b| off(a).total_cmp(&off(b)))
        .map(|unit| unit.0)
}

/// How near one of the units a die is let go of, against how far apart the board's positions are.
const REACH: f32 = 0.4;
/// How far a die's glow stands off it, and the line round the unit it would fall to, in metres of the table.
const GLOW: f32 = 0.0016;
const LINE: f32 = 0.0011;
const PALE: [f32; 3] = [0.9, 0.95, 1.0];

pub(super) fn add(app: &mut App) {
    app.init_resource::<Drag>()
        .add_message::<PointerInput>()
        .add_message::<Opened>()
        .add_message::<LetGoOf>()
        .add_observer(on_press)
        .add_systems(
            Update,
            (
                follow.in_set(Dragging),
                (offer, aim).chain().after(super::dice).after(Laid),
            ),
        );
}

/// A die as [`offer`] sees it.
type OfferedDie = (
    Entity,
    &'static Rolled,
    &'static Thrown,
    (Has<Spent>, Has<Offered>, Has<Held>, Has<InHand>),
    Option<&'static Graspable>,
    Option<&'static Children>,
);

/// Marks the dice that may be picked up now, once they lie still, for the mouse and for the hands, and those
/// that are given out; holds the one a pointer drags under it.
fn offer(
    mut commands: Commands,
    (followed, watch, appearances): (Res<Follow>, Res<WatchStatus>, Res<Appearances>),
    (drag, time): (Res<Drag>, Res<Time>),
    (boards, places): (Query<&Footing, With<BoardRoot>>, Places),
    units: Query<(&PieceAt, &Picked)>,
    dice: Query<OfferedDie>,
    parts: Query<(), With<Mesh3d>>,
) {
    if dice.is_empty() {
        return;
    }
    let shown = (|| {
        let (table, turn) = (watch.table.as_ref()?, watch.turn.as_ref()?);
        let battle = followed.battle.as_ref().filter(|_| followed.visible)?;
        let look = super::look_of(&appearances, table)?;
        let action = &look.assign.as_ref()?.action;
        let assigns = turn.stage == Stage::Choosing
            && turn
                .next_gestures()
                .iter()
                .any(|(o, _)| o.action == *action);
        let color = units
            .iter()
            .find(|(at, picked)| assigns && picked.0.is_some() && at.cell == battle.area)
            .map(|(at, _)| at.piece.color.as_str())?;
        let to = table.info.seats.iter().find(|s| s.color == color)?;
        let mine = table.yours()?;
        let paint = appearances.seat_paint(&table.info.id, &mine.color, mine.seat);
        let [r, g, b, _] = paint.to_srgba().to_f32_array();
        Some((showing(battle, look, to.seat)?, aura::bright([r, g, b])))
    })();
    // Which of them are given out: known only while some are asked for.
    if let Some((shown, _)) = &shown {
        let of = |nth: usize| {
            dice.iter()
                .find(|(_, r, ..)| r.side == shown.side && r.nth == nth)
        };
        let row: Vec<_> = shown.dice.iter().filter_map(|nth| of(*nth)).collect();
        let was: Vec<bool> = row.iter().map(|(.., (spent, ..), _, _)| *spent).collect();
        for ((entity, ..), (was, now)) in row.iter().zip(was.iter().zip(spend(&was, shown.left))) {
            if now && !was {
                commands.entity(*entity).insert(Spent);
            } else if *was && !now {
                commands.entity(*entity).remove::<Spent>();
            }
        }
    }
    let now = time.elapsed_secs_f64();
    for (entity, rolled, thrown, (spent, offered, held, in_hand), was, children) in &dice {
        let paint = (shown.as_ref())
            .filter(|(s, _)| s.side == rolled.side && s.dice.contains(&rolled.nth))
            .filter(|_| !spent && now - thrown.at >= THROW)
            .map(|(_, paint)| *paint);
        let press = drag.2.as_ref().filter(|p| p.die == entity);
        let carried = press.is_some_and(|p| p.left && !p.grasped) && paint.is_some();
        if offered != paint.is_some() {
            match paint {
                Some(color) => commands.entity(entity).insert((
                    Offered,
                    Aura {
                        width: GLOW / rolled.size,
                        color,
                        inlays: false,
                    },
                )),
                None => commands.entity(entity).remove::<(Offered, Aura)>(),
            };
        }
        if carried != held {
            match boards.single().ok().filter(|_| carried) {
                Some(footing) => {
                    // Over the heads of all it may be put down on, or it would be lost among them.
                    let tall = (units.iter())
                        .filter(|(_, picked)| picked.0.is_some())
                        .filter_map(|(at, _)| places.piece(Some(&at.piece.piece), &at.cell))
                        .fold(LIFT, |tall, (_, unit)| tall.max(unit));
                    commands.entity(entity).insert(Held {
                        board: footing.surface,
                        lift: tall + props::DIE_SIDE * rolled.size,
                        scale: 1.0,
                    })
                }
                None => commands.entity(entity).remove::<Held>(),
            };
        }
        // Out of the pointer's way while it is held: what is under it is what the pointer is over.
        if offered != paint.is_some() || carried != held {
            let pick = match paint.is_some() && !carried && !in_hand {
                true => Pickable::default(),
                false => Pickable::IGNORE,
            };
            for part in (children.into_iter().flatten()).filter(|part| parts.contains(**part)) {
                commands.entity(*part).insert(pick);
            }
        }
        let grasps = paint.is_some() && !drag.pressed();
        let up = thrown.lies.inverse() * Vec3::Y * (props::DIE_SIDE / 2.0);
        let graspable = grasps.then(|| Graspable {
            cell: String::new(),
            lifts: Some(Lifts::Die),
            foot: -up,
            top: up,
        });
        if was != graspable.as_ref() {
            match graspable {
                Some(now) => commands.entity(entity).insert(now),
                None => commands.entity(entity).remove::<Graspable>(),
            };
        }
    }
}

/// A press on a die that may be picked up.
fn on_press(
    press: On<PointerPress>,
    dice: Query<(), With<Offered>>,
    watch: Res<WatchStatus>,
    (menu, hands): (Option<Res<EscapeMenu>>, Option<Res<grasp::Hands>>),
    mut drag: ResMut<Drag>,
) {
    if press.button != PointerButton::Primary
        || !dice.contains(press.entity)
        || hands.is_some_and(|h| h.has_mouse())
        || drag.pressed()
        || !escape_menu::closed(menu.as_deref())
    {
        return;
    }
    drag.2 = Some(DiePress {
        pointer: press.pointer.id,
        die: press.entity,
        asked_at: asked_at(&watch),
        left: false,
        grasped: false,
    });
}

/// Follows the die taken hold of until it is let go of: on a unit that may take it, that is the click on that
/// unit; anywhere else it goes back.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn follow(
    mut commands: Commands,
    mut drag: ResMut<Drag>,
    (mut inputs, mut opened): (MessageReader<PointerInput>, MessageReader<Opened>),
    mut let_go_of: MessageWriter<LetGoOf>,
    (hover, parents): (Option<Res<HoverMap>>, Query<&ChildOf>),
    menu: Option<Res<EscapeMenu>>,
    net: Res<Net>,
    mut watch: ResMut<WatchStatus>,
    dice: Query<(), (With<Offered>, Without<Spent>)>,
    units: Query<(&PieceAt, &Picked), With<Falls>>,
) {
    let Some(press) = drag.2.clone() else {
        inputs.clear();
        opened.clear();
        return;
    };
    let opens = opened.read().filter(|o| o.0 == press.pointer).count() > 0;
    let is_up = |a: &PointerAction| matches!(a, PointerAction::Release(PointerButton::Primary));
    let released = (inputs.read())
        .filter(|i| i.pointer_id == press.pointer && is_up(&i.action))
        .count()
        > 0;
    let there = dice.contains(press.die) && press.asked_at == asked_at(&watch);
    if !there || !escape_menu::closed(menu.as_deref()) {
        drag.2 = None;
        return;
    }
    if !press.left && !still_over(hover.as_deref(), press.pointer, press.die, &parents) {
        drag.2.as_mut().expect("a press").left = true;
    }
    if !(if press.grasped { opens } else { released }) {
        return;
    }
    drag.2 = None;
    let mut to = None;
    if let Ok((unit, Picked(Some(gestures), _))) = units.single().map(|(at, p)| (at, p.clone())) {
        let cell = unit.cell.clone();
        let aim = PieceAim(Some((cell.clone(), gestures)));
        let aims = (&SideAim::default(), &LineAim::default(), &aim);
        if press.left && play::click_at(&net, &mut watch, aims, &cell) != Outcome::Ignored {
            commands.entity(press.die).insert(Spent);
            to = Some(cell);
        }
    }
    if press.grasped {
        let pointer = press.pointer;
        let_go_of.write(LetGoOf { pointer, to });
    }
}

/// Which unit the die in hand would fall to, let go of now: a line is round it.
fn aim(
    mut commands: Commands,
    (drag, under): (Res<Drag>, Option<Res<Under>>),
    zoom: Option<Res<MapZoom>>,
    boards: Query<&Footing, With<BoardRoot>>,
    dice: Query<(&Transform, Option<&InHand>), With<Rolled>>,
    units: Query<(Entity, &Transform, &Picked), With<PieceAt>>,
    was: Query<Entity, With<Falls>>,
) {
    let falls = (|| {
        let press = drag.2.as_ref().filter(|p| p.left)?;
        let takes = |e: Entity| units.get(e).is_ok_and(|(.., p)| p.0.is_some());
        let mut pointed = under.iter().flat_map(|under| &under.chain);
        if !press.grasped
            && let Some(on) = pointed.find(|e| takes(**e))
        {
            return Some(*on);
        }
        let (at, in_hand) = dice.get(press.die).ok()?;
        let at = match in_hand {
            // On its way to the hand still, it is over nothing.
            Some(held) => {
                let at = held.is_in_world()?;
                zoom.as_ref().map_or(at, |z| z.to_map(at))
            }
            None if press.grasped => return None,
            None => at.translation,
        };
        let units: Vec<(Entity, Vec2)> = (units.iter())
            .filter(|(.., p)| p.0.is_some())
            .map(|(e, at, _)| (e, at.translation.xz()))
            .collect();
        falls_to(at.xz(), &units, boards.single().ok()?.pitch * REACH)
    })();
    for unit in was.iter().filter(|e| Some(*e) != falls) {
        commands.entity(unit).remove::<(Falls, Marked)>();
    }
    if let Some(unit) = falls.filter(|e| !was.contains(*e))
        && let Ok((_, at, _)) = units.get(unit)
    {
        let width = LINE / at.scale.x.max(1e-3);
        let line = OutlineLook { width, color: PALE };
        commands.entity(unit).insert((Falls, Marked(line)));
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use bevy::picking::backend::HitData;
    use bevy::picking::events::Pointer;
    use bevy::picking::pointer::Location;

    use super::*;
    use crate::appearance::{Appearance, AssignLook};
    use crate::battle::read;
    use crate::net::api::{Gesture, LegalSelection, Selections};
    use crate::picks::Glow;
    use crate::play::Turn;

    fn look() -> BattleLook {
        BattleLook {
            view: "fight".into(),
            title: "Fight at {}".into(),
            parts: ["throw", "hits", "grazes"]
                .map(|p| (p.to_string(), p.to_uppercase()))
                .to_vec(),
            roll: "throw".into(),
            faces: vec![(6, "Hit".into()), (4, "Graze".into())],
            assign: Some(AssignLook {
                action: "give".into(),
                left: "left".into(),
                parts: BTreeMap::from([
                    ("hits".into(), "Hit".into()),
                    ("grazes".into(), "Graze".into()),
                ]),
            }),
            ..Default::default()
        }
    }

    /// Seat 2 rolled `theirs` against seat 1, which rolled a hit, and has `left` still to give out.
    fn fight(part: &str, theirs: &[u8], left: Option<u32>) -> Battle {
        let ext = json!({"view": {"fight": {
            "area": "hill", "part": part,
            "sides": [{"seat": 1, "dice": [6], "left": left}, {"seat": 2, "dice": theirs, "left": 0}],
        }}});
        read(&ext, &look()).unwrap()
    }

    #[test]
    fn the_enemys_dice_that_show_what_is_given_out_now_may_be_picked_up() {
        let showing = |part, left, to| {
            showing(&fight(part, &[1, 6, 4, 5, 6], left), &look(), to)
                .map(|s| (s.side, s.dice, s.left))
        };
        assert_eq!(showing("hits", Some(2), 1), Some((1, vec![1, 4], 2)));
        assert_eq!(showing("grazes", Some(1), 1), Some((1, vec![2, 3], 1)));
        // More to give out than were rolled (an ability's), or no word of how many: all of them.
        assert_eq!(showing("hits", Some(5), 1), Some((1, vec![1, 4], 2)));
        assert_eq!(showing("hits", None, 1), Some((1, vec![1, 4], 2)));
        // The other's own are for its enemy, none of which grazes.
        assert_eq!(showing("hits", None, 2), Some((0, vec![0], 0)));
        assert_eq!(showing("grazes", None, 2), None);
        // Not while they are thrown, nor of somebody who is not in it.
        assert_eq!(showing("throw", Some(2), 1), None);
        assert_eq!(showing("hits", Some(2), 7), None);
    }

    #[test]
    fn a_die_goes_as_its_result_is_given_out_and_is_back_as_that_is_taken_back() {
        assert_eq!(spend(&[false, false, false], 3), [false, false, false]);
        assert_eq!(spend(&[false, false, false], 2), [true, false, false]);
        // The one put down is gone already, whichever it was.
        assert_eq!(spend(&[false, true, false], 2), [false, true, false]);
        assert_eq!(spend(&[false, true, false], 1), [true, true, false]);
        assert_eq!(spend(&[true, true, false], 2), [true, false, false]);
        assert_eq!(spend(&[true, true], 0), [true, true]);
        assert_eq!(spend(&[], 2), Vec::<bool>::new());
    }

    #[test]
    fn a_die_falls_to_the_nearest_unit_within_reach() {
        let [near, far] = [1, 2].map(|n| Entity::from_raw_u32(n).unwrap());
        let units = [(far, Vec2::new(0.02, 0.0)), (near, Vec2::new(0.004, 0.0))];
        assert_eq!(falls_to(Vec2::ZERO, &units, 0.01), Some(near));
        assert_eq!(falls_to(Vec2::new(0.015, 0.0), &units, 0.01), Some(far));
        assert_eq!(falls_to(Vec2::new(-0.02, 0.0), &units, 0.01), None);
        assert_eq!(falls_to(Vec2::ZERO, &[], 0.01), None);
    }

    /// A choice of the unit `piece`, at the hill, for what is given out now.
    fn give(piece: &str) -> LegalSelection {
        let kind = "piece".to_string();
        let value = piece.to_string();
        LegalSelection {
            notation: format!("give:{piece}"),
            action: "give".into(),
            gestures: vec![Gesture { kind, value }],
            ..Default::default()
        }
    }

    /// The first seat asked whom two hits of the second's fall to: an ox or a hen, 40 mm apart, with the die
    /// that shows the first of them, one that shows nothing, and the die that shows the other.
    struct Asked {
        app: App,
        dice: [Entity; 3],
        ox: Entity,
        hen: Entity,
    }

    impl Asked {
        fn new() -> Self {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
                .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    std::time::Duration::from_millis(50),
                ))
                .init_resource::<HoverMap>()
                .init_resource::<WatchStatus>()
                .insert_resource(Net::for_test().0)
                .add_message::<crate::sounds::Cue>()
                .add_systems(Update, super::super::tumble);
            add(&mut app);
            let mut appearance = Appearance::parse("games = [\"g\"]\n").unwrap();
            appearance.battle = Some(look());
            app.insert_resource(Appearances(vec![appearance]));
            app.insert_resource(Follow {
                battle: Some(fight("hits", &[6, 1, 6], Some(2))),
                visible: true,
                ..Default::default()
            });
            let mut table = crate::table::tests::table(0);
            for seat in &mut table.game.seats {
                seat.yours = seat.seat == 1;
            }
            let mut turn = Turn::new(0);
            turn.answered(Selections {
                seat: 1,
                ply: 0,
                made: vec![],
                options: vec![give("ox"), give("hen")],
                complete: false,
                may_end: false,
                state: None,
            });
            {
                let mut watch = app.world_mut().resource_mut::<WatchStatus>();
                (watch.table, watch.turn) = (Some(table), Some(turn));
            }
            let world = app.world_mut();
            let (surface, tallest, pitch) = (0.03, 0.02, 0.028);
            world.spawn((
                BoardRoot::default(),
                Footing {
                    surface,
                    tallest,
                    pitch,
                },
            ));
            let mut unit = |piece: &str, x: f32| {
                let picked = Picked(Some(give(piece).gestures), Glow::Moves);
                let at = Transform::from_xyz(x, surface, 0.0);
                world
                    .spawn((PieceAt::for_test("hill", piece, "red"), picked, at))
                    .id()
            };
            let (ox, hen) = (unit("ox", 0.0), unit("hen", 0.04));
            let dice = [0, 1, 2].map(|nth| {
                let at = Vec3::new(0.02 * nth as f32, surface, 0.1);
                let (side, size) = (1, 1.0);
                world
                    .spawn((
                        Rolled { side, nth, size },
                        Thrown::lying(at),
                        Transform::from_translation(at),
                    ))
                    .id()
            });
            app.update();
            app.update();
            Asked { app, dice, ox, hen }
        }

        fn has<C: Component>(&self, entity: Entity) -> bool {
            self.app.world().entity(entity).contains::<C>()
        }

        fn offered(&self) -> [bool; 3] {
            self.dice.map(|die| self.has::<Offered>(die))
        }

        fn at(&self, entity: Entity) -> Transform {
            *self.app.world().get::<Transform>(entity).unwrap()
        }

        fn made(&self) -> Vec<String> {
            let watch = self.app.world().resource::<WatchStatus>();
            watch.turn.as_ref().unwrap().made_notations()
        }

        fn mouse() -> Location {
            Location {
                target: bevy::camera::NormalizedRenderTarget::None {
                    width: 1,
                    height: 1,
                },
                position: Vec2::ZERO,
            }
        }

        /// Presses on a die and drags it to `to`, as `hand.rs` holds it under the pointer.
        fn drag(&mut self, die: Entity, to: Vec3) {
            self.app.world_mut().trigger(PointerPress {
                entity: die,
                pointer: Pointer::new(PointerId::Mouse, Self::mouse()),
                button: PointerButton::Primary,
                hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
                count: 1,
            });
            self.app.update();
            self.app.update();
            if self.has::<Held>(die) {
                let mut at = self.app.world_mut().get_mut::<Transform>(die).unwrap();
                at.translation = to;
            }
            self.app.update();
        }

        fn release(&mut self) {
            let up = PointerAction::Release(PointerButton::Primary);
            let up = PointerInput::new(PointerId::Mouse, Self::mouse(), up);
            self.app.world_mut().write_message(up);
            self.app.update();
        }
    }

    #[test]
    fn a_die_put_down_on_a_unit_gives_it_what_it_shows() {
        let mut asked = Asked::new();
        let [first, blank, second] = asked.dice;
        assert_eq!(asked.offered(), [true, false, true]);
        assert!(asked.has::<Graspable>(first) && !asked.has::<Graspable>(blank));
        // One that shows nothing stays where it is.
        asked.drag(blank, Vec3::ZERO);
        assert!(!asked.has::<Held>(blank));
        asked.release();
        assert!(asked.made().is_empty());

        // Carried to the hen, which has a line round it, and let go of there: it is hers.
        asked.drag(second, Vec3::new(0.036, 0.05, 0.004));
        assert!(asked.has::<Held>(second));
        assert!(asked.has::<Falls>(asked.hen) && asked.has::<Marked>(asked.hen));
        assert!(!asked.has::<Falls>(asked.ox));
        asked.release();
        assert_eq!(asked.made(), ["give:hen"]);
        // That die is gone, and the other one lies there.
        for _ in 0..30 {
            asked.app.update();
        }
        assert!(asked.has::<Spent>(second) && !asked.has::<Spent>(first));
        assert!(!asked.has::<Held>(second) && !asked.has::<Falls>(asked.hen));
        assert!(asked.at(second).scale.x < 0.01, "{:?}", asked.at(second));
        assert_eq!(asked.at(first).scale, Vec3::ONE);

        // Taken back, both are to be given out again, where they fell and as large as ever.
        {
            let mut watch = asked.app.world_mut().resource_mut::<WatchStatus>();
            assert!(watch.turn.as_mut().unwrap().back());
        }
        for _ in 0..30 {
            asked.app.update();
        }
        assert_eq!(asked.offered(), [true, false, true]);
        assert_eq!(asked.at(second).scale, Vec3::ONE);
        assert!(
            asked
                .at(second)
                .translation
                .distance(Vec3::new(0.04, 0.03, 0.1))
                < 1e-3
        );
    }

    #[test]
    fn a_die_let_go_of_anywhere_else_goes_back_to_where_it_fell() {
        let mut asked = Asked::new();
        let die = asked.dice[0];
        asked.drag(die, Vec3::new(-0.05, 0.05, 0.05));
        assert!(asked.has::<Held>(die));
        assert!(!asked.has::<Falls>(asked.ox) && !asked.has::<Falls>(asked.hen));
        asked.release();
        assert!(asked.made().is_empty() && !asked.has::<Spent>(die));
        // Not there at once, but soon.
        assert!(
            asked
                .at(die)
                .translation
                .distance(Vec3::new(0.0, 0.03, 0.1))
                > 0.01
        );
        for _ in 0..30 {
            asked.app.update();
        }
        assert!(
            asked
                .at(die)
                .translation
                .distance(Vec3::new(0.0, 0.03, 0.1))
                < 1e-3
        );
        assert_eq!(asked.offered(), [true, false, true]);
    }

    #[test]
    fn a_die_a_hand_has_picked_up_is_put_down_where_it_opens() {
        let mut asked = Asked::new();
        let die = asked.dice[0];
        let pointer = PointerId::Custom(bevy::asset::uuid::Uuid::from_u128(7));
        let hold = |asked: &mut Asked, on: Option<Entity>| {
            let world = asked.app.world_mut();
            let press = DiePress::grasped(pointer, die, world.resource::<WatchStatus>());
            world.resource_mut::<Drag>().2 = Some(press);
            asked.app.update();
            if let Some(unit) = on {
                asked.app.world_mut().entity_mut(unit).insert(Falls);
            }
            // As the mouse does nothing to one in a hand.
            asked.release();
            assert!(asked.app.world().resource::<Drag>().2.is_some());
            assert!(!asked.has::<Held>(die));
            if let Some(unit) = on {
                asked.app.world_mut().entity_mut(unit).insert(Falls);
            }
            asked.app.world_mut().write_message(Opened(pointer));
            asked.app.update();
            assert!(asked.app.world().resource::<Drag>().2.is_none());
        };
        hold(&mut asked, None);
        assert!(asked.made().is_empty());
        let ox = asked.ox;
        hold(&mut asked, Some(ox));
        assert_eq!(asked.made(), ["give:ox"]);
        // It is told, for whoever goes by what a hand has put down.
        let told = asked.app.world().resource::<Messages<LetGoOf>>();
        let told: Vec<_> = told.iter_current_update_messages().collect();
        let to = Some("hill".to_string());
        assert_eq!(told, [&LetGoOf { pointer, to }]);
    }
}
