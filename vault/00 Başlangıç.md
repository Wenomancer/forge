# forge — Başlangıç

> [!summary] Sahip için 1 dakikalık özet (2026-12-04 öğlen)
> **Bekleyen beş kararı sen bana bıraktın; verdim ve uyguladım:**
> 1. **Evin uzak seviyesinde ahşap çatkı kalıyor**, kart olarak (duvara yaslanan ince parçanın yalnız dış yüzü). Uzak seviye 304 üçgen, çatkının tamamı duruyor (eskisi 296'ydı ve çatkı yoktu). Üstüne **kapalı yüz silme**: başka parçanın içinde kalan yüz hiç yazılmıyor. Ev 1.520 → 970 üçgen, sandık 3.456 → 2.584; görüntü birebir aynı (ışın testi 0 fark).
> 2. **LOD politikası:** üsttekinin %75'inden fazlasını tutacak seviye yapılmıyor; kopya seviye yok, seviye sayısı varlığa uyuyor. LOD hedefleri **1/8 → 6/8**. Çit ve çam hâlâ hedefin üstünde; impostor sonraki iş.
> 3. **Unity testi yapıldı:** Unity 6 + glTFast, 8 paketin hepsi geçti. Test 3 gerçek hata buldu, düzeltildi.
> 4. **Unity editör betiği:** `tools/unity/ForgePack.cs`, paketten tek tıkla prefab (LODGroup, collider, animasyon controller'ı).
> 5. **Blender karşılaştırması:** sandalye, varil, taş duvar; Blender arayüzsüz, aynı ölçüler. Blender'ın ilk çıktıları geçerli glb ama havada parçalar, açık kenarlar ve ışık geçiren duvar vardı (forge bunları kendiliğinden yakalıyor). Düzeltmelerden sonra temiz. **Karşılaştırma forge'un duvarında da kusur buldu:** gövdenin %10'u ışık geçiriyor, tekrar edince dikiş var. forge'un artısı: LOD, collision, 2–4 draw call (Blender'da 7–64), daha kısa kod.
>
> **Senin yönün (kayıtlı):** "iyi çalışan bir şey yapalım". "İyi"yi kör testte insanlar söyleyecek.
>
> **Bakılacak görseller** (`Görseller/`): `2026-12-04 Blender karşılaştırması kör A-B.png` (anahtar `bench/results/2026-12-04-blender-baseline-ab-key.json`; seçmeden açma) · `2026-12-04 taş duvar tekrar dikişi forge ve Blender.png` · `2026-12-04 LOD kartlar ve kapalı yüzler.png` · `2026-12-04 Unity prefab LOD ve collision.png` · `2026-12-04 benchmark seti v1 LOD kuralı.png` · `2026-12-04 Blender cevapları beş yön.png`
>
> **Senin kararın:**
> (1) Kör test: soru resimleri hazır (`Görseller/2026-12-04 kör test …`, solda forge = A, sağda Blender = B, isim yok). Sen soruyorsun; sayıları bana yaz, kayda ben geçireyim.
> (2) Sıradaki: forge'un taş duvarını düzeltip motora "uç uca ekleme" ve "ışık geçirme" kontrollerini koymak mı, yoksa önerdiğim üreteç ailesi deneyi mi (20 varyasyon, CC0 paketlere karşı kör A/B)? Benim önerim: önce duvar ve kontroller (kısa, kendi kusurumuz), sonra deney.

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
5. Oyun için: `forge pack x.luau` (ya da `x.json`) → `out/x/` (LOD0 ve kuralın izin verdiği alt seviyeler, collision, thumbnail, asset.json, lisans); motor testleri `tools/godot_check.sh out/x`, `tools/guard.sh 6000 1500 tools/unity_check.sh out/x`; Unity'de prefab `tools/unity/ForgePack.cs`
6. Ölçüt: `python3 -I tools/bench.py [--tag ad]` → `bench/results/<tarih>-set-v1[-ad].{json,md,png}` (sabit 8 varlık; bir değişikliğin neyi etkilediğini LOD0 özetleri söylüyor). Blender karşılaştırması: `python3 -I bench/blender-baseline/measure.py`

## Notlar
- [[01 Mimari]] · [[02 Kararlar]] · [[03 Yapılacaklar]] · [[04 Günlük]] · [[06 Ana Rehber]] · [[07 Analiz 2026-12-04]]
- Görseller: `Görseller/`
