# Writes a release's version into Cargo.toml and Cargo.lock, in place of MAJOR.MINOR.0-dev, for
# that release's build alone: the release workflow runs it before building, and it is never
# committed (scripts/release-version.sh says which version).
#
#   bash scripts/release-stamp.sh 0.0.3 [DIR]
set -eu
v=$1
dir=${2:-.}
if ! printf '%s\n' "$v" | grep -Eqx '[0-9]+\.[0-9]+\.[0-9]+'; then
  echo "not a release's version: $v" >&2
  exit 1
fi
# No `$` anchors: a Windows checkout may end its lines with CR.
sed -i "s/^version = \"[0-9][0-9]*\.[0-9][0-9]*\.0-dev\"/version = \"$v\"/" "$dir/Cargo.toml"
sed -i "/^name = \"bingle-3d\"/{n;s/^version = \"[^\"]*\"/version = \"$v\"/;}" "$dir/Cargo.lock"
if ! grep -q "^version = \"$v\"" "$dir/Cargo.toml" ||
  ! grep -A1 '^name = "bingle-3d"' "$dir/Cargo.lock" | grep -q "^version = \"$v\""; then
  echo "could not write $v into Cargo.toml and Cargo.lock" >&2
  exit 1
fi
