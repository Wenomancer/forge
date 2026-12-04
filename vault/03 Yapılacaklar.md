# Yapılacaklar

> [!warning] forge 2026-12-04'te donduruldu (sahibin onayı). Aşağıdaki açık maddeler bekliyor; yeniden açma tetikleyicileri `00 Başlangıç`'ta. Asset işi: `~/desktop_local/blender-kit`.

## Rehber (2026-12-04): sıradaki adımlar, sahibin onayıyla
- [x] **1. Kaynak bütçesi + hata kodları + geçersiz girdi testleri** (2026-12-04): `seg = 100000` 10 ms / 13 MB'ta E_BUDGET; 40/40 test; 5 örnek + ev glb ve rapor byte düzeyinde aynı
- [x] 2. Sürümlü JSON IR v1 + ilk bina üreticisi (rehberin ev YAML'ı) + ilişki kontrolleri (2026-12-04)
  - [x] 2.1 İlişki kontrolleri (2026-12-04): `rel.contact / rel.supports / rel.connects`, kesin yüzey mesafesi (sınır 3 mm), temas grafiğiyle "havada" tespiti, hard ilişki bozuksa `build` glb çıkarmaz (E_CONSTRAINT). Kabul: ters çevrilen destek yakalanır (dış uç 573 mm), oturtulan geçer; orijinal evde 16,7 mm boşluk bulundu (`tests/relations.rs`).
  - [x] 2.2 IR v1 (2026-12-04): `src/ir.rs` şema + doğrulayıcı; bilinmeyen alan, yinelenen anahtar, yanlış tip, aralık dışı → E_SCHEMA + JSON yolu + "did you mean"; `.json` sahne gibi look/build/check/render'a giriyor; `forge ir` normalleştirilmiş IR + açılmış düğüm ağacı + ilişkiler; collision/LOD istenirse uyarı (soft), `max_triangles`/`generate_uv` hard.
  - [x] 2.3 Bina üreticisi (2026-12-04): `src/gen_building.luau` (`building{}`), prelude'da `strut{}` ve `constraints{}`. Rehberin ev IR'ı: 127 parça, 1.520 üçgen, 23/23 ilişki, destek uçları 0 mm. 8 uç şekilde (3×3 kulübe … 20×20, 4 kat) bütün ilişkiler geçiyor; tarama dar evde gerçek bir üretici hatası yakaladı (destek duvar dışına düşüyordu, düzeltildi). Görseller: `2026-12-04 IR ev ve el yapımı ev.png`, `2026-12-04 bina üreticisi 8 şekil.png`.
- [x] 3. Oyuna hazır paket (2026-12-04 gece): `forge pack` → `out/<ad>/`: malzemeye göre birleşmiş LOD0 (ev 127 parça → 6 draw call; animasyonlu sandık 37 → 12, klipler duruyor), LOD1/LOD2 (hedefler tutuyor, siluet ≥ 0,95), dışbükey collision parçaları (Godot `-convcolonly`), thumbnail, önizleme, normalleştirilmiş IR ya da .luau, `asset.json`, `quality.json`, `LICENSE.txt`. Khronos 0 hata/0 uyarı; Godot 4.7.1 içe aktarma testi `tools/godot_check.sh` 4 pakette geçti. Görsel: `2026-12-04 oyun paketi LOD ve collision.png`.
  - [x] Gizli yüz silme (2026-12-04): aynı çapadaki kapalı parçanın içinde kalan yüz yazılmıyor; ev 1.520 → 970, sandık 3.456 → 2.584, varil 932 → 748. 5.000–8.000 ışınla 8 LOD0'da (ve kapağı açık sandıkta) görüntü farkı 0
  - [x] LOD2'de ahşap iskelet (2026-12-04, karar 1): alt seviyelerde kart (yalnız dış yüz); evin uzak seviyesi 304 üçgen, çatkının tamamı duruyor
  - [ ] Animasyonlu varlıkta collision dinlenme pozunda; hareketli parçanın parçası animasyonu izlemiyor (sandık kapağı açılınca collision kapalı kalır)
  - [ ] Kalınlık ölçüsü kıvrık tüplerde fazla çıkıyor (yerel kutu); gerekirse `query::Solid::long_axis` ile yönlü kutu
- [x] Hareket kontrolü hızı (2026-12-04 gece): sandık `forge check` 13,5 → 2,2 sn, aslan 2,5 sn, rapor byte düzeyinde aynı. BVH gerekmedi: zamanın %70'i sarım sayısında (BVH onu hızlandırmaz), pozlar paralel ölçülüyor ve bir çiftin dinlenme derinliği bir kez hesaplanıyor (tek çekirdekte de 8,4 sn). Bir gün gerekirse: hızlı sarım sayısı (Barill 2018).
- [x] Unity import testi (2026-12-04, karar 3): `tools/unity_check.sh` (Unity 6 + glTFast 6.21.0, ~1,2 GB), 8/8 paket geçti
- [x] Sabit benchmark seti (rehber §7, 2026-12-04 gece): `bench/set-v1` (8 istek, seed, bütçe, ölçü aralığı) + `tools/bench.py` (bekçi altında `forge pack`, Khronos, metrikler, json/md/png). Sonuç: dışa aktarım 8/8, kontrol 8/8, bütçe 8/8, ölçek 8/8, LOD hedefi 1/8, ~3 sn, 145 MB, 0 $. Set collision kusurlarını yakaladı, düzeltildi (`collide = false`, ince parça grupları, birleştirme). Görseller: `2026-12-04 benchmark seti v1.png`, `2026-12-04 benchmark collision.png`.
  - [x] LOD hedef politikası (2026-12-04, karar 2): %75 kuralı, seviye sayısı varlığa uyar, kopya seviye yok; hedefler 1/8 → 6/8 (`bench/results/2026-12-04-set-v1-lod.md`)
  - [ ] Çit ve çam LOD1 hedefin üstünde (296/214, 252/177): ağaçlar ve çitler için impostor (düz kart, uzak seviye) sonraki adım
  - [ ] Benchmark'ın AI adımı: aynı 8 isteğe cevabı Claude yazsın, düzeltme sayısı ve süre ölçülsün (şu an cevaplar elle, `fix_count` ölçülmedi)
  - [ ] **Önerilen deney (sahibin "iyi çalışsın" yönü, sahibin onayıyla):** bir üreteç ailesi (kaya seti ya da tavern mobilyası) + 20 varyasyon. Geçme: 20/20 teknik kontrol, toplam < 1 saat, kör A/B'de CC0 insan yapımı paketlere (Kenney, Quaternius, KayKit) karşı ≥ %40 tercih (sahip hariç 3+ kişi)
  - [x] Blender karşılaştırması (2026-12-04, karar 5): `bench/blender-baseline/measure.py`, sandalye + varil + taş duvar, iki taraf aynı ölçülerle, kör A/B sayfası + ayrı anahtar (`bench/results/2026-12-04-blender-baseline*`)
  - [ ] İnsan tercihi (sahip soruyor, 2026-12-04; donma kararından sonra isteğe bağlı): `Görseller/2026-12-04 kör test 1 sandalye / 2 fıçı / 3 taş duvar / hepsi bir arada.png` (solda forge = A, sağda Blender = B, sahibin seçimi; isim yok). forge'un modellerini görmemiş kişilere, soru başına A ya da B. Sayılar `bench/results/2026-12-04-blender-baseline-survey.json` → `answers`, `people`. Okuma kuralı cevaplardan önce yazıldı: soru başına ve toplamda A ≥ %40 ise forge elle ayarlanmış Blender cevabına karşı tutunuyor; 5 kişiden az = yalnızca ipucu. Sol taraf A'ya biraz avantaj verir
  - [ ] **forge taş duvarı (karşılaştırmanın bulduğu):** gövdenin %10'u ışık geçiriyor (14 mm derzler + duvarı boydan geçen pahlar), tekrar edince %20,7 + dikiş. Cevapta derzleri kapat, duvar boyunca giden kenarları keskin bırak, profili 3 m döngüde kur (dişli uçlar)
  - [ ] Motora iki kontrol: `repeat = 3.0` diyen sahnede uç uca ekleme dikişi ve boşluğu; duvar gibi varlıklarda içinden geçen ışık oranı. Benchmark bunları raporlasın
  - [ ] Bitki malzeme ön ayarları (`needles`, `leaves`, `bark`): çamın yeşilleri elle yazıldı
  - [x] Unity için collision (2026-12-04, karar 4): `tools/unity/ForgePack.cs` paketten prefab kuruyor (LODGroup, convex MeshCollider, Animator controller)
  - [ ] İnce grup hull'u altındaki boşluğu da dolduruyor (masa bir blok, sandalye tek kama). Oyun propu için olağan; gerekirse grup içinde de sığ boşluk kuralı

> Aşağıdaki aslan/ML maddeleri rehberin ilk kapsamı dışında: sahip yeniden açana kadar beklemede.

## Şimdi
- [ ] Görünüş kalitesi (siluet doydu): yüz detayı (göz, burun, bıyık noktaları), yelede daha ince tutam dokusu, kürkte renk deseni (sırt koyu çizgi, bacak arkası); yüksek çözünürlükte görünüş ölçümü + sahibin gözü
- [ ] Kürk için LOD: uzak kopyada `fur_n` düşük (oyun bütçesi); çimen/yosun örneği ile `fur`'u ikinci bir yüzeyde dene
- [ ] Boy/uzunluk ölçeklenince yürüyüşte ayak kayıyor (`height=0.85 length=1.2` → 14 cm). walk{} hızı grup ölçeğini hesaba katmalı.
- [ ] Yele: göğse inen kütle hâlâ az. Gerçek yeleler dirseğe kadar iniyor.
- [ ] Kart dokusu türleri: `leaf`, `feather` (ağaç testi ve kuşlar için).
- [ ] Işık için Poly Haven HDRI (CC0) ortamı: şimdiki rastgele güneşten daha gerçekçi.
- [ ] İkinci görüş (ön ya da 3/4) ile ölçek ayarları: boy, uzunluk, genişlik
- [ ] Tür ölçü tabloları (PanTHERIA, Serio 2024 kemik ölçüleri, Meachen-Samuels kedigil) → kedigiller bilgi dosyası
- [ ] Sahibin kalibrasyonu: ~30 kör seçim (15–30 dk), otomatik eleştirmene güvenmeden önce
- [ ] Sahipten bekleniyor: RTX 3050 masaüstü mü dizüstü mü, kaç GB VRAM?
- [ ] (Sonra) kedigiller ailesi: bilgi dosyası + `felid{ species }` üretici + akıllı malzeme; aslan ilk ön ayar
- [ ] (Sonra) ağaç testinden dört yetenek: yaprak kartları / özel geometri, prosedürel doku, mesh birleştirme, dal üretici; ağaç testini yeniden koş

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
- [x] 2026-12-03 gece renk fotoğraftan (`sat` 0,5) + motorda `fur` (kısa kürk kartları, deri normali) + aslan kürkü (52e079e, 864cbb9)
- [x] 2026-12-03 akşam `walk{ rise }` + `stance` (ölçüldü, varsayılan 0), `ml/popfit.py` (fotoğraf kümesinden varsayılan öğrenme), ayar seti 16 foto, siluet tavanı ölçüldü (f4c92ef)
- [x] 2026-12-03 Motora saç kartları (doku, saydamlık, MSAA kapsaması, gölge, glb MASK) (93dbb46); yele v9 kartlarla, çam ağacı katmanları düzeltildi (43d5090); muzzle/leg/depth/ruff ayarları; işe özel ışık ve kamera; veri v2/v3 + yeniden eğitim; gerçek test seti (10 foto) ve `ml/evaluate.py` (7e0cd36)
- [x] 2026-12-03 ML döngüsü: SAM 2 kesme, CMA-ES fotoğraf uydurma, 2.000 aslanlık veri, resimden ayara modeli (R² 0,95–0,97 renk/kafa/yele), ağ tahmini + kısa arama (fd03d6d + bu commit); ücretsiz veri kaynakları notu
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
