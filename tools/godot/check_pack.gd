# Checks a forge pack after Godot imported it (run by tools/godot_check.sh): every level has the triangles and
# surfaces asset.json says, every collision piece became a convex shape (and nothing of it is drawn), every
# animation track finds its node. Prints one line "FORGE_GODOT {json}" and quits with 1 if anything failed.
extends SceneTree

func _walk(n: Node, acc: Dictionary) -> void:
	if n is MeshInstance3D:
		acc["meshes"] += 1
		for s in n.mesh.get_surface_count():
			acc["surfaces"] += 1
			var arr = n.mesh.surface_get_arrays(s)
			acc["tris"] += arr[Mesh.ARRAY_INDEX].size() / 3
			if arr[Mesh.ARRAY_TEX_UV] == null or arr[Mesh.ARRAY_TEX_UV].size() == 0:
				acc["surfaces_without_uv"] += 1
	if n is CollisionShape3D:
		acc["shapes"] += 1
		if n.shape is ConvexPolygonShape3D:
			acc["convex"] += 1
	if n is AnimationPlayer:
		var base: Node = n.get_node(n.root_node)
		for an in n.get_animation_list():
			var a: Animation = n.get_animation(an)
			for t in a.get_track_count():
				acc["tracks"] += 1
				var path := str(a.track_get_path(t)).split(":")[0]
				if base.get_node_or_null(NodePath(path)) == null:
					acc["unresolved"].append("%s: %s" % [an, path])
	for c in n.get_children():
		_walk(c, acc)

func _count(file: String) -> Dictionary:
	var acc := {"meshes": 0, "surfaces": 0, "tris": 0, "surfaces_without_uv": 0, "shapes": 0, "convex": 0, "tracks": 0, "unresolved": []}
	var ps = load("res://" + file)
	if ps == null:
		acc["error"] = "Godot did not import it"
		return acc
	var root = ps.instantiate()
	_walk(root, acc)
	root.free()
	return acc

func _init() -> void:
	var meta = JSON.parse_string(FileAccess.get_file_as_string("res://asset.json"))
	var out := {"asset": meta["asset"], "files": {}, "problems": []}
	for l in meta["lods"]:
		var got := _count(l["file"])
		out["files"][l["file"]] = got
		if got.has("error"):
			out["problems"].append("%s: %s" % [l["file"], got["error"]])
			continue
		if got["tris"] != int(l["tris"]):
			out["problems"].append("%s: %d triangles in Godot, asset.json says %d" % [l["file"], got["tris"], int(l["tris"])])
		if got["surfaces"] != int(l["draw_calls"]):
			out["problems"].append("%s: %d surfaces in Godot, asset.json says %d draw calls" % [l["file"], got["surfaces"], int(l["draw_calls"])])
		if not got["unresolved"].is_empty():
			out["problems"].append("%s: animation tracks without their node: %s" % [l["file"], str(got["unresolved"])])
	var col = meta.get("collision")
	if col != null and col["file"] != null:
		var got := _count(col["file"])
		out["files"][col["file"]] = got
		if got.has("error"):
			out["problems"].append("%s: %s" % [col["file"], got["error"]])
		else:
			if got["convex"] != int(col["pieces"]) or got["shapes"] != got["convex"]:
				out["problems"].append("%s: %d convex shapes in Godot, asset.json says %d pieces" % [col["file"], got["convex"], int(col["pieces"])])
			if got["meshes"] != 0:
				out["problems"].append("%s: %d collision pieces are drawn as meshes" % [col["file"], got["meshes"]])
	out["ok"] = out["problems"].is_empty()
	print("FORGE_GODOT ", JSON.stringify(out))
	quit(0 if out["ok"] else 1)
