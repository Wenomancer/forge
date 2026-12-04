// Batchmode test of forge packs in Unity, run by tools/unity_check.sh. For every pack folder under Assets/Forge
// it makes the prefab (ForgePack.Make) and measures what Unity made of it: triangles, submeshes (draw calls) and
// UVs per LOD level, the clips in each file, the LODGroup, the colliders (convex, cooked, triangles, hit by a ray
// from above), and in an animated pack whether the lower levels and the moving pieces' colliders follow the first
// clip. It renders each level and then the colliders to ForgeTestOut/<name>.png and writes
// ForgeTestOut/unity_report.json for tools/unity/compare.py.
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using UnityEditor;
using UnityEngine;
using UnityEngine.Rendering;

public static class ForgePackTest
{
    const int W = 420, H = 340;

    static string F(float v) => v.ToString("0.####", CultureInfo.InvariantCulture);
    static string Q(string s) => s == null ? "null" : "\"" + s.Replace("\\", "\\\\").Replace("\"", "\\\"") + "\"";
    static string V(Vector3 v) => $"[{F(v.x)},{F(v.y)},{F(v.z)}]";

    public static void Run()
    {
        AssetDatabase.Refresh(ImportAssetOptions.ForceUpdate);
        var outDir = Path.GetFullPath("ForgeTestOut");
        Directory.CreateDirectory(outDir);
        var cam = Stage();
        var js = new StringBuilder();
        js.Append("{\"unity\":").Append(Q(Application.unityVersion))
          .Append(",\"graphics\":").Append(Q(SystemInfo.graphicsDeviceType.ToString())).Append(",\"packs\":{");
        bool first = true;
        foreach (var dir in Directory.GetDirectories("Assets/Forge").OrderBy(d => d))
        {
            var folder = dir.Replace('\\', '/');
            var name = Path.GetFileName(folder);
            js.Append(first ? "" : ",").Append(Q(name)).Append(':');
            first = false;
            var prefab = ForgePack.Make(folder, out var problem);
            if (prefab == null) js.Append("{\"problem\":").Append(Q(problem)).Append('}');
            else js.Append(Measure(folder, name, prefab, cam, outDir));
        }
        js.Append("}}");
        File.WriteAllText(Path.Combine(outDir, "unity_report.json"), js.ToString());
        Debug.Log("FORGE_UNITY_DONE");
    }

    static Mesh MeshOf(Renderer r) => r is SkinnedMeshRenderer s ? s.sharedMesh : r.GetComponent<MeshFilter>()?.sharedMesh;

    static Bounds BoundsOf(IEnumerable<Renderer> rs)
    {
        Bounds? b = null;
        foreach (var r in rs.Where(r => r != null))
        {
            if (b == null) b = r.bounds;
            else { var x = b.Value; x.Encapsulate(r.bounds); b = x; }
        }
        return b ?? new Bounds();
    }

