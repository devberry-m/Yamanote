#!/usr/bin/env bash
# Package portable Linux or Windows x64 release zips into out/packages/.
# Usage: scripts/pack.sh linux | windows
#
# Builds a stripped, path-remapped release binary with bundled SDL3, checks
# dependencies, and packs yamanote-<VERSION>-<platform>-x64.zip with
# recomplauncher.json, README.txt, LICENSE.txt, and third-party notices.
# Never includes any cartridge image, save data, or private files.
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || . "$HOME/.cargo/env"

sys=${1:?Usage: scripts/pack.sh linux | windows}
ver=$(tr -d '[:space:]' < VERSION)

if [ ! -d engine/vendor ]; then
    ./scripts/fetch_engine.sh
else
    read -r _ pin < <(grep -v '^#' engine_pin.txt)
    actual=$(git -C engine rev-parse HEAD)
    if [ "$actual" != "$pin" ]; then
        echo "engine is at $actual, expected $pin. Run scripts/fetch_engine.sh." >&2
        exit 1
    fi
fi

export CMAKE="$PWD/engine/scripts/cmake-sdl"
export CARGO_PROFILE_RELEASE_STRIP=symbols
export CARGO_PROFILE_RELEASE_DEBUG=0

case "$sys" in
linux)
    exe_name=yamanote
    export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target/release-linux}"
    export RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=$PWD=/src ${RUSTFLAGS:-}"
    cargo build --release --locked --features bundled-sdl --bin yamanote
    bin="$CARGO_TARGET_DIR/release/yamanote"
    ;;
windows)
    exe_name=yamanote.exe
    target=x86_64-pc-windows-gnullvm
    export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target/release-windows}"
    export CMAKE_GENERATOR=Ninja
    export CC_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-gcc
    export CXX_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-clang++
    export AR_x86_64_pc_windows_gnullvm=x86_64-w64-mingw32-ar
    export RC=x86_64-w64-mingw32-windres
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=$PWD=/src -C link-arg=-static"
    command -v "$CC_x86_64_pc_windows_gnullvm" >/dev/null || {
        echo "Missing llvm-mingw on PATH (expected $CC_x86_64_pc_windows_gnullvm)." >&2
        exit 1
    }
    if ! rustup target list --installed | grep -Fxq "$target"; then
        rustup target add "$target"
    fi
    cargo build --release --locked --features bundled-sdl --target "$target" --bin yamanote
    bin="$CARGO_TARGET_DIR/$target/release/yamanote.exe"
    objdump -f "$bin" | grep -F 'file format pei-x86-64' >/dev/null
    imports=$(objdump -p "$bin" | awk '/DLL Name:/ {print $3}')
    if [[ -z "$imports" ]] || grep -Eiq '^(lib(winpthread|gcc|stdc|unwind|c\+\+)|SDL3|vcruntime|msvcp|std-).*\.dll$' <<<"$imports"; then
        echo "Unexpected non-stock Windows DLL imports:" >&2
        printf '%s\n' "$imports" >&2
        exit 1
    fi
    ;;
*)
    echo "Usage: scripts/pack.sh linux | windows" >&2
    exit 2
    ;;
esac

name="yamanote-${ver}-${sys}-x64"
mkdir -p out/packages
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT

cp "$bin" "$stage/$exe_name"
cp recomplauncher.json "$stage/recomplauncher.json"
cp LICENSE "$stage/LICENSE.txt"

mkdir -p "$stage/licenses"
cp engine/LICENSE "$stage/licenses/Mido.txt"
cp assets/fonts/OFL.txt "$stage/licenses/BarlowCondensed.txt"
cp engine/vendor/zakuro-gpu/shaders/NOTICES.txt "$stage/licenses/shaders.txt"
for f in engine/vendor/LICENSE-*; do
    [ -f "$f" ] && cp "$f" "$stage/licenses/$(basename "$f").txt"
done
sdl_lic=("${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/sdl3-src-*/SDL/LICENSE.txt)
if [ -f "${sdl_lic[0]:-}" ]; then
    cp "${sdl_lic[0]}" "$stage/licenses/SDL3.txt"
fi

cat > "$stage/README.txt" <<'TXT'
Yamanote — Native 16:9 PC Port of Shin Megami Tensei: Devil Survivor Overclocked
================================================================================

Quick start
-----------
1. Place your own decrypted North American cartridge image at:
     dump/dso-usa.decrypted.3ds
   (Title ID: 0004000000038800, Product Code: CTR-P-AMTE)
2. Launch yamanote (or yamanote.exe on Windows), or pass:
     yamanote --game /path/to/dso-usa.decrypted.3ds --data user
3. Or use RecompLauncher (https://recomplauncher.com), which reads
   recomplauncher.json automatically and manages setup, saves, and settings.

No game files, ROM data, or proprietary assets are included in this package.
Saves and settings are stored in the user/ folder (or RECOMPLAUNCHER_DATA).

Default controls
----------------
  D-Pad / Circle Pad : Arrow keys / W A S D  (or Controller D-Pad / Left Stick)
  A / B              : Enter / Esc           (or East / South — swappable)
  X / Y              : X / C                 (or North / West)
  L / R              : Q / E                 (or LB / RB)
  Start / Select     : Space / Backspace     (or Start / Back)
  Touch              : Mouse left-click

Shortcuts
---------
  F3 / L3            : Open Options (pauses gameplay)
  Shift / RT (hold)  : Fast-forward (T to toggle, [ / ] to adjust speed)
  F1 / F2            : Toggle Single Screen / Side by Side, flip side panel
  Tab / R3           : Toggle raw 3DS top-screen overlay
  F11                : Toggle Fullscreen
  F9 / F12 / I       : Save PNG screenshot to captures/
  F10 / O            : Start/stop 60 fps MP4 video recording (requires ffmpeg)

Source, documentation, and issue tracker:
  https://github.com/devberry-m/Yamanote
TXT

if [ "$sys" = "windows" ]; then
    sed -i 's/$/\r/' "$stage/README.txt" "$stage/LICENSE.txt"
fi

python3 - "$stage" "$name" "$exe_name" <<'PY'
from pathlib import Path
import sys
import zipfile

stage, name, exe_name = Path(sys.argv[1]), sys.argv[2], sys.argv[3]
program = (stage / exe_name).read_bytes()
cwd_bytes = str(Path.cwd()).encode()
if cwd_bytes in program:
    sys.exit(f"Build path {Path.cwd()} embedded in {exe_name}")

out_zip = Path("out/packages") / f"{name}.zip"
with zipfile.ZipFile(out_zip, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as z:
    for path in sorted(stage.rglob("*")):
        if path.is_file():
            z.write(path, Path(name) / path.relative_to(stage))
print(f"Packed {out_zip} ({out_zip.stat().st_size:,} bytes)")
PY
