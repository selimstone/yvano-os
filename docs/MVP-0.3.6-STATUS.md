# YVANO OS — MVP 0.3.6 Durum Raporu

**Dal:** `mvp/0.3.6`  
**Temel:** MVP 0.3.5 masaüstü ve kernel mimarisi  
**Sürüm:** 0.3.6 geliştirme dalı; main'e birleştirilmiş veya kararlı Release değildir.

## Uygulanan değişiklikler

- RAMFS kapasitesi 48 girdiye çıkarıldı.
- Dahili `CopKutusu` klasörü dosya yöneticisinde Çöp Kutusu olarak gösterilir.
- Dosya/klasörler geri alınabilir biçimde Çöp Kutusu'na taşınır; özgün üst klasör RAM'de korunur.
- Geri yükleme, özgün klasörün hâlâ var olmasını ve ad çakışması olmamasını doğrular.
- Çöp Kutusu'ndaki öğeler tek tek kalıcı silinebilir veya `empty-trash` komutuyla boşaltılabilir.
- TXT önizlemesine çok satırlı düzenleme/kaydetme eklendi. İçerik sınırı RAMFS ile aynı şekilde 256 bayttır.
- Terminal `write <file> <text...>` ile boşluk içeren metin yazar; `trash`, `restore`, `empty-trash` komutları eklenmiştir.
- QEMU QMP test akışı yeni editör, Çöp Kutusu ve terminal komutları için genişletilmiştir.
- Dosya Yöneticisi, TXT, klasör, Çöp Kutusu, Terminal, ağ, Wi-Fi ve pil için özgün 96×96 RGBA ikon varlıkları eklendi. Dosya/Yönetici ve donanım durum ekranlarında kullanılan simgeler aynıdır.
- Cargo/EFI/CI sürüm işaretleri 0.3.6 ile hizalanmıştır.

## Bu sürümde tamamlanmayanlar

| İstenen özellik | Durum | Gerekli altyapı |
|---|---|---|
| Wi-Fi bağlantısı | Uygulanmadı | Gerçek kablosuz chipset sürücüsü, tarama/association ve güvenlik protokolleri |
| Pil/şarj durumu | Uygulanmadı | ACPI battery/EC sürücüsü ve platforma özgü doğrulama |
| RAM kullanım göstergesi | Kısmi altyapı | Fiziksel frame sayacı mevcut; heap/process telemetrisi ve UI göstergesi yok |
| CPU bilgi/kullanım göstergesi | Uygulanmadı | CPUID tanımlama ve timer/scheduler idle accounting |
| İlk açılış kullanıcı hesabı/parola | Uygulanmadı | Güvenli parola türetme, kalıcı kimlik verisi ve oturum/lock altyapısı |
| Bilgisayardan profil resmi yükleme | Uygulanmadı | USB HID, USB depolama/dosya seçimi, kalıcı profil depolaması |
| Windows benzeri disk bilgisi/ağ ayarları | Uygulanmadı | Kalıcı volume manager, disk aygıt sürücüleri ve ağ yapılandırma servisi |

## Kalıcı olmayan sınırlar

Dosya yöneticisi RAMFS kullanır: 48 girdi, 32 bayt UTF-8 ad, dosya başına en fazla 256 bayt içerik. RAMFS, Çöp Kutusu ve kullanıcı tarafından yazılan içerik yeniden başlatıldığında kaybolur. Mevcut e1000 kodu QEMU Intel 82540EM Ethernet test yolu içindir; Wi-Fi değildir.

## Test durumu

Bu belge test sonuçlarını önceden başarılı ilan etmez. Format, host test, Clippy, UEFI build, QEMU/OVMF, Secure Boot ve 1280×720 / 1024×768 QMP testlerinin sonucu ilgili GitHub Actions çalışması tamamlandıktan sonra kayda alınmalıdır. Fiziksel laptop donanım testi bu çalışma ortamında yapılamaz.
