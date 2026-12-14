//! The board's wood (`board::BoardWood`), chosen on the escape menu's *Game Options*
//! (`escape_menu.rs`) among the woods (`look::BOARD_WOODS`): for this run, not kept.

use crate::board::BoardWood;

/// A wood's name as its row says it.
pub fn label(wood: &str) -> String {
    let mut c = wood.chars();
    c.next()
        .map(|first| first.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// The board is made of this wood from now on: the materials made of it are built again
/// (`board.rs`), only if it changed.
pub fn choose(board: &mut BoardWood, wood: &'static str) {
    if board.0 != wood {
        board.0 = wood;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wood_is_named_with_a_capital() {
        assert_eq!(label("walnut"), "Walnut");
        assert_eq!(label(""), "");
    }

    #[test]
    fn choosing_a_wood_makes_the_board_of_it() {
        let mut board = BoardWood::default();
        choose(&mut board, "cherry");
        assert_eq!(board.0, "cherry");
    }
}
