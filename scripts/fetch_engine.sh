#!/usr/bin/env bash
# Puts the engine named in engine_pin.txt into engine/, at exactly that commit. Builds nothing.
# An engine/ with local changes is left alone.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
read -r url commit < <(grep -v '^#' "$root/engine_pin.txt")
into="$root/engine"
[ -e "$into" ] || git clone -q "$url" "$into"
[ -e "$into/.git" ] || { echo "$into is there but is not a git checkout: move it away first" >&2; exit 1; }
cd "$into"
git cat-file -e "$commit^{commit}" 2> /dev/null || git fetch -q origin
if [ "$(git rev-parse HEAD)" != "$commit" ]; then
  [ -z "$(git status --porcelain --untracked-files=no)" ] || { echo "engine/ has local changes: not touching it" >&2; exit 1; }
  git checkout -q --detach "$commit"
fi
echo "engine at $(git log -1 --format='%h, %ad' --date=short)"
