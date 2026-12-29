//! What a table is set up with, in a game whose server has a catalogue of it (Bingle's ADR 0094):
//! who sits in each seat, more of them to choose from in the lobby, the other things in play, and
//! one thing in another's place. The catalogue names every option and its value, so nothing here
//! knows a game: what is picked goes to the server as the `options` of a new game, and the server
//! decides whether they make one.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

use crate::net::api::{GameInfo, SetupCatalog, SetupItem, SetupPreset};

/// The options that name who sits in the seats, and who else may be chosen in the lobby.
const SEATED: &str = "factions";
const POOL: &str = "faction-pool";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Picks {
    pub catalog: SetupCatalog,
    /// The tab shown: a catalogue tab's id, or empty for the maps.
    pub tab: String,
    /// Who sits in each seat, in seat order; none for one still to choose.
    seats: Vec<Option<String>>,
    /// More than the seats hold: the players choose among all of them in the lobby.
    spare: Vec<String>,
    /// The other items picked, by id. One that who sits here now keeps off the table (`offers`) stays,
    /// for when it may be had again, and is no part of the setup till then: read `added`.
    chosen: BTreeSet<String>,
    /// What the last shuffle dealt, which the next one replaces.
    dealt: BTreeSet<String>,
    /// What stands in a slot's place, by slot.
    swaps: BTreeMap<String, String>,
    /// What the layout seats when nothing else is picked.
    own: Vec<Option<String>>,
}

impl Picks {
    pub fn new(catalog: SetupCatalog, info: &GameInfo) -> Self {
        let mut picks = Picks {
            catalog,
            ..Default::default()
        };
        picks.fit(info);
        picks
    }

    /// What can sit in a seat.
    pub fn factions(&self) -> impl Iterator<Item = &SetupItem> {
        self.items().filter(|i| is_faction(i))
    }

    fn items(&self) -> impl Iterator<Item = &SetupItem> {
        self.catalog.tabs.iter().flat_map(|t| &t.items)
    }

    pub fn item(&self, id: &str) -> Option<&SetupItem> {
        self.items().find(|i| i.id == id)
    }

    /// The table is another layout: who sits stays as far as there are seats, and new seats take
    /// the spare ones, then the layout's own, then any.
    pub fn fit(&mut self, info: &GameInfo) {
        self.own = info
            .seats
            .iter()
            .map(|s| {
                self.factions()
                    .find(|f| f.name == s.label)
                    .map(|f| f.id.clone())
            })
            .collect();
        let n = self.own.len();
        if self.seats.len() == n {
            return;
        }
        let mut kept: Vec<String> = self.seats.drain(..).flatten().take(n).collect();
        while kept.len() < n && !self.spare.is_empty() {
            kept.push(self.spare.remove(0));
        }
        let others = self.own.iter().flatten().cloned();
        for id in others.chain(self.factions().map(|f| f.id.clone())) {
            if kept.len() == n {
                break;
            }
            if !kept.contains(&id) {
                kept.push(id);
            }
        }
        self.seats = kept.into_iter().map(Some).collect();
        self.seats.resize(n, None);
    }

    /// Who sits in the seat at `index`, in seat order.
    pub fn seated(&self, index: usize) -> Option<&SetupItem> {
        self.item(self.seats.get(index)?.as_deref()?)
    }

    fn sits(&self, id: &str) -> bool {
        self.seats.iter().flatten().any(|s| s == id)
    }

    /// Who may sit at this table: in a seat, or among those the players choose from.
    fn may_sit(&self, id: &str) -> bool {
        self.sits(id) || self.spare.iter().any(|s| s == id)
    }

    /// Whether this item can be had at this table: not beside one of the factions the catalogue
    /// says it is played without.
    pub fn offers(&self, item: &SetupItem) -> bool {
        !item.without.iter().any(|id| self.may_sit(id))
    }

    /// The other items picked that can be had at this table.
    fn added(&self) -> impl Iterator<Item = &SetupItem> {
        self.items()
            .filter(|i| self.chosen.contains(&i.id) && self.offers(i))
    }

    pub fn picked(&self, item: &SetupItem) -> bool {
        if is_faction(item) {
            self.may_sit(&item.id)
        } else {
            self.chosen.contains(&item.id) && self.offers(item)
        }
    }

