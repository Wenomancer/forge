#!/bin/bash
# Usage: tools/guard.sh 2500 300 tools/godot_check.sh out/medieval_house
# A real engine import test of a forge pack: copies its .glb files and asset.json into a throwaway Godot 4
# project, imports them headless and checks them against asset.json (tools/godot/check_pack.gd).
# Prints "FORGE_GODOT {json}"; exit 0 = every check passed. GODOT=/path/to/godot to pick the binary.
set -u
PACK=$(cd "$1" && pwd) || exit 2
GODOT=${GODOT:-godot}
HERE=$(cd "$(dirname "$0")" && pwd)
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
cp "$PACK"/*.glb "$PACK"/asset.json "$TMP"/ || exit 2
cp "$HERE/godot/check_pack.gd" "$TMP"/
printf 'config_version=5\n\n[application]\nconfig/name="forge_pack_check"\n' > "$TMP/project.godot"
"$GODOT" --headless --path "$TMP" --import > "$TMP/import.log" 2>&1
"$GODOT" --headless --path "$TMP" --script res://check_pack.gd > "$TMP/check.log" 2>&1
RC=$?
grep '^FORGE_GODOT' "$TMP/check.log" || { echo "no result from Godot:" >&2; tail -20 "$TMP/check.log" >&2; exit 2; }
exit $RC
