#!/usr/bin/env bash
# Starts Devil Survivor Overclocked in a window. Saves are kept in user/ next to this file. Extra options are passed on, see --help.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
[ -x "$here/target/release/yamanote" ] || "$here/scripts/build.sh"
exec "$here/target/release/yamanote" --game "$here/dump/dso-usa.decrypted.3ds" --data "$here/user" "$@"
