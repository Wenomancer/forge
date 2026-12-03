# Günlük

- 2026-12-02 — Fikir: AI ile terminalden 3D/2D modelleme, render, animasyon. Blender yerine kendi motorumuz, Rust + wgpu.
- 2026-12-02 — Rust 1.100.1 kuruldu (rustup minimal). İlk uçtan uca çalışma: thing 0.5 sn, sandık 6.176 üçgen (render 38 ms), aslan 129.760 üçgen.
- 2026-12-03 — Renk hatası düzeltildi (en yakın `add` parçası kazanır). QEM azaltma + weld + malzeme sınırı bölme eklendi.
  Aslan: yeniden yontuldu, 12.886 üçgen, delik yok, build ~0.8 sn, render ~40 ms. Sandık yere oturdu.
  `forge render`, `turntable` (48 kare 0.6 sn), clay+wire modları denendi. 8 test geçiyor. git init + ilk commit.
- 2026-12-03 gece (ana oturum sametcakmak-65'in yönlendirmesiyle, onay gerektirmeyen maddeler):
  - Animasyon: `clip{}` (anahtar kare + 7 ease ya da `function(t)`), 30 fps örnekleme, glTF animations; `forge anim` film şeridi + video, kare başına yere gömülme kontrolü. Sandık: kapak açılır (kilit sarsıntısı + yaylanma) ve döngülü "aralanma". glb doğrulayıcı animasyonları da kontrol ediyor; 2 poz testi.
  - Gürültü: dik sırt gürültüsünde manifold olmayan kenarlar çıktı (22-112). Kök neden yüzey ağı başına tek köşe. Ağ çıkarıcı hücre başına yama köşesine çevrildi; aynı kaya 0 hata, ince boşluk + dik gürültü testi eklendi.
  - `S.noise` adımı: gürültü listede nereye yazılırsa orada uygulanır (kırık yüzler pürüzlü, düz taban temiz). `paint` parçası şekli değiştirmeden boyar (yosun, yüz, karın).
  - Aslan v2: tutam yele için hücresel (Worley) gürültü; yüz renkleri paint ile. Bağımsız eleştiri: "aslan olarak okunuyor ama peluş oyuncak gibi" → v3 listesi `03 Yapılacaklar`.
  - UV: kutu/silindir/küre izdüşümü, dikişte köşe bölme; aslan/sandık/kaya dama tahtası temiz. 13 test geçiyor, 4 örneğin glb'si doğrulamadan temiz.
- 2026-12-03 sabah (sametcakmak-65 onayıyla: aslan v3 → çarpışma kontrolü → sprite sheet):
  - Aslan v3: eleştiri listesindeki maddeler uygulandı (20.5k üçgen, kontrol temiz). Renk lekelerinin sınırları hâlâ sert → v4.
  - Hareket kontrolü (`src/motion.rs`): her klipte en çok 60 poz. Hareketli parçanın başka parçaya dinlenme halinden fazla gömülmesini (sarım sayısı + yüzey örnekleri), yalnızca hareketli parçaya dayanan sabit parçayı ve havada kalan parçayı yakalıyor. Eski sandıkta kapak bantlarının arka tahtaya 7 mm, gövde bantlarına 10 mm gömüldüğünü buldu: şeritteki koyu kırıntılar buydu.
  - Sandık v2: menteşe ekseni en dış arka kenara (bantların arkası) taşındı → bütün kapak eksenin önünde, açılırken hiçbir şey gövdeye girmiyor. Gövde ve kapak içi oyuk. Gövde bantları içten geçen dolu kutulardı (açık sandıkta içeride siyah duvar gibi görünüyordu): dıştan saran kayışlara çevrildi. İçeride altın yığını (gürültülü heykel + 3 sikke + 3 taş).
  - Sprite sheet: kamera ve ışık sabit, model kendi ekseninde dönüyor → her yön aynı ışıkta, ayak pikseli sabit. Saydam arka planda zemin yalnız gölge olarak kalıyor. MSAA kenarları doğrusal uzayda premultiply'dan çözülüyor, 2x süper örnekleme premultiplied ortalama ile (koyu saçak yok, testli).
  - 15 test geçiyor; 4 örnek glb doğrulamadan temiz.
- 2026-12-03 sabah 2 (sametcakmak-65 onayıyla: yumuşak boya → iskelet + yürüyüş → piksel sprite):
  - Aslan v4: `paint` parçasına `blend` → renk ±blend boyunca köşe renkleriyle (COLOR_0) geçiyor; şekil parçalarının renkleri de kendi blend'leriyle karışıyor. Göz/burun sert kaldı (c0fc87f).
  - Sprite yönleri: 1 m küp S/E/N/W'de 1,012 m, çaprazlarda √2; pivot pikseli her yönde aynı. E/W'deki "uzun, ince bacak" görüntüsü 30° ortografik bakışın kısaltması, ölçek farkı değil.
  - İskelet + skinning: `bone{}`, `contact{}`, heykelde `skin`, parçada `bone` (aynalı parça _L/_R değiştirir), 4 kemiğe kadar ağırlık, glTF skin. `quadruped{}` eklem noktalarından kemikleri kuruyor, `walk{}` yerinde yürüyüş klibi + yer hızı yazıyor (32e7b4c).
  - Hareket kontrolü genişledi: basan ayağın kayması (zeminin çerçevesinde, hız hesaba katılarak), zemine gömülme, havada durma, hiç değmeme; bacakların birbirinin içinden geçmesi; gövde zıplaması. `forge anim` artık yan + 3/4 satırları, kırmızı zemin çizgisi ve temas noktaları (yeşil basıyor, turuncu havada) çiziyor.
  - İlk şerit adım uzunluğunu saklıyordu: ön pati hiç yere değmiyordu (IK uzanamıyordu). `walk` artık uzanılamayan adımda hata verip çalışan en uzun adımı söylüyor.
  - `tools/glb_pose.py`: glb'yi forge kodu olmadan kendi başına oynatıyor (skin + animasyon). Basan patiler zeminin çerçevesinde 0,2 mm içinde sabit, en alçak nokta −2 mm: dosya şeritle aynı hareket ediyor.
  - Bağımsız eleştiri 1 (v1): "dört ayaklı bir şey yürüyor ama aslan değil: parmak ucunda seken oyuncak". Ön pati salınımda sivri uçlu sarkıyor, gövde kütük, adım kısa, kuyruk çubuk, iz çok geniş, kafa yüksek.
  - Yürüyüş v2 (967c832): 3B iki kemik IK + hareketli gövde (omuz/kalça ayrı iniş-çıkış, yuvarlanma, omurga bükülmesi, yana kayma), kürek kemikleri (göğüs bastıkça aralarında çöküyor, kürek tepesi sırttan çıkıyor), salınımda bilek önce yükselip sonra öne gidiyor ve pati önkola göre kıvrılıyor, iz daraldı, adım 0,6 m (0,81 m/s), kafa alçak + baş sallama, kuyruk alçak, ucu kıvrık, gecikmeli sallanıyor.
  - Bacak kesişme kontrolü iki katmanlı oldu: kemik kapsülleri aday buluyor, deforme deride sarım sayısıyla doğrulanıyor (koltuk altı kıvrımı yanlış alarm vermiyor). Gerçek bir sorun yakaladı: ön ayak kalkarken arka ayak aynı yere geliyordu (önkol uyluğa 7 cm giriyordu) → duruş yerleri ayarlandı, temiz.
  - Piksel sprite (57f0cd1): `forge sprites --pixel` 4x render, kapsama ile sert pikseller (alfa yalnız 0/255/gölge), 1 px koyu ton kontur, tüm sayfaya tek palet (Oklab k-means, renk eksenleri 2x, karekök ağırlık → küçük altın/yakut kendi rengini koruyor). Aslan 48 px, sandık 40 px.
  - 22 test geçiyor; 4 örnek glb doğrulamadan temiz; aslan glb'si 1 skin, 26 kanal.

