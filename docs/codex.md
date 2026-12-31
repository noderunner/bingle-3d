# The codex: a game's book of reference

A game whose factions each have rules of their own can give its players a codex: one JSON file that
says what every piece, book, task and ability is and does, what the game's rulebook settles
about it, and advice. The client draws a seat's card from it: the card a click on a seat's plaque
opens beside the status board, and the page beside the card for whatever is clicked on it.

The client knows no game's words (Bingle's
[ADR 0124](https://github.com/noderunner/bingle/blob/main/docs/decisions/0124-the-server-says-what-things-are-clients-decide-how-they-look.md)):
the codex says what there is and how it hangs together, the position says how it stands now, and the
look says what it is drawn with. `src/codex.rs` reads it, `src/status_board/card_sheet.rs` says
what a card and a page have on them, and `src/status_board/card.rs` draws them.

## Where it is

It is a file of the game's assets on its server, named by the look:

```toml
[status.card]
codex = "guide/codex.json"   # GET /api/game-defs/{id}/assets/guide/codex.json
```

The client reads it once, when a game of that kind is opened, with no name and no key: anybody who
can reach the server may read a game's assets. **So nothing in it may be a secret, and nothing in it
may depend on the game being played**: one file serves every layout and every set of options. What
moves is in the position, and the codex says where (*Sections*, *Facts*).

A look without `codex`, or a server that does not have the file, leaves the card with the seat's
details alone (`ext.view.seats.<n>.details`, Bingle's ADR 0172), as it was before there were codices.

It is read as anything from a server is: at most 1 MiB and 4000 entries, a folio cut at 24
sections and whatever else one page lists at 200, every text one paragraph, cleaned of control
characters and cut at 2000 characters. A key the client does not know is passed over and a section it
cannot show is left out, so a codex may say more than an older client reads.

## The file

A made-up game, whose seats are houses:

```json
{
  "format": 1,
  "seat": "house",
  "page": "Rulebook p. {page}",
  "facts": [
    {"key": "price", "is": "cost", "label": "Cost", "note": "What one costs to hire now."},
    {"key": "might", "is": "strength", "label": "Might", "note": "The dice it rolls."},
    {"key": "left", "is": "stock", "of": "total", "label": "In the box", "note": "Still to come."}
  ],
  "lists": [{"key": "where", "title": "Where they are"}, {"key": "how", "title": "To hire one", "steps": true}],
  "kinds": {"Mercenary": "Mercenaries"},
  "entries": {
    "riders": {"name": "Riders", "is": "topic", "kind": "Class of piece", "words": ["They ride."]}
  },
  "folios": {
    "red": {
      "title": "House Red",
      "words": "Quick to strike, and slow to mend.",
      "sections": [
        {"id": "pieces", "title": "Pieces", "show": "pieces", "view": "pieces", "entries": ["knight"]},
        {"id": "books", "title": "Books", "show": "books", "view": "books", "of": 6, "entries": ["embers"]},
        {"id": "more", "title": "More", "show": "links", "entries": ["riders", "play"]}
      ],
      "entries": {
        "knight": {
          "name": "Knight", "is": "piece", "kind": "Monster", "piece": "knight",
          "printed": {"price": "2", "might": "3"},
          "rules": [{"name": "Charge", "timing": "Battle", "words": "It strikes first."}],
          "links": [{"title": "Books that change it", "entries": ["embers"]}],
          "rulings": [
            {"ask": "Does it strike first when it defends?", "say": "Yes.", "page": 12},
            {"ask": "And against another Knight?", "say": "Both strike at once.", "source": "Unofficial Ruling"}
          ],
          "tips": [{"say": "Keep two together.", "page": 14}]
        }
      }
    }
  }
}
```

### The book

| Key | Meaning |
|---|---|
| `format` | `1`. A client reads no codex of another format |
| `seat` | the key of a seat in the view (`ext.view.seats.<n>.<seat>`) whose value is the id of its folio |
| `page` | how a page of the rulebook is cited, `{page}` standing for its number |
| `facts` | the numbers the view gives of a piece (below) |
| `lists` | the lines of words the view gives of an entry: the `key` they are under, their `title`, and `steps` where their order matters, which numbers them |
| `kinds` | what a `kind` is called over several of it ("Mercenaries") |
| `entries` | the entries every folio can use |
| `folios` | one for each faction, by the id the view gives a seat |

### Folios and sections

A folio has a `title` and `words` (one or two lines, under the card's heading), its `entries`, and its
`sections`: the parts of the card, top to bottom.

| Key | Meaning |
|---|---|
| `id`, `title` | what it is called |
| `words` | what a section set `apart` says at the head of its page |
| `show` | how it is shown (below) |
| `view` | the list of the seat's view it shows: `ext.view.seats.<n>.<view>` |
| `table` | or a list of the view's own, by its path: `market.items` is `ext.view.market.items` |
| `detail` | or the pieces of one of the seat's details, by the detail's id |
| `entries` | what it shows where the position lists nothing: the card is whole before the game says anything |
| `note` | the key of what an item of its list says besides its state: `note` where it is left out |
| `of` | how many of what it lists a seat can have, where that is fewer than it lists: "3 / 6" |
| `apart` | it is a page of its own, reached by a button on the card, and not a part of the card |

The buttons to the pages set `apart`, and to every ruling, follow the card's last part: in its row
where that is a part of `links`, else under a rule with no title. A section whose `title` is empty is
set off by its rule alone.

| `show` | |
|---|---|
| `rules` | its entries' words, each on a plate: a faction's ability |
| `pieces` | a tile for each piece: its portrait, its name, its cost and strength, and a pip for each there is, lit for each that is out of the stock |
| `books` | a cover for each, bound shut until the position says the seat has it |
| `tasks` | a line for each, checked once the position says it is done, and the book that lies on it if it says one does |
| `held` | the pieces of a detail, with whose they are: captives |
| `links` | a button for each entry; link sections that follow one another share a row |
| `words` | each entry's first paragraph written on the card itself, on the look's parchment, and the look's picture for the entry (`[status.card.pictures]`) under it: a setup that ends "in the area with this glyph:" and the glyph |

**An item of a list is an object whose `id` is an entry's.** What else the client reads of it: `done`
(a book the seat has, a task that is met), the section's `note`, the `key` of every fact and every
list, `state`, where a piece is in a few words ("Available", "The Mill, The Ford"), shown under its
name on its page, and `tablet`, the book that lies on a task: `{"id": "embers"}`, or its `title` where the codex
has no entry for it. It is best to let the view's item ids be the codex's: then nothing has to be
translated, here or there.

### Facts

A fact is a number the view gives of a piece: `key` is where (in the item), `label` what it is
called, `note` what it means, and `is` what it measures, which says where it is shown.

| `is` | |
|---|---|
| `cost` | on the coin over a tile, and on a piece's page |
| `strength` | on the shield over a tile, and on a piece's page |
| `stock` | how many are left to place, of the number under `of`: the tile's pips |
| `lost` | how many are out of the seat's hands; their pips are marked |
| left out | a count, on a piece's page while it is more than none |

A value is a number, or words that begin with one: "7, one for each candle" written as
`7 — one for each candle` shows 7, and the rest is a remark on the piece's page. `3 + the enemy's`
shows `3+`. Words with no number show the entry's `short` for that fact (a few letters, such as `½`),
or a question mark.

### Entries

| Key | Meaning |
|---|---|
| `name` | and `brief`, the same in short for a button |
| `is` | `piece`, `book`, `task`, `ability`, or `topic` (anything else: a page of words) |
| `kind` | the line under its name: "Monster", "Book of House Red" |
| `piece` | the piece of the game whose portrait it has |
| `timing` | when it can be used |
| `words` | its rules, a paragraph each. The first paragraph of a book, a task or an ability is its rule as it is written, and is shown so, on the look's parchment; the rest follow as remarks |
| `rules` | its abilities by name: `name`, `timing`, `words`, and `lines` where it lists something, a line each, whose words before the first `: ` lead it |
| `printed` | the facts as its card prints them, shown while the position says nothing |
| `short` | a few letters for a fact that is a rule and no number |
| `lists` | the lines its card prints for the book's `lists`, by their keys (`{"how": ["Pay for one."]}`), shown while the position gives none: what the view says better has its place there and not among the `words` too |
| `links` | groups of other entries to read on to, each with a `title` |
| `rulings` | what the rulebook settles, and what is settled where it does not: what is asked (`ask`), the answer (`say`), and where that is from: its `page`, or for a ruling that is not the rulebook's a `source`, a few words shown where the page would be ("Unofficial Ruling"). A ruling has the one or the other; with both, the page is shown. `here` is how this game plays what a rulebook's answer leaves open, under a heading that says so; a ruling of its own with a `source` says it better, so that nobody's words stand under a page they are not on. They are shown in the order they are listed, and fold under *Rulings & errata* on the entry's page, and all of a folio's are together on a page the card leads to |
| `tips` | advice: `say`, and its `page` where it is the rulebook's |

**An entry is named** `riders` or `red/knight`: with a folio in front it is that folio's own; alone, it
is the own one of the folio being read, else the common one. So a common piece can lead to whichever
faction's book changes it.

## What the look gives

`[status.card]` in an appearance file (format 51, `appearance::StatusCard`) names the codex and the
pictures everything above is drawn with; a picture left out has something plain in its place.
`[status.card.pictures]` gives entries pictures of their own, by the names above: square for a book (on
its cover), a task or an ability (beside its name), and for a topic a picture as wide as its page,
which lies across the head of it: a map, a diagram.

A piece's portrait is the client's own drawing of the piece's model, as elsewhere on the status board.

`[status] page` (format 68) is the id of a section set apart that a click on the status board's
heading opens alone, in the card's place: what this table is played on and with, say. The heading is
lit under the pointer (`heading_hover`).

`[status.line]` (format 52, `appearance::StatusLine`) puts a line under the status board's heading,
two halves that each open a page of the codex alone, in the card's place: at the left the entry whose
id the view gives at `entry` (a path such as `map.0.id`, a number a place in a list), its words at
`name` and its picture from `pictures` by that id; at the right numbers of one of the view's maps
(`counts`, as `[[status.globals]]`), opening the section set apart whose id is `page`. The page is
read as the player's seat's, or a spectator's first seat's.

## Looking at it

`--card SEAT[,PAGE]` opens a seat's card at start, at a page of it: an entry by the names above, a
section that is `apart` by its id, or `rulings`.

```sh
./target/debug/bingle-3d --server URL --watch CODE --card 1,red/knight --frames 400 --screenshot card.png
```

A server that writes a codex should test it as a client reads it: every entry named by a section, a
link or the view is there, every `view` and `table` is a list the view has, and every look's picture
belongs to an entry.
