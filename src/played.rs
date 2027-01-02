//! Whether everything Bingle's games offer to put down can be drawn with their looks. The client has no rules, so
//! what they offer is played out at random by a program of Bingle's (`go run ./scripts/selections` there) and kept
//! here, in `tests/fixtures/played/selections.json`; `scripts/played.sh` makes it again. What a selection puts down
//! is `kinds.rs`'s to say, as it is in a game.
//!
//! Where the server says what arrives by a selection (`puts`), each kind of that is to be drawn. Where it does not,
//! the name the selection has is taken for it, and `names.toml`, beside the other file, has the names each game
//! uses in place of a kind of piece and that show nothing: a card's or an ability's, a tile's. A name that is
//! neither drawn nor there fails: it is a piece the look left out, or a choice whose piece the look should name
//! (`ActionIcon::pieces`), or one more name for the list. A game's id or a name there that ends in `*` stands for
//! all that begin so.
//!
//! The private overlay's games are played the same way, with its looks in `BINGLE3D_PRIVATE_DIR` and the two files
//! in the folder [`PLAYED_DIR_VAR`] names; neither is ever put here.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;

use crate::appearance::{Appearances, holds_for};
use crate::assets;
use crate::kinds::Kinds;
use crate::net::api::{GameInfo, Gesture, LegalSelection, PieceDef};

/// The folder with a private build's `selections.json` and `names.toml`.
const PLAYED_DIR_VAR: &str = "BINGLE3D_PLAYED_DIR";

#[derive(Deserialize)]
struct Played {
    games: BTreeMap<String, Game>,
}

