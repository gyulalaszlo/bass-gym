#!/usr/bin/env bash
# Regenerates the README's screenshots and animations in docs/media/, from the fake
# session (BASS_GYM_FAKE_SESSION) and its real-time demo (BASS_GYM_DEMO). Needs ffmpeg.
#
#   scripts/readme-media.sh
#
# Runs with HOME set to a temporary folder, so your settings and presets stay untouched.
set -euo pipefail

cd "$(dirname "$0")/.."
command -v ffmpeg >/dev/null || { echo "needs ffmpeg (brew install ffmpeg)" >&2; exit 1; }

OUT=docs/media
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$OUT"

cargo build -p bass-gym --release
BIN=$(pwd)/target/release/bass-gym

# run <name> [VAR=value ...]: the app on a fresh, empty home folder.
run() {
  local name=$1
  shift
  local home="$WORK/home-$name"
  mkdir -p "$home"
  env HOME="$home" BASS_GYM_SIZE="${SIZE:-1280x800}" "$@" "$BIN" >"$WORK/$name.log" 2>&1 ||
    { cat "$WORK/$name.log" >&2; exit 1; }
}

# shot <name> [VAR=value ...]: a PNG screenshot.
shot() {
  local name=$1
  shift
  echo "==> $OUT/$name.png"
  run "$name" BASS_GYM_SCREENSHOT="$WORK/$name.ppm" "$@"
  ffmpeg -loglevel error -y -i "$WORK/$name.ppm" "$OUT/$name.png"
}

# anim <name> <seconds> [VAR=value ...]: a GIF of the demo, 15 fps, 960 px wide.
anim() {
  local name=$1 seconds=$2
  shift 2
  echo "==> $OUT/$name.gif"
  run "$name" BASS_GYM_DEMO=1 BASS_GYM_RECORD="$WORK/$name" \
    BASS_GYM_RECORD_FPS=15 BASS_GYM_RECORD_SECONDS="$seconds" "$@"
  local scale="fps=15,scale=960:-1:flags=lanczos"
  ffmpeg -loglevel error -y -framerate 15 -i "$WORK/$name/frame-%05d.png" \
    -vf "$scale,palettegen=max_colors=128:stats_mode=diff" "$WORK/$name-palette.png"
  ffmpeg -loglevel error -y -framerate 15 -i "$WORK/$name/frame-%05d.png" -i "$WORK/$name-palette.png" \
    -lavfi "$scale[x];[x][1:v]paletteuse=dither=bayer:bayer_scale=5:diff_mode=rectangle" \
    -loop 0 "$OUT/$name.gif"
}

anim demo-timing 12
SIZE=1280x900 anim demo-chords 12 BASS_GYM_EXERCISE=diatonic_chords
anim demo-scales 10 BASS_GYM_EXERCISE=basic_scales

shot basic-timing BASS_GYM_FAKE_SESSION=grid
shot results-score BASS_GYM_FAKE_SESSION=1
shot results-stats BASS_GYM_FAKE_SESSION=stats
shot marker-editor BASS_GYM_FAKE_SESSION=editor
SIZE=1280x900 shot basic-chords BASS_GYM_EXERCISE=diatonic_chords BASS_GYM_FAKE_SESSION=grid
shot preferences BASS_GYM_PREFS=display

ls -lh "$OUT"
