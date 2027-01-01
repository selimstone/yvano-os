# YVANO OS — GOP Grafik Katmanı

## MVP 0.3.0 kapsamı

Kernel, UEFI Graphics Output Protocol (GOP) üzerinden framebuffer adresini, çözünürlüğü ve scanline stride değerini Boot Services kapanmadan önce alır. `ExitBootServices` sonrasında grafik kodu UEFI protokollerini çağırmadan doğrudan framebuffer'a yazar.

Grafik modülü:
- RGB ve BGR 32-bit piksel düzenlerini destekler.
- Sınırları kontrol edilen piksel, dikdörtgen ve yuvarlatılmış dikdörtgen çizimi yapar.
- Inter Variable TTF dosyasını `fontdue` ile UEFI Boot Services açıkken parse eder ve glifleri önceden rasterize eder.
- ASCII ve Türkçe karakterler için iki boyutta sabit glif önbelleği tutar.
- Coverage alpha blending ile kenar yumuşatma uygular.
- Eksik gliflerde eski 5×7 bitmap fallback kullanabilir.

## Sınırlar

- Ekran çıktısı GOP framebuffer'a CPU yazımıdır; GPU hızlandırması veya compositor yoktur.
- Değişken pencere gölgeleri/animasyonları ve ölçekleme katmanı yoktur.
- Inter atlası tüm Unicode aralığını kapsamaz; yalnızca ekranda kullanılan ASCII ve Türkçe harfler rasterize edilir.
- GOP'un desteklemediği Bitmask ve BltOnly modlarında çizim devre dışı kalır.
- Fiziksel GPU uyumluluğu QEMU testinden çıkarılamaz.

## Test

Windows PowerShell:

```powershell
.\scripts\build.ps1
.\scripts\run-qemu.ps1
```

CI ayrıca QEMU + OVMF açılışında `Inter font atlas: READY` ve `RTC time source: READY` seri işaretlerini doğrular; etkileşim senaryosu ekran görüntülerini artefact olarak saklar.
