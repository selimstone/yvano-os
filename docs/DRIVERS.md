# YVANO OS — Sürücü Durumu

> **Kapsam:** mvp/0.3.6 dalı, MVP 0.3.5 masaüstünü 0.1.0–0.3.2 çekirdek ve platform temeli üzerinde taşır. Bu belge, ilgili teknik alanın uygulama durumunu ve sınırlarını açıklar.

Bu belge, gerçek kernel uygulamasını, QEMU emülasyon kapsamını ve henüz bulunmayan fiziksel donanım sürücülerini ayırır.

| Bileşen | Durum | Açıklama |
|---|---|---|
| UEFI boot | Kullanılıyor | UEFI bootloader kernel EFI imajını başlatır; Secure Boot shim zinciri CI'de test edilir. |
| GOP | Kısmi kullanım | Firmware framebuffer modu/alınan adresi kullanılır; kernel CPU ile piksel yazar. Native GPU sürücüsü değildir. |
| COM1 UART | Temel tanılama | Kernel seri porta doğrulama mesajları gönderir. |
| CMOS RTC | Mevcut | Tarih/saat register'ları polling ile okunur. |
| PS/2 klavye/fare | Emülatör yolu | i8042 polling; Türkçe Q scancode eşlemesi. QEMU QMP input testleri geçer. |
| PCI | Mevcut keşif | x86 Configuration Mechanism #1 ile PCI fonksiyonlarını tarar ve class-code inventory oluşturur. |
| e1000 | QEMU'da çalışıyor | Intel 82540EM; PCI BAR0 MMIO, descriptor DMA ring, interrupt-free RX/TX polling. QEMU user-network ile DHCP/ARP/DNS akışı test edilir. |
| ATA PIO | Sınırlı sürücü | Legacy primary IDE channel, LBA28, 512-byte block read/write; QEMU ayrı diskinde sector-0 okuma test edilir. |
| GPT/MBR | Parser | GPT CRC/bounds ve MBR primary partition algoritmaları vardır; genel partition manager/boot disk entegrasyonu değildir. |
| FAT32 | Sınırlı read/write | 512-byte sector, FAT cluster chain, root-directory 8.3 file read/create. FAT kopyaları güncellenir; subdirectory, LFN, journaling ve power-loss atomicity yoktur. |
| TCP | Temel state machine | SYN handshake, in-order payload, ACK/FIN/RST host testlidir; retransmission, congestion control, reassembly ve live HTTP transport tamamlanmamıştır. |
| DHCP/ARP/DNS | QEMU'da çalışıyor | DHCPv4 lease, ARP komşu MAC çözümü ve DNS A kaydı api.github.com için QEMU user-network üzerinde doğrulanır. |
| xHCI / USB HID | Yok | USB controller enumeration/transfer ve HID report parser yok. |
| USB Mass Storage | Yok | BOT/SCSI üzerinden USB block-device sürücüsü yok. |
| AHCI / NVMe | Yok | Modern SATA/AHCI ve NVMe sürücüsü yok. |
| Wi-Fi | Yok | QEMU e1000 Ethernet sürücüsü Wi-Fi değildir; kablosuz chipset, tarama, kimlik doğrulama veya association kodu yoktur. |
| Pil / şarj | Yok | ACPI/EC battery telemetry sürücüsü yoktur; yüzde/şarj göstergesi üretilmez. |
| CPU bilgisi | Kısmi | x86-64 hedefi bilinir; CPUID marka/model ve saat telemetrisi masaüstünde sunulmaz. |
| CPU kullanım yüzdesi | Yok | Timer/scheduler ve idle accounting bulunmadığından gerçek kullanım oranı ölçülemez. |
| RAM | Kısmi | UEFI memory map fiziksel frame havuzunu sayar; genel heap/process bellek istatistiği veya canlı kullanım paneli yoktur. |
| Ses / NVIDIA GPU | Yok | Ses sürücüsü veya GPU hızlandırması yoktur. |

## Depolama kapsamı

ATA PIO sürücüsü yalnızca legacy-compatible primary IDE channel LBA28 aygıtını destekler. Bu, Acer Nitro içindeki NVMe/SATA kontrolcüsünü veya USB depolamayı desteklediği anlamına gelmez.

FAT32 kodu genel bir masaüstü dosya sistemi değildir: 512-byte logical sector, root directory ve kısa 8.3 dosya adları ile sınırlıdır. Yeni dosya yaratırken cluster ayırır, iki FAT kopyasını günceller ve root directory entry'yi son aşamada yazar. Journal, güç kesintisine karşı atomik transaction, LFN/subdirectory, rename/delete veya reboot sonrası kalıcılık testi henüz yoktur.

## Ağ kapsamı

e1000 sürücüsü QEMU Intel 82540EM emülasyonu için geliştirilmiştir. PCI BAR0 MMIO kullanır; QEMU'nun legacy I/O BAR arayüzünü kullanmaz. DHCPv4, ARP, DNS ve UDP frame üretimi QEMU user-network üzerinde doğrulanır.

TCP stop-and-wait state machine host testlidir; kernel'den TLS 1.2/1.3 bağlantısı, sertifika/hostname doğrulaması, GitHub API/Release indirme veya artifact attestation doğrulaması yapılmaz.

## Güncelleme desteğiyle ilişkisi

Windows host-side USB updater, kernel sürücüsü değildir. Kernel tarafında e1000+DHCP/ARP/DNS ve primary IDE ATA PIO yolu vardır; FAT32 root 8.3 yazma sınırlı olarak eklenmiştir. Bunlar OS-native update client demek değildir. Settings içinden GitHub Release kontrolü/indirmesi için TCP sağlamlaştırma, TLS, HTTP, GitHub API/asset client, artifact attestation doğrulaması ve Slot B staging entegrasyonu gereklidir.

Fiziksel laptop, USB ve Secure Boot gerçek donanım testi kullanıcı uygun olduğunda ayrıca yapılmalıdır.


## MVP 0.3.6 donanım sınırı

Bu dalda dosya sistemi ve terminal geliştirmeleri gerçek kernel yollarına bağlıdır. Buna karşılık Wi-Fi, pil/şarj, CPU kullanım yüzdesi, kullanıcı girişi ve profil resmi için gerekli kablosuz sürücü, ACPI/EC, timer/scheduler, kalıcı kimlik deposu ve USB HID/dosya erişimi henüz bulunmaz. Görev çubuğunda bu donanımları varmış gibi gösteren durumlar eklenmemiştir.
