//! What a piece in a test room can be seen doing, and how the table is told of it. Everything a
//! piece does is shown because a table is told that something happened (a move's `Played`, a stage of
//! a selection, a mark of the view's), so a scene is a few positions to show one after another
//! ([`Beat`]) that say it happened, and last the position as it is. What there is to see is the
//! game's look's to say. No Bevy systems in it, and no game named.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::appearance::Appearance;
use crate::net::api::{PieceOnBoard, Played, Position};

/// Something a piece can be seen doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scene {
    /// One of its model's own movements, by the look's name for it.
    Clip(String),
    /// Put on the board by this action, which its look has it rise by.
    Rises(String),
    /// Breaks up through the ground, and destroys this badge of the position it is at.
    Destroys(String),
    /// Breaks up through the ground, and swallows a piece there.
    Swallows,
    /// Breaks up through the ground where nothing is in its way.
    Surfaces,
    /// Springs up out of the ground.
    Springs,
    /// Goes under by this action, and by this one the others of its color with it.
    Sinks(String, Option<String>),
    /// Comes up by this action, and maybe the others of its color with it.
    Surges(String, bool),
    /// Set down as a piece put on the board is, and taken off it.
    Arrives,
    Leaves,
    /// Stars round its head: another's power sent it there.
    Dazed,
    /// The rite its seat performs, from every position its color stands at that a badge is on.
    Rite,
    /// Its seat scourges the area it stands in.
    Scourge,
    /// A die thrown for something where it stands, which does it or does not.
    Dice(bool),
}

/// The piece a scene is of, and where it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actor {
    pub piece: PieceOnBoard,
    pub at: String,
}

/// One of the things a scene shows, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Beat {
    /// The position is laid as it is.
    Lay(Box<Position>),
    /// The table is told that this was done, and led to this position.
    Tell(Box<Position>, Box<Played>),
    /// The table is told of one move of these selections, each with the position it led to.
    Go(Vec<(Position, Played)>),
    /// The piece itself moves.
    Clip(Actor, String),
    /// A fight's moves are told, as the server sent them.
    Fight(Vec<Value>),
}

/// The moments of a look's `clips` that are no scene of their own: it stands, and what another
/// scene here plays.
const PLAYED_BY_SCENES: &[&str] = &[
    "stands", "arrives", "taken", "rises", "dives", "breaches", "surfaces", "springs", "sinks",
    "surges",
];

/// What a piece of kind `piece` at a position with these `badges` and pieces (`here`, it among them) can be
/// seen doing, with what each is called; `named` is what a badge is called.
pub fn of(
    look: Option<&Appearance>,
    piece: &str,
    badges: &[String],
    here: &[PieceOnBoard],
    named: impl Fn(&str) -> String,
) -> Vec<(String, Scene)> {
    let mut out = vec![
        ("Is set down".to_string(), Scene::Arrives),
        ("Is taken off".to_string(), Scene::Leaves),
    ];
    let Some(look) = look else {
        return out;
    };
    if let Some(kind) = look.pieces.get(piece) {
        for action in &kind.rises {
            out.push((words(action), Scene::Rises(action.clone())));
        }
        if kind.breach.is_some() {
            out.push(("Breaks up".into(), Scene::Surfaces));
            for badge in badges.iter().filter(|b| look.badges.contains_key(*b)) {
                let label = format!("Breaks up: {} destroyed", named(badge));
                out.push((label, Scene::Destroys(badge.clone())));
            }
            if here.len() > 1 {
                out.push(("Breaks up: a piece swallowed".into(), Scene::Swallows));
            }
        }
        if kind.spring.is_some() {
            out.push(("Springs up".into(), Scene::Springs));
        }
        if let Some(depths) = &kind.depths {
            let own = here.iter().filter(|p| p.piece == piece);
            let of_its = |p: &PieceOnBoard| own.clone().any(|own| own.color == p.color);
            let others = here.iter().filter(|p| of_its(p)).count() > 1;
            if let Some(by) = depths.sinks.first() {
                out.push(("Goes under".into(), Scene::Sinks(by.clone(), None)));
                if let Some(with) = depths.with.first().filter(|_| others) {
                    let all = Scene::Sinks(by.clone(), Some(with.clone()));
                    out.push(("Goes under with the others".into(), all));
                }
            }
            if let Some(by) = depths.surges.first() {
                out.push(("Comes up".into(), Scene::Surges(by.clone(), false)));
                if others {
                    let all = Scene::Surges(by.clone(), true);
                    out.push(("Comes up with the others".into(), all));
                }
            }
        }
        for moment in kind.clips.keys() {
            if !PLAYED_BY_SCENES.contains(&moment.as_str()) {
                out.push((words(moment), Scene::Clip(moment.clone())));
            }
        }
    }
    if look.dazed.is_some() {
        out.push(("Dazed".into(), Scene::Dazed));
    }
    if look.rite.is_some() {
        out.push(("Its seat's rite".into(), Scene::Rite));
    }
    if look.scourge.is_some() {
        out.push(("Its area scourged".into(), Scene::Scourge));
    }
    if look.battle.is_some() {
        out.push(("A die that does it".into(), Scene::Dice(true)));
        out.push(("A die that does not".into(), Scene::Dice(false)));
    }
    out
}

