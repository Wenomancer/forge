# Yapılacaklar

## Sahibin onayını bekleyenler (sabah)
- [ ] glb'yi Unity'de aç (aynı anda tek Unity kuralı; o gece ana oturumun ajanı kullanıyordu) — sandık animasyonları dahil
- [ ] Khronos glTF validator (npx ile indirme gerektirir → kurulum onayı)
- [ ] GitHub özel repo açılsın mı?

## Sıradaki
- [ ] Aslan v4: renk geçişleri hâlâ keskin (paint sınırları yumuşak karışmıyor: paint'e `blend` ile renk geçişi); yeni bağımsız eleştiri
- [ ] Yürüyüş animasyonu (dört ayaklı iskelet + skinning) — sprite sheet'in asıl kullanım alanı
- [ ] Doku/renk atlası: UV'ler hazır; prosedürel doku bake (gürültü renkleri, ton geçişi) PNG olarak glb'ye
- [ ] Animasyon: iskelet şablonları (dört ayaklı, iki ayaklı), prosedürel yürüyüş, skinning (heykeller için)
- [ ] 2D: piksel-art modu (en yakın komşu, palet), SVG/Lottie
- [ ] MCP sarmalayıcı (look/build/render araç olarak)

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
- [x] 2026-12-03 Aslan v3 (eleştiri listesinden: büyük kafa, kutu ağız, kehribar göz, kulaklar kafatasında, iki tonlu akan yele, kalça/topuk/parmak, S kuyruk) (df2b404)
- [x] 2026-12-03 Hareket kontrolü: dinlenmeye göre fazladan gömülme, geride kalan parça, havada kalan parça; `anim` + `check` (3831a09)
- [x] 2026-12-03 Sandık v2: içi oyuk gövde + kapak, menteşe en dış arka kenarda (bantlar artık gövdeye girmiyor), dıştan saran kayışlar, altın yığını + sikke + taşlar (3831a09)
- [x] 2026-12-03 Sprite sheet: `forge sprites` saydam kareler, yön satırları, klip sütunları, sabit pivot pikseli, JSON atlas (327e324)
