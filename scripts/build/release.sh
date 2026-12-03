#!/usr/bin/env bash
set -euo pipefail
project_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$project_root"
source /etc/os-release
requested=${1:-$ID}
if [[ $requested != "$ID" ]]; then
  echo "Requested $requested package, but host is $ID. Run inside the matching distribution." >&2
  exit 1
fi
case "$ID" in
  arch|debian|ubuntu|fedora) ;;
  *) echo "Unsupported distribution: $ID" >&2; exit 1 ;;
esac
# Keep binary location consistent across Cargo, native recipes and artifact staging.
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$project_root/target"}
if [[ $CARGO_TARGET_DIR != /* ]]; then export CARGO_TARGET_DIR="$project_root/$CARGO_TARGET_DIR"; fi
if [[ $ID == arch && $EUID == 0 ]]; then
  if [[ ${GITHUB_ACTIONS:-false} != true ]]; then echo 'Run cargo release-arch as an unprivileged user.' >&2; exit 1; fi
  id builder &>/dev/null || useradd --create-home builder
  chown -R builder:builder "$project_root" "${CARGO_HOME:?}" "${RUSTUP_HOME:?}"
  exec runuser -u builder -- env PATH="$PATH" CARGO_HOME="$CARGO_HOME" RUSTUP_HOME="$RUSTUP_HOME" CARGO_TARGET_DIR="$CARGO_TARGET_DIR" bash "$0" arch
fi
bash scripts/build/build.sh release
bash scripts/build/package.sh
mkdir -p dist
cp "$CARGO_TARGET_DIR/release/rubbris" dist/rubbris
for manifest in plugins/*/manifest.json; do
  plugin_name=$(basename -- "$(dirname -- "$manifest")")
  cp "$CARGO_TARGET_DIR/release/rubbris-plugin-$plugin_name" "dist/rubbris-plugin-$plugin_name"
done
ldd dist/rubbris > dist/runtime-libraries.txt
(cd dist && find . -maxdepth 1 -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0 sha256sum > SHA256SUMS)
