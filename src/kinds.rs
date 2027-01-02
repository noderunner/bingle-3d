//! What a selection puts down: a kind of piece this client can draw, or nothing. **The one place that says**
//! (`Kinds::put_down`), for the board's see-through copy of it, for what waits in hand over a bowl or for a
//! headset's hand, and for what a button brings. The server says it (`LegalSelection::puts`, API 1.56). Where it
//! does not, a selection's `piece` is taken for it if it is a kind of piece: where a card or an ability is used,
//! that is the card's name or the ability's, and the client cannot know what arrives by it. Nothing is shown then,
//! which is better than a piece that will not come.
//!
//! The generic stone stands for a piece only in a game whose look gives its pieces no models: among models of their
//! own it would be taken for another piece. No Bevy systems in it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use bevy::log::warn;

use crate::appearance::Appearance;
use crate::net::api::{Arrival, GameInfo, Gesture, LegalSelection};

/// What is known of a game's kinds of piece, by what the server says of it and its look. With nothing known of it
/// (the default), every name is taken for a kind.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Kinds(Arc<Known>);

#[derive(Debug, Default, PartialEq)]
struct Known {
    game: String,
    /// The kinds the look gives a model.
    models: BTreeSet<String>,
    /// The kinds the server says the game has, in its order.
    declared: Vec<String>,
    /// The kind a choice stands for where its selections name none, by the choice's value, as the look's action
    /// panel says (`ActionIcon::pieces`).
    stands_for: BTreeMap<String, String>,
}

impl Kinds {
    pub fn of(info: &GameInfo, look: Option<&Appearance>) -> Self {
        let icons = look.and_then(|l| l.action_panel.as_ref());
        let icons = icons.map_or(&[][..], |panel| &panel.icons);
        Kinds(Arc::new(Known {
            game: info.id.clone(),
            models: look.map_or_else(BTreeSet::new, |l| l.pieces.keys().cloned().collect()),
            declared: info.pieces.iter().map(|p| p.id.clone()).collect(),
            stands_for: icons.iter().flat_map(|i| i.pieces.clone()).collect(),
        }))
    }

    /// Whether the look gives the game's pieces models of their own: the generic stone is none of them then.
    pub fn have_models(&self) -> bool {
        !self.0.models.is_empty()
    }

    /// Whether `id` is a kind of piece the client can draw as itself: one with a model, or, in a game with no
    /// models, any kind the game has.
    pub fn draws(&self, id: &str) -> bool {
        let known = &self.0;
        match self.have_models() {
            true => known.models.contains(id),
            false => known.declared.is_empty() || known.declared.iter().any(|kind| kind == id),
        }
    }

    /// What is in hand where every click puts one piece down and no selection says of what kind: the one kind the
    /// game has. Where it has others, nothing, unless all of them are stones.
    pub fn unnamed(&self) -> Option<&str> {
        let declared = &self.0.declared;
        let first = declared.first().map_or("", String::as_str);
        match self.have_models() {
            true => (declared.len() == 1 && self.draws(first)).then_some(first),
            false => Some(first),
        }
    }

    /// The kind of piece `s` puts down: the one the server says arrives where it goes (`arrives`). Where it does not
    /// say, the one `s` names, or, where it names none, or what is no kind of piece, and moves none, the one the look
    /// has its choice stand for. `None` where none of them says one the client can draw: of a piece it moves, that is
    /// the piece that stands where it starts.
    pub fn put_down<'a>(&'a self, s: &'a LegalSelection) -> Option<&'a str> {
        let drawn = |id: &&str| self.draws(id);
        if let Some(mut here) = arrivals(s) {
            let kind = self.arrives(s);
            if let (None, Some(other)) = (kind, here.next()) {
                self.unknown(&other.piece);
            }
            return kind.map(|a| a.piece.as_str());
        }
        if let Some(named) = s.piece.as_deref().filter(drawn) {
            return Some(named);
        }
        if s.from.is_some() {
            return None;
        }
        let mut choices = s.gestures.iter().filter(|g| !g.is_pos());
        let kind = choices.find_map(|g| self.stands_for(g));
        if let (None, Some(_), Some(name)) = (kind, &s.to, &s.piece) {
            self.unknown(name);
        }
        kind
    }

    /// The color word of the piece `s` puts down (`put_down`), where the server says it: another's or nobody's may
    /// arrive by what a player does.
    pub fn color_put_down<'a>(&'a self, s: &'a LegalSelection) -> Option<&'a str> {
        let color = self.arrives(s)?.color.as_str();
        Some(color).filter(|color| !color.is_empty())
    }

