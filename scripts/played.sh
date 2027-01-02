# Plays Bingle's games at random and writes what they offered, for the test that every look draws it
# (src/played.rs): of each game a look here names, to tests/fixtures/played/selections.json. Bingle is run
# from the checkout beside this one. Needs Go and Python 3.11. About fifteen seconds.
#
#   bash scripts/played.sh
#   cargo test -- played::
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
bingle=${BINGLE_CHECKOUT:-$here/../bingle}

# In Windows python3 is there and is no Python, only a word about the Store: the one that runs is taken.
python=
for name in python3 python; do
    if "$name" -c 'import tomllib' 2>/dev/null; then
        python=$name
        break
    fi
done
if [ -z "$python" ]; then
    echo "$0: needs Python 3.11 or newer" >&2
    exit 1
fi

# In a variable first: of a command that only feeds mapfile, nobody hears that it failed.
named=$("$python" - "$here"/assets/appearance/*.toml <<'PY'
import sys, tomllib
for file in sys.argv[1:]:
    look = tomllib.load(open(file, "rb"))
    if "pieces" in look or "cards" in look:
        print(*look["games"], sep="\n")
PY
)
mapfile -t games <<<"${named//$'\r'/}"
if [ -z "$named" ]; then
    echo "$0: no look names a game" >&2 # and with no game named, all there are would be played
    exit 1
fi
cd "$bingle"
go run ./scripts/selections -games 10 -o "$here/tests/fixtures/played/selections.json" "${games[@]}"
