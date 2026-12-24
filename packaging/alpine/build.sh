#!/bin/sh
# Builds the Alpine package in an Alpine container:
#
#   docker run --rm -v "$PWD:/repo" -v "$PWD/dist:/dist" alpine:3.22 \
#     sh /repo/packaging/alpine/build.sh
#
# The result is /dist/fiveplay-<version>-alpine-<arch>.apk.
set -eu

apk update
apk add alpine-sdk rustup pkgconf alsa-lib-dev eudev-dev wayland-dev
export CARGO_HOME="${CARGO_HOME:-/repo/target-alpine/cargo}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/repo/target-alpine}"
export RUSTUP_HOME=/opt/rustup
rustup-init -y --profile minimal --no-modify-path
export PATH="$CARGO_HOME/bin:$PATH"

cd /repo
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
mkdir -p /build/packaging
# abuild writes next to the APKBUILD: work on a link farm, not in the repo.
for f in Cargo.toml Cargo.lock build.rs assets src net server; do ln -s "/repo/$f" "/build/$f"; done
cp -r packaging/. /build/packaging/
cd /build/packaging/alpine
sed -i "s/^pkgver=.*/pkgver=$version/" APKBUILD
# The packages are not signed by Alpine; players install them with
# --allow-untrusted. abuild wants a key all the same.
abuild-keygen -a -n
cp /root/.abuild/*.pub /etc/apk/keys/
REPODEST=/build/out abuild -F -r
cp "$(find /build/out -name 'fiveplay-[0-9]*.apk')" "/dist/fiveplay-$version-alpine-$(uname -m).apk"
ls -l /dist
