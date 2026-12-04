// forge pack -> Unity prefab. Copy a pack folder (forge pack writes out/<name>/) under Assets in a project with
// glTFast, select it in the Project window and run Assets > Forge > Make Prefab From Pack (or call
// ForgePack.Make from your own tools).
//
// <name>.prefab is LOD0's hierarchy, so its clips move every level: the lower levels' meshes hang under the same
// nodes (forge gives a node the same name in every level) and an LODGroup switches between them: LOD0 above
// 40 % of the screen height, each next level down to 3/8 of that, the last one down to 1.5 %, then culled.
// Every "-convcolonly" node of <name>_collision.glb becomes a convex MeshCollider (not drawn); a piece of a
// moving part hangs under the node that moves it (asset.json: collision.list[].moves_with), so a chest's lid
// collider opens with the lid.
// glTFast imports clips for Mecanim, marks every one looping and leaves the Animator without a controller:
// <name>.controller holds copies of the clips with asset.json's loop flags (clips[].loop), each a state named
// after its clip, and a still "rest" state that the prefab starts in: animator.Play("open") opens a chest once.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEditor.Animations;
using UnityEngine;
using Object = UnityEngine.Object;

public static class ForgePack
{
    const string Hint = "-convcolonly";

    [Serializable] class Piece { public string node; public string moves_with; }
    [Serializable] class Collision { public Piece[] list; }
    [Serializable] class Clip { public string name; public bool loop; }
    [Serializable] class Meta { public Collision collision; public Clip[] clips; }

    [MenuItem("Assets/Forge/Make Prefab From Pack")]
    static void MakeFromSelection()
    {
        foreach (var o in Selection.objects)
        {
            var p = AssetDatabase.GetAssetPath(o);
            if (string.IsNullOrEmpty(p)) continue;
            var folder = AssetDatabase.IsValidFolder(p) ? p : Path.GetDirectoryName(p).Replace('\\', '/');
            var made = Make(folder, out var problem);
            if (made != null) Debug.Log($"forge: made {AssetDatabase.GetAssetPath(made)}", made);
            else Debug.LogError($"forge: {folder}: {problem}");
        }
    }

    /// The screen-relative height below which level `i` of `n` hands over to the next one (the last: culled).
    public static float Handover(int i, int n) => i == n - 1 ? 0.015f : 0.4f * Mathf.Pow(0.375f, i);

    /// Makes <folder>/<name>.prefab from the pack in <folder>; null, and why, when it cannot.
    public static GameObject Make(string folder, out string problem)
    {
        var name = Path.GetFileName(folder);
        var levels = new List<GameObject>();
        for (int i = 0; ; i++)
        {
            var g = AssetDatabase.LoadAssetAtPath<GameObject>($"{folder}/{name}_LOD{i}.glb");
            if (g == null) break;
            levels.Add(g);
        }
        if (levels.Count == 0)
        {
            problem = $"no {name}_LOD0.glb imported (is glTFast installed?)";
            return null;
        }
        var root = Object.Instantiate(levels[0]);
        root.name = name;
        var nodes = new Dictionary<string, Transform>();
        foreach (var t in root.GetComponentsInChildren<Transform>(true))
            if (t != root.transform && !nodes.ContainsKey(t.name)) nodes.Add(t.name, t);
        var lods = new List<LOD> { new LOD(Handover(0, levels.Count), root.GetComponentsInChildren<Renderer>(true)) };
        for (int i = 1; i < levels.Count; i++)
        {
            var lower = Object.Instantiate(levels[i]);
            var rs = new List<Renderer>();
            foreach (var mf in lower.GetComponentsInChildren<MeshFilter>(true))
            {
                // a file with one root node: glTFast makes that node the object itself
                var node = mf.transform == lower.transform ? root.transform : null;
                if (node == null && !nodes.TryGetValue(mf.name, out node))
                {
                    problem = $"{name}_LOD{i}.glb has a node '{mf.name}' that {name}_LOD0.glb has not";
                    Object.DestroyImmediate(lower);
                    Object.DestroyImmediate(root);
                    return null;
                }
                // in its own file the mesh is in this node's space too
                var go = new GameObject($"{mf.name}_LOD{i}");
                go.transform.SetParent(node, false);
                go.AddComponent<MeshFilter>().sharedMesh = mf.sharedMesh;
                var r = go.AddComponent<MeshRenderer>();
                r.sharedMaterials = mf.GetComponent<MeshRenderer>().sharedMaterials;
                rs.Add(r);
            }
            Object.DestroyImmediate(lower);
            lods.Add(new LOD(Handover(i, levels.Count), rs.ToArray()));
        }
        var group = root.AddComponent<LODGroup>();
        group.SetLODs(lods.ToArray());
        group.RecalculateBounds();
        var text = AssetDatabase.LoadAssetAtPath<TextAsset>($"{folder}/asset.json");
        var meta = text != null ? JsonUtility.FromJson<Meta>(text.text) : null;
        AddColliders(folder, name, root, nodes, meta);
        AddController(folder, name, root, meta);
        var path = $"{folder}/{name}.prefab";
        var prefab = PrefabUtility.SaveAsPrefabAsset(root, path, out bool saved);
        Object.DestroyImmediate(root);
        problem = saved ? null : $"could not save {path}";
        return saved ? prefab : null;
    }