    /// Picks the item with this id, or puts it back.
    pub fn toggle(&mut self, id: &str) {
        let Some(item) = self.item(id) else { return };
        if !is_faction(item) {
            if !self.chosen.remove(id) {
                self.chosen.insert(id.to_string());
            }
            self.dealt.remove(id);
        } else if let Some(i) = self.spare.iter().position(|s| s == id) {
            self.spare.remove(i);
        } else if let Some(seat) = self.seats.iter().position(|s| s.as_deref() == Some(id)) {
            self.seats[seat] = (!self.spare.is_empty()).then(|| self.spare.remove(0));
        } else if let Some(open) = self.seats.iter_mut().find(|s| s.is_none()) {
            *open = Some(id.to_string());
        } else {
            self.spare.push(id.to_string());
        }
    }

    /// Every seat has somebody to be.
    pub fn complete(&self) -> bool {
        self.seats.iter().all(Option::is_some)
    }

    /// More to choose from than seats: the players choose theirs in the lobby.
    pub fn has_pool(&self) -> bool {
        !self.spare.is_empty()
    }

    /// The slots that can be given something else at this table: those of who sits at it.
    pub fn slots(&self) -> impl Iterator<Item = &crate::net::api::SwapSlot> {
        self.catalog
            .swaps
            .iter()
            .flat_map(|s| &s.slots)
            .filter(|slot| self.sits(&slot.id))
    }

    /// What stands in this slot's place.
    pub fn swap(&self, slot: &str) -> Option<&str> {
        self.swaps.get(slot).map(String::as_str)
    }

    /// `choice` stands in another slot's place at this table, and so cannot in this one's.
    pub fn swapped_elsewhere(&self, slot: &str, choice: &str) -> bool {
        self.swaps
            .iter()
            .any(|(s, c)| s != slot && c == choice && self.sits(s))
    }

    pub fn set_swap(&mut self, slot: &str, choice: Option<String>) {
        match choice {
            Some(choice) if !self.swapped_elsewhere(slot, &choice) => {
                self.swaps.insert(slot.to_string(), choice);
            }
            Some(_) => {}
            None => {
                self.swaps.remove(slot);
            }
        }
    }

    /// How many are picked of those the shuffle deals, and how many are recommended: one fewer
    /// than the seats.
    pub fn budget(&self) -> (usize, usize) {
        let picked = self.added().filter(|i| i.budget).count();
        (picked, self.seats.len().saturating_sub(1))
    }

    /// Fills the seats still open, and deals others up to the number recommended, in place of
    /// what the last shuffle dealt. A faction that something picked is played without gets a seat
    /// only when no other is left. `below(n)` is a random number less than `n`.
    pub fn shuffle(&mut self, mut below: impl FnMut(usize) -> usize) {
        for id in std::mem::take(&mut self.dealt) {
            self.chosen.remove(&id);
        }
        let shunned: BTreeSet<&String> = self.added().flat_map(|i| &i.without).collect();
        let (mut last, mut free): (Vec<String>, Vec<String>) = self
            .factions()
            .filter(|f| !self.picked(f))
            .map(|f| f.id.clone())
            .partition(|id| shunned.contains(id));
        for seat in self.seats.iter_mut().filter(|s| s.is_none()) {
            let from = if free.is_empty() {
                &mut last
            } else {
                &mut free
            };
            if !from.is_empty() {
                *seat = Some(from.swap_remove(below(from.len())));
            }
        }
        let (picked, recommended) = self.budget();
        let mut pool: Vec<String> = self
            .items()
            .filter(|i| i.budget && !self.chosen.contains(&i.id) && self.offers(i))
            .map(|i| i.id.clone())
            .collect();
        for _ in picked..recommended {
            if pool.is_empty() {
                break;
            }
            let id = pool.swap_remove(below(pool.len()));
            self.chosen.insert(id.clone());
            self.dealt.insert(id);
        }
    }

    /// The options of a new game; none for the layout as it comes. A table of bots only has
    /// nobody to choose from a pool (`pool` false).
    pub fn options(&self, pool: bool) -> Option<Value> {
        let as_it_comes = self.seats == self.own
            && !(pool && self.has_pool())
            && self.added().next().is_none()
            && self.swaps_here().is_empty();
        (!as_it_comes).then(|| self.all_options(pool))
    }

