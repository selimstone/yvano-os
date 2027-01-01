# YVANO OS Mimarisi

## MVP 0.1.0 — UEFI açılış zinciri

Kararlı temel, x86-64 için iki imajlı UEFI açılış zinciridir:

1. Firmware, `EFI/BOOT/BOOTX64.EFI` dosyasını başlatır.
2. Rust UEFI bootloader, kendi imajının bulunduğu dosya sisteminden `EFI/BOOT/YVANO.EFI` dosyasını okur ve UEFI `LoadImage` / `StartImage` servisleriyle başlatır.
3. Kernel, UEFI metin konsoluna YVANO açılış mesajını yazar.
4. Kernel `ExitBootServices` çağırır, COM1 seri porta doğrulama mesajı gönderir ve `hlt` döngüsüne girer.

İlk aşamada kernel de UEFI PE/COFF imajı olarak paketlenmiştir. Bu, özel ELF yükleyici geliştirilene kadar kullanılan geçici bir bootstrap sadeleştirmesidir.

## 0.2.0 — GOP ve erken masaüstü prototipi

`mvp/0.2.0` dalındaki kernel:

1. Kernel, Boot Services açıkken `GraphicsOutput` protokolünü bulur ve açar.
2. Framebuffer başlangıç adresi, byte uzunluğu, çözünürlük, scanline stride ve RGB/BGR piksel sırası alınır.
3. UEFI protokol tanıtıcısı `ExitBootServices` çağrısından önce kapatılır.
4. Devirden sonra grafik modülü UEFI protokollerini çağırmadan framebuffer belleğine doğrudan yazım yapar.
5. Bitmap font, piksel ve dikdörtgen çizim primitive'leriyle masaüstü, görev çubuğu, Başlat menüsü ve pencere yüzeyleri çizilir.
6. i8042 PS/2 uyumlu klavye/fare aygıtları polling ile okunur; çözümlenen hareket, buton ve tuş olayları sabit kapasiteli tek-üreticili kernel kuyruğundan masaüstüne aktarılır.
7. Erken pencere yöneticisi odak/öne alma, başlık çubuğundan taşıma ve kapatma işlemlerini uygular. Terminal girişi yalnızca geçici RAM tamponunda tutulur.

QEMU/OVMF CI, kernel'in bu masaüstü döngüsüne ulaştığını ve PS/2 klavye/fare komutlarının ACK aldığını doğrular. Bu henüz gerçek etkileşim testi değildir; yerel QEMU'da fare tıklama, sürükleme ve terminale yazma elle doğrulanmalıdır.

Framebuffer, genel amaçlı RAM değil aygıt belleğidir. Kernel henüz kendi page table'larını veya PCI/GPU sürücüsünü kurmaz. Bu nedenle doğrudan erişim firmware'in bıraktığı modun ve bellek eşlemesinin korunmasına bağlıdır. Bitmask ve BltOnly piksel biçimleri desteklenmez.

## GDT ve IDT

Kernel, ring-0 code/data segmentlerinden oluşan kendi GDT'sini yükler, CS/DS/ES/SS segmentlerini yeniler ve 256 girişli IDT kurar. Şimdilik tüm vektörler aynı fail-safe halt stub'ına gider; maskable interrupts kapalı kalır. Exception kodu/hata adresi çözümleme, PIC/APIC, timer ve gerçek IRQ handler'ları henüz yoktur. QEMU seri çıktısı kurulumun tamamlandığını doğrular. Ayrıntılar [INTERRUPTS.md](INTERRUPTS.md) içinde.

## Fiziksel bellek çerçeve ayırıcı

0.2.0 geliştirme dalı, `ExitBootServices` sonrasında alınan son UEFI bellek haritasından yalnızca conventional memory bölgelerini toplar. İlk 1 MiB alanı atlar ve sabit kapasiteli bir bölge dizisinden 4 KiB fiziksel frame adresleri döndürür.

Bu ilk allocator fiziksel adresleri döndürür; henüz sanal eşleme yapmaz ve döndürülen adresleri dereference etmez. Bu nedenle tam sanal bellek yöneticisi veya kernel heap'i değildir. Ayrıntılar [MEMORY.md](MEMORY.md) içinde.

## Mevcut sınırlar

- Mimari: x86-64
- Firmware: UEFI
- Dil: Rust, `no_std`
- Boot yolu: çıkarılabilir medya fallback yolu `EFI/BOOT/BOOTX64.EFI`
- Kernel imajı: bootstrap aşamasında `EFI/BOOT/YVANO.EFI` (UEFI PE/COFF)
- Grafik: GOP framebuffer ve erken masaüstü çizimi
- Girdi: i8042 PS/2 polling (QEMU uyumluluk yolu; USB HID değil)
- Pencere sistemi: erken aç/fokus/taşı/kapat prototipi (boyutlandırma/minimize yok)
- Tanılama: COM1 seri port
- Emülatör: QEMU + OVMF

## Henüz uygulanmayan sistemler

Özel ELF yükleyici, kendi sanal bellek/page table kurulumu, kernel heap'i, CPU exception handler'ları, gerçek IRQ/PIC/APIC ve timer yönetimi, scheduler, PCI keşfi, native USB/xHCI/HID sürücüleri, double-buffer ve bölgesel redraw, pencere boyutlandırma/minimize, Türkçe Q klavye eşlemesi, kalıcı depolama sürücüleri, FAT32, kullanıcı alanı ve fiziksel Acer testi henüz yoktur.

Firmware giriş veya dosya sistemi protokolleri native kernel sürücüsü olarak tanımlanmayacaktır.

## Sonraki kilometre taşları

1. Sürüm kontrollü boot-info ABI ve native kernel giriş noktası.
2. GDT, IDT ve CPU exception handler'ları.
3. Fiziksel frame allocator'ı sanal bellek ve kernel heap ile birleştirme.
4. Native PCI ve xHCI keşfi.
5. Gerçek interrupt/PS2 IRQ ve timer altyapısı; ardından PCI keşfi.
6. xHCI ve USB HID klavye/fare.
7. Double-buffer grafik yüzeyi ve eksiksiz pencere yöneticisi.
8. Depolama taşıma katmanı ve FAT32 okuma/yazma.
