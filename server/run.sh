#!/bin/sh
# Starts the FivePlay server in the Docker image, on the newest release.
#
# Downloads the latest GitHub release's server binary for this machine
# (fiveplay-server-x86_64 / fiveplay-server-aarch64), checks it against the
# SHA-256 GitHub publishes for it and runs it, telling it which release it is
# (FIVEPLAY_RELEASE) so it can restart itself when a newer one comes out (see
# server/src/update.rs; Docker's restart policy brings it back through this
# script). If anything fails (no network, GitHub down, no binary for this
# machine) it runs the server built into the image instead.
#
# FIVEPLAY_AUTO_UPDATE=0 always runs the built-in server.
set -u
repo="${FIVEPLAY_UPDATE_REPO:-draftiermovie/fiveplay}"
dir="${FIVEPLAY_DATA:-/var/lib/fiveplay}"
builtin="${FIVEPLAY_BUILTIN:-/usr/local/bin/fiveplay-server}"

latest() {
  json=$(curl -fsSL --max-time 20 -H "Accept: application/vnd.github+json" \
    "${FIVEPLAY_UPDATE_API:-https://api.github.com}/repos/$repo/releases/latest") || return 1
  asset="fiveplay-server-$(uname -m)"
  tag=$(printf '%s' "$json" | jq -r '.tag_name // empty')
  url=$(printf '%s' "$json" | jq -r --arg n "$asset" '.assets[] | select(.name == $n) | .browser_download_url')
  sum=$(printf '%s' "$json" | jq -r --arg n "$asset" '.assets[] | select(.name == $n) | .digest // empty')
  sum="${sum#sha256:}"
  [ -n "$tag" ] && [ -n "$url" ] && [ -n "$sum" ] || {
    echo "auto-update: the latest release has no $asset; running the built-in server"
    return 1
  }
  bin="$dir/fiveplay-server-$tag"
  if [ ! -x "$bin" ]; then
    echo "auto-update: downloading $asset from release $tag"
    curl -fsSL --max-time 300 -o "$dir/download" "$url" || return 1
    if ! echo "$sum  $dir/download" | sha256sum -c - > /dev/null 2>&1; then
      echo "auto-update: the download does not match its published checksum"
      rm -f "$dir/download"
      return 1
    fi
    chmod 755 "$dir/download"
    # Keep only this release's binary.
    rm -f "$dir"/fiveplay-server-*
    mv "$dir/download" "$bin"
  fi
  echo "auto-update: running release $tag"
  export FIVEPLAY_RELEASE="$tag"
  exec "$bin" "$@"
}

if [ "${FIVEPLAY_AUTO_UPDATE:-1}" != 0 ]; then
  mkdir -p "$dir" 2> /dev/null
  latest "$@"
  # No newer release could be fetched: keep the last one downloaded.
  for kept in "$dir"/fiveplay-server-*; do
    [ -x "$kept" ] || continue
    tag="${kept##*/fiveplay-server-}"
    echo "auto-update: running the release downloaded before, $tag"
    export FIVEPLAY_RELEASE="$tag"
    exec "$kept" "$@"
  done
fi
exec "$builtin" "$@"