    static string Measure(string folder, string name, GameObject prefab, Camera cam, string outDir)
    {
        var go = (GameObject)PrefabUtility.InstantiatePrefab(prefab);
        var js = new StringBuilder("{\"prefab\":").Append(Q(AssetDatabase.GetAssetPath(prefab)));
        var group = go.GetComponent<LODGroup>();
        var lods = group.GetLODs();
        js.Append(",\"lod_group\":").Append(lods.Length).Append(",\"levels\":[");
        for (int i = 0; i < lods.Length; i++)
        {
            long tris = 0;
            int subs = 0, noUv = 0, n = 0;
            foreach (var r in lods[i].renderers.Where(r => r != null))
            {
                n++;
                var mesh = MeshOf(r);
                if (mesh == null) continue;
                for (int k = 0; k < mesh.subMeshCount; k++) tris += mesh.GetIndexCount(k) / 3;
                subs += mesh.subMeshCount;
                if (!mesh.HasVertexAttribute(VertexAttribute.TexCoord0)) noUv++;
            }
            var file = $"{name}_LOD{i}.glb";
            var clips = AssetDatabase.LoadAllAssetsAtPath($"{folder}/{file}").OfType<AnimationClip>()
                .Where(c => !c.name.StartsWith("__preview")).Select(c => Q(c.name));
            js.Append(i > 0 ? "," : "").Append("{\"file\":").Append(Q(file)).Append(",\"tris\":").Append(tris)
              .Append(",\"submeshes\":").Append(subs).Append(",\"renderers\":").Append(n)
              .Append(",\"without_uv\":").Append(noUv).Append(",\"clips\":[").Append(string.Join(",", clips)).Append("]}");
        }
        js.Append("],\"size\":").Append(V(BoundsOf(lods[0].renderers).size));

        // colliders: convex, cooked (a convex shape has a volume), under Unity's 255 triangles, hit from above
        Physics.SyncTransforms();
        var cols = go.GetComponentsInChildren<MeshCollider>(true);
        var still = go.transform.Find("collision");
        int convex = 0, cooked = 0, hits = 0, maxTris = 0, moving = 0;
        foreach (var c in cols)
        {
            if (c.convex) convex++;
            if (c.sharedMesh != null) maxTris = Mathf.Max(maxTris, (int)(c.sharedMesh.GetIndexCount(0) / 3));
            var b = c.bounds;
            if (b.size.x > 1e-4f && b.size.y > 1e-4f && b.size.z > 1e-4f) cooked++;
            var from = new Vector3(b.center.x, b.max.y + 1f, b.center.z);
            if (c.Raycast(new Ray(from, Vector3.down), out _, b.size.y + 2f)) hits++;
            if (still == null || !c.transform.IsChildOf(still)) moving++;
        }

        // an animated pack: at the end of its first clip, every level is where LOD0 is, and moving colliders moved
        var legacy = go.GetComponentInChildren<Animation>(true);
        var animator = go.GetComponentInChildren<Animator>(true);
        var clipRoot = legacy != null ? legacy.gameObject : animator != null ? animator.gameObject : go;
        var all = AnimationUtility.GetAnimationClips(clipRoot);
        var clip = all.FirstOrDefault();
        js.Append(",\"animation\":").Append(Q(legacy != null ? "legacy Animation on " + clipRoot.name : animator != null ? "Animator on " + clipRoot.name : "none"));
        js.Append(",\"prefab_clips\":[").Append(string.Join(",", all.Select(c => "{\"name\":" + Q(c.name) + ",\"loop\":" + (c.isLooping ? "true" : "false") + "}"))).Append(']');
        if (animator != null)
            js.Append(",\"starts_in\":").Append(Q(animator.runtimeAnimatorController is UnityEditor.Animations.AnimatorController ac ? ac.layers[0].stateMachine.defaultState?.name : null));
        int movedWithClip = 0;
        string follow = "null", clipName = "null";
        if (clip != null)
        {
            clipName = Q(clip.name);
            var before = cols.Select(c => c.bounds.center).ToArray();
            clip.SampleAnimation(clipRoot, clip.length);
            Physics.SyncTransforms();
            for (int k = 0; k < cols.Length; k++)
                if ((still == null || !cols[k].transform.IsChildOf(still)) && Vector3.Distance(before[k], cols[k].bounds.center) > 0.01f)
                    movedWithClip++;
            var c0 = BoundsOf(lods[0].renderers).center;
            float worst = 0;
            for (int i = 1; i < lods.Length; i++) worst = Mathf.Max(worst, Vector3.Distance(c0, BoundsOf(lods[i].renderers).center));
            follow = lods.Length > 1 ? (worst < 0.02f ? "true" : "false") : "null";
            js.Append(",\"levels_apart_at_clip_end_m\":").Append(F(worst));
            clip.SampleAnimation(clipRoot, 0);
            Physics.SyncTransforms();
        }
        js.Append(",\"clip_sampled\":").Append(clipName).Append(",\"levels_follow\":").Append(follow);
        js.Append(",\"colliders\":{\"count\":").Append(cols.Length).Append(",\"convex\":").Append(convex)
          .Append(",\"cooked\":").Append(cooked).Append(",\"max_tris\":").Append(maxTris).Append(",\"ray_hits\":").Append(hits)
          .Append(",\"moving\":").Append(moving).Append(",\"moved_with_clip\":").Append(movedWithClip).Append('}');

        var image = Path.Combine(outDir, name + ".png");
        Picture(go, group, lods.Length, cols, cam, image);
        js.Append(",\"image\":").Append(Q(image)).Append('}');
        Object.DestroyImmediate(go);
        return js.ToString();
    }

