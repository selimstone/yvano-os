# YVANO OS — Test

## QEMU / OVMF (Windows)

1. QEMU ve MSYS2 UCRT64 EDK II firmware dosyalarının kurulu olduğunu doğrulayın.
2. PowerShell'de depo kökünden `.\scripts\build.ps1` çalıştırın.
3. `.\scripts\run-qemu.ps1` çalıştırın.

### Beklenen 0.1.0 boot doğrulaması

UEFI konsolunda şu satırlar görünmelidir:

```text
YVANO OS
Minimal Operating System
Kernel successfully started.
MVP Version 0.1.0
```

Seri çıktıda aynı dört satır kernel'in `ExitBootServices` sonrasında COM1 üzerinden yazdığı mesajlardır.

### 0.2.0 GOP grafik geliştirme dalı

`mvp/0.2.0` dalında ek olarak GOP framebuffer yakalanır ve statik grafik doğrulama ekranı çizilir. Seri çıktıda şu satırlar aranır:

```text
GDT/IDT initialization: PASS
Physical frame allocator self-check: PASS
GOP framebuffer desktop preview drawn.
```

Bu mesaj kernel'in çizim koduna ulaştığını gösterir; ekranda görüntünün fiziksel olarak doğru göründüğünü tek başına ispatlamaz. Görüntüyü QEMU penceresinde ayrıca kontrol edin.

## Test kapsamı ve sınırlar

- Derleme ve statik kontroller GitHub Actions üzerinde çalıştırılır.
- QEMU/OVMF testi GitHub Actions üzerinde sanal x86-64 UEFI makinesini başlatır ve COM1 çıktısını doğrular.
- Windows üzerindeki yerel QEMU testi ayrıca çalıştırılmalıdır.
- Fiziksel bilgisayar testi otomatik CI tarafından yapılamaz; USB üzerinden kullanıcı tarafından ayrıca doğrulanmalıdır.
- Bu geliştirme aşamasında native USB HID, fare, klavye, pencere sistemi ve kalıcı dosya sistemi bulunmaz.

## Beklenen çalışma davranışı

Kernel UEFI Boot Services'i kapattıktan sonra henüz scheduler ve native input sürücüleri bulunmadığından CPU'yu `hlt` döngüsünde tutar. QEMU penceresi açık kalır; kapatmak sanal makineyi durdurur.
