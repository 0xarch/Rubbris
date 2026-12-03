#!/usr/bin/env bash
set -euo pipefail
project_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$project_root"
source /etc/os-release
package_version=0.18.0
output="$project_root/dist"
mkdir -p "$output"
package_work=$(mktemp -d)
trap 'rm -rf -- "$package_work"' EXIT
source_dir="$package_work/rubbris-$package_version"
mkdir -p "$source_dir"
# A checkout uses Git's file list; release source archives use explicit project roots.
git_root=$(git -c safe.directory="$project_root" rev-parse --show-toplevel 2>/dev/null || true)
if [[ $git_root == "$project_root" ]]; then
  git -c safe.directory="$project_root" ls-files --cached --others --exclude-standard -z |
    while IFS= read -r -d '' file; do
      if [[ -f $file || -L $file ]]; then printf '%s\0' "$file"; fi
    done | tar --null -T - -cf - | tar -xf - -C "$source_dir"
else
  [[ -f Cargo.toml && -f Cargo.lock && -f src/main/main.rs ]] || { echo 'Incomplete Rubbris source directory.' >&2; exit 1; }
  source_entries=()
  for entry in Cargo.toml Cargo.lock build.rs LICENSE README.md CHANGELOG.md STRUCTURES.md .cargo .github src xtask scripts packaging docs po plugins; do
    if [[ -e $entry ]]; then source_entries+=("$entry"); fi
  done
  tar --exclude='.git' --exclude='target' --exclude='dist' --exclude='lutris' --exclude='nautilus' \
    -cf - "${source_entries[@]}" | tar -xf - -C "$source_dir"
fi
# A shared Cargo cache makes native recipe builds incremental locally and in CI.
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$project_root/target"}
if [[ $CARGO_TARGET_DIR != /* ]]; then export CARGO_TARGET_DIR="$project_root/$CARGO_TARGET_DIR"; fi
case "$ID" in
  arch)
    if (( EUID == 0 )); then echo 'Arch packages must be built as an unprivileged user.' >&2; exit 1; fi
    cp packaging/arch/PKGBUILD "$package_work/PKGBUILD"
    tar -czf "$package_work/rubbris-$package_version.tar.gz" -C "$package_work" "rubbris-$package_version"
    (cd "$package_work" && makepkg --nodeps --noconfirm --cleanbuild)
    cp "$package_work"/*.pkg.tar.zst "$output/"
    ;;
  debian|ubuntu)
    cp -a packaging/debian "$source_dir/debian"
    # Binary-only packages; dependencies must already be installed.
    (cd "$source_dir" && dpkg-buildpackage -b -us -uc -d)
    cp "$package_work"/*.deb "$output/"
    ;;
  fedora)
    mkdir -p "$package_work/rpm/SOURCES"
    tar -czf "$package_work/rpm/SOURCES/rubbris-$package_version.tar.gz" -C "$package_work" "rubbris-$package_version"
    rpmbuild -bb --nodeps --define "_topdir $package_work/rpm" packaging/fedora/rubbris.spec
    cp "$package_work"/rpm/RPMS/*/*.rpm "$output/"
    ;;
  *) echo "Unsupported distribution: $ID" >&2; exit 1 ;;
esac
