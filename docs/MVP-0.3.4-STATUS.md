# YVANO OS MVP 0.3.4 — geliştirme durumu

> **Kapsam:** Bu belge main dalındaki MVP 0.3.4 uygulamasını ve QEMU/CI doğrulama sınırlarını anlatır.

## Bu dalda uygulananlar

- 3.1 grafit/mavi tasarım token'ları, özgün prosedürel wallpaper, sol kısayolsuz ve çözünürlüğe duyarlı merkez dock, özgün YVANO işaretli başlat menüsü ve uygulama araması.
- Jepri Creations W11 Cursor Light Free'den ok, el, I-beam ve yeniden boyutlandırma `.cur` varlıkları; orijinal hotspot ve pikselleri koruyan önceden yüklemeli decoder ve atıf metni.
- Pencere başlık çubuğunun solunda işlevsel kırmızı/sarı/yeşil traffic-light kontrolleri.
- Dosya Yöneticisi'nde Home/Belgeler/Projeler kenar çubuğu navigasyonu, üst yol gösterimi, yuvarlak hover/seçim satırları ve RAMFS işlemleri.
- Sağ tık menülerinde hover ve gruplama ayırıcıları; gerçek kapat/küçült/büyüt-geri yükle pencere düğmeleri.
- Terminal için lisanslı DejaVu Sans Mono atlası, UEFI Boot Services açıkken önceden rasterize edilir; [font lisansı](../kernel/assets/fonts/DEJAVU-LICENSE.txt).
- Terminal, sabit kapasiteli RAMFS üzerinde dosya listeleme, gezinme, okuma, oluşturma, yazma, kopyalama, yeniden adlandırma ve silme komutları çalıştırır.
- Başlat menüsünde klavyeyle arama, UTF-8 Backspace, uygulama alias'ları, boş sonuç durumu ve Enter ile açma.
- Var olan pencere yönetimi (taşıma, yeniden boyutlandırma, büyütme/geri yükleme, küçültme, geri getirme, kapatma), bildirimler, RTC ve geçici RAMFS Dosya Yöneticisi korunur.
- QEMU QMP entegrasyon akışı Start/search, File Manager ve Terminal RAMFS işlemleri, bildirim/context menüleri, pencere kontrolleri ve dirty-region etkileşimlerini kapsar.
- Fare hareketi sırasında imleç görünürlüğünü korumak için eski/yeni imleç bölgeleri sahneyle birlikte yeniden çizilir; QEMU testi hareket yolu boyunca ara konumları kontrol eder.
- Dock hover redraw yolu yalnızca hover hedefi değiştiğinde eski/yeni kontrol alanlarını invalidation olarak işaretler; aynı dock öğesi üzerinde kalmak bütün alt şeridi tekrar çizmez.
- QEMU testi 1280×720 ile 1024×768 ekran geometrilerinde çalıştırılır.
- [Windows 11 QEMU kurulum ve kullanım rehberi](INSTALL-WINDOWS.md) Türkçe eklendi; fiziksel kurulum desteklenmediği açıkça belirtilmiştir.
- UEFI SBAT sürüm işaretleri, CI artifact adları ve kurulum yönergeleri MVP 0.3.4 ile eşleşir.

## Bu sürümde bulunmayanlar

- Login/authentication, lock screen, kullanıcı profili yönetimi, gerçek quick settings veya ayarları kalıcı değiştiren Settings sayfaları yoktur.
- Ağ, ses ve pil sürücüleri/telemetrisi yoktur; bu yüzden bu göstergeler kullanıcı arayüzünde gösterilmez.
- Masaüstü Dosya Yöneticisi en fazla 32 girişli, geçici RAMFS kullanır; yeniden başlatmada dosyalar silinir. Platform-core'de ayrı test edilen ATA PIO ve sınırlı FAT32 root 8.3 read/create algoritmaları vardır; bunlar masaüstü File Manager'a bağlı kalıcı disk desteği değildir.
- Girdi i8042/PS/2 polling'dir. USB HID, I2C HID, timer/scheduler, GPU acceleration/compositor ve fiziksel laptop testleri yoktur. Zamanlı cursor durumu bulunmadığından `.ani` animasyonları etkin değildir.
- Bu sürüm dahili diske kurulum veya çift önyükleme düzenlemesi yapmaz. UEFI medya QEMU ya da dikkatle hazırlanan USB üzerinden denenir.

## Doğrulama

Depo kökünde Rust kontrolleri:

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --target x86_64-unknown-uefi -- -D warnings
cargo check --locked --workspace --target x86_64-unknown-uefi
cargo build --locked --release --workspace --target x86_64-unknown-uefi
```

CI ayrıca 43 platform-core host testini, Windows PowerShell build'ini, 512/1024 MiB OVMF boot'u, Secure Boot OVMF zincirini ve QMP PS/2 etkileşim senaryolarını çalıştırır. QEMU masaüstü senaryoları 1280×720 ve 1024×768 çözünürlüklerde imleç hareketini, dock hover/çıkışını ve framebuffer kararlılığını sınar. QEMU testleri fiziksel donanım uyumluluğunu kanıtlamaz. Bu status belgesi uygulama kapsamını açıklar; başarılı bir fiziksel kurulum iddiası değildir.
