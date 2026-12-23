//! The moves of a game as the server lists them (`GET /games/{code}/moves`) and as its `move`
//! events say them, and what is read from them: the squares a move touched and where its pieces
//! started (the last move's marks), and the moves the other seats played since a player's own
//! last, which *Show again* shows (Bingle's `docs/ui.md`, which this follows boundary for
//! boundary).
//!
//! Plain data with no Bevy in it, so it is tested without a window. The move list's history
//! (#197) reads the same records; `since` is one reading of them, not the only one.
//!
//! A move is one impulse (Bingle's ADR 0114), of which a seat may make several selections: it is
//! one record, with the squares of each. The position after the `i`th record (counting from
//! zero) is `GET …/state?at_ply=i+1`.

use serde_json::Value;

/// The squares one selection touched, as the server says them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Part {
    pub from: String,
    pub to: String,
    /// The positions a jump went through: they stand for `to` when there are some.
    pub path: Vec<String>,
    pub aim: String,
    /// The server's notation.
    pub notation: String,
    /// What was done, and with a piece of which kind and color, where the server says.
    pub action: String,
    pub piece: String,
    pub color: String,
}

impl Part {
    /// What a `move` event or an entry of the list says of a selection.
    fn of(data: &Value) -> Part {
        let text = |key: &str| data[key].as_str().unwrap_or_default().to_string();
        Part {
            from: text("from"),
            to: text("to"),
            path: texts(&data["path"]),
            aim: text("aim"),
            notation: text("notation"),
            action: text("action"),
            piece: text("piece"),
            color: text("color"),
        }
    }

    /// Whether `other` is the same selection, by what is always said of one: an event and the
    /// list need not say as much of the rest.
    fn same(&self, other: &Part) -> bool {
        let key = |p: &Part| {
            (
                p.from.clone(),
                p.to.clone(),
                p.path.clone(),
                p.aim.clone(),
                p.notation.clone(),
            )
        };
        key(self) == key(other)
    }

    /// The squares to mark: where from, the path or else where to, and what was aimed at.
    fn squares(&self, out: &mut Vec<String>) {
        let mut add = |cell: &str| {
            if !cell.is_empty() && !out.iter().any(|c| c == cell) {
                out.push(cell.to_string());
            }
        };
        add(&self.from);
        if self.path.is_empty() {
            add(&self.to);
        } else {
            self.path.iter().for_each(|c| add(c));
        }
        add(&self.aim);
    }
}

/// The strings of a JSON array, and none for anything else.
pub fn texts(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// One move: one impulse of one seat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MoveRecord {
    /// The number of the move, from one: the position after it is `at_ply = ply`.
    pub ply: u64,
    pub seat: Option<u32>,
    /// The server made it for the seat: a reaction declined, or Auto-Play.
    pub auto: bool,
    pub auto_play: bool,
    /// It answered a reaction of its seat (API 1.46), which the server works out.
    pub reaction: bool,
    /// Each selection's squares, in order.
    pub parts: Vec<Part>,
}

impl MoveRecord {
    /// An entry of `GET …/moves`: with `selections` when the move had several, each its own;
    /// else its own squares are its one selection's.
    pub fn from_entry(entry: &Value) -> MoveRecord {
        let flag = |v: &Value, key: &str| v[key].as_bool().unwrap_or(false);
        let selections = entry["selections"].as_array().filter(|s| !s.is_empty());
        let parts: Vec<Part> = match selections {
            Some(list) => list.iter().map(Part::of).collect(),
            None => vec![Part::of(entry)],
        };
        let any = |key: &str| {
            flag(entry, key) || selections.is_some_and(|s| s.iter().any(|x| flag(x, key)))
        };
        MoveRecord {
            ply: entry["ply"].as_u64().or(entry["seq"].as_u64()).unwrap_or(0),
            seat: entry["seat"].as_u64().and_then(|s| u32::try_from(s).ok()),
            auto: any("auto"),
            auto_play: any("auto_play"),
            reaction: any("reaction"),
            parts,
        }
    }

