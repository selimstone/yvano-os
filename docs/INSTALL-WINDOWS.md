# YVANO OS 0.3.4 — Windows 11 kurulum ve QEMU test rehberi

> **Kapsam:** Bu yönerge, main dalındaki MVP 0.3.4'ü ve yalnızca belgelenen UEFI/QEMU veya kontrollü USB akışını anlatır; günlük kullanım için kurulum veya fiziksel donanım desteği iddia etmez.

Bu rehber, `main` dalındaki MVP 0.3.4 UEFI prototipini Windows 11 üzerinde derleyip QEMU içinde güvenli biçimde denemek içindir. **YVANO OS dahili SSD/HDD'ye masaüstü işletim sistemi olarak kalıcı kurulamaz.** Masaüstü Dosya Yöneticisi RAMFS kullanır ve dosyalar yeniden başlatmada silinir. Platform-core içinde sınırlı FAT32 root 8.3 read/create algoritmaları bulunması, masaüstüne bağlı kalıcı depolama desteği anlamına gelmez. Bu rehber Windows diskini, Windows Boot Manager'ı veya EFI bölümünü değiştirmez; fiziksel USB'yi biçimlendirmez.

## 1. Gereksinimler

- Windows 11 x64.
- Git for Windows.
- Rust stable ve `rustup`; derleme `x86_64-unknown-uefi` hedefini kullanır.
- MSYS2 UCRT64 ortamında QEMU ve OVMF/EDK II UEFI firmware dosyaları.
- QEMU için en az 512 MiB sanal RAM; derleme ve emülasyon için ana bilgisayarda ek boş bellek.

`scripts/run-qemu.ps1`, aşağıdaki MSYS2 UCRT64 yollarını bekler:

```text
C:\msys64\ucrt64\bin\qemu-system-x86_64.exe
C:\msys64\ucrt64\share\qemu\edk2-x86_64-code.fd
C:\msys64\ucrt64\share\qemu\edk2-i386-vars.fd
```

MSYS2 UCRT64 kabuğunda paket veritabanını güncelleyin ve QEMU paketini kurun:

```bash
pacman -Syu
pacman -S --needed mingw-w64-ucrt-x86_64-qemu
```

İlk `pacman -Syu` işlemi kabuğun yeniden açılmasını isterse MSYS2 UCRT64'ü yeniden açıp ikinci komutu çalıştırın. PowerShell'de beklenen dosyaları doğrulayın:

```powershell
Test-Path C:\msys64\ucrt64\bin\qemu-system-x86_64.exe
Test-Path C:\msys64\ucrt64\share\qemu\edk2-x86_64-code.fd
Test-Path C:\msys64\ucrt64\share\qemu\edk2-i386-vars.fd
```

Her satır `True` vermelidir. Bir firmware dosyası yoksa QEMU'yu başlatmayın; MSYS2 kurulumundaki UEFI firmware paketini/konumunu doğrulayın. Betik firmware dosyalarını kendi oluşturmaz.

Rust kurulduktan sonra PowerShell'de gerekli hedef ve kalite araçlarını ekleyin:

```powershell
rustup toolchain install stable
rustup default stable
rustup target add x86_64-unknown-uefi
rustup component add rustfmt clippy
```

## 2. `mvp/0.3.4` dalını alma

PowerShell'i açıp depoyu klonlayın:

```powershell
git clone --branch main --single-branch https://github.com/selimstone/yvano-os.git
Set-Location yvano-os
git branch --show-current
git pull --ff-only origin main
```

İlk komut `mvp/0.3.4` göstermelidir. Daha sonra güncellemek için aynı depo klasöründe `git pull --ff-only origin mvp/0.3.4` kullanın.

## 3. Derleme ve EFI dosyalarını bulma

Depo kökünde:

```powershell
.\scripts\build.ps1
```

Derleme başarılıysa aşağıdaki EFI imajları oluşturulur:

```text
build\esp\EFI\BOOT\BOOTX64.EFI
build\esp\EFI\BOOT\YVANO.EFI
```

Dosyaları doğrulamak için:

```powershell
Test-Path .\build\esp\EFI\BOOT\BOOTX64.EFI
Test-Path .\build\esp\EFI\BOOT\YVANO.EFI
```

