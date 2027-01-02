# The asset pipeline

Everything in `assets/` but the fonts is made here, by scripts, so it can be read in a review,
changed by a person or an agent, and made again (plan, decision 8).

```sh
bash scripts/assets.sh                 # every step (the table below)
bash scripts/assets.sh stones          # one step
bash scripts/assets.sh previews        # render the assets in Cycles, to look at
bash scripts/assets.sh piece_previews  # the same for the chessmen, checkers, Tak, cards, dice, discs and the rigged pawn
bash scripts/assets.sh garden_previews # the same for the garden, from where a player sits
bash scripts/assets.sh sanctum_previews # the same for the sanctum (SANCTUM_VIEWS=sanctum-seat,…)
```

The script runs Blender with no window (`--background`) on `blender/build.py`, which:

1. fetches each source in `sources.toml` into `target/asset-sources/` (once) and checks its
   SHA-256;
2. runs the steps asked for, each writing into `assets/`.

Commit what changes in `assets/` with the scripts that made it. A new file there must also be
listed in `src/assets.rs` (a test says so), which compiles it into the binary.

## Blender

Blender **5.3**, which `build.py` checks. The script finds it as `$BLENDER`, else `blender` on
`PATH`, else Flathub's `org.blender.Blender`:

```sh
flatpak install --user flathub org.blender.Blender
```

On the maintainer's machine it runs on the host, not in the toolbox: Flatpak's Blender sees the
NVIDIA GPU there, and Cycles renders the previews with OptiX. Its sandbox has its own `/tmp`, so
the scripts read and write only inside the repository (`target/` for what is not committed).

Blender's Python brings what the steps use: numpy, OpenImageIO (reading and writing images),
zstandard (KTX2) and tomllib. Nothing is installed into it.

## The steps

