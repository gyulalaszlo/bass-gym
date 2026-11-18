#!/usr/bin/env bash
# Builds Bass Gym.app and installs it into ~/Applications.
#
#   scripts/install-macos.sh [--no-build] [bundle-macos.sh options]
#
#   --no-build   install the bundle already in target/bundle
set -euo pipefail

cd "$(dirname "$0")/.."

BUILD=1
args=()
for arg in "$@"; do
  case "$arg" in
    --no-build) BUILD=0 ;;
    -h|--help) sed -n '2,6p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) args+=("$arg") ;;
  esac
done

NAME="Bass Gym"
SRC="target/bundle/$NAME.app"
DEST_DIR="$HOME/Applications"
DEST="$DEST_DIR/$NAME.app"

(( BUILD )) && scripts/bundle-macos.sh ${args[@]+"${args[@]}"}
[[ -d "$SRC" ]] || { echo "no $SRC: run without --no-build" >&2; exit 1; }

# A running copy saves its settings when asked to quit.
if pgrep -xq bass-gym; then
  echo "==> quitting the running $NAME"
  osascript -e "quit app \"$NAME\"" 2>/dev/null || true
  for _ in {1..50}; do pgrep -xq bass-gym || break; sleep 0.1; done
fi

echo "==> installing $DEST"
mkdir -p "$DEST_DIR"
rm -rf "$DEST"
ditto "$SRC" "$DEST"

# Lets Finder and the Dock pick up the (new) icon.
LSREGISTER=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
[[ -x "$LSREGISTER" ]] && "$LSREGISTER" -f "$DEST"
touch "$DEST"

echo "installed: open \"$DEST\""
