#!/usr/bin/env bash
set -euo pipefail
project_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$project_root"
: "${DESTDIR:?Set DESTDIR to a package staging directory}"
prefix=${PREFIX:-/usr}
binary=${RUBBRIS_BINARY:-${CARGO_TARGET_DIR:-target}/release/rubbris}
install -Dm755 "$binary" "$DESTDIR$prefix/bin/rubbris"
install -Dm644 packaging/assets/io.github.rubbris.Rubbris.desktop "$DESTDIR$prefix/share/applications/io.github.rubbris.Rubbris.desktop"
install -Dm644 packaging/assets/io.github.rubbris.Rubbris.svg "$DESTDIR$prefix/share/icons/hicolor/scalable/apps/io.github.rubbris.Rubbris.svg"