    /// The options in full, as a saved setup keeps them.
    pub fn all_options(&self, pool: bool) -> Value {
        let mut out = Map::new();
        for item in self.added() {
            if item.value.is_empty() {
                out.insert(item.option.clone(), json!(true));
            } else if let Value::Array(list) =
                out.entry(item.option.clone()).or_insert_with(|| json!([]))
            {
                list.push(json!(item.value));
            }
        }
        let swaps = self.swaps_here();
        if let Some(option) = self.catalog.swaps.as_ref().filter(|_| !swaps.is_empty()) {
            out.insert(option.id.clone(), json!(swaps));
        }
        let seats: Vec<&String> = self.seats.iter().flatten().collect();
        out.insert(SEATED.into(), json!(seats));
        if pool && self.has_pool() {
            let all: Vec<&String> = seats.into_iter().chain(&self.spare).collect();
            out.insert(POOL.into(), json!(all));
        }
        Value::Object(out)
    }

    fn swaps_here(&self) -> BTreeMap<&String, &String> {
        self.swaps.iter().filter(|(s, _)| self.sits(s)).collect()
    }

    /// Takes on a ready-made or saved setup, on the layout it is for (`info`), in place of what
    /// was picked.
    pub fn apply(&mut self, options: &Value, info: &GameInfo) {
        let list = |option: &str| -> Vec<String> {
            options[option]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        };
        self.seats.clear();
        self.spare.clear();
        self.dealt.clear();
        self.fit(info);
        let known = |ids: Vec<String>, picks: &Picks| -> Vec<String> {
            ids.into_iter()
                .filter(|id| picks.item(id).is_some_and(is_faction))
                .collect()
        };
        let seats = known(list(SEATED), self);
        if seats.len() == self.seats.len() {
            self.seats = seats.into_iter().map(Some).collect();
        }
        self.spare = known(list(POOL), self)
            .into_iter()
            .filter(|id| !self.sits(id))
            .collect();
        self.chosen = self
            .items()
            .filter(|i| !is_faction(i))
            .filter(|i| {
                if i.value.is_empty() {
                    options[&i.option] == json!(true)
                } else {
                    list(&i.option).contains(&i.value)
                }
            })
            .map(|i| i.id.clone())
            .collect();
        self.swaps = self
            .catalog
            .swaps
            .as_ref()
            .and_then(|s| options[&s.id].as_object())
            .into_iter()
            .flatten()
            .filter_map(|(slot, c)| Some((slot.clone(), c.as_str()?.to_string())))
            .collect();
    }

    /// How many of a tab's items are picked, as its label says it: of the seats' tab, out of the
    /// seats there are.
    pub fn tally(&self, tab: &str) -> String {
        let Some(tab) = self.catalog.tabs.iter().find(|t| t.id == tab) else {
            return String::new();
        };
        let n = tab.items.iter().filter(|i| self.picked(i)).count();
        if tab.items.iter().any(is_faction) {
            format!(" {n}/{}", self.seats.len())
        } else if n > 0 {
            format!(" {n}")
        } else {
            String::new()
        }
    }

    /// Everything picked, those who sit first, in seat order.
    pub fn all_picked(&self) -> Vec<&SetupItem> {
        let who = self.seats.iter().flatten().chain(&self.spare);
        who.filter_map(|id| self.item(id))
            .chain(self.added())
            .collect()
    }

    pub fn preset(&self, id: &str) -> Option<&SetupPreset> {
        self.catalog.presets.iter().find(|p| p.id == id)
    }
}

