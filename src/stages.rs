//! What one selection brings about may be several things that are to be seen one after another: a
//! piece of the board's own rolls a die, goes where it says, and takes what stands there off. The
//! position the server sends is the one after all of them, and its view may say what the board
//! was like on the way (`ext.view.stages`, a list of [`Stage`]s): what of the position was
//! otherwise then. The table shows each in turn (`Table::stage`), then the position itself.
//!
//! - **A stage is told as a selection is** (`Table::tick`): the pieces it moved are carried, the
//!   badges it took go, the camera goes to the positions it is about (`follow.rs`), its dice are
//!   thrown on them (`battle.rs`), in one row with those just thrown there for others, each in the
//!   color of whose it is, and its lines of the log are on the banner of the phase they are under,
//!   added to those already there (`banners.rs`).
//! - **Nothing is asked meanwhile**: it is nobody's turn while a stage is shown, and what would
//!   open over the table waits (`moment.rs`).
//! - **The next selection waits** until the position itself is shown (`net::release_moves`). The
//!   player's own, a click where turns are not confirmed, or a table read again shows it at once.
//! - **How long one is shown** is [`Stage::secs`] at the player's *Move pace*. Before the log
//!   opens another part (a line between dashes, `nouns::is_heading`), and before the position
//!   itself, what the banners say is read too, and, where the player confirms each turn, confirmed.
//!
//! [`Stage`] and [`read`] have no Bevy in them. Nothing here names a game.

use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::banners::nouns;
use crate::moment::Moment;
use crate::net::api::{GameState, PieceOnBoard, Played, Position};
use crate::net::{MovePace, Paced, Released, WatchStatus};
use crate::pace::Pace;
use crate::table::{Table, Tick};

pub struct StagesPlugin;

impl Plugin for StagesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Show>()
            .add_systems(Update, run.after(Released).before(crate::battle::Followed));
    }
}

/// How long a stage is shown before the next, in seconds at *Normal*: where nothing is thrown,
/// for the camera to come and what moved to be seen; and once its dice lie still, to read them.
pub const SHOWN: f64 = 2.2;
pub const READ: f64 = 1.4;
/// And where the next throws more beside them, which they stay to be read with.
pub const READ_ON: f64 = 0.7;
/// The most stages one selection has: more, and it is shown whole.
const MOST: usize = 40;

/// A moment on the way from the position before a selection to the one after it, as the view
/// says it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Stage {
    /// How many of the selection's lines of the log have been told by its end.
    pub lines: usize,
    /// The positions it is about.
    pub at: Vec<String>,
    /// The dice thrown in it, and the color of whose they are.
    pub dice: Vec<u8>,
    pub color: String,
    /// Whether they did what they were thrown for, where they were thrown for something: said over them
    /// once they lie still (`verdict.rs`).
    pub passes: Option<bool>,
    /// The game's action a piece would have come by, had a seat called it: one that awakens by itself awakens as
    /// it does for a seat (`board.rs`).
    pub action: String,
    /// The piece moved in it, from a position (none where it comes onto the board) to another.
    pub piece: String,
    pub from: String,
    pub to: String,
    /// What stood on the positions where something else stands in the end.
    pub cells: BTreeMap<String, Vec<PieceOnBoard>>,
    /// What the view said otherwise: a key's value then, or of a key with something for each
    /// position, those that were otherwise.
    pub view: Map<String, Value>,
}

/// The stages of the selection a position came of; none where it says none, or what cannot be
/// read as such.
pub fn read(position: &Position) -> Vec<Stage> {
    let said = &position.ext["view"]["stages"];
    let stages: Vec<Stage> = match said {
        Value::Array(list) if list.len() <= MOST => {
            serde_json::from_value(said.clone()).unwrap_or_default()
        }
        _ => Vec::new(),
    };
    stages
}