    /// Of what the server says arrives where `s` goes, the one to show: the piece `s` names, where others come with
    /// it, else the first that the client can draw.
    fn arrives<'a>(&self, s: &'a LegalSelection) -> Option<&'a Arrival> {
        let mut drawn = arrivals(s)?.filter(|a| self.draws(&a.piece)).peekable();
        let first = drawn.peek().copied();
        drawn.find(|a| s.piece.as_ref() == Some(&a.piece)).or(first)
    }

    /// The kind of piece the look has `choice` stand for.
    fn stands_for(&self, choice: &Gesture) -> Option<&str> {
        let kind = self.0.stands_for.get(&choice.value)?;
        Some(kind.as_str()).filter(|id| self.draws(id))
    }

    /// Says in the log, once a run, that the look has no model for `name`, where it has any: a piece it left out,
    /// or what is no piece. Whether it was said now.
    pub fn unknown(&self, name: &str) -> bool {
        static SAID: Mutex<BTreeMap<String, BTreeSet<String>>> = Mutex::new(BTreeMap::new());
        let game = &self.0.game;
        if !self.have_models() {
            return false;
        }
        let Ok(mut said) = SAID.lock() else {
            return false;
        };
        if said.get(game).is_some_and(|names| names.contains(name)) {
            return false;
        }
        said.entry(game.clone()).or_default().insert(name.into());
        warn!("{game:?}: its look has no model for {name:?}");
        true
    }
}

/// Whether the server says that nothing arrives where `s` goes: then there is nothing to show there or to hold,
/// not even a stone in a game whose pieces are stones.
pub fn brings_nothing(s: &LegalSelection) -> bool {
    arrivals(s).is_some_and(|mut here| here.next().is_none())
}

