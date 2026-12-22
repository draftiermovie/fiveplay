#!/bin/sh
# Starts a FivePlay program on a virtual screen, plays the practice range for
# a few seconds and checks that it drew a picture and left without an error:
#   sh packaging/test-play.sh <program> <name>
# Keeps the picture as /out/<name>.png (or in $OUT). Needs Xvfb and a Vulkan
# driver; Mesa's software one will do.
set -eu

program=$1
name=$2
out=${OUT:-/out}
work=$(mktemp -d)
cd "$work"
Xvfb :77 -screen 0 960x540x24 >xvfb.log 2>&1 &
xvfb=$!
trap 'kill $xvfb 2>/dev/null || true' EXIT
sleep 2
status=0
DISPLAY=:77 XDG_RUNTIME_DIR=$work FIVEPLAY_SAVE=$work/save.cfg \
  FIVEPLAY_NO_UPDATE_CHECK=1 FIVEPLAY_TEST_SCREEN=range \
  timeout 240 "$program" --smoke-test >play.log 2>&1 || status=$?
grep -v ALSA play.log | tail -n 40
if [ "$status" != 0 ]; then
  echo "The game stopped with error $status" >&2
  exit 1
fi
# A blank or black picture is only a few KB.
size=$(wc -c <screen-preview.png)
mkdir -p "$out"
cp screen-preview.png "$out/$name.png"
echo "$name: picture of $size bytes"
[ "$size" -gt 20000 ]