pub fn is_faction(item: &SetupItem) -> bool {
    item.kind == "faction"
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn catalog() -> SetupCatalog {
        serde_json::from_value(json!({
            "tabs": [
                {"id": "who", "label": "Houses", "items": [
                    {"kind": "faction", "id": "owl", "name": "Owl", "option": "factions", "value": "owl"},
                    {"kind": "faction", "id": "elk", "name": "Elk", "option": "factions", "value": "elk"},
                    {"kind": "faction", "id": "cat", "name": "Cat", "option": "factions", "value": "cat"},
                    {"kind": "faction", "id": "bee", "name": "Bee", "option": "factions", "value": "bee"}]},
                {"id": "beasts", "label": "Beasts", "items": [
                    {"kind": "beast", "id": "wyrm", "name": "Wyrm", "option": "beasts", "value": "wyrm", "budget": true},
                    {"kind": "beast", "id": "imp", "name": "Imp", "option": "beasts", "value": "imp", "budget": true}]},
                {"id": "rules", "label": "Rules", "items": [
                    {"kind": "rule", "id": "fog", "name": "Fog", "option": "fog"}]}],
            "presets": [{"id": "big", "name": "Big", "game_def_id": "houses-4", "options": {}}],
            "swaps": {"id": "books", "label": "Books",
                "slots": [{"id": "owl", "label": "Night"}, {"id": "bee", "label": "Hive"}],
                "choices": [{"id": "day", "label": "Day"}, {"id": "dusk", "label": "Dusk"}]}
        }))
        .unwrap()
    }

    pub fn info(id: &str, labels: &[&str]) -> GameInfo {
        let seats: Vec<Value> = labels
            .iter()
            .enumerate()
            .map(|(i, l)| json!({"seat": i + 1, "color": "red", "label": l}))
            .collect();
        serde_json::from_value(json!({
            "id": id, "name": id, "seats": seats, "board": {"kind": "map", "positions": []}
        }))
        .unwrap()
    }

    fn picks() -> Picks {
        Picks::new(catalog(), &info("houses", &["Owl", "Elk", "Cat"]))
    }

    #[test]
    fn a_layout_as_it_comes_has_no_options_and_each_pick_is_one_of_its_option() {
        let mut p = picks();
        assert_eq!(p.options(true), None);
        for id in ["wyrm", "imp", "fog"] {
            p.toggle(id);
        }
        p.set_swap("owl", Some("day".into()));
        p.set_swap("bee", Some("dusk".into()));
        assert_eq!(
            p.options(true).unwrap(),
            json!({"factions": ["owl", "elk", "cat"], "beasts": ["wyrm", "imp"], "fog": true,
                   "books": {"owl": "day"}}),
            "a slot of who does not sit is left out"
        );
        for id in ["wyrm", "imp", "fog"] {
            p.toggle(id);
        }
        p.set_swap("owl", None);
        assert_eq!(p.options(true), None);
    }

    #[test]
    fn a_seat_left_is_filled_from_the_spare_ones_and_more_than_the_seats_make_a_pool() {
        let mut p = picks();
        p.toggle("bee");
        assert!(p.has_pool() && p.complete());
        assert_eq!(
            p.options(true).unwrap(),
            json!({"factions": ["owl", "elk", "cat"], "faction-pool": ["owl", "elk", "cat", "bee"]})
        );
        assert_eq!(p.options(false), None, "bots choose from no pool");
        assert_eq!(p.tally("who"), " 4/3");
        p.toggle("elk");
        assert_eq!(p.seated(1).unwrap().id, "bee");
        p.toggle("bee");
        assert!(!p.complete());
        p.toggle("elk");
        assert_eq!(p.options(true), None);
    }

    #[test]
    fn another_layout_keeps_who_sits_as_far_as_it_has_seats() {
        let mut p = picks();
        p.toggle("owl");
        p.toggle("bee");
        p.fit(&info("houses-4", &["Owl", "Elk", "Cat", "Bee"]));
        let sit = |p: &Picks, n: usize| -> Vec<String> {
            (0..n).map(|i| p.seated(i).unwrap().id.clone()).collect()
        };
        assert_eq!(sit(&p, 4), ["bee", "elk", "cat", "owl"]);
        p.fit(&info("houses", &["Owl", "Elk", "Cat"]));
        assert_eq!(sit(&p, 3), ["bee", "elk", "cat"]);
    }

    #[test]
    fn a_shuffle_fills_the_seats_and_deals_the_recommended_number_anew() {
        let mut p = picks();
        p.toggle("cat");
        p.shuffle(|_| 0);
        assert!(p.complete());
        assert_eq!(p.budget(), (2, 2));
        p.shuffle(|n| n - 1);
        assert_eq!(p.budget(), (2, 2), "in place of the last deal");
        p.toggle("wyrm");
        p.shuffle(|_| 0);
        assert_eq!(p.budget(), (2, 2));
    }

    #[test]
    fn a_saved_setup_comes_back_as_it_was() {
        let mut p = picks();
        for id in ["elk", "bee", "imp", "fog", "elk"] {
            p.toggle(id);
        }
        p.set_swap("bee", Some("dusk".into()));
        let saved = p.all_options(true);
        let mut q = picks();
        q.toggle("wyrm");
        q.apply(&saved, &info("houses", &["Owl", "Elk", "Cat"]));
        assert_eq!(q.all_options(true), saved);
        q.apply(
            &json!({"factions": ["owl"]}),
            &info("houses", &["Owl", "Elk", "Cat"]),
        );
        assert_eq!(
            q.options(true),
            None,
            "seats of another number are the layout's"
        );
    }

    /// The usual catalogue, its imp played without the bees, and without the cat.
    fn shy() -> Picks {
        let mut catalog = catalog();
        let imp = catalog.tabs[1].items.iter_mut().find(|i| i.id == "imp");
        imp.unwrap().without = vec!["bee".into(), "cat".into()];
        Picks::new(catalog, &info("houses", &["Owl", "Elk", "Cat"]))
    }

    fn offered(p: &Picks, id: &str) -> bool {
        p.offers(p.item(id).unwrap())
    }

    #[test]
    fn what_is_played_without_a_faction_is_offered_only_while_that_is_not_chosen() {
        let mut p = shy();
        assert!(!offered(&p, "imp"), "the cat sits here");
        assert!(offered(&p, "wyrm"));
        p.toggle("cat");
        assert!(offered(&p, "imp"));
        p.toggle("imp");
        assert_eq!((p.tally("beasts"), p.budget().0), (" 1".into(), 1));
        assert_eq!(p.all_options(true)["beasts"], json!(["imp"]));
        // The bees come to sit, and it is no part of the setup in any way.
        p.toggle("bee");
        assert!(!offered(&p, "imp") && !p.picked(p.item("imp").unwrap()));
        assert_eq!((p.tally("beasts"), p.budget().0), (String::new(), 0));
        assert!(p.all_picked().iter().all(|i| i.id != "imp"));
        assert_eq!(
            p.options(true).unwrap(),
            json!({"factions": ["owl", "elk", "bee"]})
        );
        // They leave, and it is as it was picked.
        p.toggle("bee");
        assert!(p.picked(p.item("imp").unwrap()));
    }

    #[test]
    fn a_faction_the_players_may_choose_in_the_lobby_keeps_it_away_too() {
        let mut p = shy();
        p.toggle("cat");
        p.toggle("bee");
        assert!(!offered(&p, "imp"));
        p.toggle("bee");
        p.fit(&info("houses-2", &["Owl", "Elk"]));
        assert!(offered(&p, "imp"));
        p.toggle("cat");
        assert!(p.has_pool() && !offered(&p, "imp"));
    }

    #[test]
    fn a_shuffle_deals_nothing_that_cannot_be_had_beside_who_sits() {
        for last in [false, true] {
            let below = |n: usize| if last { n - 1 } else { 0 };
            let mut p = shy();
            p.shuffle(below);
            assert_eq!(p.budget(), (1, 2), "the wyrm alone, beside the cat");
            // With the imp picked, neither the cat nor the bees are dealt while another is left.
            let mut p = shy();
            for id in ["cat", "elk", "imp"] {
                p.toggle(id);
            }
            p.seats.pop();
            p.shuffle(below);
            assert_eq!(p.seated(1).unwrap().id, "elk");
            assert!(p.picked(p.item("imp").unwrap()));
            // With none other left, a seat is filled all the same.
            let mut p = shy();
            p.toggle("cat");
            p.toggle("imp");
            p.shuffle(below);
            assert!(p.complete() && !p.picked(p.item("imp").unwrap()));
        }
    }

    #[test]
    fn one_thing_stands_in_one_place_only() {
        let mut p = picks();
        p.toggle("elk");
        p.toggle("bee");
        p.set_swap("owl", Some("day".into()));
        p.set_swap("bee", Some("day".into()));
        assert_eq!((p.swap("owl"), p.swap("bee")), (Some("day"), None));
        assert_eq!(p.slots().count(), 2);
    }
}
