#!/usr/bin/env python3
"""Makes the pictures on the games' cards in the main screen: each game in play, drawn by the client itself.

It runs a Bingle of its own, which says where a game's pieces stand, and the client against it with
`--card-pictures`, makes each picture a PNG of 256 colors with ffmpeg, puts it in `pictures/cards/` of the looks'
folder, and names it in the game's look (`[card.pictures]`). Games that look alike share one file.

    python3 assets-src/card_pictures.py                    # the games of this repository
    python3 assets-src/card_pictures.py --looks DIR... --record FILE     # those of private folders

Only the games whose look has changed since are drawn (src/picture_record.rs keeps count, and its test says when to
run this); GAME... or --all draws them anyway. A picture that comes out as the one there is leaves the file as it
is, and a game whose look names a picture made otherwise (no PNG in `pictures/cards/`) keeps that. The client opens a window while it draws: a display and a graphics card are needed.

Needs Python 3.11, ffmpeg, and, unless --client and --server name programs already built, cargo and Go. Bingle is
built from the checkout beside this one ($BINGLE_CHECKOUT); for private games, one with them in it (--tags private).
"""

import argparse
import json
import os
import re
import shlex
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import tomllib
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RECORD = "card_pictures.json"
CARDS = "pictures/cards"
# Two pictures are alike when no spot of them (a fiftieth of a side) differs by more than this, of 255. Two drawings
# of one game differ by 20 at most, and no two of the games here that look otherwise by less than 64.
ALIKE = 30
SPOTS = 55


def ffmpeg(*args):
    return subprocess.run(["ffmpeg", "-v", "error", "-y", *map(str, args)], check=True, stdout=subprocess.PIPE).stdout


def spots(picture):
    return ffmpeg("-i", picture, "-vf", f"scale={SPOTS}:{SPOTS}:flags=area,format=rgb24", "-f", "rawvideo", "-")


def alike(a, b):
    return max(abs(x - y) for x, y in zip(a, b, strict=True)) <= ALIKE


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def built(args, folder):
    """The client and the server, built unless they are named."""
    client, server = args.client, args.server
    if not client:
        cargo = shlex.split(os.environ.get("BINGLE3D_CARGO", "cargo"))
        said = subprocess.run(
            [*cargo, "build", "--message-format=json-render-diagnostics"], cwd=ROOT, check=True, stdout=subprocess.PIPE
        ).stdout.decode()
        client = next(m["executable"] for m in map(json.loads, said.splitlines()) if m.get("executable"))
    if not server:
        bingle = os.environ.get("BINGLE_CHECKOUT", ROOT.parent / "bingle")
        server = Path(folder) / ("bingle.exe" if os.name == "nt" else "bingle")
        tags = ["-tags", args.tags] if args.tags else []
        subprocess.run(["go", "build", *tags, "-o", server, "."], cwd=bingle, check=True)
    return client, server


def serve(server, folder):
    """Runs the server on this machine alone, with a database of its own."""
    port = free_port()
    env = {
        **os.environ,
        "BINGLE_ADDR": f"127.0.0.1:{port}",
        "BINGLE_METRICS_ADDR": f"127.0.0.1:{free_port()}",
        "BINGLE_DB_PATH": os.path.join(folder, "bingle.db"),
    }
    log = open(os.path.join(folder, "server.log"), "wb")
    running = subprocess.Popen([server], env=env, cwd=folder, stdout=log, stderr=log)
    url = f"http://127.0.0.1:{port}"
    for _ in range(100):
        try:
            urllib.request.urlopen(f"{url}/api/game-defs", timeout=2).close()
            return running, url
        except OSError:
            time.sleep(0.2)
    running.kill()
    sys.exit(Path(folder, "server.log").read_text(errors="replace")[-2000:] + "\nthe server does not answer")


def looks_of(assets):
    """Each look of a folder, with the games it is for and the pictures it names."""
    for file in sorted((assets / "appearance").glob("*.toml")):
        look = tomllib.loads(file.read_text(encoding="utf-8"))
        yield file, look.get("games", []), look.get("card", {}).get("pictures", {})


def name_pictures(file, pictures):
    """Writes a look's [card.pictures], in place of the one it has or at its end."""
    # What of the table there is: its lines up to the first that is no game's, as a comment on what follows.
    with open(file, encoding="utf-8", newline="") as f:
        text = f.read()
    end = "\r\n" if "\r\n" in text else "\n"
    lines = ["[card.pictures]", *(f'"{game}" = "{name}"' for game, name in sorted(pictures.items()))]
    table = re.search(r"^\[card\.pictures\][^\n]*\n(?:[\w\"'][^\n]*(?:\n|$))*", text, re.MULTILINE)
    if table:
        text = text[: table.start()] + end.join(lines) + end + text[table.end() :]
    elif pictures:
        about = "# Made by bingle-3d's assets-src/card_pictures.py, which writes this table too."
        text = text.rstrip("\r\n") + end * 2 + end.join([about, *lines]) + end
    if tomllib.loads(text).get("card", {}).get("pictures", {}) != pictures:
        sys.exit(f"{file}: its [card.pictures] is not written as this script can change it")
    with open(file, "w", encoding="utf-8", newline="") as f:
        f.write(text)


