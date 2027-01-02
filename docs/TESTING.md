# YVANO OS MVP 0.3.1 — Test

> **Dal kapsamı (MVP 0.3.1):** Bu dal 0.1.0–0.3.0 masaüstü temelinin üzerine dirty-region/backbuffer çizim iyileştirmelerini ve UEFI güç menüsü işlemlerini ekler. 0.3.2 ağ, ATA/FAT32 ve host-side updater altyapısı ile 0.3.4 yeni koyu masaüstü tasarımı bu dalda yoktur.

## QEMU / OVMF doğrulaması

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

## MVP 0.3.1 regresyon senaryoları

Güncel `mvp/0.3.1` dalında `scripts/test-qemu-input.py` aşağıdaki ilave senaryoları çalıştırır:

- Görev çubuğundaki başlatıcı, arama, uygulama simgeleri, uygulama ızgarası ve bildirim alanına giriş/çıkış hover geçişleri.
- QEMU açılışında yazılım backbuffer'ın etkin olduğuna dair seri tanılamanın doğrulanması.
- Terminale hızlı tuş olayları gönderilmesi ve giriş satırının güncellenmesi.
- Dosya yeniden adlandırma alanına hızlı tuş olayları gönderilmesi; yazım sırasında yalnızca dosya adı giriş alanının dirty-region alanı güncellenir.
- Yavaş ve hızlı pencere sürükleme, dosya yöneticisi işlemleri, iki pencere arasında geçiş ve öndeki pencereye tekrar tıklama.
- Başlat menüsünden UEFI warm reboot ve shutdown.
- Terminalde `reboot` komutuyla ikinci bir uçtan uca UEFI warm reboot.

Yerel QEMU çalıştırıcısı reboot işlemini engellemez. Bu nedenle terminal veya Başlat menüsü yeniden başlatma isteği verdiğinde sanal makine yeniden açılır. Sanal güç kapatma isteğinde QEMU konuğu kapanır.

## Güvenlik sınırı

Bu sürümde doğrulama yalnızca izole QEMU/OVMF konuğunda yapılmalıdır. Ana makinenin fiziksel diskleri QEMU'ya bağlanmaz. BIOS/UEFI Boot Order, Secure Boot, TPM, BitLocker, MOK/NVRAM veya Windows EFI bölümü değiştirilmez. Fiziksel USB açılış testi bu sürüm için kapsam dışıdır.

## Sürüm sınırları

- Dosya Yöneticisi şu anda 32 giriş, isim başına 32 UTF-8 baytı ve dosya başına 256 bayt içerik ile sınırlı geçici RAMFS kullanır. Yeniden başlatmada veriler kaybolur; FAT32 veya kalıcı disk desteği yoktur.
- Wi-Fi, ses ve pil simgeleri görsel göstergelerdir; aygıt sürücüsü veya gerçek donanım durumu değildir.
- Girdi yolu PS/2 polling'dir. USB HID, I2C HID ve fiziksel dizüstü klavyesi/touchpad doğrulaması yoktur.
- RTC CMOS üzerinden okunur. Ağ saat eşitlemesi, saat dilimi arayüzü ve scheduler yoktur.
- Inter atlası ASCII ve Türkçe karakterleri kapsar; diğer Unicode karakterler bitmap fallback kullanabilir.
- Grafikler GOP framebuffer'a CPU yazımıdır; GPU hızlandırması veya compositor yoktur.

QEMU testleri fiziksel Acer donanım desteğini, USB HID uyumluluğunu veya kalıcı depolamayı kanıtlamaz. Yerel Windows QEMU testi ayrıca çalıştırılmalı; fiziksel donanım testi ayrıca yapılmalıdır.

## Dal başındaki CI sonucu (2 Ocak 2027)

`mvp/0.3.1` dal başı CI çalışması [#53237051028](https://github.com/selimstone/yvano-os/actions/runs/53237051028), Windows PowerShell build'ini tamamladı; ancak QEMU etkileşim testi kernel seri çıktısında bulunmayan `Taskbar removed launcher slot no-op: PASS` işaretçisini beklerken zaman aşımına uğradı. Bu nedenle bu dal için CI tamamen başarılı olarak raporlanmamalıdır. Test betiği ile kernel'in ürettiği marker sözleşmesi yeniden eşleştirilmelidir.
