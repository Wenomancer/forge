#!/bin/bash
# Usage: tools/guard.sh 6000 1500 tools/unity_check.sh out/medieval_house [out/chest ...]
# A real Unity import test of forge packs (the Unity side of tools/godot_check.sh). Copies each pack (its .glb
# files and asset.json) into a Unity test project, makes its prefab with tools/unity/ForgePack.cs (one LODGroup
# rig: the lower levels under the nodes the clips move, a convex MeshCollider per "-convcolonly" node) and checks
# it against asset.json (tools/unity/ForgePackTest.cs + compare.py): triangles and draw calls per level, UVs,
# clips, colliders cooked and hit by a ray, lower levels and moving colliders following a clip. Each prefab is
# rendered to <project>/ForgeTestOut/<name>.png (every level, then the colliders).
# The project is made on first use: FORGE_UNITY_PROJECT (default ~/desktop_local/TheDream/forge-unity-test),
# with glTFast 6.21.0 from Unity's registry. UNITY=/path/to/Unity picks the editor.
# Prints "FORGE_UNITY {json}"; exit 0 = every check passed.
set -u
[ $# -ge 1 ] || { echo "usage: $0 <pack dir>..." >&2; exit 2; }
HERE=$(cd "$(dirname "$0")" && pwd)
UNITY=${UNITY:-/Applications/Unity/Hub/Editor/6000.6.3f1/Unity.app/Contents/MacOS/Unity}
PROJ=${FORGE_UNITY_PROJECT:-$HOME/desktop_local/TheDream/forge-unity-test}
[ -x "$UNITY" ] || { echo "no Unity editor at $UNITY (set UNITY=)" >&2; exit 2; }
if [ ! -f "$PROJ/ProjectSettings/ProjectVersion.txt" ]; then
  LOG="${TMPDIR:-/tmp}/forge-unity-create.log"
  "$UNITY" -batchmode -quit -createProject "$PROJ" -logFile "$LOG" || { echo "could not make $PROJ (see $LOG)" >&2; exit 2; }
fi
python3 -I - "$PROJ/Packages/manifest.json" <<'EOF' || exit 2
import json, sys
p = sys.argv[1]
d = json.load(open(p))
if d["dependencies"].get("com.unity.cloud.gltfast") != "6.21.0":
    d["dependencies"]["com.unity.cloud.gltfast"] = "6.21.0"
    json.dump(d, open(p, "w"), indent=2)
EOF
mkdir -p "$PROJ/Assets/Editor"
cp "$HERE/unity/ForgePack.cs" "$HERE/unity/ForgePackTest.cs" "$PROJ/Assets/Editor/" || exit 2
rm -rf "$PROJ/Assets/Forge" "$PROJ/Assets/Forge.meta" "$PROJ/ForgeTestOut"
for p in "$@"; do
  d=$(cd "$p" && pwd) || exit 2
  n=$(basename "$d")
  mkdir -p "$PROJ/Assets/Forge/$n"
  cp "$d"/*.glb "$d"/asset.json "$PROJ/Assets/Forge/$n/" || exit 2
done
"$UNITY" -batchmode -projectPath "$PROJ" -executeMethod ForgePackTest.Run -quit -logFile "$PROJ/unity_check.log"
RC=$?
if [ ! -f "$PROJ/ForgeTestOut/unity_report.json" ]; then
  echo "no report from Unity (exit $RC), from $PROJ/unity_check.log:" >&2
  grep -E 'error|Exception|Aborting' "$PROJ/unity_check.log" | head -20 >&2
  exit 2
fi
python3 -I "$HERE/unity/compare.py" "$PROJ/ForgeTestOut/unity_report.json" "$PROJ/Assets/Forge"
