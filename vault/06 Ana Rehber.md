# AI-Native 3D Game Asset Engine

## Claude Code için ana geliştirme talimatı

Bu belge mevcut, daha önce geliştirilmiş ancak durdurulmuş 3D asset motorunu yeniden canlandırmak için hazırlanmıştır. Hedef, insanın manuel modelleme yapmasını gerektirmeyen, AI tarafından kontrol edilen, oyunlara hazır 3D asset üreten bir motor geliştirmektir. Öncelik kendi ML modelimizi eğitmek değil, deterministik geometri, prosedürel üretim, semantik tasarım ve otomatik doğrulamadır.

## 0. Mevcut projeyi kurtar ve analiz et

- Repo, README, bağımlılıklar, mimari, testler, Git geçmişi ve mevcut üretim örneklerini incele. Çalışan parçaları koru; sıfırdan yazmaya karar verme.
- Mevcut değişiklikleri silme, resetleme veya kullanıcı çalışmasını ezme. Gizli anahtarları çıktılarına dahil etme.
- Build ve testleri çalıştır; mümkünse mevcut motorla örnek asset üret ve render al.
- Aşağıdaki hedeflerle mevcut yetenekleri karşılaştır: mevcut, eksik, hatalı, yeniden kullanılabilir.
- Teknik borçları, lisansları, performans darboğazlarını ve başarısız üretim örneklerini raporla.
- Küçük, geri alınabilir değişikliklerle ilerle. Her aşamada çalışan sonuç ve test kanıtı sun. Haftalık takvim oluşturma; aşamaları kabul kriterleriyle yönet.

## 1. Ürün vizyonu ve sınırlar

Kullanıcı doğal dilde tasarım ister. AI tasarımı planlar, motor araçlarını çağırır, çıktıyı inceler ve gerekirse düzeltir. Kullanıcı vertex, mesh veya node düzenlemek zorunda kalmaz; revizyonları doğal dille ister.

İlk kapsam: stilize low-poly binalar, mobilyalar, bitkiler, sandıklar, variller, çevre objeleri ve modüler asset setleri. Fotogerçekçi yüzler, organik karakterler ve serbest biçimli heykeller ilk sürümün zorunlu kapsamı değildir.

Başarı yalnızca güzel render değildir: düzenlenebilir semantik yapı, stil tutarlılığı, doğru ölçek, UV, materyal, collision, LOD, polygon bütçesi ve oyun motoruna aktarım birlikte sağlanmalıdır.

## 2. Mimari

```mermaid
flowchart TD
 A[Natural language request] --> B[AI Orchestrator]
 B --> C[Semantic Design IR]
 C --> D[Constraint Solver]
 D --> E[Procedural and Geometry Engine]
 E --> F[Material and UV Engine]
 F --> G[Render and Quality Engine]
 G --> H{Acceptance checks}
 H -->|Fail| B
 H -->|Pass| I[LOD Collision Export]
 I --> J[Game-ready asset package]
```

Bileşenleri bağımsız arayüzlerle tasarla. Mevcut kodun dili ve mimarisi uygunsa koru. LLM sağlayıcısı ve geometri backend'i değiştirilebilir olsun. AI karar verir; motor hesaplar ve doğrular.

### Geometry Engine
- Primitifler, extrusion, bevel, sweep, lathe, loft, boolean, transform, instancing, mesh birleştirme ve triangulation.
- Birim, koordinat sistemi, normal, winding, pivot ve tolerans standardı.
- Deterministik seed; aynı sürüm ve girdilerle tekrarlanabilir sonuç.
- Hatalı geometriyi anlamlı hata kodlarıyla raporla.

### Procedural Engine
- Parametrik bina grameri: kat, çatı, pencere, kapı, balkon, kirişler.
- Mobilya: parça ilişkileri, boyutlar, bağlantılar, varyasyonlar.
- Bitki: L-system, dallanma, yaprak dağılımı, seed.
- Çevre objeleri: sandık, varil, taş, çit ve modüler parçalar.
- Arazi gerekiyorsa Perlin/Simplex noise ve erozyon; ilk MVP için zorunlu değil.
- Generator'lar birleştirilebilir olsun; her yeni obje için devasa hardcoded şablon yazma. Genel operatörler ve gramerlerden yararlan.

