# YVANO OS — Sürücü Durumu

Bu belge, mevcut kod ile henüz bulunmayan donanım sürücülerini birbirinden ayırır.

| Bileşen | Durum | Açıklama |
|---|---|---|
| UEFI | Kullanılıyor | UEFI çıkarılabilir medya açılış zinciri. |
| GOP | Kısmi kullanım | Framebuffer adresi/modu boot sırasında alınır; kernel CPU ile piksel yazar. |
| Inter yazı | Mevcut | `fontdue` atlası Boot Services öncesinde rasterize edilir; GPU sürücüsü değildir. |
| COM1 UART | Temel tanılama | Kernel seri porta doğrulama mesajları gönderir. |
| CMOS RTC | Mevcut | Tarih/saat register'ları polling ile okunur. |
| PS/2 klavye/fare | Emülatör yolu | i8042 polling; Türkçe Q karakter eşlemesi. |
| PCI | Keşif + e1000/ATA bağlama | Kernel başlangıcında x86 Configuration Mechanism #1 ile aygıtlar taranır. QEMU 82540EM e1000 için I/O BAR + DMA descriptor polling; legacy primary IDE için LBA28 ATA PIO okuma/yazma sürücüsü vardır. |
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


## Güncelleme desteğiyle ilişkili sürücü sınırı

MVP 0.3.2'deki Windows USB aracı kernel sürücüsü değildir. Kernel tarafında e1000 ve primary IDE PIO sürücüleri eklendi; PCI aygıt sınıflandırması, DHCPv4, ARP ve DNS A kaydı çözümleme katmanları da var. Gerçek QEMU testleri bu katmanları doğrulamak zorunda. xHCI/USB Mass Storage, AHCI/NVMe, Wi-Fi ve diğer fiziksel NIC modelleri henüz yoktur. FAT32 şu an block-device üzerinden salt okunur 8.3 root-file erişimi sağlar; genel yazma ve dizin güncellemesi tamamlanmamıştır. Kernel'de ağ/Wi-Fi sürücüsü ve TLS/HTTP istemcisi de bulunmaz.

Bu nedenle mevcut aygıt sürücüleri, YVANO masaüstünün kendi içinden GitHub'a bağlanıp güncelleme paketi indirmesi için yeterli değildir. Host-side updater desteği, kernel'in USB veya ağ aygıtlarını kullandığı anlamına gelmez.
