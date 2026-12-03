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