İki sonuç da `True` olmalıdır. Önyükleyici `BOOTX64.EFI`, aynı medya üzerindeki kernel `YVANO.EFI` dosyasını yükler.

## 4. QEMU'da güvenli başlatma

Derlemeden sonra:

```powershell
.\scripts\run-qemu.ps1
```

İsteğe bağlı olarak 1024 MiB sanal bellek:

```powershell
.\scripts\run-qemu.ps1 -MemoryMB 1024
```

QEMU 1 sanal CPU, 1280×720 ekran ve TCG yazılım emülasyonu ile başlar. Betik yalnızca deponun `build\esp` klasörünü sanal USB medya olarak bağlar; ana bilgisayarın dahili diskini veya Windows EFI bölümünü QEMU'ya eklemez. QEMU penceresini kapatmak için pencereyi normal şekilde kapatın; sanal makine `-no-reboot` ile yeniden başlatma döngüsüne girmez.

Geliştirme imajları imzasızdır. Bu nedenle Secure Boot açık gerçek bilgisayarda bu EFI dosyalarını doğrudan başlatmayın. QEMU testi için Secure Boot kapatılması gerekmez; CI ayrıca ayrı ve izole OVMF değişkenleriyle imzalı zinciri sınar.

## 5. Masaüstünü inceleme ve etkileşim kontrol listesi

QEMU penceresinde masaüstü açıldıktan sonra:

1. Sol kenarda uygulama kısayolu bulunmadığını; altta ortalanmış kompakt dock'ta YVANO işaretini ve dört uygulama simgesini gördüğünüzü kontrol edin.
2. Masaüstünde sağ tıklayın; menünün ekran içinde kaldığını, dışarı tıklayınca veya `Esc` tuşuna basınca kapandığını doğrulayın.
3. Dock'taki Dosyalar uygulamasını açın. Home, Belgeler ve Projeler arasında kenar çubuğundan geçiş yapın; klasör/dosya oluşturun, klasör açın ve dosya önizleyin.
4. Bir dosya veya klasöre sağ tıklayıp kopyalama, yeniden adlandırma ve silme işlemlerini deneyin.
5. Terminal'i açın, komut satırına tıklayın ve `help` yazıp Enter'a basın. `ls`, `pwd`, `cd`, `cat`, `mkdir`, `touch`, `write`, `cp`, `mv` ve `rm` komutları geçici RAMFS üzerinde çalışır; `write` tek sözcüklü içerik alır. Bu prototip genel amaçlı shell veya süreç başlatıcısı değildir.
6. Pencere başlığının solundaki kırmızı kapat, sarı küçült ve yeşil büyüt/geri yükle düğmelerini deneyin. Pencereleri sürükleyin ve sağ alt tutamaçtan boyutlandırın.
7. Başlat menüsündeki aramayı deneyin. Sonuç bulunmayan sorgu boş durum göstermeli, bulunan uygulama Enter ile açılmalıdır.
8. Fare imlecinin normal, tıklanabilir, metin ve yeniden boyutlandırma yüzeylerinde orijinal W11 Cursor Light Free şekillerine geçtiğini gözleyin. Jepri Creations atfı ve dağıtım izinleri `kernel/assets/cursors/w11-light/ATTRIBUTION.txt` içindedir.
9. Başlat menüsünde **Kapat** ve **Yeniden Başlat** düğmelerinin onay ekranlarını açıp **Vazgeç** ile kapatın. Onayı verirseniz UEFI `ResetSystem` sırasıyla `SHUTDOWN` veya `COLD` ister; firmware davranışı gerçek cihaza bağlıdır ve dosyalar RAM'de olduğu için kaybolur.
10. Cursor'u masaüstünde ve dock üzerinde en az birkaç saniye hareketsiz bırakın, dock'a girip çıkın ve ekranın sabit kaldığını kontrol edin. QEMU testleri bu aralıklar için gerçek framebuffer screenshot karşılaştırmaları yapar.

Başarılı açılışta koyu grafit/mavi 3.1 duvar kâğıdı ve masaüstü görünür; Sistem Bilgisi penceresinde `YVANO OS 0.3.4`, seri tanılamada `MVP Version 0.3.4` ve `Interactive framebuffer desktop initialized.` görünür. Otomatik QEMU QMP regresyon testi GitHub Actions'ta 1280×720 ve 1024×768 çözünürlüklerde çalışır; Windows'taki bu manuel kontrol listesi CI testinin yerine geçtiği iddiasında değildir.

