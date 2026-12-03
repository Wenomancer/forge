# Günlük

- 2026-12-02 — Fikir: AI ile terminalden 3D/2D modelleme, render, animasyon. Blender yerine kendi motorumuz, Rust + wgpu.
- 2026-12-02 — Rust 1.100.1 kuruldu (rustup minimal). İlk uçtan uca çalışma: thing 0.5 sn, sandık 6.176 üçgen (render 38 ms), aslan 129.760 üçgen.
- 2026-12-03 — Renk hatası düzeltildi (en yakın `add` parçası kazanır). QEM azaltma + weld + malzeme sınırı bölme eklendi.
  Aslan: yeniden yontuldu, 12.886 üçgen, delik yok, build ~0.8 sn, render ~40 ms. Sandık yere oturdu.
  `forge render`, `turntable` (48 kare 0.6 sn), clay+wire modları denendi. 8 test geçiyor. git init + ilk commit.