    /// The list `GET …/moves` answers, in the order played.
    pub fn list(entries: &Value) -> Vec<MoveRecord> {
        entries
            .as_array()
            .map(|a| a.iter().map(MoveRecord::from_entry).collect())
            .unwrap_or_default()
    }

    /// The squares the move touched, each once, in the order they are named.
    pub fn squares(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.parts.iter().for_each(|p| p.squares(&mut out));
        out
    }

    /// Where its pieces started: each selection's `from`, but for a square a piece only passed
    /// through (a step that lands where the next starts).
    pub fn origins(&self) -> Vec<String> {
        let landed: Vec<&String> = self
            .parts
            .iter()
            .flat_map(|p| {
                if p.path.is_empty() {
                    std::slice::from_ref(&p.to)
                } else {
                    p.path.as_slice()
                }
            })
            .collect();
        let mut out: Vec<String> = Vec::new();
        for p in &self.parts {
            if !p.from.is_empty() && !landed.contains(&&p.from) && !out.contains(&p.from) {
                out.push(p.from.clone());
            }
        }
        out
    }

    /// What the move was, in the server's notation; its squares where the server gives none.
    pub fn words(&self) -> String {
        let words: Vec<String> = self
            .parts
            .iter()
            .map(|p| match p.notation.as_str() {
                "" if p.from.is_empty() => p.to.clone(),
                "" => format!("{}-{}", p.from, p.to),
                notation => notation.to_string(),
            })
            .filter(|w| !w.is_empty())
            .collect();
        words.join("; ")
    }

    /// The viewer's own turn: a move they chose, which answered no reaction. A move made for
    /// them (`auto`, `auto_play`) is not one, and neither is the answer to a reaction.
    pub fn is_full_turn_of(&self, mine: &[u32]) -> bool {
        self.seat.is_some_and(|s| mine.contains(&s))
            && !self.auto
            && !self.auto_play
            && !self.reaction
    }
}

/// A selection that arrived as an event: part of the move `ply`, played by `seat`, with what the
/// server says of it. It joins the last record when that is the same move, else it begins the
/// next. False when it leaves a gap, a move the list does not hold: the list is then to be read
/// again.
pub fn push_selection(moves: &mut Vec<MoveRecord>, record: MoveRecord) -> bool {
    let Some(part) = record.parts.first().cloned() else {
        return true;
    };
    match moves.last_mut() {
        // Already held (the list was read after the event was sent): nothing is added twice.
        Some(last) if last.ply == record.ply => {
            if !last.parts.iter().any(|p| p.same(&part)) {
                last.parts.push(part);
            }
            last.auto |= record.auto;
            last.auto_play |= record.auto_play;
            last.reaction |= record.reaction;
            true
        }
        Some(last) if record.ply != last.ply + 1 => false,
        None if record.ply > 1 => false,
        _ => {
            moves.push(record);
            true
        }
    }
}

/// What the selections after the `after`th up to the `to`th did, in the game's own words, as
/// the position after them keeps it (Bingle's `docs/api.md`): its event log (`ext.log`, whose
/// entries count the selections as the socket does), or where it keeps none, what its last
/// selection narrated (`ext.events`). With no `after`, the `to`th alone. None for a game that
/// does not narrate.
pub fn told(ext: &Value, after: Option<u64>, to: u64) -> Vec<String> {
    let from = after.filter(|a| *a < to).map_or(to, |a| a + 1);
    match ext["log"].as_array() {
        Some(log) => log
            .iter()
            .filter(|e| e["ply"].as_u64().is_some_and(|p| (from..=to).contains(&p)))
            .flat_map(|e| texts(&e["lines"]))
            .filter(|l| !l.trim().is_empty())
            .collect(),
        None => texts(&ext["events"])
            .into_iter()
            .filter(|l| !l.trim().is_empty())
            .collect(),
    }
}

