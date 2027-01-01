//! What the table is showing of the move shown last that nothing is laid over: a battle as it is
//! fought (`battle.rs`), and a piece rising out of its scene or going under in one (`sea.rs`). While it lasts,
//! whoever would ask the player something or tell them something waits ([`Moment`]): the
//! banners (`banners.rs`), what a turn's choices are spread as (`slates.rs`, `wheels.rs`,
//! `action_tray.rs`), and the action panel with its plaque (`action_panel.rs`). They come once
//! it is over, as they would have.
//!
//! - **A battle** holds them until its card has caught up with it, its dice lie still and, once
//!   it is over, how it ended was read and card and dice are off the table (`battle::Reads`). One that still waits for a
//!   seat's choice keeps the banners back on its own, for the card says what is asked; but no
//!   longer than [`ASKED_MOST`], so that a player who takes their time is named. The next move
//!   does not wait for a banner kept back so ([`Moment::next_waits`]): it is what was chosen.
//!   What the log tells under a heading (how the dice fell) comes all the same once they lie
//!   still ([`Moment::banner_waits`]).
//! - **What the player builds is theirs**: the card stepping on with the move being built holds
//!   nothing back, or the panel would go away between two of their choices.
//! - **A selection shown a stage at a time** (`stages.rs`) holds back what would open over the
//!   window until the last of them has been: the banners tell of each as it is shown.
//! - **A table that is not seen yet**, behind the loading screen or from a headset's front room
//!   (`loading.rs`), holds back all of it.
//! - **A move just shown** holds back what opens over the window for an instant ([`FRESH`]): what
//!   it starts is only known once the board has read it, a frame or two later. A banner in sight
//!   already stays meanwhile ([`Moment::only_fresh`]).
//!
//! [`of`], which decides, has no Bevy in it.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::appearance::Appearances;
use crate::awakening::Awakening;
use crate::battle::{self, Follow};
use crate::clearing::Clearing;
use crate::loading::Loading;
use crate::net::WatchStatus;
use crate::play::Turn;
use crate::rite::Rite;
use crate::sea::Rising;

pub struct MomentPlugin;

impl Plugin for MomentPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Moment>().add_systems(
            Update,
            look.in_set(Looked)
                .after(battle::Followed)
                .before(crate::spread::Waited),
        );
    }
}

/// Where it is worked out what the table is showing: whoever waits for it reads it after this.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Looked;

/// The longest a battle that waits for a seat's choice keeps the banners back.
pub const ASKED_MOST: f64 = 8.0;
/// How long a move just shown keeps back what would open over the window.
pub const FRESH: f64 = 0.12;

/// What the table is showing, if it is something to be waited for.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    /// Something plays on the table: a battle's parts, its dice, a piece awakening, a rite.
    pub plays: bool,
    /// A move was shown this instant.
    pub fresh: bool,
    /// A battle is on, and waits for a seat to choose.
    pub fought: bool,
    /// What a selection brought about is being shown a stage at a time.
    pub staged: bool,
}

impl Moment {
    /// Whether the player's own choices wait: the action panel and its plaque.
    pub fn panel_waits(self) -> bool {
        self.plays || self.staged
    }

    /// Whether what a choice is spread as over the window waits.
    pub fn spread_waits(self) -> bool {
        self.plays || self.fresh || self.staged
    }

    /// Whether the banners wait.
    pub fn banners_wait(self) -> bool {
        self.plays || self.fresh || self.fought
    }

    /// Whether the banners wait, where one of them tells what the game's log has a heading for
    /// (`told`: a phase, how a battle's dice fell). That one says what happened, which a battle
    /// that goes on to ask for a choice does not say again: it comes once the dice lie still.
    pub fn banner_waits(self, told: bool) -> bool {
        if told {
            self.next_waits()
        } else {
            self.banners_wait()
        }
    }

    /// Whether the banners (`told` as in [`Moment::banner_waits`]) wait for nothing but a move
    /// just shown: one that was in sight before it need not go away for that.
    pub fn only_fresh(self, told: bool) -> bool {
        let settled = Moment {
            fresh: false,
            ..self
        };
        self.fresh && !settled.banner_waits(told)
    }

    /// Whether a banner that waits holds the next move back until it has been read. Not over a
    /// battle that only waits for a seat to choose: the next move is that choice, and the banner
    /// and it would wait for each other.
    pub fn next_waits(self) -> bool {
        self.plays || self.fresh
    }
}

/// [`Moment`] for whoever waits: nothing is waited for where there is none (a test of a module
/// alone).
#[derive(SystemParam)]
pub struct Waits<'w>(Option<Res<'w, Moment>>);

impl Waits<'_> {
    pub fn now(&self) -> Moment {
        self.0.as_deref().copied().unwrap_or_default()
    }
}

/// What a battle is at, as [`of`] reads it.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Fight {
    /// How long its card and its dice still take, in seconds.
    pub busy: f64,
    /// Whether it is on: else it is over, and there to be read.
    pub on: bool,
}

