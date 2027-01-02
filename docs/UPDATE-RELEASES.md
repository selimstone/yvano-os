# YVANO OS Sürüm Paketleme ve GitHub Release Rehberi

Bu belge, tag tabanlı release sürecini ve kullanıcıya sunulan dosyaların kapsamını açıklar. Sürüm numarası `Cargo.toml` içindeki `[workspace.package].version` alanından okunur; kernel SBAT sürüm bilgisi, README, CHANGELOG ve durum belgeleri aynı sürümle uyumlu olmalıdır.

## Release dosyaları

Release workflow başarıyla tamamlandığında üç dosya yayımlar:

- `yvano-os-vX.Y.Z-uefi-update.zip`: Windows host tarafındaki USB güncelleyicisinin kullandığı yalnızca güncelleme payload'ı (bootloader EFI, kernel EFI ve `YVANO.VERSION`). Tam kurulum medyası değildir.
- `manifest.json`: paket boyutu, SHA-256 değerleri, payload metadata'sı, sürüm/uyumluluk bilgisi ve changelog alanları.
- `yvano-os-vX.Y.Z-uefi-boot-media.zip`: `EFI/BOOT` ve `EFI/YVANO/A` dizinlerini içeren, önceden FAT32 biçimlendirilmiş UEFI USB'nin köküne çıkarılabilen boot-media ağacı.

**Bu workflow ISO üretmez ve USB'yi biçimlendirmez.** Boot-media ZIP içindeki EFI imajları normal build çıktısıdır; Secure Boot imzalı kurulum imajı olarak sunulmaz. Secure Boot kullanımı için ayrı imzalama/MOK hazırlığı ve gerçek cihaz doğrulaması gerekir. Medya yalnızca uyumlu x86-64 UEFI ortamında denenmelidir.

## Release koşulları

`.github/workflows/release.yml` yalnızca `v*` tag push olayında çalışır. Workflow:

1. Tag'in `vMAJOR.MINOR.PATCH` biçimini doğrular.
2. Tag commit'inin `main` dalı geçmişinde olmasını zorunlu tutar; yalnızca geliştirme dalında kalan bir commit yayımlanamaz.
3. Tag sürümü ile Cargo workspace sürümünü karşılaştırır.
4. `scripts/build.ps1` ile UEFI boot medya ağacını üretir.
5. `New-UpdatePackage.ps1` ve `Test-UpdatePackage.ps1` ile update ZIP/manifest üretip hash ve içerik doğrulaması yapar.
6. Aynı build'in `build/esp` klasörünü boot-media ZIP'e paketler; gerekli EFI yollarını ve sürüm işaretçisini kontrol eder.
7. CHANGELOG içinden ilgili sürüm bölümünü Release açıklaması olarak alır.
8. Update ZIP, boot-media ZIP ve manifest için GitHub artifact attestation üretir.
9. Üç dosyayı GitHub Release asset'i olarak yayımlar.

## Yerel paket doğrulaması

Windows PowerShell'de depo kökünden:

```powershell
.\scripts\build.ps1
.\scripts\New-UpdatePackage.ps1 -Version 0.3.6 -OutputDirectory "dist" -MinimumSupportedVersion "0.3.0"
.\scripts\Test-UpdatePackage.ps1 -Version 0.3.6 -PackageDirectory "dist"
Compress-Archive -Path ".\build\esp\*" -DestinationPath ".\dist\yvano-os-v0.3.6-uefi-boot-media.zip" -CompressionLevel Optimal
```

Boot-media ZIP'in kökünde `EFI/BOOT/BOOTX64.EFI`, `EFI/BOOT/YVANO.EFI`, `EFI/BOOT/YVANO.VERSION` ve `EFI/YVANO/A/YVANO.EFI` bulunmalıdır. ZIP'i yeni ve ayrı bir FAT32 USB'nin kök dizinine çıkarın; mevcut EFI bölümünü, Windows diskini veya firmware anahtarlarını değiştirmeyin. Otomatik format/partition adımı bulunmaz.

## Yeni sürüm yayımlama kontrol listesi

- [ ] Cargo workspace ve SBAT sürüm işaretlerini güncelle.
- [ ] README, CHANGELOG ve durum/kurulum belgelerini gerçek kapsamla eşleştir.
- [ ] Minimum desteklenen sürümü bilinçli olarak belirle.
- [ ] Host testleri, Clippy, UEFI build, Secure Boot shim ve QEMU/OVMF testlerini geçir.
- [ ] Windows PowerShell build, package/manifest/hash, sanal FAT32 update/recovery testlerini geçir.
- [ ] Release dosyalarının ISO mu, update payload'ı mı, UEFI boot-media ZIP'i mi olduğunu açıklamada açıkça belirt.
- [ ] Değişiklikleri `main` dalına birleştir.
- [ ] Aynı `main` commit'ine `vX.Y.Z` etiketi koy.
- [ ] Release workflow'un başarılı olduğunu; üç asset'in ve attestations'ın oluştuğunu doğrula.
- [ ] Update ZIP için `gh attestation verify` doğrulamasını beklenen repository/workflow ile yap.
- [ ] Fiziksel USB/laptop ve Secure Boot testi yapılmadıysa release notlarında bunu açıkça belirt.

## Güvenlik ve doğrulama sınırları

Release workflow tag'in main üzerinde olmasını ve sürüm eşleşmesini zorunlu kılar. Artifact attestation, indirilen dosyanın beklenen GitHub repository/workflow tarafından üretildiğini doğrulamaya yardımcı olur; tek başına donanım uyumluluğu, kodun hatasızlığı veya Secure Boot imzası anlamına gelmez. Windows USB updater update ZIP ve manifest'i doğruladıktan sonra mevcut YVANO EFI dosyalarını yedekler ve değiştirir; bu bir kurulum aracı değildir.

File Manager snapshot kalıcılığı yalnızca ayrılmış FAT32 `YVANO DATA` hacmi ve legacy primary IDE LBA28 PIO yolunda çalışır. AHCI, NVMe, USB Mass Storage, Wi-Fi, pil telemetrisi, USB HID ve fiziksel laptop desteği Release tarafından vaat edilmez. Hesap kaydı API'si ilk açılış/login UI'sına bağlanmış tam bir hesap sistemi değildir.