    static void AddController(string folder, string name, GameObject root, Meta meta)
    {
        var animator = root.GetComponent<Animator>();
        if (animator == null || animator.runtimeAnimatorController != null) return;
        var clips = AssetDatabase.LoadAllAssetsAtPath($"{folder}/{name}_LOD0.glb").OfType<AnimationClip>()
            .Where(c => !c.name.StartsWith("__preview")).ToList();
        if (clips.Count == 0) return;
        var path = $"{folder}/{name}.controller";
        AssetDatabase.DeleteAsset(path);
        var ctl = AnimatorController.CreateAnimatorControllerAtPath(path);
        var sm = ctl.layers[0].stateMachine;
        sm.defaultState = sm.AddState("rest");
        foreach (var c in clips)
        {
            var copy = Object.Instantiate(c);
            copy.name = c.name;
            var said = meta?.clips?.FirstOrDefault(x => x.name == c.name);
            if (said != null)
            {
                var s = AnimationUtility.GetAnimationClipSettings(copy);
                s.loopTime = said.loop;
                AnimationUtility.SetAnimationClipSettings(copy, s);
            }
            AssetDatabase.AddObjectToAsset(copy, ctl);
            sm.AddState(c.name).motion = copy;
        }
        AssetDatabase.SaveAssets();
        animator.runtimeAnimatorController = ctl;
    }

    static void AddColliders(string folder, string name, GameObject root, Dictionary<string, Transform> nodes, Meta meta)
    {
        var src = AssetDatabase.LoadAssetAtPath<GameObject>($"{folder}/{name}_collision.glb");
        if (src == null) return;
        var movesWith = new Dictionary<string, string>();
        var list = meta?.collision?.list;
        if (list != null)
            foreach (var p in list)
                if (!string.IsNullOrEmpty(p.moves_with)) movesWith[p.node] = p.moves_with;
        var col = Object.Instantiate(src);
        var group = new GameObject("collision").transform;
        group.SetParent(root.transform, false);
        foreach (var mf in col.GetComponentsInChildren<MeshFilter>(true))
        {
            if (!mf.name.EndsWith(Hint)) continue;
            var go = new GameObject(mf.name.Substring(0, mf.name.Length - Hint.Length));
            // where the piece is in its file (the rest pose, as LOD0 is), then under the node that moves it
            var m = col.transform.worldToLocalMatrix * mf.transform.localToWorldMatrix;
            go.transform.SetParent(group, false);
            go.transform.localPosition = m.GetColumn(3);
            go.transform.localRotation = m.rotation;
            go.transform.localScale = m.lossyScale;
            if (movesWith.TryGetValue(mf.name, out var by) && nodes.TryGetValue(by, out var node))
                go.transform.SetParent(node, true);
            var mc = go.AddComponent<MeshCollider>();
            mc.sharedMesh = mf.sharedMesh;
            mc.convex = true;
        }
        Object.DestroyImmediate(col);
    }
}