| Step | Makes | From |
|---|---|---|
| `environment` | `environment/room_{diffuse,specular}.ktx2`: the room's light for Bevy's `EnvironmentMapLight` | an HDR panorama, graded for a table top (the floor below the horizon made the dim table the board stands on, colors at half saturation), then GGX-filtered per roughness level, and irradiance from spherical harmonics |
| `woods` | `textures/wood/<wood>_{albedo,normal,arm}.jpg`: three board woods (teak, walnut, cherry), pale maple, and the table's felt | scanned wood and cloth, resized |
| `stones` | `models/stone.glb`, `textures/stone/{slate,shell}_albedo.jpg`, polished minerals for colored stones: `textures/stone/{lapis,jasper,tiger_eye,black_slate}_albedo.jpg`, and two polished marbles for pieces cut flat (a disc, a ring): `textures/stone/marble_{white,black}_albedo.jpg` | the stone's profile, turned; the colors drawn with numpy (the minerals in `minerals.py`, numpy alone, so they can be tried outside Blender: lapis's cloud, calcite and pyrite flecks, jasper's veins, tiger's eye's bands and silk, slate's layers). A marble is the same again every 64 mm both ways (its noise goes round the texture's edges), so a material lays it side by side with itself (`metres = 0.064`) and a piece mapped in metres is cut from it at its real size: white with soft grey veins, black with crisp white ones, each vein an even width along its length |
| `engraving` | `textures/engraving/glyphs_{albedo,normal}.png`: the coordinates' glyphs as cuts in wood, an atlas of 8 × 5 cells | each glyph of Fira Sans set as a Blender text object and rendered from above in Cycles; the cut's color (walls darkening to its bottom) and its walls' slopes worked out from that shape |
| `surfaces` | `textures/garden/*`: what the garden is made of, but its leaves and its water | scanned surfaces resized as the woods are (tatami, hinoki, linen, moss, cut stone, bark, a bamboo fence, the rocks' own); and, drawn with numpy, the raked gravel (a scan of gravel with a furrow's shape laid over it) and a bamboo cane |
| `leaves` | `textures/garden/{maple,bamboo,pine,shrub}_albedo.png`: sheets of sprays cut out (PNG with alpha), for the cards the garden's trees and bushes are made of | each spray modelled leaf by leaf, every leaf folded along its midrib, and rendered from above in Cycles in its own color, darker where others lie over it. Graphics cards round differently, so a sheet made on another differs in its last bit |
| `water` | `textures/garden/water_ripples.png`: how still water slopes in a light air (red, green), and the web of light it gathers on its bed (blue) | drawn with numpy: rays sent down through that surface, bent as its slope bends them, and counted where they land |
| `tableware` | `models/bowl.glb`, `models/bowl_stones.glb`: a turned bowl, and the heap of stones in it | the bowl's profile, turned; the board's stone with few triangles, three dozen of them heaped |
| `chessmen` | `models/chess/{king,queen,bishop,knight,rook,pawn}.glb`: a set of chessmen of the usual pattern, the king 46 mm tall | five turned from profiles written in `chessmen.py`, with what a lathe cannot do added after (the rook's battlements, the queen's coronet, the cut in the bishop's mitre, the king's cross); the knight's head from an outline of its side, given a carved head's thickness, with a mane, an eye and a mouth cut in |
| `rigged` | `models/rigged_pawn.glb`: the chessmen's pawn with a skeleton of three joints (`root`, `body`, `head`) and three animations (`idle`, a 4 s loop; `arrive`, 1 s; `spin`, 1.2 s); `models/rigged_disc.glb`: the disc of two sides (its parts `light`, its upper half, and `dark`) with three joints (`root`, `body`, `top`) and two animations (`idle`, a 3 s loop; `turns`, 0.6 s); for the showcase and the client's tests | `chessmen.make("pawn")` and `discs.disc()`, each vertex weighted to the joints by its height; each animation an action of its own on an NLA track, exported by name (*A rigged piece*) |
| `checkers` | `models/checkers/{man,king}.glb`: a wooden draughtsman, and a king, which is two | a profile turned, its edge milled |
| `tak` | `models/tak/{flat,wall}.glb`: a square block lying flat, and the same block on its edge (Tak's capstone is the chessmen's pawn) | a box with its edges eased |
| `fences` | `models/fence.glb`, `models/bowl_fences.glb`: a slender rail of wood 90 % of a 28 mm cell's side long, so the squares' corners show between fences (Fendo's), and a heap of them for the bowl | a box with its edges eased; the heap plain boxes dropped every way |
| `tiles` | `models/tile_hex.glb`: a hexagonal tile of wood laid over one cell of a hexagonal board (Courtfall's terrain), a little narrower than a 28 mm cell across its flats, so the board's lines show round it; its points to the far and near sides, as the client's cells' are | a hexagonal prism with its edges eased |
| `move_tiles` | `models/move_tile.glb`: a tile of wood 64 mm by 70 mm and 4.5 mm thick, on which the client draws a move card (its grid, its stamped squares, its name); `textures/stamp/square_albedo.png`: a square stamped in ink on wood, its alpha the ink's cover | the tile's outline with its corners rounded, extruded, its top and bottom edges eased; the stamp drawn with numpy: a square with a ragged edge, the ink thinner in places and the wood's grain showing through in specks |
| `playing_cards` | `models/card.glb`: a blank playing card with a place on each side for a picture; `textures/cards/back_albedo.jpg`: a back for it | the card's outline, its `face`, `back` and `edge` each a part; the back drawn with numpy |
| `card_faces` | `textures/cards/faces/<suit>_<rank>_albedo.png`: the faces of the usual deck's 52 cards (`spades_a`, `hearts_10`, `clubs_k`), and the 16 a deck numbered from 1 to 13 has in place of its aces and courts (`spades_1`, `hearts_13`), 640 × 896 | drawn with numpy: a suit is an outline of curves, a rank is lettered in Fira Sans (set by Blender, turned into triangles), a court card has a crown, a coronet or a plumed cap in a frame, an 11, a 12 and a 13 their figure, large, between two suits; the outlines are filled on a grid four times as fine and averaged down |
| `dice` | `models/die.glb`: a die of six sides; `models/die_blank.glb`: the same with no pips, for a look's pictures of its sides | a cube with its edges rounded, a ball cut out of it for each pip (`body` and `pips` are its parts); the blank one the cube alone (`body`) |
| `chess_clock` | `models/chess_clock.glb`: a chess clock 160 mm long (a travel set's, as the boards are), its front leaning back with an analog face at each end and an amber lamp under each, and a button on top over each | primitives, no source: the case's side outline along its length, its edges eased; on it the dials, their sixty marks, a brass bezel round each dial and lamp, and the lamps (the node `case`, its parts `frame`, `face`, `marks`, `bezel`, `lamp_left` and `lamp_right`). Unlike the other models, each part that moves is a node of its own about its pivot (`hour_`, `minute_`, `second_`, `flag_` and `button_` with `left` or `right`): a hand or flag points to the twelve and turns about its node's z, a button goes down its node's y |
| `discs` | `models/disc.glb`: a disc 15 mm across and 3.6 mm thick, light on one side and dark on the other, its faces flat and its edges sharp, and `models/disc_large.glb`, a turned one 24 mm across and 4.4 mm thick to fill a square (Othello's); `models/ring.glb`: a ring 25 mm across and 4 mm tall (a disc lying inside it stands not much lower) that a disc lies inside, flat on top with sharp edges | each turned from a profile: the small disc and the ring as cut from a slab, their edges only just broken (0.12 mm, which still catches the light), the large disc's faces dished inside a rim and its edges rounded; a disc's faces with the half of the edge beside each are its two parts, `light` (up, as it lies) and `dark`; the ring's are `piece` and `trim`, a band 1 mm wide round each edge of its top (the outer and the hole's) and 1 mm down the wall, for a metal |
| `bags` | `models/bag.glb`: a cloth pouch 11 cm across and 10 cm tall that a game's pieces are drawn from, full, tied closed with a drawstring in a bow at the front, its two ends hanging onto the table | a profile turned, then slumped a little and gathered into thirteen uneven pleats, deepest at the neck where the string pulls and in the ruffle over it; the string a tube once round the neck, a bow of two loops, and two knotted ends down the belly (`cloth` and `cord` are its parts) |
| `pointer` | `textures/pointer/pointer_albedo.png`: the mouse pointer (`src/cursor.rs`), an arrowhead of brushed metal seen from above, with a thin dark rim and a soft shadow so that it is seen on any board; 384 texels each way, eight for each logical pixel it is shown at | `sculta/pointer.sculta`, the shape, in [Sculta](https://github.com/wrong-nebula/sculta) 0.4.7 (which this step, `slab_button`, `grab_hand`, `loading`, `garden` and `sanctum` need: `$SCULTA`, else `sculta` on `PATH`); its metal and its light in Cycles, where the lights hang so that each flat facet shows one spot of them |
| `slab_button` | `models/slab_button.glb`, `slab_coin.glb`, `slate_tablet.glb` and `wheel_button.glb`: the button that lies on a board in a headset (`src/slab_buttons.rs`), 44 mm each way, its parts `body` (the block, with a square field sunk in it) and `trim` (the band round the field and the studs on its corners, drawn in the seat's paint), made longer by the client for words; the coin a cost is on, 14 mm across; `slate_tablet.glb`, the tablet that lies in a slate and is written on (`src/stone_slate.rs`), its parts the button's, made as wide and as deep as it is wanted by the client; and `wheel_button.glb`, the button a wheel lies in on a slate in the air (`src/wheel_slate.rs`), 56 mm across, its parts `body` (the boss, a dish 41.6 mm across sunk in it) and `trim` (the band round that, the claws and the studs) | `sculta/slab_button.sculta`, `sculta/slab_coin.sculta`, `sculta/slate_tablet.sculta` and `sculta/wheel_button.sculta`, the shapes, in Sculta; joined and shaded smooth in Blender. No textures: the client gives them their materials |
| `grab_hand` | `models/grab_hand.glb`: the hand that takes hold of figures in a headset (`src/grasp.rs`), a right hand as large as a real one, its fingers straight, its wrist going on a little way up the arm, where the client has it fade out; a left one is made of it by the client | `sculta/grab_hand.sculta`, the shape, in Sculta, whose joints are those the client binds it to (`src/grasp/skeleton.rs`; a test compares them); smoothed and made lighter in Blender. No textures and no skeleton in the file: the client gives it both |
| `loading` | `textures/loading/table_albedo.jpg`: the picture of the loading screen (`src/loading.rs`), 2560×1440: an old box of games open on a table at night, a small world of tiles risen out of it, and pieces, dice and stones carried round it by a stream of sparks. What matters is in the middle, so that a window of any shape may cut its sides or its top off, and its foot is dark, for the words over it | `sculta/loading_box.sculta` and `sculta/loading_world.sculta`, the box and every tile, in Sculta; the pieces are the client's own models, the woods the `woods` step's. Lit and rendered in Cycles, then finished with numpy: the glow of what is bright, the film's curve, darker corners, a little grain. A minute and a half on a graphics card; `LOADING_DRAFT=0.4` renders a small rough one into `target/asset-previews/loading.jpg` instead |
| `garden` | `environments/garden.glb`: the whole garden, one file | modelled in `garden.py` with the helpers of `meshkit.py`: the ground and where the pond and the gravel end (`yard.py`), the water and what is in it (`water.py`), the trees and bushes (`foliage.py`). The trunks and limbs (`sculta/maple.sculta`, `sculta/pine.sculta`) and the stones round the pond (`sculta/river_stones.sculta`) are made in Sculta; the rocks are a scanned set, made lighter. What moves carries how far it does in its second texture coordinates |
| `garden_light` | `environment/garden_{diffuse,specular}.ktx2`: the garden's light; `textures/garden/pond_reflection_albedo.png`: what stands round the pond, for its surface to give back | Cycles renders the garden from just above the table, all the way round, under the sun that `assets/environments/garden.toml` gives the client and a photograph of a sky (pure sky, no ground), turned to put its sun where the garden's is, with the sun itself clipped out; that panorama is filtered as the room's photograph is. The pond's picture is rendered from the point the file's `[reflection]` names, without the platform and what lies in the water. The sky the client draws is not made here but by the client (`src/clouds.rs`) |
| `sanctum_surfaces` | `textures/sanctum/*`: what the sanctum is made of | scanned flagstones and ashlar resized as the garden's are, a little less colored; and, drawn with numpy, fifteen book spines and the pages' edges on one picture (leather, raised bands, gilt lines, a label), a window's lead cames in diamonds (PNG with alpha, cut out), soft mist that repeats (its thickness in alpha) the moonlight seen in the air (bright down its middle), dark stone worked with a point, for what is carved, the skin of a tentacle and of its suckers, pale so that a paint colors them, and what the old books on the tomb are made of: creased leather, the edges of leaves, and two leaves written in no alphabet (`sanctum_books.py`) |
| `sanctum` | `environments/sanctum.glb`: the whole sanctum, one file | modelled in `sanctum.py` with the helpers of `meshkit.py`: a groin vault of two barrels, its ribs, walls with windows cut through them (`triangle_fill` with the windows as holes, then made thick), a roof over all that keeps the moon out but at the window, the round table, the stool each seat is given, the carved pedestal and the seat with a living tentacle for its back, slime hanging about it, that a game may have in their place (`sanctum_stone.py`), a hearth built into a wall with a fire of tongues that the client moves (`sanctum_hearth.py`), a ring of candles on chains, candlesticks, braziers, cases of shelves with three sets of books stood in them by turns, the door, the tomb with candles and old books on it (`sanctum_books.py`, their shapes `sculta/old_books.sculta`, in Sculta), the windows' glass and leading, the moonbeam's cards and two sheets of mist |
| `sanctum_light` | `environment/sanctum_{diffuse,specular}.ktx2`: the sanctum's light | as the garden's: Cycles renders the sanctum from just above the table, lit by the moon and the lamps of `assets/environments/sanctum.toml` at the same strengths (a value of 1 is `intensity` cd/m², so `lumens / intensity` watts), with a black world and the mist and moonbeam left out, and that panorama is filtered |
| `previews` | `target/asset-previews/*.png`, not shipped | Cycles, with the materials of `assets/appearance/hex.toml` |
| `piece_previews` | `target/asset-previews/{chess,checkers,tak,blooms,fendo,cards-dice,discs,rigged,…}.png`, not shipped | Cycles, each piece made as its step makes it, in the materials its appearance file gives it (the card, the die and the disc in their generic look, `src/look.rs`, with two of the usual deck's faces); `rigged`, a sheet of the rigged pawn bound to its skeleton: at rest, then each animation at its start, its middle and its peak (the key furthest from rest), each labelled with its animation and frame; `PIECE_VIEWS=chess,tak` renders only those |
| `garden_previews` | `target/asset-previews/garden-*.png`, not shipped | Cycles, the garden from the client's camera at a few places, and from high above (`GARDEN_VIEWS=garden-seat,garden-plan` renders only those) |

The sounds (`sounds/{tick,thump,key,tock,cheer,groan,roll,rise,taken}.ogg`) are not Blender's: `python3
assets-src/sounds/sounds.py`, on the host, synthesises them (wood's modes, decaying sine waves
over a burst of noise; a breath of air as noise through a filter that opens and closes; a crowd
as a score of voices, each a buzz through a vowel's formants, with
applause and a little of a hall; with Python's standard library) and encodes them as Ogg Vorbis with
ffmpeg, bit-exactly, so the same script makes the same files.

The places' ambience (`sounds/ambience/{garden,sanctum}.ogg`) is recorded, not synthesised:
`python3 assets-src/sounds/ambience.py`, on the host, fetches the CC0 recordings that
`sources.toml` lists under `sounds/` (Freesound's own Ogg of each, checked by SHA-256), cuts a
stretch of each, filters it with ffmpeg (farther off, its loudest moments held down), mixes them
at their levels and crossfades the mix's last seconds into its first, so it loops with no seam.
Mono Ogg Vorbis at 32 kHz, a few hundred kilobytes each. Its levels and its seam are printed, and
`ambience::tests` checks them as the client decodes it; nobody but a person can say how it
sounds.

The places' music (`sounds/music/sanctum.ogg`) is composed and synthesised, nothing in it recorded:
`python3 assets-src/sounds/music.py`, on the host, with numpy and ffmpeg. The score is data at the
head of its second half (chords, a bass, a motif, a lament), the instruments are functions over it,
and each is laid on a stem of its own, brought to its level in `PIECES` and heard partly through a
hall; `--stems` writes each by itself into `target/sounds/` too. It is made on a buffer that runs on
from its end into its start, the hall with it, so it has no seam. Stereo Ogg Vorbis at 32 kHz, some
two megabytes for four minutes, made in under a minute. Its level and its seam are printed, and
`music::tests` checks them as the client decodes it.

How the client reads them:

- **Woods** are mapped by position, in metres (`look::world_uvs`), so a wood's texture must be
  seamless and its real size known (`look::WOODS`), with the color an oil finish gives the raw
  veneer that was scanned. Its normal map is read three times finer than its color, for the
  pores a close look sees. `arm` is ambient occlusion, roughness and metalness in red, green and
  blue, as glTF reads them.
- **Textures** are JPEG, and the client makes their mipmaps when they load
  (`src/textures.rs`); a color texture's name ends in `_albedo`, which is how it is read as
  sRGB.
- **Models** are glTF, in metres, made for a 28 mm cell; the first mesh is used. The client
  reads how low and how high a model reaches from its file (`assets::model_span`): a piece is
  stood by its foot, and what is on it in a stack is raised by its height, so nothing else
  says how tall it is. The pieces here are centred on their middle. One with a face (a knight)
  looks to the far side of the table, +y in Blender: the client turns it for its seat.
- **A model of several parts** (a card's face, back and edge; a die's body and pips; a disc's
  light and dark sides; a ring and its trim) has a
  material slot for each and is exported with them (`meshkit.export_glb(…, materials=True)`),
  so each part carries a name: the client gives each name a material (`props::spawn`).
- **Materials** are not in the models: an appearance file (`assets/appearance/*.toml`) or the
  generic look (`src/look.rs`) says what each thing is made of, and the previews read the same
  file. A piece's first part is its seat's material; a part after it is what the piece's look
  gives it (`parts`), or its seat's look (`seats.<word>.parts`: a trim that is gold on one
  seat's pieces and silver on the other's), or else the piece's own material. A metal is a
  material with `metallic` (and no color but its `tint`, which is what it reflects).
- **A material may be drawn flat**, as a cel is inked (look format 10): `shading = "toon"` cuts
  the sun's light on it into a few hard bands (`bands`, 2 to 8, 3 without) over the sky's and
  the room's, with no shine, and `shade` (0 to 1, 0 without) is how much of the sun the darkest
  band still has; its shadows fall on it as on anything. `shading = "unlit"` is exactly its
  color whatever the light, so it may look pasted on. So a figure painted in flat inks need not
  carry a normal or a roughness map, which only work against the look. The previews
  (`matlib.py`) draw either as any other material: see one in the client (`--showcase`).

## The pictures on the games' cards

The main screen shows each game by a picture of it in play, a PNG in `pictures/cards/`. The client draws them, with
the code that lays a table, so they are made with a script of their own and not with Blender:

```sh
python3 assets-src/card_pictures.py            # the games whose look has changed since
python3 assets-src/card_pictures.py --all      # every game
```

It runs a Bingle built from the checkout beside this one, which says where each game's pieces stand, and this
client against it (`--card-pictures`), in a window on a machine with a graphics card. It makes each picture a PNG of
256 colors with ffmpeg (440 pixels a side, about 90 kB), names it in the game's look (`[card.pictures]`) and in
`src/assets.rs`, and writes down in `card_pictures.json` what it was drawn from. Games that look alike share a file,
and a picture that comes out as it was is left alone, as is one made otherwise that a look names (no PNG in
`pictures/cards/`).

**Run it when `cargo test -- picture_record::` says so**: a game with a look has no picture, or its look, one of the
models or textures that names, or how the client draws a picture (`DRAWN`) has changed. A test cannot see a position
changed in Bingle: name the game then. A game with no look of its own goes into `appearance/standard.toml`.

For looks in private folders, `--looks DIR... --record FILE`, each a folder as the client reads one, and
`--tags` for the Bingle that has their games.

## A piece

A game's appearance file (`assets/appearance/*.toml`) names a model for each kind of piece, by
the id the game gives it, and how it `stands`: `loose` (a stone: turned any way, leaning a
little), `upright` (a turned piece), `square` (a block set down by hand: square to the board, a
quarter turn any way, a little askew and a little aside of the middle, so a stack's blocks do
not line up), `forward` (a piece with a face, looking across the board from its seat's side, as
a chess knight does), `front` (a figure, looking at the seat in front, the player's, whoever's
it is and wherever it stands; look format 50) or `fitted` (a tile: true to the board, never
turned). A kind it does not name is the generic stone. A seat's
pieces are all of that seat's material, unless a piece has a `material` of its own.

A piece may have **a dark line round it**, as a comic or a cel inks one, drawn by the client
(look format 12): `outline = { width = 0.0004, color = [0.02, 0.02, 0.025] }`, the width in
metres at the model's own size (so a piece drawn larger has a line in proportion; above 0 and at
most 5 mm), the color sRGB as a material's `tint`. The client draws the model again a little
larger and inside out, with its normals averaged where faces meet, so a hard edge opens no gap
and nothing in the model is needed for it (`src/outline.rs`). **A model need not carry a line
of its own**: a shell of its own, pushed out and turned inside out in a black material, can be
dropped from it once its look asks for `outline` (it relied on a `StandardMaterial` culling back
faces, which the look never promised). A part turned inside out has no line drawn round it, so
a model that keeps its own shell may still be outlined.

A piece is mapped in metres from every side, with the finer second set (`meshkit.box_uv(…,
detail=True)`), so it can be made of a wood; each kind from its own place in the wood
(`offset`). **A mesh cut with a boolean is put in order after** (`meshkit.boolean` does it,
with `meshkit.settle`): the cut leaves its vertices in whatever order its threads finished, and
the file would differ from run to run.

## A rigged piece

A piece may have a skeleton, whose animations the client plays as it stands, arrives and acts
(`src/rig.rs`): a look names which animation plays at which moment, by its name in the file
(`clips`, look format 11). Such a model must:

- **be one mesh bound to one skin**, its first mesh (the one the piece draws), with at most 64
  joints and at most 4 joints to a vertex (one set of `JOINTS_0`/`WEIGHTS_0`); its other parts,
  if any, bound to the same skin;
- **have its skeleton at the model's origin**: the mesh and everything above it in the file
  neither moved, turned nor scaled (an armature applied, its object at the origin), and its
  joints all under **one root joint**;
- **stand at rest in the pose a plain model would**: the rest pose is what is drawn when nothing
  plays (a ghost, a piece under a stack, *Still pieces*), and what the client measures the
  piece's height and foot by;
- **not move its root** in any animation: the client moves the piece; a skeleton moves only
  under it. An animation that loops (`stands`) ends where it starts, and reads well started
  anywhere in it: pieces of a kind each start it at a place of their own (#191);
- **export each animation by the name a look uses**: an action of its own on an NLA track,
  exported with `export_animation_mode = "NLA_TRACKS"` and sampled (`rigged.py`);
- **key a pose in each bone's own axes**: a pose bone turns and stretches about its own, not
  the scene's, and a bone runs up its own Y, so a bone standing upright turns about the table's
  up by its Y and leans by its X or Z (`rigged.py`'s `lean` and `stretch`, #183). The
  `rigged` preview sheet (`piece_previews`) shows a clip keyed the wrong way: a head tipped
  over where it should turn.

The moments are `stands` (looped while it stands), `arrives` (once, when it is put on the
board), `moves` (once, when it moves), `taken` (once, as it is carried off to a tray, or as it
is taken off the table, where it stood: the client then shrinks it away, so a clip that ends
with the figure gone into its base reads as its end), `turns` (once, as a piece of two sides
lands turned over), `rises` (once, as it rises out of a portal), `calls` (once, as one of its
color rises where it stands), `fights` (once, on every piece where a battle's dice are thrown),
or the id of an action of the game (once, on the piece that does it, or on each of the acting
seat's pieces that has the clip when the action names none: a Devour). **A moment is short**:
under a second and a half, faded into and out of (`rig::FADE`).

**A piece of two sides may have a skeleton** (#177): both its halves (its model's first two
parts) bound to the one skin, one set of clips for the kind whichever side is up. It never lies
upside down: turning it over swaps its halves' materials, so a clip moves the same halves either
way. A moment given while it turns over plays as it goes, the skeleton turning with it.
**A die may not** (`clips and a die`): it lies turned to show a stack's count, its model's up
any of six ways, so a clip made upright would play on its side; and a die counts, it does not
act.

## A card and a die

- **The card** lies face up about the origin, its top to the far side of the table. A side's
  picture fills it: **any image of 5 to 7, as a JPEG or a PNG**. On the face the picture's top
  is the card's top; the back is mapped the other way across, so its picture reads rightly when
  the card is turned over about its long axis (`props::card_lies`). The client reads no SVG: one
  is made a PNG or a JPEG first (Blender's own SVG import reads filled shapes, but no text and
  no strokes, so it will not do for a card in general).
- **The usual deck's faces** (`card_faces.py`) are such pictures, one for each of its 52 cards:
  the card's paper with the face printed on it. With them, for **a deck numbered from 1 to 13**
  in the same suits, the 16 it has where the usual one has its aces and courts: a 1, which is
  an ace with 1 in its corners, and an 11, a 12 and a 13, which are number cards whose suits
  are not counted out (twelve and thirteen of them cannot be told apart across a table): each
  has its figure, large, between two suits where a two has its own. The client finds one by
  the suit's symbol and the rank's label, as the server gives them (`props::standard_face`);
  a card of any other deck has no picture here. The step also lays them all on one sheet to
  look at, `target/asset-previews/card-faces.png`. A PNG, since a JPEG rings round flat ink
  on flat paper; the 68 are 1.3 MB together. There are no jokers: no game deals one yet.
- **The die** has 1 up and 6 down, 2 towards the player and 5 away, 3 to the right and 4 to
  the left, as dice are made; `props::die_showing` turns it to show a number. The blank die
  lies the same way: the client lays a look's picture of a side on that side's flat
  (`props::die_picture`).
- Their generic looks are in `src/look.rs` (`paper`, `card_side`, `die`, `pips`), which
  `piece_previews.py` repeats.

To look at any of these in the client, which draws a face from one side only:

```sh
cargo run -- --showcase --view 15,38,0.5 --frames 200 --screenshot showcase.png
cargo run -- --showcase --card-face my-face.png --view 0,62,0.22,0,0.11   # a picture on a card
```

`--showcase` lays every piece model the appearance files name on the table, in each material it
is given, with the dice and a few cards (four of the usual deck face up, one face down and a
pile), and beside the chess clock a large knight in each way light may fall on a material (as
on anything, toon, unlit, from the clock out); `--view`'s last two numbers aim the camera at a
place on the table.

## An environment

A place to play in (`src/environment.rs`) is two files: `assets/environments/<id>.toml`, which
is the client's (its sun, sky, mist, camera, cushions and **materials**), and a model the
pipeline makes.

- **The model is one glTF file with no materials of its own.** Each mesh's material slot is only
  a name; the TOML file says what that name is made of (`look::MaterialSpec`), and the client and
  the pipeline both read it (`matlib.py` builds the same material for Cycles). So a look is
  changed by editing data, and a preview shows what the client will.
- **The table top is at height 0 with its middle at the origin**, in metres. In Blender x is to
  the player's right, y away from the player, z up.
- **Things that repeat share a mesh** (`meshkit.instance`, `garden.put`): the client draws each
  mesh's copies in one batch. The garden is about 117,000 triangles in 77 meshes.
- **Texture coordinates** are the mesh's own. A material with `metres` expects them in metres
  (`meshkit.box_uv`, or a floor mapped from above); a `wood` also needs the finer second set
  (`box_uv(..., detail=True)`). Every mesh needs some, for its tangents.
- **A face is seen from one side** in the client, though Cycles shows both: check the winding
  of anything flat (a card, a fence) in the client's own screenshot.
- **The cushion** is one node, standing on z = 0 about the origin; the client lays one out for
  each seat (`[seating]`). `garden.seats` lays two out for the previews.
- **The light is made from the model**, so run `garden_light` after `garden` when what is seen
  from the table changes much. Its Cycles render is noisy, so its files' bytes differ from run
  to run; the other steps give the same bytes each time.

To look: `bash scripts/assets.sh garden_previews`, then the client,
`--environment garden --view 60,15,2 --frames 200 --screenshot garden.png`.

## Adding a source

Only CC0 sources, so the client can ship what is made from them with no conditions. Add an entry
to `sources.toml` with the file's URL and SHA-256 (`sha256sum` it once downloaded), the asset's
name, page and authors, and a line to `assets/CREDITS.md`.
