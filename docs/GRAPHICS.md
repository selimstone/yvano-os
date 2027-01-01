# YVANO OS — GOP Grafik Katmanı

## Bu geliştirme dalındaki kapsam

Bu aşama, UEFI Graphics Output Protocol (GOP) üzerinden sağlanan framebuffer adresini ve mod bilgisini UEFI Boot Services kapanmadan önce yakalar. Kernel, ExitBootServices sonrasında UEFI protokollerini çağırmadan framebuffer belleğine doğrudan yazıp basit bir grafik doğrulama ekranı çizer.

Grafik modülü:
- Ekran genişliği, yüksekliği ve scanline stride değerlerini kullanır.
- RGB ve BGR 32-bit piksel düzenlerini destekler.
- Piksel ve dikdörtgen çizer.
- Dahili 5x7 bitmap glifleriyle temel ASCII metin basar.
- Her yazmayı framebuffer sınırları içinde ve volatile olarak yapar.

## Önemli sınırlar

Bu, etkileşimli masaüstü değildir. Bu aşamada:
- Fare imleci ve fare olayları yoktur.
- Klavye olayları yoktur.
- Pencere yöneticisi veya uygulama başlatıcısı yoktur.
- Grafik hızlandırması yoktur.
- UEFI GOP'un sağladığı framebuffer, firmware'in bıraktığı mod ve bellek eşlemesi korunabildiği sürece kullanılır. Kernel henüz kendi PCI/GPU sürücüsünü yüklemez.
- Bitmask ve BltOnly piksel biçimleri desteklenmediğinden bu modlarda grafik çizimi devre dışı kalır.

UEFI GOP protokol nesnesi ve Boot Services, ExitBootServices sonrasında kullanılmaz. Yalnızca daha önce alınan framebuffer adresi ve mod bilgisi kullanılır.

## Test

Windows PowerShell, depo kök dizininde:

```powershell
.\scripts\build.ps1
.\scripts\run-qemu.ps1
```

QEMU penceresinde antrasit zeminli, YVANO başlıklı grafik doğrulama ekranı beklenir. Seri çıktıda `GOP framebuffer desktop preview drawn.` satırı görülmelidir.

Bu çıktı tek başına fiziksel GPU uyumluluğunu veya etkileşimli masaüstünü kanıtlamaz. Fiziksel Acer Nitro testi ayrıca yapılmalıdır.
