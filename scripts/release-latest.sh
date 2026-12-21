# Prints the flag that says whether the release of VERSION is to be GitHub's "latest":
# `--latest`, or `--latest=false` when the release that is latest now (its tag, `v0.0.9`) is of a
# newer version. Merges close together are built side by side, and an older one can finish last;
# left to itself, GitHub gives "latest" to whichever was published last.
#
#   bash scripts/release-latest.sh "$VERSION" "$(gh release view --json tagName --jq .tagName)"
set -eu
version=$1
latest=${2:-}
latest=${latest#v}
if [ -n "$latest" ] && [ "$latest" != "$version" ] &&
  [ "$(printf '%s\n%s\n' "$latest" "$version" | sort -V | tail -n 1)" = "$latest" ]; then
  echo --latest=false
else
  echo --latest
fi
