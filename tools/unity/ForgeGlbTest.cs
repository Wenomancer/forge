// Batchmode test of forge glb files in Unity (glTFast import):
// Unity -batchmode -projectPath . -executeMethod ForgeGlbTest.Run -quit
// For every glb under Assets/Forge: lists the imported sub-assets, samples every animation clip,
// measures the lowest skinned vertex and the contact_* nodes in world space, and renders a
// side + 3/4 strip to ForgeTestOut/<name>_<clip>.png. Report: ForgeTestOut/report.txt
using System.IO;
using System.Linq;
using System.Text;
using UnityEditor;
using UnityEngine;

public static class ForgeGlbTest
{
    const int W = 360, H = 260, N = 8;

    public static void Run()
    {
        var outDir = Path.GetFullPath("ForgeTestOut");
        Directory.CreateDirectory(outDir);
        var sb = new StringBuilder();
        AssetDatabase.Refresh(ImportAssetOptions.ForceUpdate);
        sb.AppendLine($"Unity {Application.unityVersion}, graphics {SystemInfo.graphicsDeviceType}");

        // stage: ground, sun, ambient
        var ground = GameObject.CreatePrimitive(PrimitiveType.Plane);
        ground.transform.localScale = new Vector3(2, 1, 2);
        var gm = new Material(Shader.Find("Standard")) { color = new Color(0.62f, 0.6f, 0.56f) };
        ground.GetComponent<Renderer>().sharedMaterial = gm;
        var sun = new GameObject("sun").AddComponent<Light>();
        sun.type = LightType.Directional;
        sun.intensity = 1.2f;
        sun.shadows = LightShadows.Soft;
        sun.transform.rotation = Quaternion.Euler(50, -35, 0);
        RenderSettings.ambientMode = UnityEngine.Rendering.AmbientMode.Flat;
        RenderSettings.ambientLight = new Color(0.45f, 0.47f, 0.52f);
        var cam = new GameObject("cam").AddComponent<Camera>();
        cam.clearFlags = CameraClearFlags.SolidColor;
        cam.backgroundColor = new Color(0.82f, 0.85f, 0.9f);
        cam.fieldOfView = 30;

        foreach (var path in Directory.GetFiles("Assets/Forge", "*.glb"))
        {
            var p = path.Replace('\\', '/');
            var imp = AssetImporter.GetAtPath(p);
            sb.AppendLine($"\n== {p} importer={(imp ? imp.GetType().Name : "NONE")}");
            var all = AssetDatabase.LoadAllAssetsAtPath(p);
            foreach (var g in all.GroupBy(a => a.GetType().Name))
                sb.AppendLine($"  {g.Key}: {g.Count()} ({string.Join(", ", g.Take(6).Select(a => a.name))}{(g.Count() > 6 ? ", ..." : "")})");
            var prefab = AssetDatabase.LoadAssetAtPath<GameObject>(p);
            if (!prefab) { sb.AppendLine("  NO PREFAB"); continue; }
            var go = Object.Instantiate(prefab);
            var smrs = go.GetComponentsInChildren<SkinnedMeshRenderer>();
            var mrs = go.GetComponentsInChildren<MeshRenderer>();
            sb.AppendLine($"  skinned renderers {smrs.Length}, mesh renderers {mrs.Length}, animator {(go.GetComponentInChildren<Animator>() ? "yes" : "no")}, legacy Animation {(go.GetComponentInChildren<Animation>() ? "yes" : "no")}");
            foreach (var s in smrs)
                sb.AppendLine($"  skin '{s.name}': bones {s.bones.Length}, root bone {(s.rootBone ? s.rootBone.name : "-")}, verts {s.sharedMesh.vertexCount}, submeshes {s.sharedMesh.subMeshCount}, colors {s.sharedMesh.colors.Length > 0}, materials {string.Join("/", s.sharedMaterials.Select(m => m ? m.shader.name : "null").Distinct())}");
            var contacts = go.GetComponentsInChildren<Transform>().Where(t => t.name.StartsWith("contact_")).OrderBy(t => t.name).ToArray();
            var clips = all.OfType<AnimationClip>().Where(c => !c.name.StartsWith("__preview")).ToArray();
            if (clips.Length == 0) clips = new AnimationClip[] { null };
            foreach (var clip in clips)
            {
                var label = clip ? clip.name : "static";
                if (clip) sb.AppendLine($"  clip '{clip.name}': length {clip.length:F3}s, legacy {clip.legacy}, loop {clip.isLooping}, curves {AnimationUtility.GetCurveBindings(clip).Length}");
                var strip = new Texture2D(W * N, H * 2, TextureFormat.RGB24, false);
                var rt = new RenderTexture(W, H, 24) { antiAliasing = 4 };
                cam.targetTexture = rt;
                float lowest = float.MaxValue;
                for (int i = 0; i < N; i++)
                {
                    float t = clip ? clip.length * i / N : 0;
                    if (clip) clip.SampleAnimation(go, t);
                    var b = new Bounds(go.transform.position, Vector3.zero);
                    bool first = true;
                    float minY = float.MaxValue;
                    foreach (var s in smrs)
                    {
                        var m = new Mesh();
                        s.BakeMesh(m, true);
                        foreach (var v in m.vertices)
                        {
                            var w = s.transform.TransformPoint(v);
                            minY = Mathf.Min(minY, w.y);
                            if (first) { b = new Bounds(w, Vector3.zero); first = false; } else b.Encapsulate(w);
                        }
                    }
                    foreach (var r in mrs)
                    {
                        if (first) { b = r.bounds; first = false; } else b.Encapsulate(r.bounds);
                        minY = Mathf.Min(minY, r.bounds.min.y);
                    }
                    lowest = Mathf.Min(lowest, minY);
                    var cs = string.Join(" ", contacts.Select(c => $"{c.name.Replace("contact_", "")}={c.position.y:F4}"));
                    sb.AppendLine($"    t={t:F3} min_y={minY:F4} size=({b.size.x:F2},{b.size.y:F2},{b.size.z:F2}) {cs}");
                    float d = Mathf.Max(b.size.y, b.size.z, b.size.x) * 2.3f + 0.5f;
                    var look = b.center;
                    for (int row = 0; row < 2; row++)
                    {
                        var dir = row == 0 ? new Vector3(1, 0.12f, 0) : new Vector3(0.75f, 0.35f, 0.75f);
                        cam.transform.position = look + dir.normalized * d;
                        cam.transform.LookAt(look);
                        cam.Render();
                        RenderTexture.active = rt;
                        strip.ReadPixels(new Rect(0, 0, W, H), i * W, (1 - row) * H);
                        RenderTexture.active = null;
                    }
                }
                sb.AppendLine($"  lowest vertex over the clip: {lowest:F4} m");
                strip.Apply();
                var file = Path.Combine(outDir, $"{Path.GetFileNameWithoutExtension(p)}_{label}.png");
                File.WriteAllBytes(file, strip.EncodeToPNG());
                sb.AppendLine($"  strip: {file}");
            }
            Object.DestroyImmediate(go);
        }
        File.WriteAllText(Path.Combine(outDir, "report.txt"), sb.ToString());
        Debug.Log("FORGE_TEST_DONE\n" + sb);
    }
}