impl Stage {
    /// What the game was like in it, `end` being the state all of it led to: nobody's turn, and
    /// not over yet.
    pub fn state(&self, end: &GameState) -> GameState {
        let mut state = GameState {
            impulse_seat: None,
            winner_seat: None,
            status: "active".into(),
            ..end.clone()
        };
        let position = &mut state.state;
        position.cells.extend(self.cells.clone());
        if let Some(view) = position.ext["view"].as_object_mut() {
            for (key, was) in &self.view {
                match (view.get_mut(key), was) {
                    (Some(Value::Object(now)), Value::Object(was)) => {
                        now.extend(was.clone());
                    }
                    _ => {
                        view.insert(key.clone(), was.clone());
                    }
                }
            }
        }
        if let Some(last) = position.ext["log"]
            .as_array_mut()
            .and_then(|l| l.last_mut())
        {
            for key in ["lines", "brief"] {
                if let Some(lines) = last[key].as_array_mut() {
                    lines.truncate(self.lines);
                }
            }
        }
        state
    }

    /// What it did, as a selection's event would say: a piece carried across the board, by
    /// nobody.
    pub fn played(&self) -> Played {
        Played {
            action: self.action.clone(),
            piece: self.piece.clone(),
            color: self.color.clone(),
            from: self.from.clone(),
            to: self.to.clone(),
            ..Default::default()
        }
    }

    /// How long it is shown, in seconds at *Normal*, where its dice are read for so long.
    fn secs(&self, read: f64) -> f64 {
        match self.dice.len() {
            0 => SHOWN,
            n => {
                let told = self.passes.map_or(0.0, |_| crate::verdict::READ);
                crate::battle::thrown_for(n) + read + told
            }
        }
    }
}

/// The stages the table is showing: where it goes, and how far it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Staged {
    pub(crate) end: Box<GameState>,
    pub(crate) stages: Vec<Stage>,
    pub(crate) at: usize,
}

impl Staged {
    /// The stages of the selection that led to `end`, where it has any.
    pub fn of(end: &GameState) -> Option<Staged> {
        let stages = read(&end.state);
        (!stages.is_empty()).then(|| Staged {
            end: Box::new(end.clone()),
            stages,
            at: 0,
        })
    }

    /// The one shown.
    pub fn stage(&self) -> &Stage {
        &self.stages[self.at]
    }

    /// What the game was like in the stage before the one shown, where there is one.
    pub fn before(&self) -> Option<GameState> {
        let before = self.at.checked_sub(1)?;
        Some(self.stages[before].state(&self.end))
    }

    /// What the game is like after the one shown.
    pub fn next(&self) -> GameState {
        match self.stages.get(self.at + 1) {
            Some(next) => next.state(&self.end),
            None => (*self.end).clone(),
        }
    }

    /// Whether what comes after the one shown goes on under the same heading of the log: not the
    /// last, nor one whose first line is another heading.
    pub fn goes_on(&self) -> bool {
        self.goes_on_from(self.at)
    }

    fn goes_on_from(&self, at: usize) -> bool {
        let lines = self.end.state.ext["log"]
            .as_array()
            .and_then(|log| log.last()?["lines"].as_array());
        let opens = |line: &Value| line.as_str().is_some_and(nouns::is_heading);
        let next = lines.and_then(|l| l.get(self.stages[at].lines));
        at + 1 < self.stages.len() && !next.is_some_and(opens)
    }

    /// How long the one shown is, in seconds at *Normal*: less where the next throws more dice
    /// beside its own.
    pub fn secs(&self) -> f64 {
        let row = self.row();
        let more = row.iter().any(|(i, _)| *i == self.at + 1);
        self.stage().secs(if more { READ_ON } else { READ })
    }

    /// Whether dice are thrown where the one shown is, in it or in one beside it that is about
    /// the same positions: they are to be seen there, as much as what stands there.
    pub fn throws(&self) -> bool {
        let here = &self.stage().at;
        let near = |s: &&Stage| s.at == *here;
        let after = self.stages[self.at..].iter().take_while(near);
        let before = self.stages[..self.at].iter().rev().take_while(near);
        after.chain(before).any(|s| !s.dice.is_empty())
    }

    /// The dice on the table: those thrown last under the heading the one shown is under, and
    /// which stage threw them.
    pub fn dice(&self) -> Option<(usize, &Stage)> {
        for i in (0..=self.at).rev() {
            if !self.stages[i].dice.is_empty() {
                return Some((i, &self.stages[i]));
            }
            if i > 0 && !self.goes_on_from(i - 1) {
                break;
            }
        }
        None
    }