/// An id as words: `rise-again` is "Rise again".
fn words(id: &str) -> String {
    let words = id.replace(['-', '_'], " ");
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// The position without one of this piece where it stands.
pub fn without(position: &Position, actor: &Actor) -> Position {
    let mut out = position.clone();
    if let Some(stack) = out.cells.get_mut(&actor.at) {
        if let Some(i) = stack.iter().rposition(|p| *p == actor.piece) {
            stack.remove(i);
        }
        if stack.is_empty() {
            out.cells.remove(&actor.at);
        }
    }
    out
}

/// Each other piece of its color where it stands, taken away one after another, with what that leaves.
fn its_others(
    position: &Position,
    actor: &Actor,
) -> impl Iterator<Item = (Position, PieceOnBoard)> {
    let there = position.cells.get(&actor.at).into_iter().flatten();
    let others = there.filter(|p| p.color == actor.piece.color).cloned();
    let (others, at) = (others.collect::<Vec<_>>(), actor.at.clone());
    let mut left = position.clone();
    others.into_iter().map(move |piece| {
        let other = Actor {
            piece,
            at: at.clone(),
        };
        left = without(&left, &other);
        (left.clone(), other.piece)
    })
}

/// The position with this at `key` of its view.
fn with_view(position: &Position, key: &str, value: Value) -> Position {
    let mut out = position.clone();
    if !out.ext.is_object() {
        out.ext = json!({});
    }
    if !out.ext["view"].is_object() {
        out.ext["view"] = json!({});
    }
    out.ext["view"][key] = value;
    out
}

/// The badges of a position's view, with what `at` has changed.
fn badges_with(position: &Position, at: &str, change: impl Fn(&mut Vec<String>)) -> Value {
    let mut badges: BTreeMap<String, Vec<String>> = position.badges();
    change(badges.entry(at.to_string()).or_default());
    json!(badges)
}

/// What is shown for `scene` of a piece in `position`, which is what the table is left with.
pub fn play(position: &Position, actor: &Actor, scene: &Scene) -> Vec<Beat> {
    let real = || Beat::Lay(Box::new(position.clone()));
    let tell = |p: Position, played: Played| Beat::Tell(Box::new(p), Box::new(played));
    let placed = |action: &str| Played {
        action: action.to_string(),
        piece: actor.piece.piece.clone(),
        color: actor.piece.color.clone(),
        to: actor.at.clone(),
        ..Default::default()
    };
    let away = without(position, actor);
    let here = |p: &Position| p.cells.get(&actor.at).cloned().unwrap_or_default();
    // The piece comes up where it is: first the position without it, then with it, and at last
    // `end`, which has lost what it destroyed.
    let stages = |before: Value, comes: Value, end: Position| {
        let end = with_view(&end, "stages", json!([before, comes]));
        vec![tell(end, Played::default()), real()]
    };
    let bare = json!({ "at": [actor.at], "cells": { &actor.at: pieces(&here(&away)) } });
    let comes = |cells: &[PieceOnBoard], view: Value| {
        json!({
            "at": [actor.at], "piece": actor.piece.piece, "color": actor.piece.color,
            "to": actor.at, "cells": { &actor.at: pieces(cells) }, "view": view,
        })
    };
    match scene {
        Scene::Clip(moment) => vec![Beat::Clip(actor.clone(), moment.clone())],
        Scene::Arrives => vec![
            Beat::Lay(Box::new(away)),
            tell(position.clone(), placed("")),
        ],
        Scene::Rises(action) => vec![
            Beat::Lay(Box::new(away)),
            tell(position.clone(), placed(action)),
        ],
        Scene::Leaves => vec![tell(away, Played::default()), real()],
        Scene::Sinks(by, with) => {
            let mut going = vec![(away.clone(), placed(by))];
            if let Some(with) = with {
                going.extend(its_others(&away, actor).map(|(left, other)| {
                    let brings = Played {
                        action: with.clone(),
                        piece: other.piece,
                        color: other.color,
                        from: actor.at.clone(),
                        ..Default::default()
                    };
                    (left, brings)
                }));
            }
            vec![Beat::Go(going), real()]
        }
        Scene::Surges(by, others) => {
            let gone = its_others(&away, actor).last().filter(|_| *others);
            let before = gone.map_or(away, |(left, _)| left);
            vec![
                Beat::Lay(Box::new(before)),
                tell(position.clone(), placed(by)),
            ]
        }
        Scene::Surfaces | Scene::Springs => {
            let now = comes(&here(position), json!({}));
            stages(bare, now, position.clone())
        }
        Scene::Destroys(badge) => {
            let lost = badges_with(position, &actor.at, |b| {
                if let Some(i) = b.iter().position(|b| b == badge) {
                    b.remove(i);
                }
            });
            let end = with_view(position, "badges", lost);
            let there = json!({ "badges": { &actor.at: here_badges(position, &actor.at) } });
            let mut before = bare;
            before["view"] = there.clone();
            stages(before, comes(&here(position), there), end)
        }
        Scene::Swallows => {
            // One of the others there is there twice until it is swallowed: the position loses
            // nothing.
            let mut crowd = here(position);
            let other = here(&away).pop().unwrap_or(actor.piece.clone());
            crowd.push(other.clone());
            let mut few = here(&away);
            few.push(other);
            let before = json!({ "at": [actor.at], "cells": { &actor.at: pieces(&few) } });
            stages(before, comes(&crowd, json!({})), position.clone())
        }
        Scene::Dazed => {
            let mark = json!([{
                "piece": actor.piece.piece, "color": actor.piece.color, "at": actor.at,
            }]);
            vec![tell(with_view(position, "dazed", mark), placed("")), real()]
        }
        Scene::Rite => {
            let color = &actor.piece.color;
            let stands = |at: &str| {
                let there = position.cells.get(at).into_iter().flatten();
                there.clone().any(|p| p.color == *color)
            };
            let mut at: Vec<String> = position.badges().into_keys().collect();
            at.retain(|at| stands(at));
            if at.is_empty() {
                at.push(actor.at.clone());
            }
            let rite = json!({ "color": color, "at": at, "signs": 2 });
            vec![
                tell(with_view(position, "rite", rite), Played::default()),
                real(),
            ]
        }
        Scene::Scourge => {
            let color = &actor.piece.color;
            let cast = json!({ "color": color, "at": actor.at, "dice": 5 });
            let thrown = json!([{ "at": [actor.at], "color": color, "dice": [6, 6, 5, 4, 1] }]);
            let cast = with_view(position, "scourge", cast);
            vec![
                tell(with_view(&cast, "stages", thrown), Played::default()),
                real(),
            ]
        }
        Scene::Dice(passes) => {
            let thrown = json!([{
                "at": [actor.at], "color": actor.piece.color, "passes": passes,
                "dice": [if *passes { 6 } else { 1 }],
            }]);
            vec![
                tell(with_view(position, "stages", thrown), Played::default()),
                real(),
            ]
        }
    }
}

fn here_badges(position: &Position, at: &str) -> Vec<String> {
    position.badges().remove(at).unwrap_or_default()
}

fn pieces(stack: &[PieceOnBoard]) -> Value {
    stack
        .iter()
        .map(|p| json!({ "piece": p.piece, "color": p.color }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stages;

    fn position() -> Position {
        serde_json::from_value(json!({
            "cells": { "mill": [
                { "piece": "rider", "color": "red" },
                { "piece": "worm", "color": "grey" },
            ] },
            "ext": { "view": { "badges": { "mill": ["bridge"], "ford": ["bridge"] } } },
        }))
        .unwrap()
    }

    fn worm() -> Actor {
        Actor {
            piece: PieceOnBoard {
                piece: "worm".into(),
                color: "grey".into(),
            },
            at: "mill".into(),
        }
    }

    fn told(beats: &[Beat]) -> &Position {
        beats
            .iter()
            .find_map(|b| match b {
                Beat::Tell(p, _) => Some(&**p),
                _ => None,
            })
            .expect("the table is told of something")
    }

    #[test]
    fn a_scene_is_of_what_the_look_gives_the_piece() {
        let look: Appearance = toml::from_str(
            "games = [\"g\"]\n[dazed]\n[rite]\n[scourge]\n[badges.bridge]\npiece = \"span\"\n\
             [pieces.worm]\nmodel = \"pawn\"\nrises = [\"call-up\"]\n\
             clips = { stands = \"idle\", gnash = \"bite\", sinks = \"idle\" }\n[pieces.worm.breach]\n\
             [pieces.worm.depths]\nsinks = [\"dive\"]\nwith = [\"bring\"]\nsurges = [\"rise\"]\n\
             [pieces.span]\nmodel = \"pawn\"\n",
        )
        .unwrap();
        let labels = |look: Option<&Appearance>, others: &[(&str, &str)]| -> Vec<String> {
            let badges = ["bridge".to_string(), "fog".to_string()];
            let here = [&[("worm", "grey")], others].concat();
            let here: Vec<PieceOnBoard> = (here.into_iter())
                .map(|(piece, color)| PieceOnBoard {
                    piece: piece.into(),
                    color: color.into(),
                })
                .collect();
            of(look, "worm", &badges, &here, |b| format!("a {b}"))
                .into_iter()
                .map(|(label, _)| label)
                .collect()
        };
        let red = &[("rider", "red")];
        assert_eq!(labels(None, red), ["Is set down", "Is taken off"]);
        assert_eq!(
            labels(Some(&look), red),
            [
                "Is set down",
                "Is taken off",
                "Call up",
                "Breaks up",
                "Breaks up: a bridge destroyed",
                "Breaks up: a piece swallowed",
                "Goes under",
                "Comes up",
                "Gnash",
                "Dazed",
                "Its seat's rite",
                "Its area scourged",
            ]
        );
        assert!(!labels(Some(&look), &[]).contains(&"Breaks up: a piece swallowed".to_string()));
        let own = labels(Some(&look), &[("rider", "grey")]);
        for label in ["Goes under with the others", "Comes up with the others"] {
            assert!(own.contains(&label.to_string()), "{label}");
        }
    }

    /// Whatever a scene shows on the way, the table is left with the position as it was.
    #[test]
    fn every_scene_ends_with_the_position_as_it_is() {
        let p = position();
        for scene in [
            Scene::Rises("call".into()),
            Scene::Destroys("bridge".into()),
            Scene::Swallows,
            Scene::Surfaces,
            Scene::Springs,
            Scene::Sinks("dive".into(), Some("bring".into())),
            Scene::Surges("rise".into(), true),
            Scene::Arrives,
            Scene::Leaves,
            Scene::Dazed,
            Scene::Dice(true),
        ] {
            let beats = play(&p, &worm(), &scene);
            let last = match beats.last().unwrap() {
                Beat::Lay(p) | Beat::Tell(p, _) => &**p,
                other => panic!("{scene:?} ends with {other:?}"),
            };
            assert_eq!(*last, p, "{scene:?}");
        }
        let clip = play(&p, &worm(), &Scene::Clip("gnash".into()));
        assert_eq!(clip, [Beat::Clip(worm(), "gnash".into())]);
    }

    /// All in one move, the piece first: as a game takes them off the board.
    #[test]
    fn those_of_its_color_go_under_with_it_one_after_another_and_no_other_does() {
        let mut p = position();
        let grey = |piece: &str| PieceOnBoard {
            piece: piece.into(),
            color: "grey".into(),
        };
        let mill = p.cells.get_mut("mill").unwrap();
        mill.extend([grey("eel"), grey("eel")]);
        let beats = play(
            &p,
            &worm(),
            &Scene::Sinks("dive".into(), Some("bring".into())),
        );
        let Beat::Go(going) = &beats[0] else {
            panic!("{beats:?}");
        };
        let said: Vec<_> = (going.iter())
            .map(|(p, played)| (played.action.as_str(), p.cells["mill"].len()))
            .collect();
        assert_eq!(said, [("dive", 3), ("bring", 2), ("bring", 1)]);
        assert_eq!(going[2].0.cells["mill"][0].piece, "rider");
        // And come up together.
        let beats = play(&p, &worm(), &Scene::Surges("rise".into(), true));
        let Beat::Lay(before) = &beats[0] else {
            panic!("{beats:?}");
        };
        assert_eq!(before.cells["mill"].len(), 1);
    }

    /// The board tells what is destroyed by what is gone in the stage after the piece comes.
    #[test]
    fn what_it_destroys_is_there_until_it_comes_up() {
        let state = |p: &Position| crate::test_room::at_rest(p.clone());
        let beats = play(&position(), &worm(), &Scene::Destroys("bridge".into()));
        let end = told(&beats);
        let stages = stages::read(end);
        assert_eq!(stages.len(), 2);
        let before = stages[0].state(&state(end)).state;
        let comes = stages[1].state(&state(end)).state;
        assert_eq!(before.cells["mill"].len(), 1, "the piece is not there yet");
        assert_eq!(comes.cells["mill"].len(), 2);
        assert_eq!(before.badges()["mill"], ["bridge"]);
        assert_eq!(comes.badges()["mill"], ["bridge"]);
        assert!(!end.badges().contains_key("mill"), "it is gone at last");
        assert_eq!(end.badges()["ford"], ["bridge"], "and no other is");

        let beats = play(&position(), &worm(), &Scene::Swallows);
        let end = told(&beats);
        let stages = crate::stages::read(end);
        let comes = stages[1].state(&state(end)).state;
        assert_eq!(comes.cells["mill"].len(), 3, "the rider twice");
        assert_eq!(end.cells["mill"].len(), 2);
    }

    #[test]
    fn a_die_says_whether_it_did_it_and_stars_whose_head_they_are_round() {
        let beats = play(&position(), &worm(), &Scene::Dice(false));
        assert_eq!(stages::read(told(&beats))[0].passes, Some(false));
        let beats = play(&position(), &worm(), &Scene::Dazed);
        assert_eq!(told(&beats).ext["view"]["dazed"][0]["at"], "mill");
    }
}