def draw(client, url, assets, record, out, private):
    """Has the client draw every game the record is not right for, and gives the record as it is then."""
    out.mkdir()
    (out / RECORD).write_text(json.dumps(record))
    (out / "config").mkdir()
    (out / "config/config.toml").write_text('name = "Pictures"\nauto_login = true\n')
    env = {**os.environ, "BINGLE3D_CONFIG_DIR": str(out / "config"), "BINGLE3D_CACHE_DIR": str(out / "cache")}
    env.pop("BINGLE3D_PRIVATE_DIR", None)
    command = [client, "--server", url, "--no-audio-devices", "--desktop", "--card-pictures", out]
    if private:
        command += ["--private-dir", assets]
    with open(out / "client.log", "wb") as log:
        ended = subprocess.run(command, env=env, stdout=log, stderr=log, timeout=1800)
    if ended.returncode:
        sys.exit((out / "client.log").read_text(errors="replace")[-3000:] + "\nthe client could not draw them all")
    return json.loads((out / RECORD).read_text())


def put(out, assets):
    """Puts the pictures drawn with the looks, and names each in its game's."""
    cards = assets / CARDS
    drawn = {picture.stem: picture for picture in out.glob("*.png")}
    there = {file: spots(file) for file in sorted(cards.glob("*.png"))}
    looks = list(looks_of(assets))
    named = {game: name for _, _, pictures in looks for game, name in pictures.items()}
    redrawn = 0
    for game in sorted(drawn):
        if game in named and not (assets / named[game]).match(f"{CARDS}/*.png"):
            continue
        seen = spots(drawn[game])
        was = assets / named[game] if game in named else None
        # The one it has first, then any other.
        like = [file for file in sorted(there, key=lambda f: f != was) if alike(there[file], seen)]
        if like:
            named[game] = f"{CARDS}/{like[0].name}"
            continue
        cards.mkdir(parents=True, exist_ok=True)
        file = cards / f"{game}.png"
        palette = "split[a][b];[a]palettegen=reserve_transparent=0[p];[b][p]paletteuse=dither=sierra2_4a"
        args = ["-filter_complex", palette, "-pred", "mixed", "-compression_level", "9", "-bitexact"]
        ffmpeg("-i", drawn[game], *args, file)
        # A game that shared its file, and no longer looks like it, leaves that to the others.
        others = [g for g, name in named.items() if name == f"{CARDS}/{file.name}" and g != game and g not in drawn]
        if others:
            sys.exit(f"{file.name} is the picture of {', '.join(others)} too: draw those with it")
        there[file] = spots(file)
        named[game] = f"{CARDS}/{file.name}"
        redrawn += 1
    for file, games, pictures in looks:
        now = {game: named[game] for game in games if game in named}
        if now != pictures:
            name_pictures(file, now)
    kept = {name for _, _, pictures in looks_of(assets) for name in pictures.values()}
    for file in cards.glob("*.png"):
        if f"{CARDS}/{file.name}" not in kept:
            file.unlink()
    print(f"{assets}: {len(drawn)} drawn, {redrawn} of them another picture than before, {len(kept)} files in all")


def compile_in():
    """Names the pictures in the client's list of its files (src/assets.rs)."""
    source = ROOT / "src/assets.rs"
    with open(source, encoding="utf-8", newline="") as f:
        text = f.read()
    end = "\r\n" if "\r\n" in text else "\n"
    text = re.sub(rf' *"{CARDS}/[^"]*",\r?\n', "", text)
    lines = "".join(f'    "{CARDS}/{f.name}",{end}' for f in sorted((ROOT / "assets" / CARDS).glob("*.png")))
    first_sound = text.index('    "sounds/')
    with open(source, "w", encoding="utf-8", newline="") as f:
        f.write(text[:first_sound] + lines + text[first_sound:])


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("games", nargs="*", metavar="GAME", help="draw these, whatever the record says")
    args.add_argument("--all", action="store_true", help="draw every game")
    args.add_argument("--looks", nargs="+", type=Path, help="private folders of looks, in place of assets/")
    args.add_argument("--record", type=Path, help="the record of those")
    args.add_argument("--client", help="a bingle-3d already built")
    args.add_argument("--server", help="a Bingle already built")
    args.add_argument("--tags", help="the build tags of the Bingle to build")
    args = args.parse_args()
    if bool(args.looks) != bool(args.record):
        sys.exit("--looks and --record go together")
    folders = [folder.resolve() for folder in args.looks or [ROOT / "assets"]]
    file = args.record or ROOT / "assets-src" / RECORD
    record = json.loads(file.read_text()) if file.exists() else {}
    record = {} if args.all else {game: was for game, was in record.items() if game not in args.games}
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as scratch:
        client, server = built(args, scratch)
        running, url = serve(server, scratch)
        try:
            outs = []
            for n, assets in enumerate(folders):
                out = Path(scratch) / f"drawn{n}"
                record |= draw(client, url, assets, record, out, bool(args.looks))
                outs.append((out, assets))
        finally:
            running.kill()
            running.wait()
        for out, assets in outs:
            put(out, assets)
    # A game no server has is in the record too: nothing of it is missing.
    games = sorted({game for assets in folders for _, games, _ in looks_of(assets) for game in games})
    text = json.dumps({game: record.get(game) for game in games}, indent=2) + "\n"
    file.write_text(text, encoding="utf-8", newline="\n")
    if not args.looks:
        compile_in()


if __name__ == "__main__":
    main()
