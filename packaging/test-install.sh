#!/bin/sh
# Installs a FivePlay package the way a player would, on a clean copy of the
# distribution, and plays it for a few seconds: the check every release has to
# pass (.github/workflows/build.yml, job "install").
#
#   docker run --rm -v "$PWD:/repo:ro" -v "$PWD/dist:/dist:ro" -v "$PWD/out:/out" \
#     debian:12 sh /repo/packaging/test-install.sh
#
# /dist holds the packages, /out gets a screenshot of the running game.
set -eu

. /etc/os-release
arch=$(uname -m)
echo "== $PRETTY_NAME on $arch"

# 1. Install only the package: what it needs has to come with it.
# 2. Then a screen and a graphics driver, which a player's desktop has.
case "$ID" in
  debian | ubuntu)
    export DEBIAN_FRONTEND=noninteractive
    deb=$([ "$arch" = x86_64 ] && echo amd64 || echo arm64)
    apt-get update -q
    apt-get install -yq --no-install-recommends /dist/fiveplay_*_"$deb".deb
    screen="apt-get install -yq --no-install-recommends xvfb mesa-vulkan-drivers"
    ;;
  fedora)
    dnf install -yq --setopt=install_weak_deps=False /dist/fiveplay-*."$arch".rpm
    screen="dnf install -yq --setopt=install_weak_deps=False xorg-x11-server-Xvfb mesa-vulkan-drivers"
    ;;
  opensuse*)
    zypper --non-interactive --quiet refresh
    zypper --non-interactive install --no-recommends --allow-unsigned-rpm /dist/fiveplay-*."$arch".rpm
    screen="zypper --non-interactive install --no-recommends xorg-x11-server-Xvfb libvulkan_lvp"
    ;;
  arch)
    pacman -Syu --noconfirm
    pacman -U --noconfirm /dist/fiveplay-bin-*-"$arch".pkg.tar.zst
    screen="pacman -S --noconfirm xorg-server-xvfb vulkan-swrast"
    ;;
  alpine)
    apk add --allow-untrusted /dist/fiveplay-*-alpine-"$arch".apk
    screen="apk add xvfb mesa-vulkan-swrast"
    ;;
  void)
    mkdir /packages
    cp /dist/fiveplay-*."$arch".xbps /packages/
    xbps-install -Syu xbps
    xbps-rindex -a /packages/*.xbps
    xbps-install -Sy --repository=/packages fiveplay
    screen="xbps-install -y xorg-server-xvfb mesa-vulkan-lavapipe"
    ;;
  *)
    echo "No package for $ID" >&2
    exit 1
    ;;
esac

echo "== Files"
test -x /usr/bin/fiveplay
test -s /usr/share/applications/fiveplay.desktop
test -s /usr/share/icons/hicolor/512x512/apps/fiveplay.png
if ldd /usr/bin/fiveplay | grep "not found"; then exit 1; fi
# The game opens these itself, so ldd does not list them.
missing=0
for lib in libX11.so.6 libX11-xcb.so.1 libXcursor.so.1 libXi.so.6 \
  libxkbcommon.so.0 libxkbcommon-x11.so.0 libvulkan.so.1; do
  # Not every bare system has find.
  found=
  for file in /usr/lib/"$lib" /usr/lib64/"$lib" /lib/"$lib" /usr/lib/*-linux-gnu/"$lib"; do
    [ ! -e "$file" ] || found=$file
  done
  echo "$lib: ${found:-MISSING}"
  [ -n "$found" ] || missing=1
done
[ "$missing" = 0 ]

$screen
echo "== Play"
sh "$(dirname "$0")/test-play.sh" /usr/bin/fiveplay "$ID-$arch"
if [ "$ID" = debian ] && ls /dist/*"$arch".AppImage >/dev/null 2>&1; then
  # Containers have no FUSE: the AppImage unpacks itself instead.
  export APPIMAGE_EXTRACT_AND_RUN=1
  cp /dist/FivePlay-"$arch".AppImage /tmp/FivePlay
  chmod +x /tmp/FivePlay
  sh "$(dirname "$0")/test-play.sh" /tmp/FivePlay "appimage-$arch"
fi
echo "== $PRETTY_NAME: installed and played"
