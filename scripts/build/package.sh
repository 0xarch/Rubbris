#!/usr/bin/env bash
set -euo pipefail
project_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$project_root"
source /etc/os-release
package_version=0.16.0beta2
output="$project_root/dist"
mkdir -p "$output"
package_work=$(mktemp -d)
trap 'rm -rf -- "$package_work"' EXIT
source_dir="$package_work/rubbris-$package_version"
mkdir -p "$source_dir"
# Include tracked and new project files, respecting .gitignore for reference repos.
git -c safe.directory="$project_root" ls-files --cached --others --exclude-standard -z |
  while IFS= read -r -d '' file; do
    if [[ -f $file || -L $file ]]; then printf '%s\0' "$file"; fi
  done | tar --null -T - -cf - | tar -xf - -C "$source_dir"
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
