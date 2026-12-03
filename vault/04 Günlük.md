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
