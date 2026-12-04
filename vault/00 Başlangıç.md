# forge — Başlangıç

> [!summary] Durum (2026-12-04): forge donduruldu, asset işi Blender kitinde
> **Sahip onayladı.** Aynı isteklerde Blender sahibin gözünde ya daha iyi ya da yakın çıktı (karşılaştırma `bench/results/2026-12-04-blender-baseline.md`, resimler `Görseller/2026-12-04 kör test …`). Görünüşü motor değil tasarım belirliyor; forge'un artıları (kontroller, LOD + collision paketi, Unity/Godot testleri) Blender'a taşınabiliyor.
> **Asset işi artık Blender kitiyle:** `~/desktop_local/blender-kit` (Blender arayüzsüz; `kit.py build | check | look | seethrough | selftest`). forge'un destek kuralı ve ışık geçirme ölçümü oraya taşındı, yanına açık kenar (kaynaklamadan sonra), zemin, bütçe ve ölçü kontrolleri eklendi.
> forge'da hiçbir şey silinmedi: derleniyor, 73 test geçiyor. **Yeniden açma tetikleyicileri:** (1) bir oyun çok sayıda varlığı LOD + collision ile hızlıca isterse, pack fikirlerini (kapalı yüz, kart, %75 kuralı) Blender çıktısına taşı; (2) binlerce hızlı render isteyen bir deney (ters modelleme) gelirse forge'un render'ı; (3) kör testte insanlar forge'a özgü bir üstünlük gösterirse.
> **Ders:** önce bedava ana akım aracı aynı işte ölç, sonra motor yaz.
> **Public:** denetim yapıldı (geçmişte anahtar, şifre, token yok; dosyalarda ev yolu ya da başka proje adı yok; 57 commit'in yazar e-postası sahibin gmail'i). Sahip mailin görünmesini sorun etmedi: repo 2026-12-04'te olduğu gibi (geçmiş + vault) **public** yapıldı, MIT lisansı eklendi (c00678d). https://github.com/Wenomancer/forge, LinkedIn gönderisinin ilk yorumunda verilecek.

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
