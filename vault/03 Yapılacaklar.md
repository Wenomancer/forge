# Yapılacaklar

## Şimdi
- [ ] Araştırma raporu (AI 3D araçları, bulut/yerel, konumlandırma) → sahiple yön kararı. Karar gelmeden aile üreticisi yazılmaz.
- [ ] (Karar sonrası) kedigiller ailesi: bilgi dosyası + `felid{ species }` üretici + akıllı malzeme; aslan v8 ilk ön ayar

## Sıradaki
- [ ] Doku/renk atlası: UV'ler hazır; prosedürel doku bake (gürültü renkleri, ton geçişi) PNG olarak glb'ye
- [ ] Aslan v6 (eleştiri 4'ten, sahip onaylarsa): gövde hareketini görünür yap (kürek kemiği sırttan 3-5 cm çıksın, leğen ±5° yuvarlanma/±4° sapma, göğüs ters yuvarlanma); basan bacaklarda eklem açıları (topuk ~130°, bilek/pastern 15° öne), alt bacağı %30 incelt; patileri %25 kısalt, yalnız parmak yastıkları bassın; ağırlığı öne al (kalçayı %20 küçült, omuz/üst kol kütlesi, böğür girintisi); kafa yüksekliği (ana oturum: alçak; eleştirmen: yüksek → sahibin kararı); kuyrukta yukarı-aşağı hareket + tutam savrulması; yele daha büyük, geriye akan tutamlar + temiz renk sınırı; 48 px'te S/N satırlarında adım okunmuyor
- [ ] Deri: dirsek topuzu, ön bacak arkasında koyu çukur, dizde çöküntü, kalkık topukta hacim kaybı, karın altında olası uyluk taşması, uzanırken omuz/göğüste düz yüzler, kıvrık pati hacim kaybediyor (eklemde ağırlık yumuşatma, hacim koruyan skinning ya da düzeltici şekil)
- [ ] Koşu/tırıs, dönüş, durma/kalkma, bekleme klipleri
- [ ] İki ayaklı iskelet şablonu + yürüyüş (insan/goblin)
- [ ] Deride eklem kıvrımları: dirsek/koltuk altı kendi içine katlanıyor (kontrol bunları bacak kesişmesinden ayırıyor ama görüntüde ince çizgi kalıyor) → eklem bölgesinde ağırlık yumuşatma
- [ ] 2D: SVG/Lottie
- [ ] MCP sarmalayıcı (look/build/render araç olarak)

## Bitti
- [x] 2026-12-03 GitHub private repo Wenomancer/forge; Khronos validator (0 hata/0 uyarı); Unity ayrı test projesi (glTFast, batchmode, mm uyumu)
- [x] 2026-12-03 Uzak parça atlama (~7x), pişmiş AO, head_bob/head_sway (00f9be8); aslan v7 (26a76c3), v8 ara sürüm (6aba216)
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
- [x] 2026-12-03 Aslan v4: yumuşak boya kenarları (paint `blend`, köşe renkleri) (c0fc87f)
- [x] 2026-12-03 İskelet + skinning + dört ayaklı yürüyüş; ayak kayması/gömülme/havada kalma, bacak kesişmesi, gövde zıplaması kontrolleri; yan + 3/4 şerit, zemin çizgisi, temas noktaları; glb'yi bağımsız oynatan betik (32e7b4c)
- [x] 2026-12-03 Piksel-art sprite: `--pixel`, ortak palet, kontur (57f0cd1)
- [x] 2026-12-03 Yürüyüş v2: 3B IK, hareketli gövde, kürek kemikleri, kıvrılan pati, gecikmeli kuyruk; derin doğrulamalı bacak kesişme kontrolü (967c832)
- [x] 2026-12-03 Yürüyüş v3: patiler salınım boyunca havada, iniş yerinde süzülerek basma, arka itme, görünür gövde hareketi, kafa/kuyruk; sprite çerçevesi gölgeyi de sığdırıyor (e873b22)
- [x] 2026-12-03 Yürüyüş v4: parmak yolu (sürtünme/damga yok), sabit kafa, salınım kontrolleri, daha akıllı kesişme doğrulaması (5cd7370)
- [x] 2026-12-03 Yürüyüş v5: dik duruş (yüksek topuk, dik metatars), 7 kemikli zincir kuyruk; bağımsız eleştiri 4: "background animal acceptable" (c1229be)