## 6. Derleme kontrolleri

Depo kökünde PowerShell:

```powershell
cargo fmt --all -- --check
cargo clippy --locked --workspace --target x86_64-unknown-uefi -- -D warnings
cargo check --locked --workspace --target x86_64-unknown-uefi
cargo build --locked --release --workspace --target x86_64-unknown-uefi
```

`cargo test` UEFI hedefi için Windows üzerinde bu masaüstünün QEMU etkileşim testinin yerine geçmez. Projede kernel için host'ta çalıştırılan birim testi harness'i tanımlı değildir; emüle klavye/fare regresyon testi CI'daki QEMU QMP senaryosudur.

## 7. Fiziksel USB ve kurulum sınırları

Bu MVP dahili SSD/HDD'ye masaüstü işletim sistemi olarak kalıcı kurulamaz. File Manager geçici RAMFS kullanır ve dosyalar kaybolur. Ayrı platform-core katmanındaki ATA PIO ve FAT32 root 8.3 read/create desteği sınırlıdır; AHCI/NVMe, USB Mass Storage ve kalıcı File Manager entegrasyonu yoktur. Masaüstü yalnızca PS/2 girdi yolunu destekler; USB HID ve I²C HID sürücüsü yoktur. Fiziksel dizüstü klavyesi/touchpad'i veya belirli bir bilgisayarda USB'den açılış doğrulanmış değildir.

QEMU'daki sanal USB açılışı gerçek USB cihaz testi değildir. Gerçek bilgisayarda ileride yapılacak deneysel açılış için UEFI uyumluluğu, imzalı medya ve uygun Secure Boot/MOK akışı ayrıca doğrulanmalıdır; yalnızca ayrılmış test USB'si kullanılmalı, Windows diski/EFI bölümü ve firmware anahtarları değiştirilmemelidir. `docs/INSTALLATION.md` ile `docs/SECURE-BOOT.md` mevcut imzalı medya prosedürünü ve risk sınırlarını açıklar. Fiziksel USB hazırlığı bu rehberin parçası değildir ve otomatik yapılmaz.

UEFI spesifikasyonu `ResetSystem` çağrısının `ExitBootServices` sonrasında çalışmasını garanti etmez. Çağrı geri dönerse YVANO OS bunu başarısız istek olarak bildirir; QEMU'daki başarılı talep marker'ı gerçek bilgisayarın kapanma veya soğuk yeniden başlama testinin yerine geçmez.

Kalıcı kurulumdan önce en azından blok aygıtı keşfi, bölümleme okuma, kalıcı dosya sistemi, güvenli disk yazımı, USB HID ve fiziksel donanım doğrulaması geliştirilmelidir.

## 8. Sorun giderme

- `x86_64-unknown-uefi` target bulunamadıysa `rustup target add x86_64-unknown-uefi` komutunu çalıştırıp derlemeyi yineleyin.
- `cargo` veya `rustup` tanınmıyorsa Rust kurulumunu doğrulayın ve yeni bir PowerShell oturumu açın.
- `run-qemu.ps1` QEMU/firmware dosyası bulamazsa `C:\msys64\ucrt64\...` dosya yollarını doğrulayın; betik farklı bir MSYS2 kurulum konumunu otomatik algılamaz.
- EFI dosyaları eksikse önce `.\scripts\build.ps1` komutunu çalıştırın ve derleme hatasının tamamını inceleyin.
- QEMU UEFI shell'e düşerse `build\esp\EFI\BOOT\BOOTX64.EFI` ve `YVANO.EFI` dosyalarının ikisinin de bulunduğunu, aynı build çıktısına ait olduğunu doğrulayın.
- Siyah ekran veya yanıt vermeyen fare/klavye görülürse önce QEMU penceresini kapatıp varsayılan 512 MiB seçeneğiyle yeniden deneyin. Fiziksel donanım girdisi bu QEMU test kapsamına dahil değildir.

Bu rehber Windows 11 bilgisayarında fiilen kurulup denenmiş olduğu iddiasını taşımaz; kullanıcı kendi ortamında yukarıdaki adımlarla doğrulama yapmalıdır.
