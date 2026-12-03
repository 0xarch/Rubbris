#!/usr/bin/env bash
set -euo pipefail
project_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$project_root"
: "${DESTDIR:?Set DESTDIR to a package staging directory}"
prefix=${PREFIX:-/usr}
binary=${RUBBRIS_BINARY:-${CARGO_TARGET_DIR:-target}/release/rubbris}
install -Dm755 "$binary" "$DESTDIR$prefix/bin/rubbris"
install -Dm644 packaging/assets/io.github._0xarch.Rubbris.desktop "$DESTDIR$prefix/share/applications/io.github._0xarch.Rubbris.desktop"
install -Dm644 packaging/assets/rubbris.svg "$DESTDIR$prefix/share/icons/hicolor/scalable/apps/rubbris.svg"
install -Dm644 packaging/assets/rubbris-symbolic.svg "$DESTDIR$prefix/share/icons/hicolor/symbolic/apps/rubbris-symbolic.svg"
install -Dm644 LICENSE "$DESTDIR$prefix/share/licenses/rubbris/LICENSE"
for language in zh_CN; do
  locale_file="$DESTDIR$prefix/share/locale/$language/LC_MESSAGES/rubbris.mo"
  mkdir -p "$(dirname -- "$locale_file")"
  msgfmt --check --check-format -o "$locale_file" "po/$language.po"
done
for manifest in plugins/*/manifest.json; do
  plugin_name=$(basename -- "$(dirname -- "$manifest")")
  plugin_binary="$(dirname -- "$binary")/rubbris-plugin-$plugin_name"
  install -Dm755 "$plugin_binary" "$DESTDIR$prefix/share/rubbris/plugins/org.rubbris.$plugin_name/rubbris-plugin-$plugin_name"
  install -Dm644 "$manifest" "$DESTDIR$prefix/share/rubbris/plugins/org.rubbris.$plugin_name/manifest.json"
done