    /// The stages whose dice lie in one row with those ([`dice`](Self::dice)), in the order they are
    /// thrown: the ones beside it, under the same heading, that throw some for the same positions,
    /// as where each player rolls one. Those still to come are among them, for they have their
    /// places kept.
    pub fn row(&self) -> Vec<(usize, &Stage)> {
        let Some((last, thrown)) = self.dice() else {
            return Vec::new();
        };
        let beside = |i: usize| !self.stages[i].dice.is_empty() && self.stages[i].at == thrown.at;
        let first = (0..last)
            .rev()
            .take_while(|&i| beside(i) && self.goes_on_from(i))
            .last()
            .unwrap_or(last);
        let end = (last..self.stages.len() - 1)
            .take_while(|&i| self.goes_on_from(i) && beside(i + 1))
            .last()
            .map_or(last, |i| i + 1);
        (first..=end).map(|i| (i, &self.stages[i])).collect()
    }
}

/// How far the show of a selection's stages is: the stage shown, when it was first, and when the
/// dice on the table were thrown, by the stages that threw them.
#[derive(Resource, Debug, Default)]
pub struct Show {
    shown: Option<(u64, Tick)>,
    since: f64,
    thrown: BTreeMap<usize, f64>,
}

impl Show {
    /// The dice of one stage thrown then, for a test of what is done with them.
    #[cfg(test)]
    pub fn throwing(stage: usize, at: f64) -> Show {
        Show {
            thrown: [(stage, at)].into(),
            ..default()
        }
    }

    /// When the dice of this stage were thrown, where they are on the table and it was seen.
    pub fn thrown(&self, stage: usize) -> Option<f64> {
        self.thrown.get(&stage).copied()
    }
}

/// Whether the dice the stage shown throws are still falling: what they say is not told yet.
pub fn falls(table: &Table, show: &Show, now: f64) -> bool {
    let Some(stage) = table.stage().filter(|s| !s.dice.is_empty()) else {
        return false;
    };
    let shown = show.shown.map(|(_, tick)| tick);
    shown != table.tick() || now < show.since + crate::battle::thrown_for(stage.dice.len())
}