### Semantic Engine
- Asset'i parçalara ve işlevsel ilişkilere ayır: örneğin sandalye = oturma yüzeyi, ayaklar, sırt desteği.
- Stable ID, parent-child, anchor, attachment, symmetry, support, contact, clearance ilişkileri.
- Revizyonlarda etkilenmeyen parçaları koru. Semantik ağacı geometriye derle; geometriyi tek gerçek kaynak olarak kullanma.

### Material Engine
- PBR: base color, roughness, metallic, normal ve gerektiğinde emissive.
- Prosedürel doku, palet, stil profili, UV unwrap ve atlas.
- Asset setinde ortak materyal ve texel density; dış dokularda lisans ve kaynak kaydı.

### Constraint Engine
- Boyut, oran, temas, hizalama, simetri, çakışma, bağlantı, destek ve bütçe kuralları.
- Hard/soft constraint ayrımı. Çelişkili isteklerde sessizce hatalı model üretme.
- Basit kurallar için deterministik çözüm; gerektiğinde optimizasyon veya constraint solver.

### Quality Engine
- Geometrik kontroller: degenerate face, NaN, bozuk normal, istenmeyen self-intersection, açık kenar ve non-manifold yapı. Açık yüzeyin tasarım gereği geçerli olabileceğini dikkate al.
- Semantik kontroller: eksik parça, yanlış bağlantı, ölçek, havada duran parça, istenmeyen çakışma.
- Oyun kontrolleri: triangle budget, UV overlap politikası, materyal sayısı, collision, LOD ve export doğruluğu.
- Çok açılı render: ön, arka, yan, üst, perspektif; gerektiğinde wireframe, depth ve normal görüntüleri.
- Görsel değerlendirme için hazır multimodal model opsiyonel. Estetik puanları kesin gerçek olarak kabul etme; insan değerlendirmesiyle kalibre et.

### AI Orchestrator
- Kullanıcı isteğini yapılandırılmış tasarım planına dönüştür.
- Araçları typed schema ile sun; serbest Python veya shell çalıştırmayı varsayılan yol yapma.
- Araç keşfi, planlama, hata yönetimi, render inceleme, lokal düzeltme ve tekrar doğrulama.
- Maksimum iterasyon, süre, token ve maliyet sınırları; sonsuz düzeltme döngüsü yok.
- Her üretimde plan, tool call, seed, model sürümü, maliyet ve doğrulama sonuçlarını kaydet.

## 3. Semantik tasarım dili (IR/DSL)

İlk sürümde JSON Schema veya eşdeğer typed model kullan. YAML yalnızca okunabilir örnektir. Şema sürümlü, genişletilebilir ve doğrulanabilir olsun.

```yaml
schema_version: 1
asset: medieval_house
seed: 42
style: stylized_low_poly
units: meters
structure:
  floors: 2
  width: 6
  depth: 8
  roof: gable
parts:
  windows: 6
  chimney: true
  balcony: true
  timber_frame: true
materials:
  walls: aged_plaster
  roof: red_tiles
  frame: dark_wood
constraints:
  max_triangles: 5000
  generate_uv: true
  generate_collision: true
  lod_levels: 3
```

Bu yüksek seviyeli tanımı genel parça grafiği ve geometri operatörlerine derle. Yalnızca önceden tanımlı ev/sandalye şablonlarına mahkûm kalma. AI yeni kompozisyonlar oluşturabilmeli; bilinmeyen alanlar ve geçersiz değerler reddedilmeli.

Örnek araç sözleşmeleri: `create_asset`, `add_part`, `attach_parts`, `set_parameter`, `apply_material`, `inspect_asset`, `render_views`, `validate_asset`, `patch_asset`, `export_asset`. Bunlar önerilen isimlerdir; mevcut API uygunsa yeniden kullan.

## 4. Backend ve hazır teknolojiler

Her şeyi sıfırdan yazma. Mevcut backend'i ölç ve uygun olanları seç:

