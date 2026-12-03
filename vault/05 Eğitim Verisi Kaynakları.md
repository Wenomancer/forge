# Eğitim verisi kaynakları (ücretsiz)

- 2026-12-03 tarihli araştırma. Bağımsız bir araştırmacı yaptı; lisanslar kaynakların kendi sayfalarından, sayılar canlı API'lerden alındı.
- Hiçbir veri indirilmedi.
- forge ücretli ürün olacağı için ölçü **ticari kullanım**.

**Kısaltmalar:**
- **OK:** serbest.
- **ATTR:** atıfla serbest.
- **SA:** aynı lisansla paylaşma şartı var.
- **NO:** üründe kullanılamaz.

## Kısa sonuç
- Her adım için temiz veri var, **dört ayaklı hareket yakalama hariç**. Yürüyüş prosedürel kalır ve kemik ölçüsü tablolarıyla beslenir.
- Gerçek kedigil fotoğrafı + maske var: Open Images V7'de Lion, Tiger, Leopard, Cheetah, Jaguar ve Lynx maskeli.
- Tür ölçüleri tabloları ("bilgi motorun içinde") ücretsiz ve küçük.

## İlk 10 (öncelik sırasıyla)
1. **Open Images V7 maskeleri.** Kedigiller, kedi, köpek, at, insan, kıyafet, kılıç, çiçek.
   - Lisans: etiketler CC BY 4.0, resimler CC BY 2.0 olarak listeli (garanti yok).
   - Kullanım: uydurma döngüsü için gerçek fotoğraf + maske.
   - Boyut: ≤2 GB (tahmin).
2. **Ölçü tabloları** (<100 MB):
   - PanTHERIA, Amniote, EltonTraits, COMBINE: "telif kısıtı yok", atıf verilir.
   - AnimalTraits: CC0.
   - Memeli bacak kemikleri: Serio 2024, Dryad CC0; 423 tür, bunların 178'i Carnivora; humerus, radius, femur, tibia, kafatası.
   - Kedigil ön bacakları: Meachen-Samuels 2011, CC0.
   - AVONET: kuş morfolojisi, CC BY.
   - Omuz yüksekliği tablosu yok; kemik boylarından hesaplanır.
3. **Poly Haven:** 1.000 HDRI + 874 doku, CC0. Sentetik render'a gerçek ışık ve arka plan verir, render ile fotoğraf arasındaki farkı kapatır. Erişim API ile; site taramayı yasaklıyor.
4. **iNaturalist açık veri.** Fotoğraf başına lisans var. Araştırma düzeyinde aslan: 255 CC0 + 1.541 CC-BY (NC olanlar hariç).
5. **ambientCG:** 2.047 malzeme, CC0.
6. **Anny** (naver, Apache-2.0) + **MakeHuman CC0 varlıkları:** insan ailesi. SMPL'in ticari güvenli yerine geçen. Anny'nin `smplx` topolojisi NC, kullanma.
7. **İnsan hareketi:** CMU mocap (her kullanıma serbest, ham hâliyle satılamaz) + 100STYLE (CC BY 4.0, 1,47 GB).
8. **Referans şekiller:** Quaternius (her kit CC0 mu, ayrıca bak), Kenney (CC0), Poly Haven ağaç/bitki.
9. **Wikimedia Commons:** API'de `haslicense:unrestricted|attribution` filtresi çalışıyor; nadir türler için.
10. **Infinigen kaynak kodu** (BSD-3): yaratık ve ağaç parametre aralıklarını okumak için. Kurulum gerekmiyor.

## Kullanılamaz (NO)
- **ML eğitimini yasaklayanlar:** Poly Pizza (şartları ML eğitimini yasaklıyor), Mixamo (ek şartlar ML'yi yasaklıyor), AMASS, SMPL/SMPL-X/SMAL (ticari amaçlı eğitim yasak).
- **Ticari olmayan (NC) ya da yalnız araştırma:** Bandai Namco hareket verisi (CC BY-NC), MANN köpek mocap'i (CC BY-NC), PFERD at verisi, CUB-200, NABirds, iNat2021 yarışma seti, ShapeNet.
- **Lisansı belirsiz:** APT-36K, Animal Kingdom, AnimalPose, Animal3D.

## Kırmızı bayraklar
- **GBIF:** kaydın lisansı fotoğrafın lisansı değil. CC BY kayıtlarda NC fotoğraflar çıktı; her fotoğrafın kendi lisansına bakılmalı.
- **COCO, LVIS, AP-10K, StanfordExtra, Open Images:** etiketler serbest, resimler karışık. Her resmin lisansı, sahibi ve URL'si saklanmalı; CC0/CC-BY dışındakiler atılmalı.
- **Objaverse:** Sketchfab'den toplanmış. "NoAI" etiketi tartışmalı. Nesne başına lisans var, riskli.
- **Aynalar lisansı değiştirebiliyor:** NABirds'ün Roboflow kopyası CC BY, CMU'nun bir FBX kopyası NC diyor. Asıl kaynağın şartı geçerli.
- **Kod lisansı ≠ çıktı lisansı:** Infinigen kodu BSD ama çıktılarının lisansı yazmıyor.

## Bizde zaten kullanılanlar
- **Modeller:** DINOv2-small (Apache-2.0), SAM 2.1 tiny (Apache-2.0), torchvision DeepLabV3 (BSD).
- **Referans fotoğraflar** (Wikimedia):
  - c0 = "Male lion walking", CC0.
  - c2 = Serengeti erkek aslan, CC BY-SA 2.0. Yalnız test için; ürüne girmez.
