"""Each place's ambience: a quiet loop of where the table stands, made from recordings.

    python3 assets-src/sounds/ambience.py

A natural sound is better recorded than synthesised, so these are cut from CC0 recordings listed
in `assets-src/sources.toml` (their file names start `sounds/`), fetched into
`target/asset-sources/` and checked against their SHA-256 as the scanned textures are. Each place
is a few layers, each a stretch of one recording filtered by ffmpeg (made farther off, its loudest
moments held down), brought to a level of its own and mixed; the mix is then made a loop by
crossfading its last seconds into its first, so where it ends it goes on into where it began with
no click and no change of level. Written as 16-bit WAV into `target/sounds/`, then encoded as mono
Ogg Vorbis into `assets/sounds/ambience/` with ffmpeg (on the host; `-bitexact`).

Every loop is well under the effects in level (`sounds.py`'s peak at -11 to -15 dBFS): about
-35 dBFS RMS, its peaks under -20, at the client's *Ambience: On*; *Quiet* plays it at half that.
Only Python's standard library is used.
"""

import array
import hashlib
import math
import subprocess
import sys
import tomllib
import urllib.request
import wave
from pathlib import Path

RATE = 32000
ROOT = Path(__file__).resolve().parents[2]
SOURCES = ROOT / "assets-src" / "sources.toml"
CACHE = ROOT / "target" / "asset-sources"
WORK = ROOT / "target" / "sounds"
OUT = ROOT / "assets" / "sounds" / "ambience"

# How long a loop is, and how much more of each recording it is cut from, crossfaded into its
# start.
CROSSFADE = 4.0

# The loudest any loop may be, in dBFS.
PEAK = -20.0

# Each place: how long its loop is, and its layers. A layer is a recording, where in it to start,
# the ffmpeg filters it goes through, and the level (dBFS RMS) it is brought to.
PLACES = {
    # A stone vault at night: the hearth's fire a little way off, its crackle held down and the
    # room round it, and a low wind in the vault.
    "sanctum": (
        42.0,
        [
            (
                "sounds/campfire_01.ogg",
                18.0,
                # Farther off: less top, less bottom, its loudest snaps held down, and the vault
                # round it.
                "volume=22dB,highpass=f=70,lowpass=f=2800,lowpass=f=4500,"
                "alimiter=limit=0.18:attack=0.5:release=40:level=false,"
                "aecho=0.8:0.55:43|71|113:0.22|0.16|0.1",
                -37.0,
            ),
            (
                "sounds/low_wind_indoor.ogg",
                85.0,
                "highpass=f=45,lowpass=f=900",
                -40.0,
            ),
        ],
    ),
    # A garden late in the afternoon: still air among trees with a bird now and then, far off,
    # and a thread of water into a basin nearby.
    "garden": (
        40.0,
        [
            (
                "sounds/quiet_forest_single_bird.ogg",
                26.0,
                "highpass=f=60,lowpass=f=9000,alimiter=limit=0.2:attack=1:release=50:level=false",
                -38.0,
            ),
            (
                "sounds/water_stream_small_trickle.ogg",
                8.0,
                "highpass=f=380,lowpass=f=6000",
                -42.0,
            ),
        ],
    ),
}


def fetch():
    """Downloads each sound source not already in the cache, and checks it against its hash."""
    with open(SOURCES, "rb") as f:
        listed = [s for s in tomllib.load(f)["source"] if s["file"].startswith("sounds/")]
    for s in listed:
        path = CACHE / s["file"]
        path.parent.mkdir(parents=True, exist_ok=True)
        if not path.exists() or sha256(path) != s["sha256"]:
            print(f"fetching {s['file']}")
            request = urllib.request.Request(s["url"], headers={"User-Agent": "asset-pipeline"})
            with urllib.request.urlopen(request) as response:
                path.with_suffix(".part").write_bytes(response.read())
            path.with_suffix(".part").replace(path)
        got = sha256(path)
        if got != s["sha256"]:
            raise SystemExit(f"{s['file']}: SHA-256 is {got}, not {s['sha256']} as listed")


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def decode(file, start, seconds, filters):
    """`seconds` of a recording from `start`, through `filters`, as mono floats at `RATE`."""
    raw = subprocess.run(
        [
            "ffmpeg", "-loglevel", "error", "-ss", str(start), "-t", str(seconds),
            "-i", str(CACHE / file),
            "-af", f"pan=mono|c0=0.5*c0+0.5*c1,{filters},aresample={RATE}",
            "-f", "f32le", "-ac", "1", "-",
        ],
        check=True,
        capture_output=True,
    ).stdout
    samples = array.array("f")
    samples.frombytes(raw)
    want = int(RATE * seconds)
    if len(samples) < want:
        raise SystemExit(f"{file}: only {len(samples) / RATE:.1f} s from {start} s")
    return list(samples[:want])


def rms_db(samples):
    return 10 * math.log10(sum(s * s for s in samples) / len(samples) + 1e-30)


def peak_db(samples):
    return 20 * math.log10(max(abs(s) for s in samples) + 1e-30)


def looped(samples, seconds):
    """The first `seconds` of `samples`, with what follows them crossfaded into their start (at
    equal power: the two are not alike), so the end runs on into the start."""
    n = int(RATE * seconds)
    x = int(RATE * CROSSFADE)
    out = samples[:n]
    for i in range(x):
        f = i / x
        out[i] = samples[i] * math.sin(f * math.pi / 2) + samples[n + i] * math.cos(f * math.pi / 2)
    return out


def place(name, seconds, layers):
    mix = [0.0] * int(RATE * (seconds + CROSSFADE))
    for file, start, filters, level in layers:
        layer = decode(file, start, seconds + CROSSFADE, filters)
        gain = 10 ** ((level - rms_db(layer)) / 20)
        for i, s in enumerate(layer):
            mix[i] += s * gain
    out = looped(mix, seconds)
    # Held under the peak as a whole, if a moment of it is over.
    over = peak_db(out) - PEAK
    if over > 0:
        out = [s * 10 ** (-over / 20) for s in out]
    return out


def write(name, samples):
    WORK.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    wav = WORK / f"ambience_{name}.wav"
    with wave.open(str(wav), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(
            b"".join(
                int(max(-1.0, min(1.0, s)) * 32767).to_bytes(2, "little", signed=True)
                for s in samples
            )
        )
    ogg = OUT / f"{name}.ogg"
    subprocess.run(
        [
            "ffmpeg", "-loglevel", "error", "-y", "-i", str(wav),
            "-c:a", "libvorbis", "-q:a", "1",
            "-fflags", "+bitexact", "-flags:a", "+bitexact", "-map_metadata", "-1",
            str(ogg),
        ],
        check=True,
    )
    seam = abs(samples[0] - samples[-1])
    print(
        f"{ogg.relative_to(ROOT)}: {len(samples) / RATE:.1f} s, {ogg.stat().st_size} bytes, "
        f"{rms_db(samples):.1f} dBFS RMS, peak {peak_db(samples):.1f}, seam step {seam:.5f}"
    )


if __name__ == "__main__":
    fetch()
    for name in sys.argv[1:] or PLACES:
        seconds, layers = PLACES[name]
        write(name, place(name, seconds, layers))
