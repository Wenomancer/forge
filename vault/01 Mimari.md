# Mimari

Akış: `.luau` → (mlua/Luau, sandbox, 30 sn / 2 GB sınır) → düz tablo → serde → `SceneDesc`
→ `build` (dünya matrisleri, malzemeler, geometri) → `check` / `gltf` / `render`.

| Dosya | Görev |
|---|---|
| `src/prelude.luau` | Sahne API'si: kurucular, parametre doğrulama (bilinmeyen anahtarda izinli liste + satır no), mat, mirror/array/radial, shape.* |
| `src/script.rs` | Luau çalıştırma, hata mesajları |
| `src/scene.rs` | Veri tipleri (Node, Geo, SdfDesc, MatDesc) |
| `src/prims.rs` | Kutu (pahlı), silindir/koni, küre, kapsül, torus, lathe, extrude (pah + ear clipping), tube (Catmull-Rom), plane |
| `src/sdf.rs` | Heykel: SDF parçaları (smooth union/sub/inter, ayna), surface nets, yüzeye izdüşüm, kaynak (weld), malzeme sınırı bölme |
| `src/decimate.rs` | QEM üçgen azaltma (link koşulu, ters dönme kontrolü, malzeme sınırı korunur) |
| `src/build.rs` | Hiyerarşi, pivot, flat, malzeme kalıtımı |
| `src/check.rs` | Ölçü, yere değme, delik/manifold olmayan kenar, ters yüz, kopuk/havada parça |
| `src/gltf.rs` | glb yazıcı (TRS hiyerarşi, parça başına mesh, malzeme başına primitive, emissive strength) |
| `src/render.rs` + `shader.wgsl` | Headless wgpu: GGX PBR, gölge haritası (PCF), stüdyo ortamı, ACES, ızgara zemin, MSAA, lit/clay/normals, tel kafes |
| `src/sheet.rs` | Kontak sayfası + gömülü 5x7 yazı tipi |
| `tools/validate_glb.py` | Bağımsız glb yapı kontrolü (paket gerektirmez) |

Kurallar: metre, Y yukarı, ön yüz +Z, zemin y=0; rot derece, X→Y→Z sırası.