/// What the table is showing: `since` a move was last shown, `fight` if a battle is shown,
/// `scene` whether a piece is awakening, and `building` whether the player has chosen something
/// towards their move.
pub fn of(since: f64, fight: Option<Fight>, scene: bool, building: bool) -> Moment {
    let fighting = fight.is_some_and(|f| f.busy > 0.0 || !f.on);
    Moment {
        plays: scene || fighting && !building,
        fresh: since < FRESH,
        fought: fight.is_some_and(|f| f.on) && since < ASKED_MOST,
        staged: false,
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn look(
    watching: Res<WatchStatus>,
    appearances: Option<Res<Appearances>>,
    followed: Option<Res<Follow>>,
    (scenes, rites, clearings): (Query<&Rising>, Query<&Rite>, Query<&Clearing>),
    (awakening, loading): (Option<Res<Awakening>>, Option<Res<Loading>>),
    time: Res<Time>,
    mut shown: Local<(Option<u64>, f64)>,
    mut moment: ResMut<Moment>,
) {
    let now = time.elapsed_secs_f64();
    // While an earlier position is looked at, nothing plays on the table.
    let Some(table) = watching.table.as_ref().filter(|t| t.again.is_none()) else {
        moment.set_if_neq(Moment::default());
        return;
    };
    let told = table.played.as_ref().map(|(seq, _)| *seq);
    if shown.0 != told {
        // A table read rather than told by a move shows nothing new.
        *shown = (
            told,
            if told.is_some() {
                now
            } else {
                f64::NEG_INFINITY
            },
        );
    }
    let fight = appearances
        .as_deref()
        .and_then(|a| a.for_game(&table.info.id))
        .and_then(|l| l.battle.as_ref())
        .zip(followed.as_deref())
        .and_then(|(look, followed)| followed.fight(look, now));
    let building = watching.turn.as_ref().and_then(Turn::preview).is_some();
    let staged = awakening.is_some_and(|a| a.stage().is_some());
    let scene = staged
        || loading.is_some_and(|l| l.covers)
        || !clearings.is_empty()
        || scenes.iter().any(Rising::sleeps)
        || rites.iter().any(Rite::plays);
    moment.set_if_neq(Moment {
        staged: table.staged().is_some(),
        ..of(now - shown.1, fight, scene, building)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: f64 = 100.0;

    #[test]
    fn nothing_shown_holds_nothing_back() {
        let calm = of(LONG, None, false, false);
        assert_eq!(calm, Moment::default());
        assert!(!calm.panel_waits() && !calm.spread_waits() && !calm.banners_wait());
    }

    #[test]
    fn a_battle_is_seen_to_its_end_before_anything_is_asked_or_told() {
        let at = |busy, on| of(3.0, Some(Fight { busy, on }), false, false);
        // Its parts and its dice.
        let going = at(1.0, true);
        assert!(going.panel_waits() && going.spread_waits() && going.banners_wait());
        // It waits for a choice: the choice is asked, the banners wait on.
        let asks = at(0.0, true);
        assert!(!asks.panel_waits() && !asks.spread_waits() && asks.banners_wait());
        // And the choice itself, another seat's, is not kept waiting for a banner kept back.
        assert!(going.next_waits() && !asks.next_waits());
        // Nor is how its dice fell, once they have: the card does not say that again.
        assert!(going.banner_waits(true) && !asks.banner_waits(true));
        assert!(asks.banner_waits(false));
        // Over: as long as it is there to be read.
        let over = at(0.0, false);
        assert!(over.panel_waits() && over.spread_waits() && over.banner_waits(true));
    }

    #[test]
    fn a_seat_that_takes_its_time_in_a_battle_is_named() {
        let fight = Some(Fight {
            on: true,
            ..default()
        });
        assert!(of(ASKED_MOST - 0.1, fight, false, false).banners_wait());
        assert!(!of(ASKED_MOST + 0.1, fight, false, false).banners_wait());
    }

    #[test]
    fn the_player_s_own_choices_are_not_taken_away_as_the_card_steps_on() {
        let fight = Some(Fight {
            busy: 0.5,
            on: true,
        });
        assert!(!of(LONG, fight, false, true).panel_waits());
        // But an awakening is seen whoever is choosing.
        assert!(of(LONG, None, true, true).panel_waits());
    }

    #[test]
    fn a_move_just_shown_keeps_back_what_would_open_but_not_the_panel() {
        let fresh = of(0.0, None, false, false);
        assert!(fresh.spread_waits() && fresh.banners_wait() && !fresh.panel_waits());
        // One in sight already stays, unless the move is of a battle or an awakening.
        assert!(fresh.only_fresh(false) && fresh.only_fresh(true));
        let fight = Some(Fight {
            on: true,
            ..default()
        });
        let fought = of(0.0, fight, false, false);
        assert!(!fought.only_fresh(false) && fought.only_fresh(true));
        assert!(!of(0.0, None, true, false).only_fresh(false));
        assert!(!of(FRESH, None, false, false).only_fresh(false));
        assert_eq!(of(FRESH, None, false, false), Moment::default());
    }
}
