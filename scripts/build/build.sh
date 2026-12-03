#!/usr/bin/env bash
set -euo pipefail
project_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$project_root"
mode=${1:-release}
case "$mode" in
  release) cargo_flags=(--release) ;;
  debug) cargo_flags=() ;;
  *) echo 'Usage: build.sh [release|debug]' >&2; exit 1 ;;
esac
# Keep this aligned with the gtk4/libadwaita Cargo feature floors.
pkg-config --atleast-version=4.8 gtk4
pkg-config --atleast-version=1.4 libadwaita-1
pkg-config --exists sqlite3
rustc --version
pkg-config --modversion gtk4 libadwaita-1 sqlite3
cargo build --bins --locked "${cargo_flags[@]}"