/// What the `step`th selection did, as [`told`] says, each line as short as the game has it: an
/// entry of its log may have a short form of each of its lines (`brief`, one for each, empty where
/// it is not worth telling in passing). `after` leaves that many of its lines out, told
/// already.
pub fn brief(ext: &Value, step: u64, after: usize) -> Vec<String> {
    let Some(log) = ext["log"].as_array() else {
        return told(ext, None, step);
    };
    let entries = log.iter().filter(|e| e["ply"].as_u64() == Some(step));
    let said = |v: &Value| {
        let words = v.as_str().unwrap_or_default().trim();
        (!words.is_empty()).then(|| words.to_string())
    };
    entries
        .flat_map(|e| {
            let lines = e["lines"].as_array().map_or(&[][..], Vec::as_slice);
            let short = |n: usize| e["brief"].get(n).filter(|b| b.is_string());
            (lines.iter().enumerate().skip(after))
                .filter_map(move |(n, line)| said(short(n).unwrap_or(line)))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// What the other seats did since `viewer`'s last selection, in the game's own words, oldest
/// first, as the position's event log keeps it (`ext.log`, which a game that keeps one trims to
/// what every seat has still to read): each seat with its lines, the lines of one seat's
/// selections in a row together. With none of the viewer's in the log, all of it. None for a
/// game that keeps no log.
pub fn told_since(ext: &Value, viewer: u32) -> Vec<(u32, Vec<String>)> {
    let Some(log) = ext["log"].as_array() else {
        return Vec::new();
    };
    let seat = |e: &Value| e["seat"].as_u64().and_then(|s| u32::try_from(s).ok());
    let from = log
        .iter()
        .rposition(|e| seat(e) == Some(viewer))
        .map_or(0, |i| i + 1);
    let mut out: Vec<(u32, Vec<String>)> = Vec::new();
    for e in &log[from..] {
        let Some(by) = seat(e).filter(|s| *s != viewer) else {
            continue;
        };
        let lines: Vec<String> = texts(&e["lines"])
            .into_iter()
            .filter(|l| !l.trim().is_empty())
            .collect();
        if lines.is_empty() {
            continue;
        }
        match out.last_mut() {
            Some((last, said)) if *last == by => said.extend(lines),
            _ => out.push((by, lines)),
        }
    }
    out
}

/// What `moves[index]` did, in the game's own words, as the position's log keeps it (`ext.log`,
/// whose entries number selections: a move's are one for each of its parts, on from those of the
/// moves before it). None where the log holds no line of it: it keeps only what every seat has
/// still to read, and a selection may say nothing.
pub fn told_by(ext: &Value, moves: &[MoveRecord], index: usize) -> Vec<String> {
    let (Some(log), Some(m)) = (ext["log"].as_array(), moves.get(index)) else {
        return Vec::new();
    };
    let selections = |m: &MoveRecord| m.parts.len().max(1) as u64;
    let before: u64 = moves[..index].iter().map(selections).sum();
    let own = before + 1..=before + selections(m);
    log.iter()
        .filter(|e| e["ply"].as_u64().is_some_and(|p| own.contains(&p)))
        .flat_map(|e| texts(&e["lines"]))
        .filter(|l| !l.trim().is_empty())
        .collect()
}

/// One move of the other seats since the viewer's last turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SinceMove {
    /// Where it stands in the list: the position after it is `at_ply = index + 1`.
    pub index: usize,
    pub seat: u32,
}

/// The moves the other seats played after the viewer's last full turn.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Since {
    /// The moves played when that turn ended: the position then is `at_ply = from`.
    pub from: usize,
    pub list: Vec<SinceMove>,
}

/// The moves after the last full turn of the seat(s) in `mine`, those of the others, in the order
/// played. With no turn of the viewer's yet, every move so far. A move of a seat in `mine` that
/// is no full turn (one made for them, or an answer to a reaction) is not one of them and does
/// not end the run either.
pub fn since(moves: &[MoveRecord], mine: &[u32]) -> Since {
    let from = moves
        .iter()
        .rposition(|m| m.is_full_turn_of(mine))
        .map_or(0, |i| i + 1);
    let mut list: Vec<SinceMove> = Vec::new();
    for (index, m) in moves.iter().enumerate().skip(from) {
        let Some(seat) = m.seat.filter(|s| !mine.contains(s)) else {
            continue;
        };
        list.push(SinceMove { index, seat });
    }
    Since { from, list }
}

impl Since {
    /// The position to read for each frame of *Show again*: the one the viewer's turn left, then
    /// the one after each of the moves (`at_ply`).
    pub fn frames(&self) -> Vec<u64> {
        std::iter::once(self.from as u64)
            .chain(self.list.iter().map(|m| m.index as u64 + 1))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_the_others_did_since_the_viewers_last_is_read_from_the_log() {
        let ext = json!({"log": [
            {"ply": 1, "seat": 2, "lines": ["Two, before."]},
            {"ply": 2, "seat": 1, "lines": ["One moves."]},
            {"ply": 3, "seat": 1, "lines": null},
            {"ply": 4, "seat": 2, "lines": ["Two gathers."]},
            {"ply": 5, "seat": 2, "lines": ["Two moves."]},
            {"ply": 6, "seat": 3, "lines": []},
            {"ply": 7, "seat": 4, "lines": ["Four fights."]},
            {"ply": 8, "seat": 2, "lines": ["Two again."]},
        ]});
        assert_eq!(
            told_since(&ext, 1),
            vec![
                (
                    2,
                    vec!["Two gathers.".to_string(), "Two moves.".to_string()]
                ),
                (4, vec!["Four fights.".to_string()]),
                (2, vec!["Two again.".to_string()]),
            ]
        );
        assert_eq!(
            told_since(&ext, 4),
            vec![(2, vec!["Two again.".to_string()])]
        );
        assert_eq!(
            told_since(&ext, 9).len(),
            5,
            "no move of its own yet: all of it"
        );
        assert!(told_since(&json!({"events": ["x"]}), 1).is_empty());
    }

    /// A move's words are the log's entries for its own selections, numbered on from those of
    /// the moves before it, one for each of their parts.
    #[test]
    fn a_moves_words_are_its_own_selections_in_the_log() {
        let moves = MoveRecord::list(&json!([
            {"ply": 1, "seat": 1, "notation": "a"},
            {"ply": 2, "seat": 2, "selections": [{"notation": "b1"}, {"notation": "b2"}]},
            {"ply": 3, "seat": 3, "notation": "c"},
        ]));
        let ext = json!({"log": [
            {"ply": 2, "seat": 2, "lines": ["Two gathers."]},
            {"ply": 3, "seat": 2, "lines": ["Two moves on.", " "]},
            {"ply": 4, "seat": 3, "lines": null},
        ]});
        assert!(told_by(&ext, &moves, 0).is_empty(), "trimmed from the log");
        assert_eq!(told_by(&ext, &moves, 1), ["Two gathers.", "Two moves on."]);
        assert!(told_by(&ext, &moves, 2).is_empty(), "it says nothing");
        assert!(told_by(&ext, &moves, 3).is_empty(), "no such move");
        assert!(told_by(&json!({}), &moves, 1).is_empty(), "no log");
    }

    #[test]
    fn a_selection_is_told_in_brief_where_its_log_has_short_forms() {
        let ext = json!({"log": [
            {"ply": 4, "lines": ["Red rests."], "brief": ["Red: rests"]},
            {"ply": 5, "lines": ["Red moves a cart to the ford.", "Red meets a goal.", "Rain."],
                "brief": ["Red: cart \u{2192} ford", ""]},
        ]});
        // One it has none for is told as it stands, and one with nothing in it not at all.
        assert_eq!(brief(&ext, 5, 0), ["Red: cart \u{2192} ford", "Rain."]);
        assert_eq!(brief(&ext, 5, 1), ["Rain."], "what has been told");
        assert_eq!(brief(&ext, 4, 0), ["Red: rests"]);
        assert!(brief(&ext, 6, 0).is_empty());
        let events = json!({"events": ["Red rests."]});
        assert_eq!(brief(&events, 5, 0), told(&events, None, 5));
    }

    #[test]
    fn a_selection_is_told_in_the_games_words_from_its_log_or_its_events() {
        let ext = json!({"log": [
            {"ply": 3, "seat": 1, "lines": ["One moves."]},
            {"ply": 4, "seat": 2, "lines": ["Two gathers.", ""]},
            {"ply": 5, "seat": 2, "lines": null},
            {"ply": 6, "seat": 2, "lines": ["Two moves.", "Two takes the gate."]},
        ], "events": ["not read where there is a log"]});
        assert_eq!(told(&ext, None, 6), ["Two moves.", "Two takes the gate."]);
        assert_eq!(
            told(&ext, Some(3), 6),
            ["Two gathers.", "Two moves.", "Two takes the gate."],
            "every selection shown since the last told"
        );
        assert!(
            told(&ext, None, 5).is_empty(),
            "a selection that says nothing"
        );
        assert_eq!(
            told(&ext, Some(9), 6),
            told(&ext, None, 6),
            "an earlier one alone"
        );
        assert_eq!(
            told(&json!({"events": ["Three draws."]}), Some(1), 4),
            ["Three draws."],
            "no log: what the last narrated"
        );
        assert!(
            told(&json!({}), None, 4).is_empty(),
            "a game that does not narrate"
        );
    }

    fn mv(ply: u64, seat: u32, from: &str, to: &str) -> MoveRecord {
        MoveRecord {
            ply,
            seat: Some(seat),
            parts: vec![Part {
                from: from.into(),
                to: to.into(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn a_listed_move_names_the_squares_of_each_selection() {
        let list = MoveRecord::list(&json!([
            {"seq": 1, "ply": 1, "seat": 1, "from": "a1", "to": "a2", "auto": true},
            {"seq": 2, "ply": 2, "seat": 2, "from": "b1", "to": "b3", "path": ["b2", "b3"],
             "aim": "c3", "reaction": true},
            {"seq": 3, "ply": 3, "seat": 3, "from": "x", "to": "y",
             "selections": [{"seq": 5, "from": "c1", "to": "c2"},
                            {"seq": 6, "to": "d4", "aim": "d5", "auto_play": true}]},
            {"seq": 4, "ply": 4, "seat": 1}
        ]));
        assert_eq!(list.len(), 4);
        assert_eq!(list[0].squares(), ["a1", "a2"]);
        assert!(list[0].auto && !list[0].reaction);
        assert_eq!(
            list[1].squares(),
            ["b1", "b2", "b3", "c3"],
            "a path stands for where to; the aim counts"
        );
        assert!(list[1].reaction);
        assert_eq!(
            list[2].squares(),
            ["c1", "c2", "d4", "d5"],
            "each selection's, not the move's own"
        );
        assert!(list[2].auto_play, "a flag of any selection is the move's");
        assert!(list[3].squares().is_empty(), "a pass touches no square");
        assert_eq!(list[3].ply, 4);
    }

    #[test]
    fn the_moves_since_the_viewers_last_turn_are_listed_in_the_order_played() {
        let moves = vec![
            mv(1, 1, "a1", "a2"),
            mv(2, 2, "b1", "b2"),
            mv(3, 3, "c1", "c2"),
            mv(4, 1, "a2", "a3"), // the viewer's own turn
            mv(5, 2, "b2", "b3"),
            mv(6, 3, "c2", "c3"),
            mv(7, 4, "d1", "d2"),
        ];
        let s = since(&moves, &[1]);
        assert_eq!(s.from, 4);
        let seats: Vec<(usize, u32)> = s.list.iter().map(|m| (m.index, m.seat)).collect();
        assert_eq!(seats, [(4, 2), (5, 3), (6, 4)]);
        assert_eq!(
            s.frames(),
            [4, 5, 6, 7],
            "the position left, then after each"
        );
        // Before the viewer has moved at all, everything so far.
        let early = since(&moves[1..3], &[1]);
        assert_eq!(early.from, 0);
        assert_eq!(early.list.len(), 2);
        assert_eq!(early.list[0].seat, 2);
    }

    #[test]
    fn what_was_made_for_the_viewer_or_answered_a_reaction_is_no_turn_of_theirs() {
        let mut declined = mv(4, 1, "", "");
        declined.auto = true;
        let mut timed_out = mv(6, 1, "", "");
        timed_out.auto_play = true;
        let mut answer = mv(7, 1, "a2", "a3");
        answer.reaction = true;
        let moves = vec![
            mv(1, 1, "a1", "a2"), // the viewer's turn
            mv(2, 2, "b1", "b2"),
            mv(3, 3, "c1", "c2"),
            declined,
            mv(5, 2, "b2", "b3"),
            timed_out,
            answer,
            mv(8, 3, "c2", "c3"),
        ];
        let s = since(&moves, &[1]);
        assert_eq!(s.from, 1, "none of the later ones ended it");
        let seats: Vec<u32> = s.list.iter().map(|m| m.seat).collect();
        assert_eq!(
            seats,
            [2, 3, 2, 3],
            "the viewer's own, made for them or not, are never among them"
        );
        // A turn after the answer ends it for real.
        let mut more = moves.clone();
        more.push(mv(9, 1, "a3", "a4"));
        more.push(mv(10, 2, "b3", "b4"));
        let s = since(&more, &[1]);
        assert_eq!((s.from, s.list.len()), (9, 1));
    }

    #[test]
    fn a_move_started_where_its_pieces_left_and_not_where_they_only_passed() {
        let step = |from: &str, to: &str| Part {
            from: from.into(),
            to: to.into(),
            ..Default::default()
        };
        // A piece stepping i3-j4, j4-i5, i5-i6, and a stone placed: it started at i3 alone.
        let mut walk = mv(1, 2, "", "");
        walk.parts = vec![
            step("i3", "j4"),
            step("", "j9"),
            step("j4", "i5"),
            step("i5", "i6"),
        ];
        assert_eq!(walk.origins(), ["i3"]);
        assert_eq!(walk.squares(), ["i3", "j4", "j9", "i5", "i6"]);
        // A jump through a path started where it left; a placement started nowhere.
        let mut jump = mv(2, 3, "a1", "");
        jump.parts[0].path = vec!["a3".into(), "a5".into()];
        assert_eq!(jump.origins(), ["a1"]);
        assert!(mv(3, 4, "", "c3").origins().is_empty());
    }

    #[test]
    fn selections_of_one_move_join_and_a_gap_asks_for_the_list_again() {
        let mut moves = Vec::new();
        assert!(push_selection(&mut moves, mv(1, 2, "a1", "a2")));
        assert!(push_selection(&mut moves, mv(2, 3, "b1", "b2")));
        let mut second = mv(2, 3, "b2", "b4");
        second.reaction = true;
        assert!(push_selection(&mut moves, second.clone()));
        assert!(push_selection(&mut moves, second), "told twice, held once");
        assert_eq!(moves.len(), 2);
        assert_eq!(moves[1].squares(), ["b1", "b2", "b4"]);
        assert!(moves[1].reaction);
        assert!(
            !push_selection(&mut moves, mv(5, 2, "", "")),
            "move 3 and 4 were missed"
        );
        assert!(!push_selection(&mut Vec::new(), mv(3, 2, "", "")));
    }
}
