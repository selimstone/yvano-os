# YVANO OS — GOP Grafik Katmanı

> **Dal kapsamı (MVP 0.2.0):** Bu dal, 0.1.0 UEFI tabanı üzerine GOP framebuffer masaüstü prototipini, PS/2 polling girişini, Başlat menüsünü ve pencere yöneticisini ekler. Inter/RTC/RAMFS File Manager, 0.3.x güncelleme altyapısı, USB HID ve kalıcı depolama bu dalda yoktur.

## Bu geliştirme dalındaki kapsam

Bu aşama, UEFI Graphics Output Protocol (GOP) üzerinden sağlanan framebuffer adresini ve mod bilgisini UEFI Boot Services kapanmadan önce yakalar. Kernel, ExitBootServices sonrasında UEFI protokollerini çağırmadan framebuffer belleğine doğrudan yazıp basit bir grafik doğrulama ekranı çizer.

Grafik modülü:
- Ekran genişliği, yüksekliği ve scanline stride değerlerini kullanır.
- RGB ve BGR 32-bit piksel düzenlerini destekler.
- Piksel ve dikdörtgen çizer.
- Dahili 5x7 bitmap glifleriyle temel ASCII metin basar.
- Her yazmayı framebuffer sınırları içinde ve volatile olarak yapar.

## Önemli sınırlar

Bu belge yalnızca GOP framebuffer çizim katmanını açıklar. MVP 0.2.0 bu katmanın üzerinde ayrı bir etkileşimli masaüstü kabuğu çalıştırır: PS/2 polling fare/klavye girişi, imleç, görev çubuğu, Başlat menüsü ve temel pencere yöneticisi mevcuttur. Bu nedenle “grafik katmanı tek başına masaüstü değildir” ifadesi, bu dalda etkileşimli masaüstünün bulunmadığı anlamına gelmez.

Sınırlar:
- Donanım hızlandırması veya özel GPU sürücüsü yoktur; CPU GOP framebuffer üzerine çizer.
- Girdi IRQ/USB HID üzerinden değil, i8042 PS/2 polling ile okunur.
- Kalıcı FAT32 dosya sistemi, USB depolama, sanal bellek ve heap allocator henüz yoktur.
- Bitmask ve BltOnly GOP piksel biçimleri desteklenmediğinden bu modlarda grafik çizimi devre dışı kalır.
- GOP protokol nesnesi ve Boot Services, ExitBootServices sonrasında kullanılmaz; önceden yakalanan framebuffer bilgisi kullanılır.

## Test

Windows PowerShell, depo kök dizininde:

```powershell
.\scripts\build.ps1
.\scripts\run-qemu.ps1
```

QEMU penceresinde antrasit zeminli, YVANO başlıklı grafik doğrulama ekranı beklenir. Seri çıktıda `GOP framebuffer desktop preview drawn.` satırı görülmelidir.

Bu çıktı tek başına fiziksel GPU uyumluluğunu veya etkileşimli masaüstünü kanıtlamaz. Fiziksel Acer Nitro testi ayrıca yapılmalıdır.
