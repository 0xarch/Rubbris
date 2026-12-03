#!/usr/bin/env bash
set -euo pipefail
# Run explicitly as root; this script never escalates privileges itself.
if (( EUID != 0 )); then
  echo 'Run this dependency installer as root.' >&2
  exit 1
fi
source /etc/os-release
case "$ID" in
  arch)
    pacman -Syu --noconfirm --needed base-devel gettext pkgconf gtk4 libadwaita sqlite openssl libarchive git curl ca-certificates
    ;;
  debian|ubuntu)
    export DEBIAN_FRONTEND=noninteractive
    apt-get update
    apt-get install -y --no-install-recommends build-essential gettext pkg-config libgtk-4-dev libadwaita-1-dev libsqlite3-dev libssl-dev liblzma-dev libzstd-dev git curl ca-certificates libarchive-tools debhelper dpkg-dev
    ;;
  fedora)
    dnf install -y gcc gcc-c++ make gettext pkgconf-pkg-config gtk4-devel libadwaita-devel sqlite-devel openssl-devel xz-devel libzstd-devel git curl ca-certificates bsdtar rpm-build
    ;;
  *) echo "Unsupported distribution: $ID" >&2; exit 1 ;;
esac
