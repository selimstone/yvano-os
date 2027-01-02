# YVANO OS MVP — Test

> **Dal kapsamı (MVP 0.1.0):** Bu dal yalnızca UEFI bootloader/kernel açılış zincirini kapsar. GOP masaüstü, PS/2 girdi, dosya sistemi, ağ, güç yönetimi ve güncelleme özellikleri bu sürümde yoktur; sonraki sürüm dallarına aittir.

## QEMU / OVMF (Windows)

1. QEMU ve MSYS2 UCRT64 EDK II firmware dosyalarının kurulu olduğunu doğrulayın.
2. PowerShell'de depo kökünden `.\scripts\build.ps1` çalıştırın.
3. `.\scripts\run-qemu.ps1` çalıştırın.
4. QEMU penceresindeki UEFI konsolunda şu satırları görmeyi bekleyin:

```text
YVANO OS
Minimal Operating System
Kernel successfully started.
MVP Version 0.1.0
```

PowerShell terminalindeki seri çıktıda da aynı dört satır bulunmalıdır. Seri çıktı kernel'in `ExitBootServices` sonrasında COM1 üzerinden yazdığı mesajdır; bu, yalnızca bootloader'ın başlamasından daha güçlü bir kernel-handoff kanıtıdır.

## Test kapsamı ve sınırlar

- Derleme ve statik kontroller GitHub Actions üzerinde çalıştırılır.
- QEMU/OVMF testi GitHub Actions üzerinde sanal x86-64 UEFI makinesi başlatır ve COM1 çıktısını doğrular.
- Windows üzerindeki yerel QEMU testi ayrıca çalıştırılmalıdır.
- Fiziksel bilgisayar testi otomatik CI tarafından yapılamaz; USB üzerinden kullanıcı tarafından ayrıca doğrulanmalıdır.

## Beklenen çalışma davranışı

Kernel UEFI boot services'i kapattıktan sonra MVP kapsamında scheduler bulunmadığından CPU'yu `hlt` döngüsünde tutar. QEMU penceresi açık kalır; kapatmak sanal makineyi durdurur.
