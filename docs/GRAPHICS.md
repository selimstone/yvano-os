# YVANO OS — GOP Grafik Katmanı

> **Dal kapsamı (MVP 0.3.1):** Bu dal 0.1.0–0.3.0 masaüstü temelinin üzerine dirty-region/backbuffer çizim iyileştirmelerini ve UEFI güç menüsü işlemlerini ekler. 0.3.2 ağ, ATA/FAT32 ve host-side updater altyapısı ile 0.3.4 yeni koyu masaüstü tasarımı bu dalda yoktur.

## MVP 0.3.1 kapsamı

Kernel, UEFI Graphics Output Protocol (GOP) üzerinden framebuffer adresini, çözünürlüğü ve scanline stride değerini Boot Services kapanmadan önce alır. `ExitBootServices` sonrasında grafik kodu UEFI protokollerini çağırmadan doğrudan framebuffer'a yazar.

Grafik modülü:
- RGB ve BGR 32-bit piksel düzenlerini destekler.
- Sınırları kontrol edilen piksel ve dikdörtgen çiziminin yanında, köşelerinde 4×4 alt piksel örneklemesi kullanan yuvarlatılmış yüzeyler çizer.
- Vektör çizgilerini ve daireleri 4×4 coverage sampling ve alpha blending ile rasterize eder; görev çubuğu işaretleri, fare işaretçisi ve simge detayları bu yolu kullanır.
- Inter Variable TTF dosyasını `fontdue` ile UEFI Boot Services açıkken parse eder ve glifleri önceden rasterize eder.
- ASCII ve Türkçe karakterler için iki boyutta sabit, gri tonlamalı glif önbelleği tutar.
- Eksik karakterler için pikselli bitmap yazı tipine düşmez; metin yerleşiminde boşluk korunur.

## MVP 0.3.1 yeniden çizim davranışı

Kernel, 1920×1200'e kadar ekran modlarında sahneyi ayrılmış bir RAM backbuffer üzerinde birleştirir ve yalnızca biriken dirty-region alanlarını GOP framebuffer'a aktarır. Backbuffer sınırını aşan modlarda güvenli biçimde doğrudan GOP çizimine geri düşer. Bu, sahne çizimi sırasında görünür framebuffer'ın adım adım değiştirilmesini azaltır; donanımsal page flipping veya vsync değildir.


- Görev çubuğu işaretçi hareketlerinde eski/yeni etkileşim kontrolünün alanı ile sınırlı dirty-region çizimi kullanır.
- Başlat düğmesinin YVANO monogramı, Ara alanının büyüteci, uygulama simgeleri ve fare işaretçisi alt piksel örneklemeli vektör çizgileri/daireleriyle oluşturulur.
- Başlat menüsü, pencere çerçeveleri, bildirim/bağlam panelleri ve dosya araçları yumuşatılmış köşe yüzeyleri kullanır.
- Görev çubuğundaki Ara alanı görsel yer tutucudur ve henüz işlem yapmaz; eski altıncı uygulama ızgarası kaldırılmıştır.
- Terminal girişinde karakter değişikliği yalnızca komut giriş satırını; komut yürütme çıktı/giriş yüzeyini yeniler.
- Dosya yeniden adlandırma moduna giriş/çıkış araç çubuğunu; yazım sırasındaki karakter değişikliği yalnızca ad alanını yeniler.
- En üstteki opak pencere taşınırken eski/yeni pencere sınırları ile eski/yeni imleç alanı birleştirilerek tek clipped scene pass yapılır.

Bu iyileştirmeler CPU ile doğrudan GOP framebuffer çizimini optimize eder. Ekran taramasıyla senkronize donanımsal sunum veya gerçek double buffering sağlamaz; bu nedenle fiziksel ekran flicker/tearing sorununun tüm cihazlarda giderildiği iddia edilmez.

## Sınırlar

- Ekran çıktısı GOP framebuffer'a CPU yazımıdır; GPU hızlandırması veya compositor yoktur.
- RAM backbuffer ve dirty-region sunumu vardır; donanımsal compositor/page flipping, vsync ve GPU hızlandırması yoktur.
- Inter atlası tüm Unicode aralığını kapsamaz; yalnızca ekranda kullanılan ASCII ve Türkçe harfler rasterize edilir.
- GOP'un desteklemediği Bitmask ve BltOnly modlarında çizim devre dışı kalır.
- Fiziksel GPU uyumluluğu QEMU testinden çıkarılamaz.

## Test

Windows PowerShell:

```powershell
.\scripts\build.ps1
.\scripts\run-qemu.ps1
```

CI ayrıca QEMU + OVMF açılışında `Inter font atlas: READY` seri işaretini, Ara alanının ve kaldırılan altıncı başlatıcı konumunun etkisiz olduğunu, yalnızca Başlat düğmesinin menüyü açtığını doğrular; etkileşim senaryosu ekran görüntülerini artefact olarak saklar.
