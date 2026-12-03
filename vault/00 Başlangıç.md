# forge — Başlangıç

Yalnızca terminalden, AI (Claude Code) ile sürülen kendi 3D motorumuz. Blender yok, el ile düzenleme yok:
sahne bir `.luau` betiği, motor onu modele, glb'ye, görüntüye ve videoya çevirir.

- Kaynak: `~/desktop_local/TheDream/forge` (Rust + wgpu, Metal)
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
- [[01 Mimari]] · [[02 Kararlar]] · [[03 Yapılacaklar]] · [[04 Günlük]]
- Görseller: `Görseller/`