| Teknoloji | Rol |
|---|---|
| Blender Python API | Headless geometri, modifier, render, prototip |
| OpenUSD | Sahne ve asset veri modeli |
| Open CASCADE | Hassas parametrik geometri |
| Manifold | Mesh boolean |
| CGAL | Hesaplamalı geometri |
| Open3D / Trimesh | Mesh analizi ve işleme |
| MaterialX | Materyal tanımlama |
| meshoptimizer | Mesh ve LOD optimizasyonu |
| glTF / GLB | Oyun motorlarına aktarım |

Referanslar: https://docs.blender.org/api/current/ ; https://openusd.org/ ; https://www.opencascade.com/ ; https://github.com/elalish/manifold ; https://www.cgal.org/ ; https://www.open3d.org/ ; https://trimesh.org/ ; https://materialx.org/ ; https://github.com/zeux/meshoptimizer ; https://www.khronos.org/gltf/

Hepsini kurmak zorunlu değildir. Blender headless backend olarak kullanılabilir; motorun semantik API'sini Blender UI veya MCP komutlarına bağımlı yapma. Ticari dağıtım, GPL/LGPL ve diğer lisans yükümlülüklerini entegrasyon biçimine göre incele; bağımlılık lisans envanteri oluştur. Blender çıktısının lisansı ile Blender yazılımının dağıtım lisansını birbirine karıştırma.

## 5. Üretim ve otomatik düzeltme döngüsü

1. İstekten hedef, stil, ölçek, parça ve teknik bütçeleri çıkar.
2. Tasarım planı ve IR üret; şemayı doğrula.
3. Geometri ve materyalleri oluştur.
4. Teknik kontrolleri çalıştır ve çok açılı render al.
5. AI'a görüntülerle birlikte yapılandırılmış hata raporu ver.
6. Tüm asset'i yeniden üretmek yerine mümkünse semantik patch uygula.
7. Önceki sürümle karşılaştır; kötüleşen sonucu geri al.
8. Kabul kriterleri sağlanırsa export et; sağlanmazsa açık başarısızlık raporu ver.

LLM çıktısı güvenilmez girdi olarak ele alınmalı. Dosya erişimi, ağ ve çalıştırma izinlerini sınırla. Geometri işlemlerine kaynak limitleri koy.

## 6. Game-ready çıktı

- GLB/glTF, gerektiğinde diğer formatlar; hedef oyun motoruna gerçek import testi.
- Doğru ölçek, eksen, pivot, isimlendirme ve materyal eşlemesi.
- LOD0/1/2 için yapılandırılabilir triangle hedefleri; silüeti ve UV'yi koru.
- Basit collision proxy; karmaşık mesh collision yalnızca gerektiğinde.
- Paket: asset dosyası, dokular, thumbnail, semantik IR, metadata, kalite raporu ve lisans bilgisi.
- Set üretiminde ortak stil profili, palet, ölçü standardı ve modüler bağlantı noktaları.

## 7. Benchmark ve test stratejisi

Mevcut motoru değiştirmeden önce baseline al. Sabit prompt ve seed seti oluştur. Örnekler: orta çağ evi, sandalye, masa, varil, sandık, çam ağacı, çit, taş duvar; ardından aynı stil içinde set ve revizyon testleri.

Ölç: geçerli export oranı, teknik kontrol geçiş oranı, triangle bütçesi, üretim süresi, API maliyeti, düzeltme sayısı, görsel tutarlılık ve insan tercih puanı. Aynı promptlarla mevcut motor ve mümkünse Blender MCP baseline'ını karşılaştır. Sonuçları uydurma; çalıştırılamayan testleri açıkça işaretle.

Unit test: geometri operatörleri, şema, constraint ve generator. Integration test: prompt/IR -> asset -> render -> export -> import. Regression test: sabit seed, geçmiş hatalar, revizyonlarda değişmeyen parçalar. Geometrik toleransları kullan; farklı backend sürümlerinde birebir binary eşitliği şart koşma.

## 8. Sentetik veri fabrikası (ML eğitimi zorunlu değil)

Prosedürel motor olgunlaştığında kontrollü varyasyon üret. Her örneğe seed, IR, mesh, çok açılı render, açıklama, stil ve kalite metrikleri ekle. Hatalı örnekleri filtrele veya kalite modelinde negatif örnek olarak etiketle.

