# forge — Başlangıç

> [!summary] Sahip için 1 dakikalık özet (2026-12-03 sabah)
> **forge şimdi ne yapıyor:** `.luau` betiğinden 3D model (parçalar + heykel: yumuşak birleşme, gürültü/tutam, yumuşak boya, oyun için üçgen azaltma, UV) → glb (doğrulayıcı temiz), render, turntable, otomatik kontrol raporu. İskelet + skinning, dört ayaklı yürüyüş üretici (3B IK, gövde, kürek, kafa, zincir kuyruk). Hareket kontrolü ayak kaymasını, gömülmeyi, bacak kesişmesini ve kötü salınımı yakalıyor; glb ayrıca bağımsız bir betikle oynatılıp ölçülüyor. 2D: 8 yönlü sprite sheet + JSON atlas, piksel-art modu.
>
> **Bakılacak 4 görsel** (`Görseller/`):
> 1. `2026-12-03 aslan yürüyüş v5.gif`: yürüyüş, yandan
> 2. `2026-12-03 aslan yürüyüş v5 beş görünüm.png`: aynı döngü beş açıdan, temas noktalarıyla
> 3. `2026-12-03 aslan piksel yürüyüş 48px.png`: 8 yön piksel-art sprite
> 4. `2026-12-03 sandık v2 açılma şeridi.png`: anahtar kareli animasyon (kapak)
>
> **Son bağımsız eleştiri (v5):** "background animal acceptable": adım zamanlaması, pati temasları ve siluet sağlam; yakın kamerada gövde katı, bacaklar sütun gibi, patiler çizme gibi. Liste `04 Günlük`te, sıradaki iş `03 Yapılacaklar`ta ("Aslan v6").
>
> **Senin onayını bekleyenler:** (1) glb'yi Unity'de açıp test etmek, (2) Khronos glTF validator (npx ile indirme gerekiyor), (3) GitHub özel repo.
>
> **Sıradaki (öneri, senin seçimin):** aslan v6 (gövde hareketi görünür, bacak açıları, patiler, ağırlık önde) · dokuyu PNG olarak glb'ye bake · koşu/dönüş/bekleme klipleri · iki ayaklı iskelet · forge'u MCP aracı yapmak. Kafa yüksekliğinde iki görüş çelişiyor (alçak mı, yüksek mi): senin kararın. Yeni iş başlatılmadı; yön senden.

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

## Notlar
- [[01 Mimari]] · [[02 Kararlar]] · [[03 Yapılacaklar]] · [[04 Günlük]] · [[06 Ana Rehber]] · [[07 Analiz 2026-12-04]]
- Görseller: `Görseller/`
