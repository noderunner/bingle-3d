# A headset's frame: where it goes, and the way to 90 a second

A headset at 90 Hz is due a picture every 11.1 ms. Its runtime needs some of that for itself (to place
the picture as the head moves, and to encode it when it is streamed), so the client should be done in
about 9.

## How it was measured

With no headset: Monado's OpenXR runtime with its simulated one, paced faster than any frame so that it
holds nothing back, on an RTX 2080 Ti and a Core i9-9900K. Both eyes at 2644 × 2644, which is what
SteamVR asks for a Steam Frame on that card (its panels are 2160 × 2160); the head held still at a seat
in the sanctum, a board of 71 pieces, the figures moving. A frame's time is the time from one to the
next, the median over some seconds.

**What this does not show**: the runtime's own share on a real headset, a head and hands that move, and
the processor of any other machine. Two traps, for whoever measures it again:

- Monado paces a client by how long its frames took to draw *and* to be finished by the graphics card,
  one after the other, so one that does both at once (`pipelined`) looks no faster.
  `U_PACING_APP_USE_MIN_FRAME_PERIOD=1` for its service turns that off.
- At 300 × 300 an eye the graphics card has next to nothing to do: what is left is the processor's.

## To measure it again: `--telemetry FILE`

`--telemetry FILE` (README, *Building*) writes down every frame: what it took, what the headset's display
gave it and how many pictures were missed, the game's own work, and every pass on the processor and on the graphics
card. Its last line says the median, the slowest hundredth and the worst frames with what took longer in them.
In a headset the head of the file has the size of an eye's picture and the `--vr-trade` it ran with, so that two
files can be set side by side:

```sh
bingle-3d --vr --vr-trade cascades=2 --telemetry cascades.jsonl
jq -c 'select(.kind == "summary") | {median, slowest_1_percent, over, passes}' cascades.jsonl
```

- Play until the table has been seen for a minute, then quit from the menu: the summary is written as the client
  ends. The frames under a loading screen are in the file and not in the summary.
- A frame that is `over` with no pass longer than usual waited for something else: the runtime, the system, or
  the drawing's own preparation on the processor, which Bevy does not time as a pass.
- **The option itself costs 0.15 ms a frame**: 3.49 ms with it (3.485 to 3.490) and 3.33 without (3.308 to 3.352),
  three runs of 3000 frames each by turns, of `--showcase` at 1280 × 720 with `--max-fps 0` on an RTX 5080
  Laptop. Of the 11.1 ms of a headset at 90 Hz that is a seventieth; it was not measured in one.
- It writes some 700 bytes a frame: 4 MB a minute at 90 a second.

## What it was, and what is in `main`

| | 71 pieces | a crowded board of 8 players |
|---|---|---|
| before | 33.8 ms (30 a second) | 41.3 ms (24) |
| the window rests and the eyes share the sun's shadows (#372) | 25.7 | |
| the eyes' depth prepass, and pieces at rest stop their clips (#373) | 22.7 | |
| toon materials are bindless (#374) | **20.1 (50)** | **25.8 (39)** |

Two runs of one and the same differ by up to a millisecond.

Of the 17.0 ms the graphics card spends in passes it can time, over half is coloring what is solid, a
seventh what is see-through, a tenth the sun's shadows, and a little less the depth prepass. By what is in the
picture and not by pass: the room's nine lamps cost 6.4 ms of it, and the pieces' triangles 3 to 4.

## What more there is to have, for something given up

`--vr-trade LIST` (`src/vr_trades.rs`; `vr_trade` in `config.toml`), on top of what is in `main`. One at a time, at
2644 × 2644 an eye with 71 pieces:

| | a frame is shorter by | what is seen of it |
|---|---|---|
| `figures=4000` | 2.6 ms | leaning in, a figure is a little more angular |
| `lamps=4` | 2.6 | the candlesticks and the hearth's glow no longer light what is round them; the table is lit as before |
| `cascades=2` | 2.2 | the sun's shadows are a little coarser near by |
| `msaa=2` | 2.0 | edges crawl more as the head moves (the one player who tried it in a headset saw none of it) |
| `shadowedge=hard` | 1.9 | the edges of shadows are stepped, not soft |
| `figures=8000` | 1.8 | nothing from a seat; leaning in, a little fine relief |
| `lampshadows=off` | 1.7 | **wrong**: the lamp over the table shines through it, on its foot and the floor |

Together, the time of a frame in milliseconds:

| | 71 pieces, 2644 | 71 pieces, 2160 | 8 players, 2644 |
|---|---|---|---|
| `main` | 20.1 | 16.8 | 25.8 |
| `figures=8000,cascades=2,shadowedge=hard` | 16.0 | 14.6 | 19.7 |
| `figures=4000,cascades=2,lamps=4,shadowedge=hard,pipelined=on` | 13.2 | 11.0 | 15.8 |
| the same and `msaa=2` | 12.2 | 10.5 | 14.7 |

## Which of the two is the limit

The graphics card, in `main`: it is 98% busy, and `pipelined=on` alone changes nothing (20.3 ms). The
processor needs about 14 ms of a frame there, 4.5 of them the game and the rest Bevy's drawing, so once the card
is quicker, or has less to do, the processor is the limit: with the trades above and without `pipelined` a frame
is 14.4 ms, and with it 13.2.

What `pipelined=on` costs is that the hands are seen a frame later; the eyes are placed as they are drawn. It
was tried on a Steam Frame together with `figures=4000,cascades=2,lamps=4,shadowedge=hard,msaa=2`, by one player
at one table, who saw nothing wrong with the picture.

## In a headset

A Steam Frame, streamed to at 90 Hz from an RTX 5080 Laptop, 3036 × 3036 an eye, watching a board of pieces; three
runs of each, pictures a second and the median of what the graphics card needs for one:

| | pictures a second | graphics card |
|---|---|---|
| `main` | 35.9, 37.3, 36.9 | 23.7 ms |
| `figures=8000,cascades=2,shadowedge=hard` | 42.3, 42.1, 42.9 | 20.1 |
| `figures=4000,cascades=2,lamps=4,shadowedge=hard,msaa=2,pipelined=on` | 51.0, 51.8, 50.8 | 16.2 |

The graphics card is the limit there still: 90 a second leaves it 11.1 ms.

## What is not tried yet

- **The room's still lamps, baked into it.** They are the dearest thing in the picture, and all but the one over
  the table light little that moves: a lightmap would give back much of what `lamps=4` does with the glow still
  there, though not its flicker. The one over the table has to stay a lamp, for the pieces.
- **What the lenses hide.** A runtime can say which corners of each eye's picture are never seen
  (`XR_KHR_visibility_mask`); not drawing them is free. The simulated runtime does not have it, so it takes a
  headset to try.
- **Outlines as bindless materials**, as the toon ones are: less for the processor.
- **Models with fewer triangles in their files**, in place of `figures`: the same gain, and less to load.
