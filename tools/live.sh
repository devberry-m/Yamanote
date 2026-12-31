#!/bin/bash
# tools/live.sh NAME RUN FRAMES EVERY KEYS [OPTIONS]: go on from a test run in a real window, pressing keys (see press.py).
#   Run it under Xvfb / a headless display. Pictures go to work/live/NAME, which must be new.
set -euo pipefail
cd "$(dirname "$0")/.."
from=work/runs/${2:?} out=work/live/${1:?}
scene=$(ls -v "$from"/scene-*.local | tail -1)
start=${scene##*scene-}
start=${start%.local}
mkdir -p work/live; mkdir "$out"
if [ -d "$from/user" ]; then cp -r "$from/user" "$out/"; fi
target/release/yamanote --game dump/dso-usa.decrypted.3ds --data "$out" --replay "$from/inputs.txt" --resume "$scene" --frames $((start + $3)) \
  --resolution 3 --dump "$(seq -s, $((start + $4)) "$4" $((start + $3)))" "${@:6}" &
game=$!
sleep 1
if ! tools/press.py "$5"; then
    kill "$game" 2>/dev/null || true
    wait "$game" || true
    exit 1
fi
wait "$game"
