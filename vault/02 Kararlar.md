# Kararlar

- 2026-12-02 — Blender yerine sıfırdan kendi motorumuz (sahip: "en kötü ihtimalle niye yapamadığımızı anlarız").
- 2026-12-02 — Dil: Rust + wgpu (sahibin seçimi). Sahne betiği Luau (sandbox), çıktı glTF/glb.
- 2026-12-02 — Kullanıcı elle hiçbir şey düzenlemez; yalnızca AI terminalden sürer. Arayüz = CLI + JSON çıktı + PNG.
- 2026-12-02 — İlk hedef kendi oyun assetlerimiz; SaaS şimdilik yok. İsim "forge" (geçici).
- 2026-12-03 — Organik şekiller SDF heykelle (surface nets), oyun için `tris` hedefiyle QEM azaltma; renk sınırları yarım kenardan bölünür (üçgen merdiveni yok).
- 2026-12-03 — glb doğrulaması üçüncü parti araç kurmadan kendi Python betiğimizle (Khronos validator npx ile kurulum onayı ister, ertelendi).
- 2026-12-03 — Animasyon değerleri mutlak (`at`/`rot`/`scale` gibi), Luau tarafında 30 fps'te örneklenip LINEAR glTF olarak yazılır (Euler büyük açılar ve ease'ler doğru çıksın diye).
- 2026-12-03 — Heykel gürültüsünün yeri açık: `S.noise{}` listede nereye konursa oraya kadar olanı bozar; gizli sıra kuralı yok. `sculpt{noise=}` en sona uygulanır.
- 2026-12-03 — Ağ çıkarıcı hücre başına değil yama başına köşe üretir (belirsiz yüzde merkez işaretiyle karar), böylece ince parçalar manifold kalır.
- 2026-12-03 — UV varsayılanı "auto": primitif kendi UV'sini korur, heykel kutu izdüşümü alır; `uvscale` = 1 tekrar kaç metre (aynı değer = aynı doku yoğunluğu).
- 2026-12-03 — Hareket kontrolü mutlak gömülmeye değil, dinlenme pozuna göre artışa bakar: duran modelde bilinçli iç içe geçmeler (bant tahtanın içinde) uyarı vermez, yalnız hareketin yarattığı gömülme uyarı verir.
- 2026-12-03 — Menteşeli parçalarda pivot, hareketli parçanın en dış kenarına konur (sandık: bantların arkası). Böylece dönüşte hiçbir nokta eksenin arkasından gövdeye inmez.
- 2026-12-03 — Sprite sheet'te kamera değil model döner: ışık ve gölge her yönde aynı kalır, ayak pikseli sabit. Satır = ekrandaki bakış yönü (S izleyiciye, E ekran sağı).
- 2026-12-03 — Yumuşak renk geçişi köşe renkleriyle (COLOR_0, beyaz `_vc` malzeme kopyası); sert boya kendi malzemesini korur. Doku bake'i sonraya kaldı.
- 2026-12-03 — İskelet kemiklerinin dinlenme dönüşü yok (yalnız konum): IK dünya uzayında çözülüp yerel Euler'e çevriliyor, Rust tarafı değişmeden kalıyor.
- 2026-12-03 — Yürüyüş yerinde (in-place) + klipte yer hızı (`speed`, glTF `extras.speed`, sprite atlası): oyun hayvanı bu hızla taşır, basan ayak kaymaz. Ayak kontrolleri zeminin çerçevesinde yapılır.
- 2026-12-03 — Basma noktası (contact) parmak yastığının ön-alt ucunda: topuk kalkarken pati bunun etrafında döner, parmak uçları yere girmez. Zemin y = 0 sözleşmesi temas kontrolünde de geçerli.
- 2026-12-03 — Kürek kemiği omzu yükseltmez, göğsü aralarına indirir: düz bacaklı hayvanlarda bile adım erişilebilir kalır.
- 2026-12-03 — Bacak kesişmesi iki katmanlı: kapsül yalnız aday bulur, karar deforme derideki sarım sayısıyla verilir (eklem kıvrımı ≠ kesişme). Yanlış alarm veren kontrol sorun saklayan kontrol kadar zararlı.
- 2026-12-03 — Piksel art: render 4x, blok kapsamasıyla sert piksel, tek ortak palet (titreme olmasın), koyu ton kontur; ditheri yok.
- 2026-12-03 — Sprite gölgesi ayrı, daha dik bir ışıktan (0.22, 1, 0.3): uzun 3B gölgeyi sığdırmak modeli %40 küçültüyordu; kısa gölge + gerçek köşelere göre çerçeve modeli ~%13 küçültüyor, hiçbir şey kesilmiyor.
- 2026-12-03 — Salınım eğrisi "önce yukarı, sonra ileri, en son aşağı": parmak yüksekliği salınımın %25-82'sinde kaldırmanın %60'ından aşağı inmiyor; ölçüm (glb_pose) eleştirmenin gözünü doğruladıktan sonra değiştirildi.
- 2026-12-03 — Salınımın yolu parmak yastığına verilir, bilek/topuğa değil: göz parmağı izliyor ve patinin açılması bileğin hızına kendi hızını ekliyor. İleri hareket zeminin çerçevesinde yumuşak başlayıp biter (kalkışta ve inişte pati yere göre duruyor); bilek yeri sayısal olarak (Newton) bulunur.
- 2026-12-03 — Eleştirmenin ölçüleri motora girdi (sürtünme, fırlama, alçakta en hızlı, damga): aynı hata bir daha göze kalmadan yakalansın. Eşikler gövde boyuna göre (kök yüksekliğinin %5'i) ya da yer hızına göre.
- 2026-12-03 — Kafa sabitlenir (boyun büker, kafa bakışını korur): kediler kafayı sabit tutar, omuzlar hareket eder.

- 2026-12-03 — Dik duruş iskelette kurulur: topuk yüksek (0,33 m), metatars neredeyse dik, leğen/omuz 5 cm yukarıda. Alçak ve patinin çok gerisindeki topuk her zaman "çömelme/sinsi yaklaşma" okunuyor; parametreyle (bob, head) düzeltilemez.
- 2026-12-03 — Kuyruk zinciri: her kemik kendi segmentine dik eksende sallanır (sarkan segment Z, yatay segment Y etrafında). Eskiden hep Y etrafındaydı: sarkan kuyruk sallanmak yerine kendi etrafında dönüyordu, çubuk gibi görünmesinin bir nedeni buydu. Ölçü: uç ±9 cm, dalga uca 0,4 döngüde varıyor.

- 2026-12-03 — **Yön (sahibin kararı): bilgi motorun içinde yaşar.**
  - forge'un içinde hazır modeller ve aileler olacak: insan, hayvanlar, kuş, böcek, ağaç, arazi, su, silah, eşya, kıyafet, takı.
  - Bir şey "sıfırdan" istendiğinde her seferinde anatomi araştırılıp sayılar elle verilmez.
  - Ölçüler ve kurallar bir kez araştırılır. Kaynağıyla birlikte ailenin bilgi dosyasına yazılır ve üreticiye girer. Kütüphanede olmayan bir şey bir kez eklenir, sonra kalıcı olur.
  - Kullanıcı dışarıdan model ekleyip düzenleyebilir, ama bu ikincil yol.
  - Neden: aslan v6 → v8 elle ~40 dk sürdü ve kalite iki eleştiride de "arka plan hayvanı kabul edilir"de kaldı. Sahip yarım saati çok uzun buldu; hedef dakikalar.

- 2026-12-03 — **Sahibin kararı: önce parasız; kendi küçük ML'imiz bilgisayarda eğitilir.** Mac (M2 Pro, MPS) kullanılıyor. Windows'taki RTX 3050 için masaüstü mü dizüstü mü ve kaç GB VRAM olduğu sahipten bekleniyor. Bulut GPU yok.
- 2026-12-03 — ML ortamı izole ve silinebilir: `forge-ml/.venv`, sürümler kilitli, telemetri kapalı. Veri, model ve koşular repo dışında. Kullanılan modeller yalnız ticari serbest lisanslı: DINOv2 ve SAM 2 (Apache-2.0), DeepLabV3 (BSD).
- 2026-12-03 — Eğitim verisi yalnız ticari serbest lisanslardan (CC0, CC-BY + atıf listesi). NC, "yalnız araştırma" ya da ML eğitimini yasaklayan kaynaklar (Mixamo, Poly Pizza, SMPL/SMAL, AMASS) kullanılmaz. Her gerçek resmin lisansı, sahibi ve URL'si saklanır.
- 2026-12-03 — Maske fotoğrafın kendi yönünde saklanır; aynalama yalnız okurken (`--flip`/`:flip`) yapılır. İki kez aynalamak c2'yi bozmuştu.
- 2026-12-03 — Tek yan görüntüden mutlak ölçek çıkmaz. Boy, uzunluk ve genişlik ikinci bir görüşten ya da tür ölçü tablosundan gelir; ağ bunları tahmin ediyormuş gibi davranmaz.
- 2026-12-03 — Akış: önce ağ tahmin eder, uydurma döngüsü kısa bir aramayla inceltir. Darboğaz %70 civarında ailenin ifade gücü: sıradaki iş ML değil, aileye eksik ayarlar.
- 2026-12-03 — **Kıl, tüy ve yaprak kartla yapılır**, SDF tutam ya da "strands" gürültüsüyle değil (bunlar kil/slime gibi okunuyor). Tek kıl malzemesi + kart başına `tint`. Kartlar halka hâlinde dizilmez (çam ağacı katmanları); kökler dağınık, boylar değişken. Altta küçük, koyu bir hacim.
- 2026-12-03 — Eğitim verisinde her resim kendi ışığını (rastgele güneş: yön, güç, renk, ortam) ve kamerasını (yan ±25°, eğim 0–22°) taşır. Model kamera açısını da tahmin eder.
- 2026-12-03 — Ölçüt: `ml/evaluate.py` ile 10 gerçek fotoğrafta ortalama siluet örtüşmesi, hem tek tahminle hem en iyi yürüyüş fazıyla. Test seti eğitimde hiç kullanılmaz.
  - 8'i iNaturalist "erkek" etiketli, CC0/CC-BY; lisans, atıf ve kaynak kayıtlı.
  - c0 CC0. c2 CC BY-SA, yalnız test.
- 2026-12-03 — Adım boyu (`stride`) ayarı denendi ve çıkarıldı: duruşu değiştirmiyor. Bükük bacaklar iskeletin eklem yüksekliklerinden geliyor.
- 2026-12-03 — **Siluet örtüşmesi doydu:** gerçek aslanlar birbirine ortalama %58 benziyor, bizimki %64,6. Aslanın şekli için silueti artırmaya çalışmak bırakıldı. Sıradaki kalite ölçütü görünüş: kürk, yele, yüz ve renk; DINOv2 benzerliği ve insan gözü.
- 2026-12-03 — Varsayılanı fotoğraftan öğrenirken ayar seti ve test seti ayrı tutulur (`popfit.py` ayar setinde, `evaluate.py --set` test setinde). Test setinde ayarlanan sonuç kabul edilmez.
- 2026-12-03 — Kürk kartları altlarındaki derinin normaliyle gölgelenir (yaygın oyun yöntemi). Kendi normalleriyle koyu benek yapıyorlardı. Kenardan görünüşte soluklaşma üçgenin kendi yönüne bakar.

- 2026-12-04 — **Sahibin kararı: `AI_Native_3D_Asset_Engine.md` ana geliştirme rehberi** (`06 Ana Rehber`). İlk kapsam stilize low-poly bina, mobilya, bitki, çevre objesi; organik karakter (aslan) ilk sürümün zorunlu kapsamı değil. ML zorunlu değil, önce algoritmik çözüm. Haftalık plan yok; aşama + kabul ölçütü. Çalışan kod yeniden yazılmaz.
- 2026-12-04 — Mac 16 GB RAM: sınırsız bir test (`sphere{ seg = 100000 }`) + arka plan ajanı makineyi kilitledi. Motor komutları `tools/guard.sh` ile (RSS + süre sınırı) çalışır, ağır işler (derleme, render, ajan) aynı anda başlatılmaz.
- 2026-12-04 — **Temas = kesin yüzey mesafesi 3 mm'nin altında**, kutu sınırı değil. "Havada" = temas grafiğinde en alçak noktaya bağlanmayan parça ya da grup (eskiden yalnız tek parça ve y=0).
- 2026-12-04 — **Bozuk hard ilişkide `forge build` glb yazmaz** (E_CONSTRAINT); `check`/`look` aynı şeyi uyarı olarak raporlar. İlişki varsayılan olarak hard; `{ hard = false }` yalnız uyarı. Rehberin "yanlış modeli sessizce üretme" kuralı.
- 2026-12-04 — `bench/baseline-2026-12-04/house.luau` tarihî ölçüt olarak değişmez; 16,7 mm destek boşluğu orada kayıtlı kalır, testler varyantları kendileri üretir.
- 2026-12-04 — **IR doğrulaması serde `deny_unknown_fields` yerine kendi doğrulayıcımızla:** her hata JSON yolunu, izinli listeyi ve yakın adı ("did you mean") söylüyor; yinelenen anahtar da hata. Aynı doğrulayıcı Luau'daki `building{}` ve `constraints{}`'e açık, sahne ile IR aynı kuralları paylaşıyor.
- 2026-12-04 — **İlişki adları betiğin yazdığı yolla eşleşir** (`floor_2/walls`), glb'deki benzersiz adla (`walls_2`) da. Üretici adları önceden bilemez; benzersizleştirme bir dışa aktarım ayrıntısı.
- 2026-12-04 — **Birleşen elemanlar (payanda, balkon desteği) `strut` olarak iki çapa noktasından türetilir**, elle açı + konumla değil. Uç uzatması yüzey normalinden hesaplanıyor, eksik kalma imkânsız.
- 2026-12-04 — Bina üreticisinde balkon kapı ve pencerelerden önce planlanır; kapı gerekirse yana kayar, desteğe çarpan pencere bölmesi boş kalır. Sığmıyorsa sessizce bozuk ev değil, `E_CONSTRAINT` + öneri.
- 2026-12-04 — Cephe bölme ve yüzeye yerleştirme şimdilik bina üreticisinin içinde; ikinci bir üretici (çit, taş duvar) ihtiyaç duyunca prelude'a genel operatör olarak çıkarılacak.
- 2026-12-04 — `generate_collision` ve `lod_levels` adım 3'e kadar uyarı (soft); `max_triangles` ve `generate_uv` hard. Desteklenmeyen istek asla sessizce yok sayılmaz.
- 2026-12-04 — **Alt LOD'lar varlığı daha az ayrıntıyla yeniden üreterek yapılır, QEM ile değil**: heykel/kürk/yuvarlak primitifler hedef oranında yeniden üretiliyor, sonra en ince ayrıntı sınıfları atılıyor. UV'ler kesin kalıyor (yeniden üretiliyor), cephe simetrisi korunuyor. Her seviye LOD0'a karşı ölçülüyor (siluet maske örtüşmesi ≥ 0,9); tutmayan hedef sessizce geçilmiyor (`met: false` + not).
- 2026-12-04 — **Collision dışbükey parçalardan**: ince (< 0,25 m) parça yok; dışbükey parça kendi ağı; değilse uç nokta hull'u (≤ 124 üçgen), dolmuyorsa en uzun eksende bölme (≤ 8). Düğüm adı Godot `-convcolonly` (her biri statik convex şekil). Dinlenme pozunda. *("İnce parça yok" kısmının yerini aşağıdaki benchmark kararı aldı.)*
- 2026-12-04 — **Animasyonlu sert varlık çapa başına birleştirilir** (kök + hareket eden düğümler), klipler korunur; **iskeletli varlık olduğu gibi** yazılır (yalnız LOD0), kemik/ağırlık bozulmasın.
- 2026-12-04 — `forge pack` varsayılanlarını sahnenin `constraints{}`'inden alır (yoksa 3 LOD + collision); paket istenen `lod_levels`/`generate_collision`'ı karşılayınca kısıt "ok" olur. `--draft` ile paket yapılmaz (teslim dosyası).
- 2026-12-04 — Gerçek motor testi Godot 4.7.1 headless ile (`tools/godot_check.sh`, ~830 MB); Unity test projesi ağır olduğu için şimdilik değil.
- 2026-12-04 — **Benchmark seti v1 sabit** (`bench/set-v1`, "forge-bench/1"): 8 istek, seed, bütçe ve ölçü aralığı değişmez; değişecekse `set-v2` açılır, eski sonuçlar karşılaştırılabilir kalır. Ölçülemeyen metrik (düzeltme sayısı, görsel tutarlılık, insan tercihi, Blender karşılaştırması) raporda "ölçülmedi" yazılır, sayı uydurulmaz.
- 2026-12-04 — **Collision bir oyuncunun çarptığı şeye göre** (benchmark sonrası, öncekinin yerine): kalın parça kendi parçasını alır; kalın parçaya boydan boya yaslanan ince parça almaz; diğer ince parçalar temasa göre gruplanıp tek hull alır (masa, çit, korkuluk); komşu parçalar, hull'ları ikisini de 5 cm'ye kadar tutuyor ve yalnız 0,15 m'den sığ boşluk dolduruyorsa birleşir; farklı hareket eden parçalar birleşmez; `collide = false` olan düğüm ve altı almaz. Her parça en çok 250 üçgen (Unity 255).
- 2026-12-04 — **Pah (`chamfer`) LOD0'ın ayrıntısıdır**: her alt LOD pahı atar (44 → 12 üçgen). `bevel` (yuvarlak kenar) ile aynı kutuda verilemez.
- 2026-12-04 — Stil ön ayarları sahnelerde de geçerli: `mat{ preset }` IR'ın ön ayar tablosunu kullanır, tek kaynak.
- 2026-12-04 — LOD hedefi ile siluet çatışırsa siluet kazanır: hedef ıskalanır, `met: false` ve nedeni yazılır. Küçük varlıklar için hedef politikası sahibin kararını bekliyor.

- 2026-12-04 — **Bekleyen beş kararı sahip bana bıraktı** ("kral kararları sen ver ram müsait"). Verdiğim kararlar ve sonuçları:
  1. **Evin uzak seviyesinde ahşap çatkı kalır, kart olarak.** Duvara yaslanan ince parça (çatkı, kiriş, denizlik) alt seviyelerde yalnız dış yüzüyle çizilir. Kapalı bir parçanın içinde kalan yüz hiçbir seviyede yazılmaz. Hedefe yine sığmasaydı çatkı atılacaktı; gerek kalmadı. Sonuç: ev LOD0 1.520 → 970 üçgen (550 kapalı yüz), uzak seviye 304 üçgen, 48 parça kart, çatkının tamamı duruyor (eski LOD2: 296 üçgen, çatkısız). Siluet 0,992.
  2. **LOD politikası:** aynı kopyayı iki kez yazmak yok. Bir seviye üsttekinin üçgenlerinin en çok %75'ini tutabilir, tutamıyorsa o seviye ve sonrakiler yapılmaz, `notes` nedenini yazar. Seviye sayısı varlığa uyar. IR'ın açık `lod_levels` isteği karşılanmazsa kalite raporu bunu yumuşak uyarı olarak söyler. Bench yapılan / istenen seviyeyi ayrı sütunda gösterir; teknik kontrol sütunu bu uyarıyı saymaz. Ağaçlar için impostor (düz kart) sonraya kaldı. Sonuç: LOD hedefleri 1/8 → 6/8. Çit ve çam hâlâ hedefin üstünde (296/214, 252/177). 24 istenen seviyeden 16'sı yapıldı.
  3. **Unity içe aktarma testi şimdi yapıldı** (RAM müsaitti): Unity 6000.6.3f1 + glTFast 6.21.0, geçici proje, batchmode, tepe ~1,2 GB. 8 paketin hepsi geçti: seviye, üçgen, malzeme, UV, collider, klip, döngü, hareket.
  4. **Unity editör betiği `tools/unity/ForgePack.cs`:** paketten prefab (LODGroup, convex MeshCollider, hareket eden parçanın collider'ı onu taşıyan düğümün altında, animasyonlu varlıkta `rest` ile başlayan Animator controller). Collision düğüm adları Godot adlandırmasında kaldı (`-convcolonly`); Unity tarafını betik çeviriyor.
- 2026-12-04 — Birleşik LOD seviyelerinde düğüm her seviyede varlığın adını taşır (`chair`, `chair_LOD1` değil). Motorlar seviyeleri adla eşleştirir; Unity testi bunu yakaladı.
- 2026-12-04 — glTFast klipleri varsayılan olarak döngülü alır ve Animator'a controller koymaz. Betik controller'ı kendisi kurar, döngü bayraklarını `asset.json`'daki `clips` listesinden alır. Sandık açılınca bir kez açılıyor, döngüye girmiyor.
- 2026-12-04 — **Karar 5: Blender karşılaştırması yapıldı, canlı Blender'a dokunmadan.** Blender kapalıydı, başka oturum kullanmıyordu. Arayüzsüz (`Blender -b`) çalıştı; MCP'nin sürdüğü bpy API'sinin aynısı. Sandalye, varil ve taş duvar için Claude bpy betiği yazdı. İki taraf aynı ölçülerle ölçüldü: Khronos, bütçe, ölçü, draw call, UV, destek kuralı, açık kenar, duvardan geçen ışın, tekrar edince dikiş. Kör A/B sayfası hazır, anahtarı ayrı dosyada (`bench/results/2026-12-04-blender-baseline*`).
  - İlk Blender çıktıları geçerli glb ama sandalyede ortadaki tahta havada, varilde 16 açık kenar, duvarda 65 taşın 55'i havada ve gövdenin %10,2'si ışık geçiriyor. forge bu sınıfları kendiliğinden yakalıyor; Blender betiğinde böyle bir kontrol yok, `checks()` ile biz ekledik.
  - 1–2 düzeltme turundan sonra (eleştirmen + ölçüm) Blender'ın üçü de kontrolden geçiyor; duvar %0 ışık geçiriyor ve dikişsiz tekrar ediyor.
  - Aynı ölçüm forge'un duvar cevabında da kusur buldu: gövdenin %10,0'u ışık geçiriyor, iki kopyanın birleştiği yerde %20,7 ve dikiş görünüyor. forge'un kontrolü bunu ölçmüyordu.
  - forge'un artısı: LOD, collision, malzemeye göre birleşme (sandalye 2 draw call; Blender'da 20), Unity/Godot testi ve daha az kod (yardımcılar motorda). Blender'ın artısı: genel araç, her şey mümkün. Ama her kontrolü yazmak gerekiyor (151 satır yardımcı).
- 2026-12-04 — **Sahibin yönü:** "biz iyi çalışan bir şey yapalım, iyi olan her şey para eder, gerisi pazarlama". forge için önce kalite; pazar araştırması sonra. "İyi"yi biz değil, kör testte insanlar söyler. İlk müşteri kendi oyunlarımız.
- 2026-12-04 — **forge donduruldu; asset işi Blender kitine geçti (sahip onayladı: "olur hacı onaylıyorum").**
  - Neden: aynı isteklerde Blender sahibin gözünde ya daha iyi ya da yakın. İki cevabı da Claude yazdı, aynı tasarım ikisinde de kurulabilir, yani görünüşü motor değil tasarım belirliyor. forge'un ölçülen artıları (destek ve ilişki kontrolleri, LOD + collision paketi, Unity/Godot testleri, benchmark) Blender'a taşınabilir; kontroller bir günde yardımcılarla birlikte 151 satırda taşındı. Blender'ın tavanı (doku, UV, Geometry Nodes, organik) forge'un yetişemeyeceği kadar yüksek.
  - Ne kaldı: repo olduğu gibi duruyor (silinen yok, 73 test geçiyor). Yeniden açma tetikleyicileri `00 Başlangıç`'ta.
  - Kit: `~/desktop_local/blender-kit`, bundan sonra oyun varlıklarının yolu (sahip: "blender kitini ön plana çıkaralım ve kullanalım bundan sonra"). `blender-work` skill'inin başında ve global talimatlarda.
  - Ders: önce bedava ana akım aracı aynı işte ölç, sonra motor yaz. Rehberde bu karşılaştırma §7'deydi; ilk adım olmalıydı.
  - Kör test (sahip soruyor) artık bu karar için şart değil: iki tasarımı kıyaslıyor, iki motoru değil.
