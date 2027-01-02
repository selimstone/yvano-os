# YVANO OS — Test

> **Dal kapsamı (MVP 0.3.2):** Bu dal 0.1.0–0.3.1 masaüstü temeli üzerine platform-core ağ/depolama modüllerini, QEMU e1000 + DHCP/ARP/DNS yolunu, primary IDE ATA PIO ve sınırlı FAT32 root işlemlerini, A/B boot-control kaydını ve Windows host-side USB güncelleyicisini ekler. Kernel içinden/Settings üzerinden otomatik güncelleme, TLS/HTTPS doğrulaması, USB HID ve fiziksel depolama sürücüleri tamamlanmış değildir.

## MVP 0.3.0 QEMU / OVMF doğrulaması

Windows PowerShell'de depo kökünden:

```powershell
.\scripts\build.ps1
.\scripts\run-qemu.ps1
```

Varsayılan sanal makine 512 MB RAM, 1 vCPU ve 1280×720 ekran kullanır. 1024 MB kontrolü için:

```powershell
.\scripts\run-qemu.ps1 -MemoryMB 1024
```

QEMU RTC'si `base=localtime` ile başlatılır; böylece konuk CMOS saatinin Windows ana makinesinin yerel saatine göre gösterilmesi hedeflenir. Sanal makineye yalnızca deponun `build\esp` klasörü sanal USB medya olarak bağlanır. Fiziksel disk, Windows EFI bölümü veya Boot Manager bağlanmaz.

## Doğrulanan özellikler

CI, Rust biçimlendirme, Clippy, UEFI release derlemesi, Cargo.lock denetimi ve Windows PowerShell derlemesini çalıştırır. QEMU + OVMF testleri 512 MB ve 1024 MB bellekle açılışı ve 1280×720 framebuffer'ı kontrol eder.

QMP üzerinden emüle PS/2 fare/klavye olayları gönderilen etkileşim testi şunları kapsar:

- Masaüstü/başlat menüsü, bildirim paneli ve dosya yöneticisini açma.
- Inter Variable font atlasının başlatılması ve RTC'nin okunması için seri tanılama işaretleri.
- Dosya ve klasör oluşturma; dosya ve klasör kopyalama; yeniden adlandırma; silme; dosya açma/önizleme; dosya sağ tık menüsü.
- Türkçe Q klavye eşlemesinden en az bir Türkçe karakterin dosya adı girişine ulaşması.
- Pencere taşıma, boyutlandırma, büyütme, geri yükleme, küçültme, görev çubuğundan geri getirme ve kapatma.

Ekran görüntüleri GitHub Actions artifact'ı olarak yüklenir. Bunlar QEMU konuk framebuffer'ından alınan gerçek ekran görüntüleridir; maket değildir.

## Pencere yeniden çizim ve performans regresyon testleri

QEMU QMP etkileşim testi, masaüstünün dirty-region çizim yolunu da doğrular:

- Yavaş, çok adımlı pencere sürükleme ve hızlı sağ-sol sürükleme.
- Hızlı sürüklemede hedef pencere bölgesinin önce çizilmesi ve eski konumda açığa çıkan alanların yeniden birleştirilmesi.
- Görev çubuğundan açık pencereler arasında geçiş; aynı öndeki pencerenin sekmesine tekrar basıldığında no-op davranışı.
- Pencere küçültme, görev çubuğundan geri getirme, kapatma ve birden fazla pencere açıkken bu işlemler.
- QEMU seri tanılamasında dirty-region çizim ve sürükleme hızlı yolunun işaretleri.

Framebuffer testleri clip sınırlarının dışına yazılmadığını, QEMU açılış testleri ise 512 MB ve 1024 MB yapılandırmalarını doğrular. Bu sanal testler gerçek monitörde tarama kaynaklı tearing/flicker ölçümü veya fiziksel dizüstü donanımı doğrulaması değildir.

## Sürüm sınırları

- Masaüstü Dosya Yöneticisi 32 giriş, isim başına 32 UTF-8 baytı ve dosya başına 256 bayt içerik ile sınırlı geçici RAMFS kullanır; masaüstü dosyaları yeniden başlatmada kaybolur. Ayrı olarak platform-core içinde FAT32 512-byte sector ve root 8.3 file read/create host testleri vardır; bu, kalıcı File Manager entegrasyonu veya reboot persistence testi değildir. QEMU ATA PIO testi yalnızca ayrı 64 MB IDE diskinden sector 0 okur.
- Wi-Fi, ses ve pil simgeleri görsel göstergelerdir; aygıt sürücüsü veya gerçek donanım durumu değildir.
- Girdi yolu PS/2 polling'dir. USB HID, I2C HID ve fiziksel dizüstü klavyesi/touchpad doğrulaması yoktur.
- RTC CMOS üzerinden okunur. Ağ saat eşitlemesi, saat dilimi arayüzü ve scheduler yoktur.
- Inter atlası ASCII ve Türkçe karakterleri kapsar; diğer Unicode karakterler bitmap fallback kullanabilir.
- Grafikler GOP framebuffer'a CPU yazımıdır; GPU hızlandırması veya compositor yoktur.

QEMU testleri fiziksel Acer donanım desteğini, USB HID uyumluluğunu veya kalıcı depolamayı kanıtlamaz. Yerel Windows QEMU testi ayrıca çalıştırılmalı; fiziksel donanım testi ayrıca yapılmalıdır.


## MVP 0.3.2 update-tooling doğrulaması

.github/workflows/update-tooling.yml, mvp/** push, main hedefli pull request ve manuel çalıştırmada Windows runner kullanır. Workflow:
- UEFI bootloader ve kernel'i derler.
- New-UpdatePackage.ps1 ve Update-Usb.ps1 PowerShell syntax tree parse kontrolünden geçirir.
- 0.3.2 paketini üretir.
- Test-UpdatePackage.ps1 ile manifest sürümü, release metadata'sı, ZIP girdileri, payload boyutları ve SHA-256 hash'lerini doğrular.
- Test artifact'larını Actions artifact olarak yüklemeyi dener.

Bu CI testi USB'ye yazmaz, gerçek Secure Boot MOK anahtarı kullanmaz ve fiziksel USB üzerinde güncelleme/boot kanıtı değildir. Gerçek USB testi için ayrı ve silinebilir bir test USB'si kullanılmalıdır.
