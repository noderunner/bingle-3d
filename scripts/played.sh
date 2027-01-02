# Plays Bingle's games at random and writes what they offered, for the test that every look draws it
# (src/played.rs): of each game a look here names, to tests/fixtures/played/selections.json. Bingle is run
# from the checkout beside this one. Needs Go and Python. About fifteen seconds.
#
#   bash scripts/played.sh
#   cargo test -- played::
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
bingle=${BINGLE_CHECKOUT:-$here/../bingle}
mapfile -t games < <(python3 - "$here"/assets/appearance/*.toml <<'PY'
import sys, tomllib
for file in sys.argv[1:]:
    look = tomllib.load(open(file, "rb"))
    if "pieces" in look or "cards" in look:
        print(*look["games"], sep="\n")
PY
)
cd "$bingle"
go run ./scripts/selections -games 10 -o "$here/tests/fixtures/played/selections.json" "${games[@]}"
