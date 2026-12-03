//! The moves of a game as the server lists them (`GET /games/{code}/moves`) and as its `move`
//! events say them, and what is read from them: the squares a move touched, and the moves the
//! other seats played since a player's own last (Bingle's `docs/ui.md`, *The moves since the
//! player's last turn*, which this follows boundary for boundary).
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
        }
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
            if !last.parts.contains(&part) {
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

/// One move of the other seats since the viewer's last turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SinceMove {
    /// Its number in the order played, from one: the number its mark carries.
    pub n: usize,
    /// Where it stands in the list: the position after it is `at_ply = index + 1`.
    pub index: usize,
    pub seat: u32,
    pub squares: Vec<String>,
}

/// The moves the other seats played after the viewer's last full turn.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Since {
    /// The moves played when that turn ended: the position then is `at_ply = from`.
    pub from: usize,
    pub list: Vec<SinceMove>,
}

/// The moves after the last full turn of the seat(s) in `mine`, those of the others, numbered in
/// the order played. With no turn of the viewer's yet, every move so far. A move of a seat in
/// `mine` that is no full turn (one made for them, or an answer to a reaction) is not marked and
/// does not end the run either.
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
        list.push(SinceMove {
            n: list.len() + 1,
            index,
            seat,
            squares: m.squares(),
        });
    }
    Since { from, list }
}

/// The marks of one square: the moves that touched it, in order, as (number, seat).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SquareMarks {
    pub square: String,
    pub moves: Vec<(usize, u32)>,
}

impl Since {
    /// The squares the first `shown` moves touched, each with its moves: what is on the board
    /// when that many have been shown (all of them, outside *Show again*).
    pub fn marks(&self, shown: usize) -> Vec<SquareMarks> {
        let mut out: Vec<SquareMarks> = Vec::new();
        for m in self.list.iter().take(shown) {
            for square in &m.squares {
                match out.iter_mut().find(|s| &s.square == square) {
                    Some(s) => s.moves.push((m.n, m.seat)),
                    None => out.push(SquareMarks {
                        square: square.clone(),
                        moves: vec![(m.n, m.seat)],
                    }),
                }
            }
        }
        out
    }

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
    fn the_moves_since_the_viewers_last_turn_are_numbered_in_the_order_played() {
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
        let seats: Vec<(usize, usize, u32)> =
            s.list.iter().map(|m| (m.n, m.index, m.seat)).collect();
        assert_eq!(seats, [(1, 4, 2), (2, 5, 3), (3, 6, 4)]);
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
        let numbered: Vec<(usize, u32)> = s.list.iter().map(|m| (m.n, m.seat)).collect();
        assert_eq!(
            numbered,
            [(1, 2), (2, 3), (3, 2), (4, 3)],
            "the viewer's own, made for them or not, are never marked"
        );
        // A turn after the answer ends it for real.
        let mut more = moves.clone();
        more.push(mv(9, 1, "a3", "a4"));
        more.push(mv(10, 2, "b3", "b4"));
        let s = since(&more, &[1]);
        assert_eq!((s.from, s.list.len()), (9, 1));
    }

    #[test]
    fn a_move_with_no_square_takes_its_number_and_shows_nowhere() {
        let moves = vec![mv(1, 2, "", ""), mv(2, 3, "c1", "c2"), mv(3, 4, "c2", "c3")];
        let s = since(&moves, &[1]);
        let marks = s.marks(3);
        let squares: Vec<&str> = marks.iter().map(|m| m.square.as_str()).collect();
        assert_eq!(squares, ["c1", "c2", "c3"]);
        assert_eq!(marks[0].moves, [(2, 3)], "the pass was the first");
        assert_eq!(
            marks[1].moves,
            [(2, 3), (3, 4)],
            "a square hit twice lists both"
        );
        assert_eq!(
            s.marks(1).len(),
            0,
            "the first frames show only what was played so far"
        );
        assert_eq!(s.marks(2).len(), 2);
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