/// Shows the table's stages one after another, each for its time.
#[allow(clippy::too_many_arguments)]
fn run(
    time: Res<Time>,
    mut watch: ResMut<WatchStatus>,
    mut show: ResMut<Show>,
    mut paced: Option<ResMut<Paced>>,
    pace: Option<Res<MovePace>>,
    moment: Option<Res<Moment>>,
    mut strikes: Option<ResMut<crate::strike::Strikes>>,
    scenes: Query<(&crate::sea::Rising, Option<&crate::breach::Struck>)>,
) {
    let now = time.elapsed_secs_f64();
    let id = watch.id();
    let staged = watch.table.as_ref().filter(|t| t.again.is_none());
    let Some((table, staged)) = staged.and_then(|t| Some((t, t.staged()?))) else {
        if show.shown.is_some() {
            *show = Show::default();
        }
        return;
    };
    let Some(tick) = table.tick() else { return };
    if show.shown != Some((id, tick)) {
        let of = |tick: Tick| Tick { stage: 0, ..tick };
        if show.shown.map(|(of_id, was)| (of_id, of(was))) != Some((id, of(tick))) {
            show.thrown.clear();
        }
        show.shown = Some((id, tick));
        show.since = now;
        let row = staged.row();
        show.thrown.retain(|i, _| row.iter().any(|(of, _)| of == i));
        if let Some((last, _)) = staged.dice() {
            show.thrown.entry(last).or_insert(now);
        }
    }
    let hurried = paced.as_ref().is_some_and(|p| p.hurried());
    let pace = match pace.map_or(Pace::Normal, |p| p.0) {
        Pace::Off => 1.0,
        other => f64::from(other.dwell()),
    };
    let secs = if hurried { 0.0 } else { staged.secs() * pace };
    // A battle, or a piece awakening, is seen to its end first; but one that breaks up through the
    // ground destroys what is there as it does, in the middle of its scene (`breach.rs`), and so does what an
    // area is scourged with (`scourge.rs`).
    let struck = scenes.iter().filter_map(|(r, struck)| Some((r, struck?)));
    let bursts = crate::breach::goes_on(struck, tick).or_else(|| {
        let scenes = scenes.iter().map(|(rising, _)| rising);
        crate::scourge::goes_on(scenes, table.state.move_seq, tick)
    });
    match bursts {
        Some(bursts) if !bursts => return,
        Some(_) => {}
        None if now < show.since + secs || moment.is_some_and(|m| m.plays) => return,
        None => {}
    }
    if bursts.is_none()
        && !staged.goes_on()
        && let Some(paced) = &paced
        && (!paced.confirmed() || paced.held() && !hurried)
    {
        return;
    }
    // An area that burns away in the next is struck from above first, with this one still shown
    // (`strike.rs`).
    if !hurried
        && let Some(strikes) = &mut strikes
        && strikes.holds((id, tick), &table.state.state, || staged.next(), now)
    {
        return;
    }
    if let Some(table) = watch.table.as_mut() {
        table.next_stage();
        let over = table.staged().is_none();
        if let Some(paced) = &mut paced {
            paced.staged(over);
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A made-up end: a rider of nobody's has gone from the mill to the ford, and burnt the
    /// bridge there.
    fn end() -> GameState {
        serde_json::from_value(json!({
            "status": "active", "move_seq": 9, "impulse_seat": 2,
            "state": {
                "cells": {"mill": [], "ford": [{"piece": "rider", "color": "grey"}],
                    "hill": [{"piece": "cart", "color": "red"}]},
                "ext": {
                    "log": [
                        {"ply": 8, "lines": ["Red rests."]},
                        {"ply": 9, "brief": ["a", "b", "c", "d", "e", "f"], "lines": [
                            "Red waits.", "— The Rider —", "The rider rolls 4.",
                            "It rides to the ford.", "The bridge burns.", "— Round 3 —"]},
                    ],
                    "view": {"phase": "day", "round": 3, "turn": {"seat": 2, "n": 5},
                        "badges": {"hill": ["flag"]},
                        "stages": [
                            {"lines": 1, "cells": {"mill": [{"piece": "rider", "color": "grey"}],
                                "ford": []},
                             "view": {"phase": "night", "round": 2, "turn": null,
                                "badges": {"ford": ["bridge"]}}},
                            {"lines": 3, "at": ["mill"], "dice": [4], "color": "grey",
                             "cells": {"mill": [{"piece": "rider", "color": "grey"}], "ford": []},
                             "view": {"phase": "night", "round": 2, "turn": null,
                                "badges": {"ford": ["bridge"]}}},
                            {"lines": 4, "at": ["ford"], "piece": "rider", "color": "grey",
                             "from": "mill", "to": "ford",
                             "view": {"phase": "night", "round": 2, "turn": null,
                                "badges": {"ford": ["bridge"]}}},
                            {"lines": 5, "at": ["ford"],
                             "view": {"phase": "night", "round": 2, "turn": null}},
                        ]},
                },
            },
        }))
        .unwrap()
    }

    #[test]
    fn a_stage_says_the_action_a_piece_would_have_come_by() {
        let stage: Stage = serde_json::from_value(json!({
            "lines": 2, "at": ["mill"], "action": "wake", "piece": "rider", "color": "grey",
            "to": "mill",
        }))
        .unwrap();
        let played = stage.played();
        assert_eq!(
            (played.action.as_str(), played.piece.as_str()),
            ("wake", "rider")
        );
        assert_eq!((played.from.as_str(), played.to.as_str()), ("", "mill"));
        assert_eq!(played.seat, None);
        // Most say none.
        assert!(Stage::default().played().action.is_empty());
    }

    #[test]
    fn a_stage_is_the_end_but_for_what_it_says_was_otherwise() {
        let end = end();
        let stages = read(&end.state);
        assert_eq!(stages.len(), 4);
        let first = stages[0].state(&end);
        let stands = |state: &GameState, at: &str| state.state.cells[at].len();
        assert_eq!(
            (
                stands(&first, "mill"),
                stands(&first, "ford"),
                stands(&first, "hill")
            ),
            (1, 0, 1)
        );
        let view = &first.state.ext["view"];
        assert_eq!(
            (&view["phase"], &view["round"], &view["turn"]),
            (&json!("night"), &json!(2), &json!(null))
        );
        assert_eq!(
            view["badges"],
            json!({"hill": ["flag"], "ford": ["bridge"]})
        );
        assert_eq!((first.impulse_seat, first.move_seq), (None, 9));
        // No more of the log than has happened, and none of what was before taken off.
        assert_eq!(first.state.ext["log"][0]["lines"], json!(["Red rests."]));
        assert_eq!(first.state.ext["log"][1]["lines"], json!(["Red waits."]));
        assert_eq!(first.state.ext["log"][1]["brief"], json!(["a"]));
        let last = stages[3].state(&end);
        assert_eq!((stands(&last, "mill"), stands(&last, "ford")), (0, 1));
        assert_eq!(last.state.ext["view"]["badges"], json!({"hill": ["flag"]}));
        assert_eq!(stages[2].played().to, "ford");
    }

    #[test]
    fn a_stage_goes_on_until_the_log_opens_another_part_and_its_dice_lie_until_then() {
        let mut staged = Staged::of(&end()).unwrap();
        let mut seen = Vec::new();
        for at in 0..staged.stages.len() {
            staged.at = at;
            seen.push((staged.goes_on(), staged.dice().map(|(i, _)| i)));
        }
        assert_eq!(
            seen,
            [
                (false, None),
                (true, Some(1)),
                (true, Some(1)),
                (false, Some(1))
            ]
        );
    }

    /// Where each player rolls one for the same places, one after another: they lie together, with
    /// room for those still to come, until the log opens another part.
    #[test]
    fn dice_thrown_one_after_another_for_the_same_places_lie_in_one_row() {
        let stage = |lines: usize, at: &str, dice: &[u8]| json!({"lines": lines, "at": [at], "dice": dice, "color": "red"});
        let end: GameState = serde_json::from_value(json!({
            "status": "active", "move_seq": 9,
            "state": {"cells": {}, "ext": {
                "log": [{"lines": ["— Dusk —", "a", "b", "c", "The mill falls.", "— Dawn —", "d"]}],
                "view": {"stages": [
                    stage(1, "hill", &[]), stage(2, "hill", &[3]), stage(3, "hill", &[5]), stage(4, "hill", &[1]),
                    stage(5, "mill", &[]), stage(7, "hill", &[6]),
                ]},
            }},
        }))
        .unwrap();
        let mut staged = Staged::of(&end).unwrap();
        let mut seen = Vec::new();
        for at in 0..staged.stages.len() {
            staged.at = at;
            let row: Vec<usize> = staged.row().iter().map(|(i, _)| *i).collect();
            seen.push((row, staged.dice().map(|(i, _)| i)));
        }
        let all = vec![1, 2, 3];
        assert_eq!(
            seen,
            [
                (vec![], None),
                (all.clone(), Some(1)),
                (all.clone(), Some(2)),
                (all.clone(), Some(3)),
                (all, Some(3)),
                (vec![5], Some(5)),
            ]
        );
        // The last of them is read as long as one alone; those before it not.
        let secs = |at: usize| {
            Staged {
                at,
                ..staged.clone()
            }
            .secs()
        };
        assert_eq!(secs(1), secs(2));
        assert!((secs(3) - secs(2) - (READ - READ_ON)).abs() < 1e-9);
        assert_eq!(secs(3), secs(5));
    }

    #[test]
    fn dice_are_to_be_seen_from_the_stage_before_them_to_the_one_after() {
        let mut staged = Staged::of(&end()).unwrap();
        // The night begins at the mill, where the rider then rolls.
        staged.stages[0].at = vec!["mill".into()];
        let seen: Vec<bool> = (0..4)
            .map(|at| {
                staged.at = at;
                staged.throws()
            })
            .collect();
        assert_eq!(seen, [true, true, false, false]);
    }

    #[test]
    fn a_view_with_no_stages_or_none_to_be_read_has_none() {
        let mut end = end();
        for said in [json!(null), json!([]), json!("x"), json!([{"lines": "x"}])] {
            end.state.ext["view"]["stages"] = said;
            assert_eq!(Staged::of(&end), None);
        }
        assert_eq!(read(&Position::default()), vec![]);
    }
}