#[derive(Deserialize)]
struct Game {
    /// The kinds of piece the game has.
    pieces: Vec<String>,
    /// What it offered, each kind of selection once.
    selections: Vec<Offer>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Offer {
    action: String,
    piece: Option<String>,
    from: bool,
    to: bool,
    /// The values of its gestures that choose no position.
    choices: Vec<String>,
    /// The kinds of piece that arrived by it, at any of the places it was made: none when nothing did, and absent
    /// where the server does not say.
    puts: Option<Vec<String>>,
}

/// The names that show nothing, by game.
type Names = BTreeMap<String, BTreeSet<String>>;

fn read(dir: &Path) -> (Played, Names) {
    let text = |file: &str| {
        let path = dir.join(file);
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    (
        serde_json::from_str(&text("selections.json")).unwrap(),
        toml::from_str(&text("names.toml")).unwrap(),
    )
}

/// Whether `name` is on the list of a game's names.
fn listed(names: &Names, game: &str, name: &str) -> bool {
    let fits = |said: &str, what: &str| match said.strip_suffix('*') {
        Some(start) => what.starts_with(start),
        None => said == what,
    };
    holds_for(game, |id| {
        (names.iter()).any(|(said, them)| fits(said, id) && them.iter().any(|n| fits(n, name)))
    })
}

/// What a game with a look offers to put down that its look does not draw and `names` does not have: the game, the
/// action and the name.
fn undrawn(played: &Played, looks: &Appearances, names: &Names) -> Vec<String> {
    let mut out = BTreeSet::new();
    for (id, game) in &played.games {
        let Some(look) = looks.for_game(id) else {
            continue;
        };
        let info = GameInfo {
            id: id.clone(),
            pieces: (game.pieces.iter())
                .map(|id| PieceDef {
                    id: id.clone(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let kinds = Kinds::of(&info, Some(look));
        for offer in game.selections.iter().filter(|o| o.to && !o.from) {
            // What the server says arrives is drawn, each of it; only where it does not say does a name count.
            if let Some(puts) = &offer.puts {
                for kind in puts.iter().filter(|kind| !kinds.draws(kind)) {
                    out.insert(format!(
                        "{id}: {:?} puts down {kind:?}, which its look does not draw",
                        offer.action
                    ));
                }
                continue;
            }
            let Some(name) = &offer.piece else {
                continue;
            };
            let choice = |value: &String| Gesture {
                kind: "action".into(),
                value: value.clone(),
            };
            let selection = LegalSelection {
                to: Some("a1".into()),
                piece: Some(name.clone()),
                gestures: offer.choices.iter().map(choice).collect(),
                ..Default::default()
            };
            if kinds.put_down(&selection).is_none() && !listed(names, id, name) {
                out.insert(format!(
                    "{id}: {:?} puts down {name:?}, which its look does not draw",
                    offer.action
                ));
            }
        }
    }
    out.into_iter().collect()
}

#[test]
fn whatever_the_public_games_put_down_is_drawn() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/played");
    let (played, names) = read(&dir);
    let looks = Appearances::built_in();
    assert_eq!(undrawn(&played, &looks, &names), Vec::<String>::new());
    // One that says nothing of pieces or cards has nothing left out (`standard.toml`).
    let says =
        |look: &&crate::appearance::Appearance| !look.pieces.is_empty() || look.cards.is_some();
    for look in looks.0.iter().filter(says) {
        assert!(
            look.games.iter().any(|id| played.games.contains_key(id)),
            "none of {:?} was played: run scripts/played.sh",
            look.games
        );
    }
}

/// The private overlay's games, when both variables name their folders.
#[test]
fn whatever_the_private_games_put_down_is_drawn() {
    let folder = |var: &str| std::env::var_os(var).filter(|dir| !dir.is_empty());
    let (Some(looks), Some(played)) = (folder(assets::PRIVATE_DIR_VAR), folder(PLAYED_DIR_VAR))
    else {
        return;
    };
    let (files, problems) = assets::read_private(Path::new(&looks)).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    assets::use_private(files);
    let looks = Appearances::all();
    let (played, names) = read(Path::new(&played));
    let seen = played
        .games
        .keys()
        .filter(|id| looks.for_game(id).is_some());
    assert!(seen.count() > 0, "no game played has a look");
    let undrawn = undrawn(&played, &looks, &names);
    assert!(undrawn.is_empty(), "{}", undrawn.join("\n"));
}

#[test]
fn what_a_look_does_not_draw_is_told() {
    let look = crate::appearance::Appearance::parse(
        "games = [\"made-up\"]\n[pieces.imp]\nmodel = \"models/disc.glb\"\n\
         [[action_panel.icons]]\nactions = [\"cast\"]\npicture = \"p.png\"\n\
         pieces = { raise = \"imp\" }\n",
    )
    .unwrap();
    let played: Played = serde_json::from_value(serde_json::json!({ "games": {
        "made-up~big": { "pieces": ["imp", "ogre"], "selections": [
            { "action": "place", "piece": "imp", "to": true, "choices": ["imp"] },
            { "action": "place", "piece": "ogre", "to": true, "choices": ["ogre"] },
            { "action": "move", "piece": "ogre", "from": true, "to": true },
            { "action": "cast", "piece": "raise", "to": true, "choices": ["raise"] },
            { "action": "cast", "piece": "curse", "to": true, "choices": ["curse"] },
            { "action": "cast", "piece": "bless", "to": true, "choices": ["bless"] },
            { "action": "cast", "piece": "ward.ogre", "to": true, "choices": ["ward.ogre"] },
            { "action": "raise", "piece": "chant", "to": true, "puts": ["imp"] },
            { "action": "raise", "piece": "song", "to": true, "puts": ["imp", "troll"] },
            { "action": "calm", "piece": "hush", "to": true, "puts": [] },
            { "action": "pass" }
        ]},
        "no-look": { "pieces": [], "selections": [{ "piece": "x", "to": true }] }
    }}))
    .unwrap();
    let names = Names::from([
        ("made-up".into(), BTreeSet::from(["bless".into()])),
        ("made*".into(), BTreeSet::from(["ward.*".into()])),
        ("other".into(), BTreeSet::from(["curse".into()])),
    ]);
    assert_eq!(
        undrawn(&played, &Appearances(vec![look]), &names),
        [
            "made-up~big: \"cast\" puts down \"curse\", which its look does not draw",
            "made-up~big: \"place\" puts down \"ogre\", which its look does not draw",
            "made-up~big: \"raise\" puts down \"troll\", which its look does not draw"
        ]
    );
}