    static Camera Stage()
    {
        var ground = GameObject.CreatePrimitive(PrimitiveType.Plane);
        ground.name = "ground";
        ground.transform.localScale = new Vector3(6, 1, 6);
        Object.DestroyImmediate(ground.GetComponent<Collider>());
        ground.GetComponent<Renderer>().sharedMaterial = new Material(Shader.Find("Standard")) { color = new Color(0.62f, 0.6f, 0.56f) };
        var sun = new GameObject("sun").AddComponent<Light>();
        sun.type = LightType.Directional;
        sun.intensity = 1.2f;
        sun.shadows = LightShadows.Soft;
        sun.transform.rotation = Quaternion.Euler(50, -35, 0);
        RenderSettings.ambientMode = AmbientMode.Flat;
        RenderSettings.ambientLight = new Color(0.45f, 0.47f, 0.52f);
        var cam = new GameObject("cam").AddComponent<Camera>();
        cam.clearFlags = CameraClearFlags.SolidColor;
        cam.backgroundColor = new Color(0.82f, 0.85f, 0.9f);
        cam.fieldOfView = 30;
        return cam;
    }

    /// Each level (forced), then the colliders alone in blue, side by side, from the same 3/4 front view.
    static void Picture(GameObject go, LODGroup group, int levels, MeshCollider[] cols, Camera cam, string file)
    {
        var b = BoundsOf(go.GetComponentsInChildren<Renderer>());
        float d = Mathf.Max(b.size.x, b.size.y, b.size.z) * 2.4f + 0.5f;
        cam.transform.position = b.center + new Vector3(0.75f, 0.45f, 0.75f).normalized * d;
        cam.transform.LookAt(b.center);
        var rt = new RenderTexture(W, H, 24) { antiAliasing = 4 };
        cam.targetTexture = rt;
        var strip = new Texture2D(W * (levels + 1), H, TextureFormat.RGB24, false);
        void Shoot(int slot)
        {
            cam.Render();
            RenderTexture.active = rt;
            strip.ReadPixels(new Rect(0, 0, W, H), slot * W, 0);
            RenderTexture.active = null;
        }
        for (int i = 0; i < levels; i++)
        {
            group.ForceLOD(i);
            Shoot(i);
        }
        group.ForceLOD(-1);
        group.enabled = false;
        var drawn = go.GetComponentsInChildren<Renderer>().Where(r => r.enabled).ToArray();
        foreach (var r in drawn) r.enabled = false;
        var blue = new Material(Shader.Find("Standard")) { color = new Color(0.35f, 0.7f, 0.95f) };
        var shown = new List<GameObject>();
        foreach (var c in cols)
        {
            var s = new GameObject("shown_" + c.name);
            s.transform.SetPositionAndRotation(c.transform.position, c.transform.rotation);
            s.transform.localScale = c.transform.lossyScale;
            s.AddComponent<MeshFilter>().sharedMesh = c.sharedMesh;
            s.AddComponent<MeshRenderer>().sharedMaterial = blue;
            shown.Add(s);
        }
        Shoot(levels);
        foreach (var s in shown) Object.DestroyImmediate(s);
        foreach (var r in drawn) r.enabled = true;
        group.enabled = true;
        cam.targetTexture = null;
        strip.Apply();
        File.WriteAllBytes(file, strip.EncodeToPNG());
        Object.DestroyImmediate(rt);
    }
}