Önce 100–1000 örnekle veri kalitesini ölç; gerekirse 10.000–100.000 varyasyona çık. Sayı tek başına kalite değildir. Train/validation/test ayrımını generator ailesi ve tasarım varyasyonlarına göre yap; yakın kopyaların veri sızıntısı yaratmasını engelle. Sentetik veri motorun mevcut tasarım uzayını aşmayı kendiliğinden öğretmez.

## 9. ML stratejisi ve bütçe

İlk hedef: sıfır özel model eğitimi. Hazır LLM ve isteğe bağlı multimodal değerlendirme kullan. Tamamen AI'sız modda kullanıcı veya kural tabanlı sistem IR sağlayabilir; doğal dilin esnek yorumlanması daha sınırlı olur.

ML ancak ölçülen darboğaz için devreye girsin:
- Parametre seçimi / text-to-IR: küçük model veya LoRA.
- Kalite sıralama: insan tercihleri ve teknik metriklerle küçük ranker.
- Serbest organik geometri: hazır 3D üretim modeli, lisans ve kalite değerlendirmesi; gerekirse fine-tuning.

Kaba deney bütçeleri (garanti veya güncel sağlayıcı tarifesi değildir): algoritmik motor $0 eğitim; hazır LLM $0 özel eğitim + API; küçük parametre modeli $10–100; kalite modeli $20–300; hazır 3D model fine-tuning $100–3000+; kapsamlı sıfırdan text-to-3D on binlerce dolar veya daha fazla. Veri, başarısız denemeler, depolama ve inference ayrıca maliyet yaratır. Önce küçük pilotla GPU-saat ölç, sonra ölçekle. Başlangıçta $100–500 deney bütçesi üst sınır olarak düşünülebilir; harcama için kullanıcı onayı al.

## 10. Uygulama sırası ve kabul kriterleri

| Aşama | Çıktı / geçiş kriteri |
|---|---|
| 0 | Repo analizi, çalışan baseline, eksiklerin listesi |
| 1 | Sürümlü IR, şema, geçersiz girdi testleri |
| 2 | Geometri backend ve deterministik örnek üretim |
| 3 | Bina, mobilya, bitki ve çevre generator'ları; kompozisyon testi |
| 4 | Semantik ilişkiler ve constraint doğrulaması |
| 5 | Materyal, UV ve çok açılı render |
| 6 | AI orchestration, sınırlı düzeltme döngüsü, patch testi |
| 7 | LOD, collision, export ve gerçek oyun motoru import testi |
| 8 | Benchmark, stil tutarlı asset seti ve gerçek oyun projesinde test |
| 9 | Sentetik veri pilotu; ML gerekliliği için ölçüme dayalı karar |

Her aşamada önce mevcut kodda karşılığı var mı kontrol et. Gereksiz yeniden yazım yapma. Aşamalar bağımlılıklara göre uyarlanabilir; değişiklik gerekçesini açıkla.

## 11. Claude Code çalışma protokolü

- İlk yanıtında mevcut projenin gerçek durumunu, mimari farklarını, yeniden kullanılabilir parçaları ve önerdiğin ilk küçük değişikliği göster.
- Mevcut dosyaları incelemeden varsayımsal mimariyi gerçekmiş gibi anlatma.
- Her adımda değişen dosyalar, test komutları, gerçek sonuçlar, render/asset yolu ve kalan riskleri bildir.
- Büyük mimari değişiklik, ücretli API, yeni ağır bağımlılık veya ML eğitimi öncesi onay iste.
- Mock sonuçları gerçek üretim gibi sunma. Görsel kaliteyi yalnızca kodun derlenmesiyle kanıtlanmış sayma.
- Kararları ve ilerlemeyi repo içindeki bir geliştirme günlüğünde tut; mevcut dokümantasyon düzenini koru.

**İlk görev:** Mevcut projeyi incele, çalıştır, bir baseline asset üretmeyi dene ve bu belgeye göre kurtarma planı çıkar. Ardından en yüksek etkili, en küçük uygulanabilir adımı öner. Henüz yeni bir motoru sıfırdan yazmaya veya model eğitmeye başlama.
