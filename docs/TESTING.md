# YVANO OS — Test

## QEMU / OVMF (Windows)

1. QEMU ve MSYS2 UCRT64 EDK II firmware dosyalarının kurulu olduğunu doğrulayın.
2. PowerShell'de depo kökünden `.\scripts\build.ps1` çalıştırın.
3. `.\scripts\run-qemu.ps1` çalıştırın (varsayılan 512 MB, 1 vCPU, 1280×720 hedefi). 1024 MB kontrolü için `.\scripts\run-qemu.ps1 -MemoryMB 1024` kullanın.

### Beklenen 0.1.0 boot doğrulaması

UEFI konsolunda şu satırlar görünmelidir:

```text
YVANO OS
Minimal Operating System
Kernel successfully started.
MVP Version 0.1.0
```

Seri çıktıda aynı dört satır kernel'in `ExitBootServices` sonrasında COM1 üzerinden yazdığı mesajlardır.

### 0.2.0 framebuffer ve PS/2 masaüstü temeli

`mvp/0.2.0` dalında ek olarak GOP framebuffer yakalanır ve PS/2 polling tabanlı masaüstü çizim döngüsü başlatılır. Seri çıktıda şu satırlar aranır:

```text
GDT/IDT initialization: PASS (IRQs remain disabled)
Physical frame allocator self-check: PASS
PS/2 keyboard: READY
PS/2 mouse: READY
Interactive framebuffer desktop initialized.
```

Bu sürümde `Interactive framebuffer desktop initialized.` masaüstü döngüsüne ulaşıldığını, PS/2 satırları ise aygıt ACK durumunu gösterir. GitHub Actions ayrıca QMP üzerinden emüle PS/2 olayları göndererek fare hareketi, Başlat menüsü, Terminal açma/taşıma/boyutlandırma/küçültme/geri getirme/kapatma, metin girişi ve yerleşik komut yürütmesini seri log marker'larıyla test eder. Bu QEMU emülasyon testidir, fiziksel donanım testi değildir. Klavye karakter eşlemesi bu prototipte US layout'tur; Türkçe Q henüz desteklenmez.

## 0.3.0 arayüz etkileşimleri

`mvp/0.3.0` dalında QEMU test senaryosu pencere küçültme, büyütme ve geri yükleme kontrollerini de çalıştırır. Alt panel, Başlat menüsü, dock ve pencere sağ tık menülerinin tıklama alanları sanal fare ile kontrol edilmelidir. Masaüstü, dock ve pencere bağlam menülerinin desteklenen eylemleri bulunur; dosya bağlam menüsü ve dosya sistemi mevcut değildir. Türkçe karakter glifleri test kapsamına alınır, ancak bu bitmap glifler Inter fontu değildir.

Inter TTF rasterizasyonu, anti-aliasing, gerçek zamanlı saat/tarih, bildirim servisi ve dosya işlemleri henüz uygulanmamıştır. Bu özellikler için başarılı test iddiasında bulunulmaz.

## Test kapsamı ve sınırlar

- Derleme ve statik kontroller GitHub Actions üzerinde çalıştırılır.
- QEMU/OVMF testi GitHub Actions üzerinde sanal x86-64 UEFI makinesini başlatır ve COM1 çıktısını doğrular.
- Windows üzerindeki yerel QEMU testi ayrıca çalıştırılmalıdır.
- Fiziksel bilgisayar testi otomatik CI tarafından yapılamaz; USB üzerinden kullanıcı tarafından ayrıca doğrulanmalıdır.
- Girdi şu an yalnızca i8042 PS/2 polling yoludur; USB HID, kendi IRQ handler'larımız, sanal bellek ve kalıcı dosya sistemi henüz yoktur.

## Beklenen çalışma davranışı

Kernel UEFI Boot Services'i kapattıktan sonra PS/2 uyumlu aygıtları polling ile okur ve GOP masaüstünü olay geldikçe yeniden çizer. QEMU penceresini kapatmak sanal makineyi durdurur.


## QEMU PS/2 masaüstü etkileşimi

GitHub Actions, QEMU QMP üzerinden sanal PS/2 klavye/fare aygıtlarına hareket, tıklama ve tuş geçişleri yollar. Test; Başlat menüsü, Terminal penceresi açma/taşıma/boyutlandırma/küçültme/geri getirme/kapatma, metin girişi ve yerleşik terminal komutunu doğrular. Bu yalnızca emüle edilmiş PS/2 aygıt yolunu sınar; USB HID ve fiziksel bilgisayar doğrulaması sayılmaz.
