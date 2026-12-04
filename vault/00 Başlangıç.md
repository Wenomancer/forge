# forge — Başlangıç

> [!summary] Sahip için 1 dakikalık özet (2026-12-04 sabah)
> **Gece biten (sen uyurken, "sormadan bitir" dediğin için):**
> 1. **IR v1 + bina üreticisi** (`1b660db`): asset artık bir JSON tarifinden de çıkıyor (`examples/medieval_house.json`); hatalı tarif JSON yolu ve "did you mean" önerisiyle reddediliyor. `building{}` rehberin evini 127 parça, 1.520 üçgenle kuruyor; 23 ilişkinin hepsi tutuyor. 8 uç şekilde test edildi.
> 2. **Oyuna hazır paket `forge pack`** (`9cbac02`): LOD0 (ev 127 parça → 6 draw call), LOD1 ve LOD2 (siluet korunuyor), collision parçaları, thumbnail, önizleme, asset.json, kalite raporu, lisans. Godot 4.7.1'e gerçek içe aktarma testi geçti; Khronos doğrulayıcısı 0 hata verdi.
> 3. **Hareket kontrolü 6 kat hızlandı** (`fcc3a88`): sandık 13,5 sn'den 2,2 sn'ye indi, sonuç aynı.
> 4. **Sabit benchmark seti** (rehber §7; `f79412e`, `183e2e1`): ev, sandalye, masa, varil, sandık, çam, çit, taş duvar tek komutla (`python3 -I tools/bench.py`) paketlenip ölçülüyor. Geçerli dışa aktarım 8/8, teknik kontrol 8/8, bütçe 8/8, ölçek 8/8; hepsi ~3 sn, 145 MB, 0 $. **LOD hedefleri 1/8**: küçük, zaten düşük poligonlu varlıklar siluet bozulmadan daha fazla inmiyor; rapor bunu açıkça "tutmadı" diye yazıyor. Set üç collision kusuru yakaladı (masa ve çitte hiç collision yoktu, duvar 37 parçaydı, çamın iğneleri collision alıyordu); düzeltildi: masa, çit, sandalye 1 parça, duvar 3, çam yalnız gövde, ev 8. Yeni: `box{ chamfer }` (ucuz pah), `mat{ preset = "oak" }`, `collide = false`.
>
> **Bakılacak görseller** (`Görseller/`): `2026-12-04 benchmark seti v1.png` (8 varlık) · `2026-12-04 benchmark collision.png` (her birinin collision'ı) · `2026-12-04 oyun paketi LOD ve collision.png` · `2026-12-04 IR ev ve el yapımı ev.png` · `2026-12-04 bina üreticisi 8 şekil.png`
>
> **Senin kararın:** (1) Evin LOD2'sinde ahşap iskelet düşüyor (siluet aynı, renk farkı %9,5): kabul mü? (2) Küçük varlıklarda LOD hedefleri: üçgen sayısına göre gevşetelim mi (ör. 1.000 altına bir ya da iki seviye), yoksa çit ve çam için impostor (düz kart) mı? (3) Unity içe aktarma testi (~2-3 GB RAM): yanındayken mi? (4) Collision Godot adlandırmasıyla yazılıyor; Unity için küçük bir editör betiği gerekiyor. (5) Benchmark'ta insan tercihi ve Blender MCP karşılaştırması senin katılımını istiyor.
>
> **Sıradaki önerim:** benchmark'ın AI adımı (aynı 8 isteğe cevabı Claude yazsın; düzeltme sayısı ve süre ölçülsün) ya da gizli yüz silme. Ayrıntı `04 Günlük`'te.

Yalnızca terminalden, AI (Claude Code) ile sürülen kendi 3D motorumuz. Blender yok, el ile düzenleme yok:
sahne bir `.luau` betiği, motor onu modele, glb'ye, görüntüye ve videoya çevirir.

- Kaynak: `~/desktop_local/forge` (Rust + wgpu, Metal; 2026-12-04'te GitHub'dan yeniden klonlandı, eski `TheDream/forge` ve `forge-ml/` diskte yok)
- **Ana rehber (2026-12-04'ten beri):** [[06 Ana Rehber]] (AI-native, oyuna hazır stilize asset motoru). Son durum analizi: [[07 Analiz 2026-12-04]]
- **RAM 16 GB:** motoru `tools/guard.sh 2000 60 target/release/forge ...` ile çalıştır; ağır işleri paralel başlatma
- İkili: `target/release/forge` — derleme: `source ~/.cargo/env && cargo build --release -j 4`
- Sahne dili: `forge api` (hepsi orada), yeni sahne: `forge new x.luau`
- İlk hedef: kendi oyun assetlerimiz. SaaS sonra ("önce ne yapabildiğimize bakalım").
- İsim şimdilik "forge", domainlere göre değişebilir.

## Döngü (AI bunu yapar)
1. `.luau` yaz → `forge look x.luau` (4 görünüm + ölçü + uyarılar, ~0.1–1 sn)
2. PNG'ye bak, JSON'daki uyarıları düzelt (yere değme, delik, ters yüz, kopuk parça)
3. Bitince `forge build x.luau` → `out/x.glb` (+ kontrol raporu), `forge render`, `forge turntable`
4. glb'yi bağımsız doğrula: `python3 -I tools/validate_glb.py out/x.glb`
5. Oyun için: `forge pack x.luau` (ya da `x.json`) → `out/x/` (LOD0/1/2, collision, thumbnail, asset.json, lisans); Godot testi `tools/godot_check.sh out/x`
6. Ölçüt: `python3 -I tools/bench.py` → `bench/results/<tarih>-set-v1.{json,md,png}` (sabit 8 varlık; bir değişikliğin neyi etkilediğini LOD0 özetleri söylüyor)

## Notlar
- [[01 Mimari]] · [[02 Kararlar]] · [[03 Yapılacaklar]] · [[04 Günlük]] · [[06 Ana Rehber]] · [[07 Analiz 2026-12-04]]
- Görseller: `Görseller/`
