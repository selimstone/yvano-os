# YVANO OS — GOP Grafik Katmanı

> **Kapsam:** Güncel main, MVP 0.3.4 masaüstünü 0.1.0–0.3.2 çekirdek ve platform temeli üzerinde taşır. Bu belge, ilgili teknik alanın uygulama durumunu ve sınırlarını açıklar.

## MVP 0.3.4 kapsamı

Kernel, UEFI Graphics Output Protocol (GOP) üzerinden framebuffer adresini, çözünürlüğü ve scanline stride değerini Boot Services kapanmadan önce alır. `ExitBootServices` sonrasında grafik kodu UEFI protokollerini çağırmadan doğrudan framebuffer'a yazar.

Grafik modülü:
- RGB ve BGR 32-bit piksel düzenlerini destekler.
- Sınırları kontrol edilen piksel, dikdörtgen, 4×4 örneklemeli kenar yumuşatılmış yuvarlak köşe ve vektör çokgen çizimi yapar.
- Inter Variable ve DejaVu Sans Mono TTF dosyalarını `fontdue` ile UEFI Boot Services açıkken parse eder ve glifleri önceden rasterize eder.
- ASCII ve Türkçe karakterler için sabit glif önbellekleri tutar; Terminal'in mono atlası 16 piksel font ölçüsündedir.
- `W11 Cursor Light Free by Jepri Creations` tema paketindeki ok, el, I-beam ve boyutlandırma `.cur` varlıklarını Boot Services açıkken çözer; 32×32 BGRA pikselleri, alfa ve her varlığın hotspot'u sabit belleğe alınır. İmleç hareketi sonrası mevcut dirty-region yolu yalnızca eski/yeni imleç bölgelerini yeniden çizer.
- Coverage alpha blending metin, vektör şekil ve yuvarlatılmış kontrol kenarlarını yumuşatır. İmleç piksellerinin alfa kanalı özgün CUR kaynağından korunur.
- DejaVu Sans Mono `kernel/assets/fonts/DEJAVU-LICENSE.txt` içindeki Bitstream Vera lisansı ve atıf koşullarıyla dağıtılır.
- Orijinal imleç dosyaları, kaynak bağlantıları ve izin/atıf koşulları `kernel/assets/cursors/w11-light/ATTRIBUTION.txt` içindedir. `.ani` animasyonları mevcut zamanlayıcılı imleç durumuna bağlanmadığı için dağıtılmaz/çalıştırılmaz.
- Desteklenmeyen gliflerde eski 5×7 bitmap fallback kullanılabilir.

## İmleç ve dock yeniden çizim davranışı

İmleç hareketinde eski imleç alanı temizlenirken masaüstü sahnesi ve yeni imleç alanı aynı framebuffer güncelleme döngüsünde birleştirilir. Bu sayede imleç, hareket eden pointer'ın arkasında bırakılmış piksellerden veya sonraki tam ekran çiziminden etkilenmemelidir.

Dock ve menü hover invalidation'ı hedef kimliğine bağlıdır: pointer aynı kontrol alanında kaldığı sürece tekrar tekrar bütün dock şeridi çizilmez; yalnızca eski ve yeni hover hedeflerinin hasarlı dikdörtgenleri işlenir. QEMU testleri, fare hareketi sırasında cursor görünürlüğünü ve dock hover/çıkış durumlarını 1280×720 ile 1024×768 framebuffer görüntülerinde sınar.

## Sınırlar

- Ekran çıktısı GOP framebuffer'a CPU yazımıdır; GPU hızlandırması veya compositor yoktur.
- GPU compositor, animasyon scheduler'ı veya genel-purpose UI ölçekleme katmanı yoktur. Dock ve menü ölçüleri ekran boyutundan hesaplanır.
- Font atlasları tüm Unicode aralığını kapsamaz; yalnızca ASCII ve Türkçe harfler rasterize edilir.
- GOP'un desteklemediği Bitmask ve BltOnly modlarında çizim devre dışı kalır.
- Fiziksel GPU uyumluluğu QEMU testinden çıkarılamaz.

## Test

Windows PowerShell:

```powershell
.\scripts\build.ps1
.\scripts\run-qemu.ps1
```

CI ayrıca QEMU + OVMF açılışında Inter ve DejaVu Sans Mono atlasları ile RTC'nin hazır olduğunu seri işaretlerinden doğrular; etkileşim senaryosu ekran görüntülerini artifact olarak saklar.
