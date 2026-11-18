#!/usr/bin/env bash
# Builds target/bundle/Bass Gym.app (and with --dmg a disk image next to it).
#
#   scripts/bundle-macos.sh [--universal] [--dmg]
#
#   --universal   arm64 + x86_64 binary (needs `rustup target add x86_64-apple-darwin
#                 aarch64-apple-darwin`)
#   --dmg         also make target/bundle/Bass-Gym-<version>.dmg
#
# Signs ad hoc, unless CODESIGN_IDENTITY names a signing identity (then with the
# hardened runtime and packaging/macos/entitlements.plist).
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT=$(pwd)

UNIVERSAL=0
DMG=0
for arg in "$@"; do
  case "$arg" in
    --universal) UNIVERSAL=1 ;;
    --dmg) DMG=1 ;;
    -h|--help) sed -n '2,11p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown option: $arg" >&2; exit 2 ;;
  esac
done

[[ "$(uname)" == Darwin ]] || { echo "macOS only" >&2; exit 1; }

NAME="Bass Gym"
EXE=bass-gym
VERSION=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version *= *"\(.*\)"/\1/p' Cargo.toml)
OUT="$ROOT/target/bundle"
APP="$OUT/$NAME.app"

# SoundFonts are build products of samples/: make them if they're missing.
shopt -s nullglob
fonts=(assets/soundfonts/*.sf2)
if (( ${#fonts[@]} == 0 )); then
  if [[ -d samples/e-piano ]] && compgen -G "samples/e-piano/*/*.flac" >/dev/null; then
    echo "==> building SoundFonts"
    cargo soundfonts
    fonts=(assets/soundfonts/*.sf2)
  else
    echo "warning: no SoundFonts (git lfs pull, then cargo soundfonts); only the FM e-piano will be offered" >&2
  fi
fi

echo "==> building $EXE $VERSION"
if (( UNIVERSAL )); then
  targets=(aarch64-apple-darwin x86_64-apple-darwin)
  installed=$(rustup target list --installed)
  for t in "${targets[@]}"; do
    grep -qx "$t" <<<"$installed" || { echo "missing target $t: rustup target add $t" >&2; exit 1; }
  done
  bins=()
  for t in "${targets[@]}"; do
    cargo build -p bass-gym --release --target "$t"
    bins+=("target/$t/release/$EXE")
  done
  BIN="$OUT/$EXE-universal"
  mkdir -p "$OUT"
  lipo -create -output "$BIN" "${bins[@]}"
else
  cargo build -p bass-gym --release
  BIN="target/release/$EXE"
fi

echo "==> assembling $APP"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/soundfonts"
cp "$BIN" "$APP/Contents/MacOS/$EXE"
cp assets/icon/AppIcon.icns "$APP/Contents/Resources/"
(( ${#fonts[@]} )) && cp "${fonts[@]}" "$APP/Contents/Resources/soundfonts/"
sed "s/@VERSION@/$VERSION/g" packaging/macos/Info.plist >"$APP/Contents/Info.plist"
printf 'APPL????' >"$APP/Contents/PkgInfo"
plutil -lint -s "$APP/Contents/Info.plist"

echo "==> signing"
if [[ -n "${CODESIGN_IDENTITY:-}" ]]; then
  codesign --force --deep --options runtime --timestamp \
    --entitlements packaging/macos/entitlements.plist \
    --sign "$CODESIGN_IDENTITY" "$APP"
else
  codesign --force --deep --sign - "$APP"
fi
codesign --verify --deep --strict "$APP"

if (( DMG )); then
  DMG_PATH="$OUT/${NAME// /-}-$VERSION.dmg"
  echo "==> making $DMG_PATH"
  stage=$(mktemp -d)
  trap 'rm -rf "$stage"' EXIT
  cp -R "$APP" "$stage/"
  ln -s /Applications "$stage/Applications"
  rm -f "$DMG_PATH"
  hdiutil create -quiet -volname "$NAME" -srcfolder "$stage" -ov -format UDZO "$DMG_PATH"
  [[ -n "${CODESIGN_IDENTITY:-}" ]] && codesign --sign "$CODESIGN_IDENTITY" "$DMG_PATH"
  echo "$DMG_PATH"
fi

echo "done: $APP ($(du -sh "$APP" | cut -f1))"
