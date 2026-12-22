#!/usr/bin/env bash
# Writes the release notes for TAG (Markdown, to stdout) from the commits
# since the previous release tag:
#   bash tools/release-notes.sh V0.7 [owner/repo] [commit] > notes.md
# (commit defaults to HEAD: the commit being released).
# Commits are grouped by their prefix (feat: new, fix: fixes, no prefix:
# changes, chore/ci/docs/test...: other); each shows its message body, without trailers such as
# Co-Authored-By. Version bumps and merges are left out. Used by the release
# job in .github/workflows/build.yml (it needs the full history and tags).
set -euo pipefail

tag="${1:?usage: release-notes.sh TAG [owner/repo] [commit]}"
repo="${2:-draftiermovie/fiveplay}"
ref="${3:-HEAD}"

# The previous release: the nearest release tag (V1.2 / v1.2.3 style) in the
# released commit's history, other than this release's own tag.
prev=$(git describe --tags --abbrev=0 --match 'V*' --match 'v*' --exclude "$tag" "$ref" 2>/dev/null || true)
range="${prev:+$prev..}$ref"

section() {
  # $1: heading, $2: regex for the commit subject prefixes to include.
  local heading="$1" pattern="$2" printed=0 hash subject title
  while read -r hash; do
    subject=$(git log -1 --format=%s "$hash")
    [[ "$subject" =~ $pattern ]] || continue
    [[ "$subject" =~ ^chore:\ version ]] && continue
    if [ "$printed" = 0 ]; then
      printf '## %s\n\n' "$heading"
      printed=1
    fi
    # "feat: a thing" -> "A thing"
    title="${subject#*: }"
    [ "$title" = "$subject" ] || title="${title^}"
    printf '### %s\n\n' "$title"
    git log -1 --format=%b "$hash" |
      grep -viE '^(co-authored-by|claude-session|signed-off-by):' |
      sed -e '/./,$!d' |
      cat -s
    printf '\n'
  done < <(git log --no-merges --reverse --format=%H "$range")
}

printf '# FivePlay %s\n\n' "$tag"
section "New" '^feat(\(.*\))?!?:'
section "Fixes" '^fix(\(.*\))?!?:'
# Commits written without a prefix ("Improve crouching") are changes too.
section "Changes" '^[^:]*$'
section "Other changes" '^(chore|ci|docs|refactor|perf|test|build|style)(\(.*\))?!?:'

cat <<'EOF'
## Which file do I download?

| You have | Download |
| --- | --- |
| Windows, want an installer (Start menu and desktop shortcuts, uninstall in Apps & Features) | `FivePlay.msi` |
| Windows, want a single file to run from anywhere | `FivePlay.exe` |
| macOS (Apple silicon or Intel) | `FivePlay-macOS.dmg`, then right-click > Open the first time |
| Linux, any distribution not below | `FivePlay-x86_64.AppImage` (make it executable); on ARM: `FivePlay-aarch64.AppImage` |
| Arch Linux (and Manjaro, EndeavourOS) | `fiveplay-bin-*-x86_64.pkg.tar.zst`, then `sudo pacman -U` it; ARM: the `aarch64` AppImage, or `makepkg -si` with `packaging/arch/PKGBUILD` |
| Debian, Ubuntu and derivatives | `fiveplay_*_amd64.deb`; on ARM: `fiveplay_*_arm64.deb` |
| Fedora, openSUSE | `fiveplay-*.x86_64.rpm`; on ARM: `fiveplay-*.aarch64.rpm` |
| Alpine Linux | `fiveplay-*-alpine-x86_64.apk` (ARM: `aarch64`), then `sudo apk add --allow-untrusted` it |
| Void Linux (glibc) | `fiveplay-*.x86_64.xbps` (ARM: `aarch64`), then `xbps-rindex -a` it and `sudo xbps-install --repository=$PWD fiveplay` |
| NixOS | Nothing: `nix run github:draftiermovie/fiveplay` |
| Running a server | Nothing: Docker servers (`docker-compose.yml`, Dokploy) download `fiveplay-server-*` and update themselves |
| Chromebook (Linux turned on in Settings > About ChromeOS > Developers) | the `.deb`: `amd64` for Intel/AMD, `arm64` for ARM (MediaTek, Snapdragon); open it from Files > Install with Linux |

FivePlay 0.7 and later check for new releases at start-up; on Windows the main menu's update button installs them.

EOF
if [ -n "$prev" ]; then
  printf '**Full changelog**: https://github.com/%s/compare/%s...%s\n' "$repo" "$prev" "$tag"
fi
