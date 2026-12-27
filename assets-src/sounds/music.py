"""The places' music, composed and synthesised here: nothing recorded, nothing sampled, nothing fetched.

    python3 assets-src/sounds/music.py          # needs numpy, and ffmpeg on the host
    python3 assets-src/sounds/music.py --stems  # each instrument by itself too, in target/sounds/

`sanctum`: four minutes in D minor for a stone vault at night, slow and dark, to be played under a
game for hours. Twenty chords of twelve seconds:

- *Emergence* (1 to 5): a low drone on D, a men's choir humming over it, a bell far off.
- *The motif* (6 to 10): four notes on a felted, slightly sour piano, over a chord that slips from
  D minor to B flat minor (the "Tarnhelm" progression: two minor chords a major third apart, which
  share one note and no key).
- *The descent* (11 to 16): the bass goes down by semitones from D to B flat, a lament's, under
  celli and a choir whose mouths open as it goes, to E flat minor, the loudest moment.
- *What is left* (17 to 20): whispers, the bell, pieces of the motif, and the open fifth it began on.

**It is made on a ring**: every sound is laid into a buffer that runs on from its end into its start,
and so does the hall it is heard in, so the piece has no seam where it starts again.

Each instrument is laid on a stem of its own, brought to its level in `PIECES`, and heard partly through the
hall (a noise that dies away over seven seconds, the high notes sooner, as in stone). Written as 16-bit
WAV into `target/sounds/`, then encoded as stereo Ogg Vorbis into `assets/sounds/music/` with ffmpeg
(`-bitexact`). The dice are numpy's, seeded for each sound by its name, so the same script makes the same
music, and changing one instrument changes no other.

At the client's full volume it is about as loud as the effects (`LOUDNESS`, `PEAK`); the player's volume, half
way up when there is none, puts it well under them.
"""

import math
import os
import subprocess
import sys
import wave
import zlib
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np

RATE = 32000
# What only moves slowly (a pitch, a bow's weight) is worked out this many times a second.
SLOW = 1000
ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / "target" / "sounds"
OUT = ROOT / "assets" / "sounds" / "music"

BEAT = 1.5
# A chord is two bars of four.
CHORD = 8 * BEAT

# How loud the whole is at the client's full volume, in dBFS: its RMS, and the most a sample may be.
LOUDNESS = -20.0
PEAK = -5.0

NAMES = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}


def hz(note):
    """A note's frequency: `D3`, `Bb2`, `C#4`."""
    step = NAMES[note[0]] + note.count("#") - note[1:].count("b")
    return 440.0 * 2 ** ((step + 12 * (int(note[-1]) + 1) - 69) / 12)


def dice(*name):
    """The dice for one sound, by its name."""
    return np.random.default_rng(zlib.crc32(" ".join(map(str, name)).encode()))


def cents(c):
    return 2.0 ** (np.asarray(c) / 1200.0)


