# YVANO OS — Sürücü Durumu

> **Dal kapsamı (MVP 0.2.0):** Bu dal, 0.1.0 UEFI tabanı üzerine GOP framebuffer masaüstü prototipini, PS/2 polling girişini, Başlat menüsünü ve pencere yöneticisini ekler. Inter/RTC/RAMFS File Manager, 0.3.x güncelleme altyapısı, USB HID ve kalıcı depolama bu dalda yoktur.

Bu belge, mevcut kodun gerçekten yaptığı işleri ve henüz bulunmayan sürücüleri ayırır.

## Mevcut durum

| Bileşen | Durum | Açıklama |
|---|---|---|
| UEFI firmware | Kullanılıyor | Firmware, çıkarılabilir medya UEFI yolundan bootloader'ı başlatır. |
| GOP | Kısmi kullanım | 0.2.0 geliştirme dalı GOP modunu ve framebuffer adresini okur. |
| Framebuffer çizimi | İlk temel mevcut | ExitBootServices sonrasında doğrudan framebuffer yazımı yapılır. |
| COM1 UART | Temel tanılama | Kernel seri porta yazı gönderir. |
| PCI | Yok | PCI aygıt keşif kodu henüz yok. |
| APIC / kesmeler | Yok | Native interrupt altyapısı henüz yok. |
| xHCI | Yok | USB kontrolcüsü sürücüsü henüz yok. |
| USB HID klavye | Yok | USB klavye raporlarını kernel okuyamaz. |
| USB HID fare | Yok | USB fare raporlarını kernel okuyamaz. |
| I2C HID | Yok | Dahili laptop klavyesi ve touchpad desteklenmez. |
| NVMe | Yok | Dahili NVMe depolama sürücüsü yok. |
| USB Mass Storage | Yok | USB bellek block-device sürücüsü yok. |
| NVIDIA GPU | Yok | RTX 5050 için özel sürücü veya hızlandırma yok. |

## GOP sınırı

GOP, UEFI firmware'in sağladığı grafik protokolüdür; native GPU sürücüsü değildir. Kernel framebuffer adresini ve modunu firmware hizmetleri açıkken alır. ExitBootServices sonrasında protokolü kullanmaz; yalnızca daha önce alınan framebuffer belleğine yazar.

Bu yöntem firmware'in bıraktığı görüntü moduna ve bellek eşlemesine bağlıdır. Kernel henüz PCI BAR yapılandırması, GPU güç yönetimi veya kendi grafik sürücüsünü yapmaz.

## Sonraki sürücü sırası

1. PCI yapılandırma alanı keşfi.
2. xHCI controller reset, capability ve operational register yönetimi.
3. USB device enumeration ve control/bulk/interrupt transfer altyapısı.
4. HID report descriptor ayrıştırma.
5. USB klavye ve fare olay kuyruğu.
6. USB Mass Storage BOT ve SCSI block komutları.

Her sürücü QEMU'da ve fiziksel donanımda ayrı test edilmeden destekleniyor olarak işaretlenmeyecek.
