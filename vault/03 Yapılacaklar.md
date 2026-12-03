# Yapılacaklar

## Sahibin onayını bekleyenler (sabah)
- [ ] glb'yi Unity'de aç (aynı anda tek Unity kuralı; o gece ana oturumun ajanı kullanıyordu) — sandık animasyonları dahil
- [ ] Khronos glTF validator (npx ile indirme gerektirir → kurulum onayı)
- [ ] GitHub özel repo açılsın mı?

## Sıradaki
- [ ] Aslan v3 — bağımsız eleştiriden (2026-12-03): kafa %20 büyük, daha geniş/kutumsu ağız, kehribar göz; yele omuzlara ve göğse akan, uçları koyu; omuz kürek kemiği, dirsek, diz/topuk kıvrımı, karın içe çekik; pençelerde parmak; kuyruk kalın + hafif S + büyük koyu püskül; karın/iç bacak açık rengi yumuşak geçişli (şu an keskin lekeler); boyun kalın
- [ ] Doku/renk atlası: UV'ler hazır; prosedürel doku bake (gürültü renkleri, ton geçişi) PNG olarak glb'ye
- [ ] Hareketli parçaların çarpışma kontrolü (`forge anim`: kapak gövdenin içinden geçiyor mu)
- [ ] Animasyon: iskelet şablonları (dört ayaklı, iki ayaklı), prosedürel yürüyüş, skinning (heykeller için)
- [ ] 2D: sprite sheet (3D'den render ederek), SVG/Lottie
- [ ] MCP sarmalayıcı (look/build/render araç olarak)
- [ ] Sandık içi oyuk + altın yığını (paint + gürültü ile)

## Bitti
- [x] 2026-12-02 Motor iskeleti: Luau sahne, primitifler, glb, kontrol raporu, headless render, kontak sayfası, turntable
- [x] 2026-12-03 Heykel renk hatası (göz çevresi siyah maske) düzeltildi
- [x] 2026-12-03 QEM üçgen azaltma (`tris`), weld, malzeme sınırı bölme; aslan 167k → 12.9k üçgen, kapalı
- [x] 2026-12-03 Sandık bant/köşe yere 6 mm gömülüyordu, düzeltildi; aslan kuyruğu gövdeye bağlandı
- [x] 2026-12-03 Bağımsız glb doğrulayıcı (`tools/validate_glb.py`), üç örnek temiz
- [x] 2026-12-03 gece Animasyon klipleri: `clip{}` (anahtar kare + ease ya da `function(t)`), glTF animations, `forge anim` film şeridi + mp4/gif, `render --clip --time`; sandık "open" + "peek" (a2a932d)
- [x] 2026-12-03 gece Heykel gürültüsü: bumps/ridged/strands, parça/heykel/`S.noise` adımı; `paint` parçaları; ince yerlerde bile kapalı yüzey (hücre başına yama köşesi) (037324d); kaya örneği
- [x] 2026-12-03 gece Aslan v2: gerçek oranlar, tutamlı yele (hücresel gürültü), paint ile yüz/burun/göz/karın; minik kopuk parçalar otomatik atılıyor (027a80c)
- [x] 2026-12-03 gece UV: box/cyl/sphere izdüşüm, `uv`/`uvscale`, `--mode uv` dama tahtası, raporda UV kapsamı (2e228fc)