def wander(n, rate, rng):
    """`n` samples at `SLOW` that drift about 0 by about 1, turning some `rate` times a second, and that run
    on from the last into the first."""
    k = np.arange(n // 2 + 1) * SLOW / n
    spectrum = np.exp(-((k / rate) ** 2)) * np.exp(1j * rng.uniform(0, math.tau, len(k)))
    spectrum[0] = 0
    slow = np.fft.irfft(spectrum, n)
    return slow / (slow.std() + 1e-12)


def times(seconds):
    """The moments of a sound so long at which its slow changes are worked out."""
    return np.arange(int(seconds * SLOW)) / SLOW


def full(slow, n):
    """What was worked out at `SLOW`, for each of `n` samples."""
    return np.interp(np.arange(n) * (SLOW / RATE), np.arange(len(slow)), slow)


def swell(n, up, down, rate=RATE):
    """Up from nothing in `up` seconds and back to it in the last `down`, each along a cosine."""
    env = np.ones(n)
    a, b = min(n, int(up * rate)), min(n, int(down * rate))
    env[:a] *= 0.5 - 0.5 * np.cos(np.pi * np.arange(a) / max(a, 1))
    env[n - b :] *= 0.5 + 0.5 * np.cos(np.pi * np.arange(b) / max(b, 1))
    return env


def shaped(sound, curve):
    """`sound` through a filter given as how much it lets through at each frequency."""
    # Room after it, so that what the filter spreads out does not come round to the start.
    size = len(sound) + RATE // 4
    f = np.fft.rfftfreq(size, 1 / RATE)
    return np.fft.irfft(np.fft.rfft(sound, size) * curve(f), size)[: len(sound)]


def noise(n, rng, tilt=0.5):
    """Noise whose power falls as 1/f^(2 tilt): white at 0, pink at 0.5."""
    f = np.fft.rfftfreq(n, 1 / RATE)
    f[0] = f[1]
    out = np.fft.irfft(np.fft.rfft(rng.standard_normal(n)) * np.maximum(f, 20) ** -tilt, n)
    return out / (out.std() + 1e-12)


def low(cut, order=2):
    return lambda f: 1 / np.sqrt(1 + (f / cut) ** (2 * order))


def high(cut, order=2):
    return lambda f: 1 / np.sqrt(1 + (cut / np.maximum(f, 1e-3)) ** (2 * order))


def peaks(formants, floor=0.0):
    """Resonances, each (Hz, width in Hz, how strong)."""

    def curve(f):
        out = np.full_like(f, floor)
        for centre, width, amp in formants:
            out += amp / np.sqrt(1 + ((f - centre) / (width / 2)) ** 2)
        return out

    return curve


def buzz(freq, n, top=6000.0, slope=1.0):
    """`n` samples of a string's or a throat's wave at a pitch that moves (`freq`, in Hz, at `SLOW`): every
    harmonic up to `top` Hz, falling as 1/n^`slope`."""
    size = 1 << 15
    k = np.arange(1, max(2, int(top / float(np.median(freq)))) + 1)
    # The highest fade out, rather than stop.
    spectrum = np.zeros(size // 2 + 1, complex)
    spectrum[k] = -0.5j * size * k**-slope * np.cos(np.pi / 2 * k / (len(k) + 1))
    table = np.fft.irfft(spectrum, size)
    phase = np.cumsum(full(freq, n)) / RATE
    return table[(phase * size).astype(np.int64) & (size - 1)]


class Stem:
    """One instrument's sound on the ring: what is heard straight from it, left and right."""

    def __init__(self, seconds):
        self.n = int(seconds * RATE)
        self.out = np.zeros((2, self.n), np.float32)

    def put(self, at, sound, pan=0.0):
        """Lays a sound on from `at` seconds, `pan` from -1 (left) to 1, round the ring's end."""
        start = int(round(at * RATE)) % self.n
        angle = (pan + 1) * math.pi / 4
        first = min(len(sound), self.n - start)
        for side, gain in enumerate((math.cos(angle), math.sin(angle))):
            self.out[side, start : start + first] += (gain * sound[:first]).astype(np.float32)
            self.out[side, : len(sound) - first] += (gain * sound[first:]).astype(np.float32)


# ---- The instruments --------------------------------------------------------------------------

# A man's mouth: its resonances for a hum, an "oo", an "oh" and an "ah".
VOWELS = {
    "mm": [(240, 90, 1.0), (1000, 300, 0.035), (2200, 400, 0.012)],
    "oo": [(310, 80, 1.0), (780, 110, 0.32), (2250, 220, 0.03), (3100, 300, 0.015)],
    "oh": [(430, 90, 1.0), (820, 110, 0.55), (2500, 220, 0.06), (3150, 300, 0.035)],
    "ah": [(640, 100, 1.0), (1080, 120, 0.6), (2550, 220, 0.13), (3200, 300, 0.07)],
}


def choir(stem, at, seconds, notes, vowels, gain, name):
    """A chord held by five singers to a note, none quite in tune or in time, each with a vibrato that
    comes as the note settles; the mouths go from the first vowel to the second and back."""
    n = int(seconds * RATE)
    t = times(seconds)
    m = len(t)
    places = {-0.7: np.zeros(n), 0.0: np.zeros(n), 0.7: np.zeros(n)}
    for i, note in enumerate(notes):
        for singer in range(5):
            rng = dice("choir", name, i, singer)
            late = rng.uniform(0, 0.7)
            since = np.clip(t - late, 0, None)
            shake = rng.uniform(9, 22) * np.sin(math.tau * rng.uniform(4.7, 5.8) * t + rng.uniform(0, 7))
            pitch = rng.normal(0, 7) + 7 * wander(m, 0.5, rng) + 3 * wander(m, 4.0, rng)
            pitch += shake * np.clip((since - 1.0) / 2.5, 0, 1)
            # Each comes to the note from just under it.
            pitch -= 35 * np.exp(-since / 0.25)
            loud = np.zeros(m)
            s = int(late * SLOW)
            loud[s:] = swell(m - s, seconds * 0.34, seconds * 0.36, SLOW)
            loud *= (1 + 0.12 * wander(m, 1.5, rng)) * hz(note) ** 0.15
            sound = buzz(hz(note) * cents(pitch), n, 6500, 1.0)
            places[(-0.7, 0.0, 0.7)[(i + singer) % 3]] += sound * full(loud, n)
    opened = full(np.sin(np.pi * t / seconds) ** 2, n)
    for place, sound in places.items():
        rng = dice("throats", name, place)
        breath = noise(n, rng) * swell(n, seconds * 0.3, seconds * 0.4) * sound.std() * 0.11
        mouth = rng.uniform(0.96, 1.05)
        closed, wide = (
            shaped(sound + breath, peaks([(f * mouth, w, a) for f, w, a in VOWELS[v]], 0.003))
            for v in vowels
        )
        stem.put(at, gain * (closed * (1 - opened) + wide * opened), place)


# What an old wooden body adds to a string, muted.
BODY = [(210, 90, 0.5), (430, 160, 0.6), (900, 500, 0.4), (1700, 1100, 0.18)]


def strings(stem, at, seconds, notes, gain, name, dark=2300.0, players=7, up=0.35, down=0.4):
    """A chord bowed softly by a section to each note."""
    n = int(seconds * RATE)
    t = times(seconds)
    env = swell(n, seconds * up, seconds * down) * gain
    body = peaks(BODY, 0.14)
    for i, note in enumerate(notes):
        sides = [np.zeros(n), np.zeros(n)]
        for player in range(players):
            rng = dice("strings", name, i, player)
            shake = np.sin(math.tau * rng.uniform(4.9, 6.2) * t + rng.uniform(0, 7))
            pitch = rng.normal(0, 6) + 5 * wander(len(t), 0.7, rng) + rng.uniform(4, 11) * shake
            weight = 1 + 0.18 * wander(len(t), 2.5, rng)
            sides[player % 2] += buzz(hz(note) * cents(pitch), n, 7000) * full(weight, n)
        spread = 0.35 + 0.4 * i / max(1, len(notes) - 1)
        for side, sound in zip((-spread, spread), sides):
            bow = noise(n, dice("bows", name, i, side)) * 0.05 * sound.std()
            sound = shaped(sound + bow, lambda f: body(f) * low(dark)(f) * high(50)(f))
            stem.put(at, sound * env, side)


def celli(stem, at, line, gain, name):
    """A melody (notes, each with its beats) by four celli, sliding from note to note."""
    lengths = [beats * BEAT for _, beats in line]
    tail = 2.5
    seconds = sum(lengths) + tail
    n = int(seconds * RATE)
    t = times(seconds)
    m = len(t)
    starts = np.concatenate([[0], np.cumsum(lengths)])
    for player in range(4):
        rng = dice("celli", name, player)
        octaves = np.full(m, math.log2(hz(line[0][0])))
        shakes = np.zeros(m)
        bow = np.zeros(m)
        for (note, _), start, length in zip(line, starts, lengths):
            here = start + rng.normal(0, 0.05)
            # The slide into it, a third of a second and more.
            slide = np.clip((t - here) / rng.uniform(0.3, 0.45) + 0.5, 0, 1)
            octaves += (math.log2(hz(note)) - octaves) * (slide * slide * (3 - 2 * slide))
            shakes = np.where(t >= here, np.clip((t - here - 0.5) / 1.2, 0, 1), shakes)
            # Each note leans out and falls back a little.
            lean = np.sin(np.pi * np.clip((t - here) / (length + 0.6), 0, 1)) ** 0.7
            bow = np.maximum(bow, 0.35 + 0.65 * lean)
        shakes *= rng.uniform(12, 19) * np.sin(math.tau * rng.uniform(4.9, 5.6) * t + rng.uniform(0, 7))
        pitch = rng.normal(0, 4) + 4 * wander(m, 0.8, rng) + shakes
        sound = buzz(2**octaves * cents(pitch), n, 6500, 1.0)
        sound += noise(n, rng) * 0.03 * sound.std()
        sound = shaped(sound, lambda f: peaks(BODY, 0.17)(f) * low(2100)(f) * high(60)(f))
        bow *= (1 + 0.1 * wander(m, 3, rng)) * swell(m, 1.5, tail, SLOW)
        stem.put(at, gain * sound * full(bow, n), (-0.35, 0.05, 0.2, 0.45)[player])


def piano(stem, at, note, force, pan=0.0):
    """A felted hammer on an old piano's strings, two to a note and not quite together."""
    rng = dice("piano", note)
    # The key's own sourness, the same each time it is played.
    f0 = hz(note) * cents(rng.normal(0, 5))
    n = 9 * RATE
    t = np.arange(n) / RATE
    out = np.zeros(n)
    for k in range(1, 26):
        f = k * f0 * math.sqrt(1 + 0.00045 * k * k)
        amp = abs(math.sin(k * math.pi / 7.3)) / k * math.exp(-f / (800 + 1100 * force))
        if amp < 1e-4:
            continue
        lives = 3.6 * (220 / f0) ** 0.45 / (1 + 0.16 * k)
        # A partial is gone after a while, and need not be worked out any further.
        rings = min(n, int(lives * 9 * RATE))
        dies = np.exp(-t[:rings] / (lives * 0.35)) * 0.75 + np.exp(-t[:rings] / lives) * 0.25
        # The two strings' sum: one tone, which swells and fades as they go in and out of step.
        apart, phase, step = f * (float(cents(rng.uniform(0.5, 1.4))) - 1), rng.uniform(0, 7), rng.uniform(0, 7)
        beats = np.cos(math.tau * apart * times(9.0) + step)
        out[:rings] += 2 * amp * dies * full(beats, rings) * np.sin(math.tau * f * t[:rings] + phase)
    # The felt: a soft start, and the knock of the key's wood far under the note.
    out *= 1 - np.exp(-t / 0.006)
    knock = shaped(noise(RATE // 2, rng, 0.2) * np.exp(-t[: RATE // 2] / 0.02), low(260))
    out[: RATE // 2] += 0.10 * knock * np.abs(out).max() / (np.abs(knock).max() + 1e-9)
    stem.put(at + rng.normal(0, 0.012), out * force * swell(n, 0.0, 2.0), pan)


# A church bell's partials against the note it is heard as: how high, how strong, how long it rings in s.
BELL = [
    (0.5, 0.75, 16.0), (1.0, 0.8, 9.0), (1.189, 0.75, 7.0), (1.498, 0.3, 4.5), (2.0, 0.85, 4.0),
    (2.51, 0.28, 2.2), (2.66, 0.2, 2.0), (3.01, 0.3, 1.6), (4.02, 0.22, 1.0), (5.2, 0.12, 0.6),
]  # fmt: skip


def bell(stem, at, note, force, pan):
    """A great bell in a tower somewhere over the vault: its top lost on the way."""
    rng = dice("bell", note, at)
    n = int(24 * RATE)
    t = np.arange(n) / RATE
    out = np.zeros(n)
    for ratio, amp, lives in BELL:
        # No bell is quite round: each partial is two, and beats.
        for apart in (-1, 1):
            f = hz(note) * ratio + apart * rng.uniform(0.08, 0.45)
            out += amp * np.exp(-t / lives) * np.sin(math.tau * f * t + rng.uniform(0, 7))
    out *= (1 - np.exp(-t / 0.012)) * swell(n, 0.0, 6.0)
    stem.put(at, force * shaped(out, low(620, 1)), pan)


def boom(stem, at, force):
    """Something very large, struck once, a long way down: a skin's pitch falls as it is let go."""
    rng = dice("boom", at)
    n = int(7 * RATE)
    t = np.arange(n) / RATE
    fall = 41 + 26 * np.exp(-t / 0.11)
    skin = np.sin(math.tau * np.cumsum(fall) / RATE) * np.exp(-t / 1.1)
    second = 0.35 * np.sin(math.tau * np.cumsum(fall * 1.59) / RATE) * np.exp(-t / 0.5)
    air = shaped(noise(n, rng, 0.6) * np.exp(-t / 0.22), low(210)) * 0.4
    stem.put(at, force * (skin + second + air) * (1 - np.exp(-t / 0.012)) * swell(n, 0, 2.5))


def drone(stem, held):
    """The ground: D in two octaves and its fifth, each harmonic breathing by itself, so that it is never
    twice the same and never moves. It is on the whole ring, so each pitch goes round it a whole number of
    times. `held`: how much of it there is at each chord."""
    seconds = stem.n / RATE
    # Nothing of it is high, so it is worked out on a ring of fewer samples, and that is made fine after.
    rate = 4000
    n = int(seconds * rate)
    t = np.arange(n) / rate
    slow = times(seconds)
    level = np.interp(slow, (np.arange(len(held)) + 0.5) * CHORD, held, period=seconds)
    fine = lambda x: np.interp(t, slow, x, period=seconds)
    sides = np.zeros((2, n))
    for note, loud, tops in (("D1", 0.4, 16), ("D2", 1.0, 16), ("A2", 0.5, 11)):
        for side in (-1, 1):
            for k in range(1, tops + 1):
                rng = dice("drone", note, side, k)
                f = round(hz(note) * k * float(cents(side * rng.uniform(1, 5))) * seconds) / seconds
                amp = loud / k * float(low(600, 1)(np.float64(f)))
                breathes = np.clip(0.62 + 0.38 * wander(len(slow), 0.11, rng), 0, None) * level
                drifts = 1.5 * wander(len(slow), 0.05, rng) + rng.uniform(0, 7)
                tone = amp * fine(breathes) * np.sin(math.tau * f * t + fine(drifts))
                angle = (1 + side * min(0.8, 0.15 + 0.08 * k)) * math.pi / 4
                sides += np.array([[math.cos(angle)], [math.sin(angle)]]) * tone
    stem.out += (np.fft.irfft(np.fft.rfft(sides, axis=1), stem.n, axis=1) * stem.n / n).astype(np.float32)


def shimmer(stem, at, seconds, notes, gain, name):
    """Glass, or bows on the very ends of their strings: high notes with hardly a pitch, and slow."""
    n = int(seconds * RATE)
    t = times(seconds)
    env = swell(n, seconds * 0.45, seconds * 0.5)
    for i, note in enumerate(notes):
        for voice in range(4):
            rng = dice("shimmer", name, i, voice)
            f = hz(note) * cents(rng.normal(0, 9) + 6 * wander(len(t), 0.4, rng))
            tone = np.sin(math.tau * np.cumsum(full(f, n)) / RATE + rng.uniform(0, 7))
            tone *= full(np.clip(0.5 + 0.5 * wander(len(t), 0.5, rng), 0, None), n)
            hiss = shaped(noise(n, rng, 0), peaks([(hz(note), hz(note) * 0.02, 1.0)]))
            stem.put(at + rng.uniform(0, 1.5), gain * (tone + 2.0 * hiss) * env, rng.uniform(-0.9, 0.9))


def whispers(stem, at, seconds, gain, name):
    """Voices with no words in them, close to the walls: breath through mouths that move as if they spoke."""
    n = int(seconds * RATE)
    m = int(seconds * SLOW)
    for mouth in range(5):
        rng = dice("whispers", name, mouth)
        air = noise(n, rng, 0.15)
        # Which vowel each makes, and the syllables, some four to a second, in phrases with rests.
        sound = 0
        for v in ("oo", "oh", "ah"):
            said = shaped(air, peaks([(f * 1.12, w * 2.2, a**0.45) for f, w, a in VOWELS[v]], 0.01))
            sound = sound + said * full(np.clip(0.3 + wander(m, 2.6, rng), 0, None), n) / 2
        hush = shaped(air, lambda f: peaks([(3300, 1500, 1.0)])(f) * low(5200)(f))
        sound += 0.25 * hush * full(np.clip(wander(m, 3.0, rng) - 0.7, 0, None), n)
        says = np.clip(wander(m, 3.4, rng) + 0.1, 0, None) * np.clip(wander(m, 0.35, rng) + 0.4, 0, 1)
        sound *= full(says, n) * swell(n, seconds * 0.4, seconds * 0.4)
        stem.put(at + rng.uniform(0, 1), gain * sound, (-0.95, 0.9, -0.5, 0.6, 0.1)[mouth])


def inhale(stem, until, seconds, gain, name):
    """The vault draws breath: a rush of low air and a chord of dust that grow until a moment, and stop."""
    rng = dice("inhale", name)
    n = int(seconds * RATE)
    t = np.arange(n) / RATE
    grows = (t / seconds) ** 3 * swell(n, 0.1, 0.12)
    for side in (-0.8, 0.8):
        air = noise(n, rng, 0.5)
        dull, bright = shaped(air, low(300)), shaped(air, low(1500))
        x = (t / seconds) ** 2
        stem.put(until - seconds, gain * grows * (dull * (1 - x) + bright * x), side)


# ---- The hall ---------------------------------------------------------------------------------

# How long a sound takes to die away by 60 dB in the vault, by its frequency in Hz.
STONE = [(63, 6.0), (125, 7.2), (250, 7.0), (500, 6.2), (1000, 5.0), (2000, 3.6), (4000, 2.2), (8000, 1.2)]


def hall(sound):
    """`sound` (left and right) as the vault answers it, on the ring: what still sounds at the end is heard
    over the start."""
    n = sound.shape[1]
    length = int(9 * RATE)
    t = np.arange(length) / RATE
    f = np.fft.rfftfreq(length, 1 / RATE)
    f[0] = f[1]
    answers = []
    for side in range(2):
        rng = dice("hall", side)
        answer = np.zeros(length)
        for centre, dies in STONE:
            band = np.exp(-((np.log2(f / centre) / 0.6) ** 2))
            hiss = np.fft.irfft(np.fft.rfft(rng.standard_normal(length)) * band, length)
            answer += hiss * 10 ** (-3 * t / dies)
        # It builds over the first moments, as the far walls come in, after the nearest have answered.
        answer *= 1 - 0.8 * np.exp(-t / 0.06)
        answer = np.concatenate([np.zeros(int(0.028 * RATE)), answer])[:length]
        for _ in range(9):
            answer[int(rng.uniform(0.012, 0.09) * RATE)] += rng.choice((-1, 1)) * rng.uniform(2, 5)
        answers.append(answer / math.sqrt(np.sum(answer**2)))
    heard = np.fft.rfft(sound, axis=1)
    out = []
    for side in range(2):
        # Each ear hears its own side of the vault, and a good deal of the other.
        into = 0.8 * heard[side] + 0.45 * heard[1 - side]
        out.append(np.fft.irfft(into * np.fft.rfft(answers[side], n), n))
    return np.array(out)


# ---- The sanctum ------------------------------------------------------------------------------

# Each chord: its bass, and the four parts over it, from the lowest.
SANCTUM = [
    ("D2", ["D2", "A2", "D3"]),                #  1  the open fifth
    ("D2", ["D2", "A2", "D3", "F3"]),          #  2  D minor
    ("D2", ["D2", "Bb2", "Eb3", "G3"]),        #  3  E flat, over the D it does not belong to
    ("D2", ["D2", "A2", "E3", "F3"]),          #  4  D minor, its ninth against its third
    ("D2", ["D2", "A2", "D3", "F3"]),          #  5
    ("D2", ["A2", "D3", "F3", "A3"]),          #  6  the motif
    ("Bb1", ["Bb2", "Db3", "F3", "Bb3"]),      #  7  B flat minor
    ("G1", ["Bb2", "D3", "G3", "Bb3"]),        #  8  G minor
    ("A1", ["G2", "C#3", "E3", "Bb3"]),        #  9  A, with its seventh and its flat ninth
    ("D2", ["A2", "D3", "F3", "A3"]),          # 10
    ("D2", ["A2", "D3", "F3", "A3"]),          # 11  the descent
    ("C#2", ["A2", "C#3", "E3", "A3"]),        # 12
    ("C2", ["G2", "C3", "Eb3", "A3"]),         # 13
    ("B1", ["G2", "B2", "D3", "F3"]),          # 14
    ("Bb1", ["F2", "Bb2", "D3", "A3"]),        # 15
    ("Eb2", ["Bb2", "Eb3", "Gb3", "Bb3"]),     # 16  E flat minor
    ("D2", ["A2", "D3", "Eb3"]),               # 17  what is left
    ("Bb1", ["F2", "Bb2", "Db3", "F3"]),       # 18
    ("A1", ["E2", "A2", "Bb2", "D3"]),         # 19
    ("D2", ["D2", "A2", "D3"]),                # 20  the open fifth
]  # fmt: skip

# How loud each is (0 is none): the drone, the basses, the strings over them, the choir and its vowels.
DRONE = [1.0, 0.85, 0.8, 0.8, 0.8, 0.65, 0.15, 0.1, 0.1, 0.6, 0.75, 0.2, 0.1, 0.1, 0.1, 0.15, 0.7, 0.4, 0.5, 1.0]
BASSES = [0, 0.3, 0.4, 0.4, 0.5, 0.6, 0.7, 0.7, 0.75, 0.6, 0.7, 0.75, 0.8, 0.85, 0.95, 1.0, 0.7, 0.45, 0.5, 0.2]
STRINGS = [0, 0, 0.2, 0.3, 0.3, 0.45, 0.6, 0.6, 0.65, 0.4, 0.45, 0.5, 0.6, 0.7, 0.85, 1.0, 0.45, 0.3, 0.3, 0]
CHOIR = [
    None, ("mm", "mm", 0.45), ("mm", "oo", 0.6), ("mm", "oo", 0.6), ("mm", "mm", 0.45),
    None, ("mm", "oo", 0.55), None, ("mm", "oo", 0.6), ("mm", "mm", 0.4),
    ("oo", "oo", 0.55), ("oo", "oh", 0.62), ("oo", "oh", 0.7), ("oo", "oh", 0.8), ("oo", "ah", 0.9),
    ("oh", "ah", 1.0), ("mm", "oo", 0.6), ("mm", "oo", 0.5), None, ("mm", "mm", 0.35),
]  # fmt: skip

# The piano: the chord, the beat in it, the note, how hard.
MOTIF = [
    (5, 4, "A4", 0.4), (5, 6, "D4", 0.35),
    (6, 0, "D4", 0.7), (6, 1, "F4", 0.62), (6, 2, "E4", 0.72), (6, 5, "A3", 0.55),
    (7, 0, "Db4", 0.7), (7, 1, "F4", 0.62), (7, 2, "Eb4", 0.7), (7, 5, "Bb3", 0.55),
    (8, 0, "D4", 0.7), (8, 1, "G4", 0.66), (8, 2, "F4", 0.72), (8, 5, "Bb3", 0.5), (8, 6.5, "D4", 0.45),
    (9, 0, "Bb4", 0.72), (9, 1, "A4", 0.6), (9, 3, "E4", 0.6), (9, 5, "C#4", 0.62),
    (10, 0, "D4", 0.66), (10, 3, "A3", 0.5), (10, 5, "F3", 0.4),
    (12, 6, "E4", 0.32), (14, 6, "F4", 0.34),
    (17, 1, "D5", 0.42), (17, 2, "Eb5", 0.46), (17, 5, "D4", 0.4),
    (18, 1, "Db4", 0.5), (18, 2, "F4", 0.45), (18, 3, "Eb4", 0.5),
    (19, 1, "Bb4", 0.45), (19, 2, "A4", 0.42), (19, 6, "E4", 0.38),
    (20, 1, "D4", 0.45), (20, 5, "A3", 0.3),
]  # fmt: skip
# Its left hand: low, answering some of them, under the motif's long note.
LOW = [(6, "D2"), (7, "Bb1"), (8, "G1"), (9, "A1"), (10, "D2"), (17, "D2"), (18, "Bb1"), (20, "D2")]

# The celli, from the first chord of the descent on: a lament, falling with the bass and then not.
LAMENT = [
    ("A3", 3), ("Bb3", 1), ("A3", 4), ("G3", 3), ("A3", 1), ("E3", 4),
    ("Eb3", 3), ("G3", 1), ("A3", 4), ("G3", 3), ("F3", 1), ("D3", 4),
    ("D3", 2), ("F3", 2), ("A3", 4), ("Bb3", 5), ("Gb3", 3), ("Eb3", 4), ("D3", 4),
]  # fmt: skip


def chord(i):
    """When a chord begins, in seconds: the first is 1."""
    return (i - 1) * CHORD


def held(play, loud):
    """Has `play` hold each chord that is not silent: there before its time and gone after it, over the ones
    beside it."""
    for i, how in enumerate(loud, 1):
        if how:
            play(i, chord(i) - 1.6, CHORD + 4.6, how)


def the_basses(stem):
    held(
        lambda i, at, lasts, gain: strings(
            stem, at, lasts, [SANCTUM[i - 1][0]], gain, f"bass {i}", 520.0, 6, 0.25, 0.3
        ),
        BASSES,
    )


def the_strings(stem):
    held(
        lambda i, at, lasts, gain: strings(stem, at, lasts, SANCTUM[i - 1][1][1:], gain, f"pad {i}"),
        STRINGS,
    )


def the_choir(stem):
    held(
        lambda i, at, lasts, how: choir(stem, at, lasts, SANCTUM[i - 1][1], how[:2], how[2], i),
        CHOIR,
    )


def the_piano(stem):
    for i, beat, note, force in MOTIF:
        # High notes to the right, as the player sits.
        pan = float(np.clip(math.log2(hz(note) / hz("D4")) * 0.3, -0.5, 0.5))
        piano(stem, chord(i) + beat * BEAT, note, force, pan)
    for i, note in LOW:
        piano(stem, chord(i) + 3 * BEAT, note, 0.26, -0.3)


def the_bell(stem):
    for i, beat, force in ((1, 1, 0.8), (6, 4, 0.5), (11, 0, 0.7), (17, 0, 1.0), (19, 4, 0.6)):
        bell(stem, chord(i) + beat * BEAT, "D3", force, 0.35)


def the_booms(stem):
    for i, force in ((1, 0.35), (11, 0.6), (14, 0.5), (16, 1.0), (17, 0.7)):
        boom(stem, chord(i), force)


def the_shimmer(stem):
    shimmer(stem, chord(3), 20, ["D6", "Eb6"], 0.6, "a")
    shimmer(stem, chord(7), 24, ["F5", "Db6", "C6"], 0.8, "b")
    shimmer(stem, chord(9), 14, ["Bb5", "C#6"], 0.8, "c")
    shimmer(stem, chord(14), 30, ["F6", "Gb5", "Bb5"], 1.0, "d")
    shimmer(stem, chord(18), 26, ["Db6", "D6"], 0.7, "e")


def the_whispers(stem):
    whispers(stem, chord(3) + 4, 20, 0.6, "a")
    whispers(stem, chord(18) - 2, 26, 1.0, "b")


def the_breath(stem):
    inhale(stem, chord(11), 6, 0.6, "a")
    inhale(stem, chord(16), 8, 1.0, "b")


# Each piece: how many chords it has, and its instruments. Each has who plays it, the level (dBFS RMS) of its
# loudest ten seconds before the whole is brought to `LOUDNESS`, and how much of it comes from the hall (0,
# only itself, to 1, only the hall).
PIECES = {
    "sanctum": (
        len(SANCTUM),
        {
            "drone": (lambda stem: drone(stem, DRONE), -23.5, 0.35),
            "basses": (the_basses, -26.0, 0.4),
            "strings": (the_strings, -24.5, 0.6),
            "choir": (the_choir, -21.5, 0.65),
            "celli": (lambda stem: celli(stem, chord(11), LAMENT, 1.0, "lament"), -25.0, 0.55),
            "piano": (the_piano, -29.0, 0.6),
            "bell": (the_bell, -28.0, 0.75),
            "boom": (the_booms, -25.0, 0.6),
            "shimmer": (the_shimmer, -39.0, 0.8),
            "whispers": (the_whispers, -40.0, 0.7),
            "breath": (the_breath, -33.0, 0.6),
        },
    ),
}

# How many instruments are made at once: each takes up to a gigabyte of memory.
AT_ONCE = 6


def db(x):
    return 20 * math.log10(max(float(x), 1e-12))


def loudest(sound, seconds=10):
    """The RMS of the loudest stretch so long, of both sides together."""
    step = int(seconds * RATE / 2)
    power = np.mean(sound.astype(np.float64) ** 2, axis=0)
    halves = np.add.reduceat(power, np.arange(0, len(power), step)) / step
    return math.sqrt(np.max(halves + np.roll(halves, -1)) / 2)


def part(piece, name):
    """One instrument of a piece at its level, with its share of the hall."""
    chords, instruments = PIECES[piece]
    play, level, wet = instruments[name]
    stem = Stem(chords * CHORD)
    play(stem)
    dry = stem.out.astype(np.float64)
    answer = hall(dry)
    # As loud as each other, so that the share says how they are heard.
    answer *= loudest(dry) / loudest(answer)
    both = math.sqrt(1 - wet) * dry + math.sqrt(wet) * answer
    return (both * 10 ** (level / 20) / loudest(both)).astype(np.float32)


def mastered(sound):
    """The whole: nothing under what a speaker gives, a little of the light the hall took from it given back,
    its few highest moments held down, at its level."""
    n = sound.shape[1]
    f = np.fft.rfftfreq(n, 1 / RATE)
    curve = high(30, 2)(f) * low(9000, 2)(f) * (1 + 0.6 * high(1300, 1)(f))
    sound = np.fft.irfft(np.fft.rfft(sound, axis=1) * curve, n)
    for _ in range(3):
        sound *= 10 ** (LOUDNESS / 20) / math.sqrt(np.mean(sound**2))
        # Rounded off over the knee, never past the peak.
        most, knee = 10 ** (PEAK / 20), 10 ** ((PEAK - 6) / 20)
        size = np.abs(sound)
        over = size > knee
        room = most - knee
        sound[over] = np.sign(sound[over]) * (knee + room * np.tanh((size[over] - knee) / room))
    return sound


def write(path, sound):
    path.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(path), "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes((np.clip(sound.T, -1, 1) * 32767).astype("<i2").tobytes())


def encode(name, wav, sound):
    OUT.mkdir(parents=True, exist_ok=True)
    ogg = OUT / f"{name}.ogg"
    subprocess.run(
        [
            "ffmpeg", "-loglevel", "error", "-y", "-i", str(wav),
            "-c:a", "libvorbis", "-q:a", "3",
            "-fflags", "+bitexact", "-flags:a", "+bitexact", "-map_metadata", "-1",
            str(ogg),
        ],
        check=True,
    )  # fmt: skip
    seam = np.abs(sound[:, 0] - sound[:, -1]).max()
    print(
        f"{ogg.relative_to(ROOT)}: {sound.shape[1] / RATE:.0f} s, {ogg.stat().st_size} bytes, "
        f"{db(math.sqrt(np.mean(sound**2))):.1f} dBFS RMS, peak {db(np.abs(sound).max()):.1f}, "
        f"seam step {seam:.5f}"
    )


def main(args):
    for piece in [a for a in args if a != "--stems"] or PIECES:
        whole = 0.0
        with ProcessPoolExecutor(min(AT_ONCE, os.cpu_count() or 1)) as pool:
            names = list(PIECES[piece][1])
            for name, sound in zip(names, pool.map(part, [piece] * len(names), names)):
                if "--stems" in args:
                    write(WORK / f"music_{piece}_{name}.wav", sound)
                whole = whole + sound.astype(np.float64)
        whole = mastered(whole)
        wav = WORK / f"music_{piece}.wav"
        write(wav, whole)
        encode(piece, wav, whole)


if __name__ == "__main__":
    main(sys.argv[1:])