/// What the server says arrives where `s` goes, from the bottom up; `None` where it does not say, and for one that
/// moves a piece, which is the piece standing where it starts.
fn arrivals(s: &LegalSelection) -> Option<impl Iterator<Item = &Arrival>> {
    let (None, Some(to), Some(puts)) = (&s.from, &s.to, &s.puts) else {
        return None;
    };
    Some(puts.iter().filter(move |a| a.at == *to))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A game whose look has a model for each of `models`, and a choice of each of `stands_for` stand for its kind.
    pub fn kinds(models: &[&str], stands_for: &[(&str, &str)]) -> Kinds {
        known("made-up", models, &[], stands_for)
    }

    fn known(game: &str, models: &[&str], declared: &[&str], stands_for: &[(&str, &str)]) -> Kinds {
        let pair = |(choice, kind): &(&str, &str)| (choice.to_string(), kind.to_string());
        Kinds(Arc::new(Known {
            game: game.into(),
            models: models.iter().map(|id| id.to_string()).collect(),
            declared: declared.iter().map(|id| id.to_string()).collect(),
            stands_for: stands_for.iter().map(pair).collect(),
        }))
    }

    /// `choice`, then a click on c3, which the server says has to do with `piece`.
    fn selection(choice: &str, piece: Option<&str>) -> LegalSelection {
        let choice = Gesture {
            kind: "action".into(),
            value: choice.into(),
        };
        LegalSelection {
            to: Some("c3".into()),
            piece: piece.map(String::from),
            gestures: vec![choice, Gesture::pos("c3")],
            ..Default::default()
        }
    }

    #[test]
    fn a_selection_puts_down_a_kind_of_piece_with_a_model_or_nothing() {
        let kinds = known("g", &["imp", "ogre"], &["imp", "ogre", "wisp"], &[]);
        let down = |piece| selection("use", piece);
        assert_eq!(kinds.put_down(&down(Some("imp"))), Some("imp"));
        // An ability, a kind the look left out, and nothing at all.
        assert_eq!(kinds.put_down(&down(Some("forage"))), None);
        assert_eq!(kinds.put_down(&down(Some("wisp"))), None);
        assert_eq!(kinds.put_down(&down(None)), None);
        assert_eq!(kinds.unnamed(), None, "one of several");
        assert_eq!(known("g", &["imp"], &["imp"], &[]).unnamed(), Some("imp"));
        assert_eq!(known("g", &["sign"], &["imp"], &[]).unnamed(), None);
    }

    #[test]
    fn what_the_look_has_a_choice_stand_for_is_put_down_where_the_selection_names_no_kind() {
        let kinds = kinds(&["imp", "ogre"], &[("raise", "ogre"), ("odd", "no-model")]);
        assert_eq!(kinds.put_down(&selection("raise", None)), Some("ogre"));
        let ability = selection("raise", Some("raise"));
        assert_eq!(kinds.put_down(&ability), Some("ogre"));
        // What it names itself comes first, and only what has a model is put down.
        let imp = selection("raise", Some("imp"));
        assert_eq!(kinds.put_down(&imp), Some("imp"));
        assert_eq!(kinds.put_down(&selection("odd", None)), None);
        // What moves is the piece that stands where it starts, whatever its icon shows.
        let moves = LegalSelection {
            from: Some("a1".into()),
            ..ability
        };
        assert_eq!(kinds.put_down(&moves), None);
    }

    #[test]
    fn what_the_server_says_arrives_is_put_down_whatever_the_selection_is_called() {
        let kinds = kinds(&["imp", "ogre"], &[("raise", "ogre")]);
        let puts = |piece: &str, puts: &[(&str, &str)]| LegalSelection {
            puts: Some(
                (puts.iter())
                    .map(|(at, piece)| Arrival {
                        at: at.to_string(),
                        piece: piece.to_string(),
                        ..Default::default()
                    })
                    .collect(),
            ),
            ..selection("raise", Some(piece))
        };
        let down = |s: &LegalSelection| kinds.put_down(s).map(String::from);
        assert_eq!(down(&puts("forage", &[("c3", "imp")])).unwrap(), "imp");
        // Where it goes, and the first of those there that the client can draw.
        let several = [("a1", "ogre"), ("c3", "wisp"), ("c3", "imp")];
        let mut raised = puts("chant", &several);
        assert_eq!(down(&raised).unwrap(), "imp");
        // In the color the server says, if it says one.
        assert_eq!(kinds.color_put_down(&raised), None);
        raised.puts.as_mut().unwrap()[2].color = "grey".into();
        assert_eq!(kinds.color_put_down(&raised), Some("grey"));
        // What it names, where another comes with that.
        let both = [("c3", "imp"), ("c3", "ogre")];
        assert_eq!(down(&puts("ogre", &both)).unwrap(), "ogre");
        // Nothing arrives, though what it does is done with an imp, or its choice stands for an ogre.
        assert_eq!(down(&puts("imp", &[])), None);
        assert!(brings_nothing(&puts("imp", &[])) && !brings_nothing(&raised));
        assert!(!brings_nothing(&selection("raise", None)), "it is not said");
        assert_eq!(down(&puts("imp", &[("a1", "imp")])), None);
        // A piece moved is the one that stands where it starts, as ever.
        let moves = LegalSelection {
            from: Some("a1".into()),
            ..puts("forage", &[("c3", "imp")])
        };
        assert_eq!(down(&moves), None);
    }

    #[test]
    fn with_no_models_every_kind_of_the_game_is_a_stone() {
        let kinds = known("g", &[], &["disc", "ring"], &[]);
        assert_eq!(kinds.put_down(&selection("x", Some("ring"))), Some("ring"));
        assert_eq!(kinds.put_down(&selection("x", Some("card"))), None);
        assert_eq!(kinds.unnamed(), Some("disc"));
        assert!(!kinds.unknown("card"), "nothing is missing");
        // And with nothing known of the game, whatever is named.
        let nothing = Kinds::default();
        assert_eq!(nothing.put_down(&selection("x", Some("q"))), Some("q"));
        assert_eq!(nothing.unnamed(), Some(""));
    }

    #[test]
    fn a_name_with_no_model_is_logged_once_for_each_game() {
        let kinds = |game| known(game, &["imp"], &[], &[]);
        assert!(kinds("logged-a").unknown("forage"));
        assert!(!kinds("logged-a").unknown("forage"));
        assert!(kinds("logged-a").unknown("hoard"));
        assert!(kinds("logged-b").unknown("forage"));
        // By a selection that would put it down, and by none that moves a piece by a card.
        let mut by_card = selection("use", Some("lynx"));
        by_card.from = Some("a1".into());
        kinds("logged-c").put_down(&by_card);
        assert!(kinds("logged-c").unknown("lynx"));
        kinds("logged-c").put_down(&selection("use", Some("heron")));
        assert!(!kinds("logged-c").unknown("heron"));
    }

    #[test]
    fn the_kinds_are_the_looks_and_the_servers() {
        let look = "games = [\"g\"]\n[pieces.imp]\nmodel = \"models/chess/pawn.glb\"\n\
                    [[action_panel.icons]]\nactions = [\"raise\"]\npieces = { raise = \"imp\" }\n";
        let look = format!("format = {}\n{look}", crate::appearance::FORMAT);
        let look = Appearance::parse(&look).unwrap();
        let info = GameInfo {
            id: "g".into(),
            ..Default::default()
        };
        assert_eq!(
            Kinds::of(&info, Some(&look)),
            known("g", &["imp"], &[], &[("raise", "imp")])
        );
        assert_eq!(Kinds::of(&info, None), known("g", &[], &[], &[]));
    }
}
