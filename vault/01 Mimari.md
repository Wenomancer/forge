# Mimari

Akış: `.luau` → (mlua/Luau, sandbox, 30 sn / 1 GB sınır, parametre üst sınırları, düğüm sayacı) → düz tablo → serde → `SceneDesc`
(ya da `.json` IR → `ir::parse` doğrulama → üreticisi (`building{}`) Luau'da veri olarak çalışır → aynı `SceneDesc`)
→ `limits::check_scene` (bellek ayırmadan üçgen tahmini) → `build` (dünya matrisleri, malzemeler, geometri, ilişki adlarını çözme) → `check` (+ `semantic`) / `gltf` / `render`.
`build` komutu hard ilişki bozuksa glb yazmaz (E_CONSTRAINT).

| Dosya | Görev |
|---|---|
| `src/prelude.luau` | Sahne API'si: kurucular, parametre doğrulama (bilinmeyen anahtarda izinli liste + satır no), mat, mirror/array/radial, shape.*, `strut{}` (iki çapa arası, uçları yüzeye gömülü), `constraints{}`, `rel.*` |
| `src/gen_building.luau` | Bina üreticisi `building{}`: cephe bölmeleri, pencere/kapı/balkon yerleşimi, ahşap iskelet, çatı, baca; kendi ilişkilerini bildirir, çelişkide E_CONSTRAINT |
| `src/ir.rs` | IR v1: şema tipleri, katı JSON (yinelenen anahtar hata), alan alan doğrulama (JSON yolu + did-you-mean), malzeme ön ayarları, `constraints` |
| `src/script.rs` | Luau çalıştırma, hata mesajları; `.json` dosyasını IR olarak üreticisine verir (`run_ir`), IR doğrulayıcılarını Luau'ya açar |
| `src/errors.rs` | Hata kodları (`error[E_CODE]`): E_PARAM, E_SCHEMA, E_BUDGET, E_GEOMETRY, E_CONSTRAINT, E_SCRIPT, E_SYNTAX, E_TIMEOUT, E_MEMORY, E_IO, E_OTHER; prelude `[E_X]` etiketini ayıklama |
| `src/limits.rs` | Kaynak sınırları (tek kaynak, prelude'a `__LIMITS` olarak geçer) + üçgen tahmini (gerçek sayının altına düşmediği testli) |
| `src/scene.rs` | Veri tipleri (Node, Geo, SdfDesc, MatDesc) |
| `src/prims.rs` | Kutu (yuvarlak kenar `rbox`, tek 45° pah `cbox`), silindir/koni, küre, kapsül, torus, lathe, extrude (pah + ear clipping), tube (Catmull-Rom), plane |
| `src/sdf.rs` | Heykel: SDF parçaları (smooth union/sub/inter, ayna), surface nets, yüzeye izdüşüm, kaynak (weld), malzeme sınırı bölme |
| `src/decimate.rs` | QEM üçgen azaltma (link koşulu, ters dönme kontrolü, malzeme sınırı korunur) |
| `src/build.rs` | Hiyerarşi, pivot, flat, malzeme kalıtımı |
| `src/check.rs` | Ölçü, yere değme, delik/manifold olmayan kenar, ters yüz, kopuk parça; `semantic` sonuçlarını ve `constraints` sonuçlarını rapora koyar |
| `src/query.rs` | Dünya uzayı üçgen ağı sorguları: BVH, kesin segment/üçgen/katı mesafesi, sarım sayısıyla içerme, uzun eksen |
| `src/semantic.rs` | Temas grafiği (3 mm), zemine bağlanmayan parça/grup, `rel.contact/supports/connects` ölçümü (mm) |
| `src/gltf.rs` | glb yazıcı (TRS hiyerarşi, parça başına mesh, malzeme başına primitive, emissive strength) |
| `src/pack.rs` | `forge pack`: malzemeye göre birleştirme (animasyonluda çapa başına), kapalı yüz silme (`faces`: aynı çapadaki kapalı bir parçanın içinde kalan yüz hiç yazılmaz, ev 1.520 → 970), LOD'lar (yeniden üretim `build::tris_scale`, sonra `plan`: parça başına `Keep` = Whole / Card / Drop; önce kalın parçaya yaslanan ince parçalar kart olur, yalnız dış yüzleri; sonra ince ayrıntı sınıfı atma; bir seviyede kart ya da atılan aşağıda geri gelmez; siluet kapısı; üsttekinin %75'inden fazlasını tutacak seviye yapılmaz, `LOD_STEP`), collision (dışbükey parça / hull / dolulukla bölme; kalına yaslanan ince parça yok, ince gruplara tek hull, sığ boşluklu komşuları birleştirme, `collide = false`), thumbnail, önizleme, asset.json, lisans |
| `bench/set-v1/` + `tools/bench.py` | Sabit benchmark seti (rehber §7: 8 istek, seed, bütçe, ölçü aralığı) ve koşucusu: bekçi altında `forge pack`, Khronos, metrikler (yapılan / istenen seviye, kapalı yüz, kart dahil) → `bench/results/<tarih>-set-v1[-etiket].{json,md,png}`; eski sonucun üstüne yazmaz (`-2`, `-3`) |
| `bench/blender-baseline/` | Blender karşılaştırması (rehber §7): sandalye, varil, taş duvar için bpy betikleri (`<id>.py` + ortak `common.py`, headless `run.py`), tek stüdyo render (`shots.py`), `measure.py` (iki tarafı aynı ölçülerle yan yana + kör A/B sayfası + ayrı anahtar dosyası), `fixes.json` (elle tutulan düzeltme turları), `survey.py` (insanlara sorulacak resimler: solda forge = A, sağda Blender = B, isimsiz, Türkçe; gösterilen modellerin sha'sı + okuma kuralı + cevaplar `bench/results/<tarih>-blender-baseline-survey.json`'da) |
| `tools/godot_check.sh` + `tools/godot/check_pack.gd` | Gerçek motor testi: paketi geçici Godot 4 projesine aktarıp `asset.json` ile karşılaştırır |
| `tools/unity_check.sh` + `tools/unity/ForgePackTest.cs` + `tools/unity/compare.py` | Gerçek motor testi Unity 6 + glTFast 6.21.0 (geçici proje `~/desktop_local/TheDream/forge-unity-test`, batchmode, bekçi ~1,2 GB): seviye, malzeme, UV, collider (convex, pişiyor, ışın çarpıyor, hareket edenin yeri), klip ve döngü bayrakları, seviyelerin klibi izlemesi, `asset.json` ile karşılaştırma; her paketin şerit resmi |
| `tools/unity/ForgePack.cs` | Unity editör betiği (Assets > Forge > Make Prefab From Pack): paket → prefab; LODGroup (%40 → ×3/8 → son %1,5), `-convcolonly` düğümlerinden convex MeshCollider (hareket eden parçanınki `moves_with` düğümünün altında), animasyonlu varlıkta `rest` durumuyla başlayan Animator controller (döngü bayrakları `asset.json`'dan) |
| `src/render.rs` + `shader.wgsl` | Headless wgpu: GGX PBR, gölge haritası (PCF), stüdyo ortamı, ACES, ızgara zemin, MSAA, lit/clay/normals, tel kafes |
| `src/sheet.rs` | Kontak sayfası + gömülü 5x7 yazı tipi |
| `tools/validate_glb.py` | Bağımsız glb yapı kontrolü (paket gerektirmez) |

Kurallar: metre, Y yukarı, ön yüz +Z, zemin y=0; rot derece, X→Y→Z sırası.

Testler: `cargo test --release` = birim testleri + `tests/invalid_input.rs` + `tests/relations.rs` + `tests/building.rs` (IR + üretici, 8 şekillik tarama) + `tests/pack.rs` (oyun paketi, collision kuralları) (ortak yardımcı `tests/common`; her forge çalıştırması kendi bellek/süre bekçisiyle; gerileme makineyi kilitleyemez).
