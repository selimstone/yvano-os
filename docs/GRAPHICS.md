# YVANO OS — GOP Grafik Katmanı

> **Kapsam:** `mvp/0.3.5` dalı, main'deki MVP 0.3.4 GOP grafik altyapısını korur ve pointer/hover yenileme yolunu özgün YVANO çizimleriyle günceller.

## MVP 0.3.5 grafik ve imleç kapsamı

Kernel, UEFI Graphics Output Protocol (GOP) üzerinden framebuffer adresini, çözünürlüğü ve scanline stride değerini Boot Services kapanmadan önce alır. `ExitBootServices` sonrasında grafik kodu UEFI protokollerini çağırmadan doğrudan framebuffer'a yazar.

Grafik modülü:
- RGB ve BGR 32-bit piksel düzenlerini destekler.
- Sınırları kontrol edilen piksel, dikdörtgen, 4×4 örneklemeli kenar yumuşatılmış yuvarlak köşe ve vektör çokgen çizimi yapar.
- Inter Variable ve DejaVu Sans Mono TTF dosyalarını `fontdue` ile UEFI Boot Services açıkken parse eder ve glifleri önceden rasterize eder.
- ASCII ve Türkçe karakterler için sabit glif önbellekleri tutar; Terminal'in mono atlası 16 piksel font ölçüsündedir.
- Ok, el, I-beam ve boyutlandırma imleçleri `kernel/src/cursor.rs` içinde özgün YVANO şekilleri olarak tanımlanır. Çizim 24×28 piksel sınırını aşmayan sabit bir save-under tamponu kullanır; imleç opak OUTLINE/FILL/ACCENT paletiyle çizilir ve alfa karıştırma yapmaz.
- Coverage alpha blending metin, vektör şekil ve yuvarlatılmış kontrol kenarlarını yumuşatır. İmleç piksellerinin alfa kanalı özgün CUR kaynağından korunur.
- DejaVu Sans Mono `kernel/assets/fonts/DEJAVU-LICENSE.txt` içindeki Bitstream Vera lisansı ve atıf koşullarıyla dağıtılır.
- İmleç çizimleri harici ikili varlığa bağlı değildir; imleç şekilleri ve renk imzası kaynak kodun parçasıdır. Bu nedenle imleçler için üçüncü taraf atıf/izin dosyası gerekmez.
- Desteklenmeyen gliflerde eski 5×7 bitmap fallback kullanılabilir.

## İmleç ve dock yeniden çizim davranışı

Normal pointer-only harekette eski imleç altındaki pikseller save-under tamponundan ham framebuffer değerleriyle geri yüklenir. Yeni konumun arka planı tamponlanır ve imleç opak piksellerle yeniden çizilir. Bu fast path masaüstü sahnesini, wallpaper'ı, pencereleri veya menüyü tekrar çizmez. UI durumu da değiştiğinde önce eski imleç alanı geri yüklenir, yalnızca hasarlı UI dikdörtgenleri yeniden birleştirilir ve yeni arka plan tekrar tamponlanır.

Dock ve menü hover invalidation'ı hedef kimliğine bağlıdır. Start menüsünde yalnızca eski ve yeni uygulama kartı veya güç düğmesi dikdörtgenleri yeniden birleştirilir; hedef aynı kaldığı sürece save-under fast path kullanılır. QEMU testleri her ara karede özgün cyan/beyaz imleç piksel imzasını ve menü açıkken pointer-only fast path tanı işaretini 1280×720 ile 1024×768 çözünürlüklerde sınar.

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
