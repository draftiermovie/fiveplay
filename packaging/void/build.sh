#!/bin/sh
# Makes the Void Linux package (glibc) from the same program as the other
# Linux packages, in a Void container:
#
#   docker run --rm -v "$PWD:/repo:ro" -v "$PWD/dist:/dist" \
#     ghcr.io/void-linux/void-glibc-full sh /repo/packaging/void/build.sh /dist/fiveplay
#
# The result is /dist/fiveplay-<version>_1.<arch>.xbps.
set -eu

program=$1
version=$(sed -n 's/^version = "\(.*\)"/\1/p' /repo/Cargo.toml | head -n 1)
root=$(mktemp -d)
install -Dm755 "$program" "$root/usr/bin/fiveplay"
install -Dm644 /repo/packaging/linux/fiveplay.desktop -t "$root/usr/share/applications"
install -Dm644 /repo/packaging/icon.png "$root/usr/share/icons/hicolor/512x512/apps/fiveplay.png"
chmod 755 "$root"
cd /dist
xbps-create -A "$(uname -m)" -n "fiveplay-${version}_1" \
  -s "Fast arena shooter against bots or other players online" \
  -H "https://github.com/draftiermovie/fiveplay" \
  -m "FivePlay developers" -l "custom" \
  -D "glibc>=2.35 libgcc>=0 alsa-lib>=0 eudev-libudev>=0 wayland>=0 libX11>=0 libXcursor>=0 libXi>=0 libxkbcommon-x11>=0 vulkan-loader>=0" \
  "$root"
ls -l /dist
