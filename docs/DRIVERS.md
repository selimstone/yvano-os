# YVANO OS — Sürücü Durumu

> **Dal kapsamı (MVP 0.3.0):** Bu dal 0.1.0–0.2.0 temeli üzerine Inter font atlasını, RTC saat/tarihini, bildirim panelini, Türkçe Q klavye eşlemesini ve geçici RAMFS Dosya Yöneticisi işlemlerini ekler. 0.3.1 çizim iyileştirmeleri, 0.3.2 ağ/depolama/güncelleme altyapısı ve 0.3.4 masaüstü tasarımı bu dalda yoktur.

Bu belge, mevcut kod ile henüz bulunmayan donanım sürücülerini birbirinden ayırır.

| Bileşen | Durum | Açıklama |
|---|---|---|
| UEFI | Kullanılıyor | UEFI çıkarılabilir medya açılış zinciri. |
| GOP | Kısmi kullanım | Framebuffer adresi/modu boot sırasında alınır; kernel CPU ile piksel yazar. |
| Inter yazı | Mevcut | `fontdue` atlası Boot Services öncesinde rasterize edilir; GPU sürücüsü değildir. |
| COM1 UART | Temel tanılama | Kernel seri porta doğrulama mesajları gönderir. |
| CMOS RTC | Mevcut | Tarih/saat register'ları polling ile okunur. |
| PS/2 klavye/fare | Emülatör yolu | i8042 polling; Türkçe Q karakter eşlemesi. |
| PCI | Yok | PCI aygıt keşif kodu henüz yok. |
| APIC / IRQ / timer | Yok | Gerçek IRQ ve scheduler yok; maskable IRQ'lar kapalıdır. |
| xHCI | Yok | USB kontrolcüsü sürücüsü henüz yok. |
| USB HID klavye/fare | Yok | USB HID raporlarını kernel okuyamaz. |
| I2C HID | Yok | Dahili laptop klavyesi/touchpad doğrulanmamıştır. |
| NVMe / SATA | Yok | Dahili depolama sürücüsü yok. |
| USB Mass Storage | Yok | USB block-device sürücüsü yok. |
| FAT32 | Yok | RAMFS dışında kalıcı filesystem yok. |
| Wi-Fi / ses / pil | Yok | Sistem tepsisindeki ikonlar görseldir; gerçek telemetri yoktur. |
| NVIDIA GPU | Yok | RTX 5050 için özel sürücü veya hızlandırma yoktur. |

## GOP sınırı

GOP, UEFI firmware'in sağladığı grafik protokolüdür; native GPU sürücüsü değildir. Kernel framebuffer adresini ve modunu firmware hizmetleri açıkken alır. ExitBootServices sonrasında protokolü kullanmaz; yalnızca önceden alınmış framebuffer belleğine yazar.

## Sonraki sürücü sırası

1. Page table/sanal bellek ve exception güvenliği.
2. PCI yapılandırma alanı keşfi.
3. APIC/IRQ ve zamanlayıcı.
4. xHCI controller, USB enumeration ve transfer altyapısı.
5. HID report descriptor ayrıştırma ve USB klavye/fare.
6. USB Mass Storage BOT/SCSI, block device ve partition discovery.
7. FAT32 read/write ve QEMU reboot persistence.
