# Prints the version a merge into main is released as (docs/plan.md, decision 11): Cargo.toml's
# major and minor, and one more than the patch of the newest release of those, or 0 for the
# first. The tags of the releases so far are read from the input, one a line (`v0.0.2`);
# any other line is passed over.
#
#   git ls-remote --tags --refs origin 'v*' | sed 's|.*refs/tags/||' |
#     bash scripts/release-version.sh [Cargo.toml]
#
# Cargo.toml's version is MAJOR.MINOR.0-dev: the patch is this script's, and -dev says a build
# is not a release. Raising MAJOR or MINOR there, by hand in a pull request, makes the next
# release MAJOR.MINOR.0. A Cargo.toml below a release already made is refused.
set -eu
toml=${1:-Cargo.toml}
base=$(sed -n 's/^version = "\([0-9][0-9]*\)\.\([0-9][0-9]*\)\.0-dev".*/\1 \2/p' "$toml" | head -1)
if [ -z "$base" ]; then
  echo "$toml: the version is not MAJOR.MINOR.0-dev" >&2
  exit 1
fi
tr -d '\r' | awk -v base="$base" '
  BEGIN { split(base, b, " "); major = b[1] + 0; minor = b[2] + 0; patch = 0 }
  /^v[0-9]+\.[0-9]+\.[0-9]+$/ {
    split(substr($0, 2), t, ".")
    if (t[1] + 0 > major || (t[1] + 0 == major && t[2] + 0 > minor)) {
      above = $0
    } else if (t[1] + 0 == major && t[2] + 0 == minor && t[3] + 1 > patch) {
      patch = t[3] + 1
    }
  }
  END {
    if (above != "") {
      printf "Cargo.toml says %d.%d, below the release %s\n", major, minor, above > "/dev/stderr"
      exit 1
    }
    printf "%d.%d.%d\n", major, minor, patch
  }'
