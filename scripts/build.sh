#!/usr/bin/env bash
# Builds target/release/yamanote. Needs Rust, cmake and a C compiler; SDL3 is built in.
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo > /dev/null || . "$HOME/.cargo/env"
if [ ! -d engine/vendor ]; then
    ./scripts/fetch_engine.sh
else
    read -r _ pin < <(grep -v '^#' engine_pin.txt)
    actual=$(git -C engine rev-parse HEAD)
    if [ "$actual" != "$pin" ]; then
        echo "engine is at $actual, expected $pin. Save local changes and run scripts/fetch_engine.sh." >&2
        exit 1
    fi
fi
export CMAKE="$PWD/engine/scripts/cmake-sdl"
exec cargo build --release --features bundled-sdl "$@"
