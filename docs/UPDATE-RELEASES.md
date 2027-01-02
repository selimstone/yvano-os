# YVANO OS Sürüm Paketleme ve GitHub Release Rehberi

> **Kapsam:** Bu belge, MVP 0.3.2'de geliştirilen host-side update altyapısını main / MVP 0.3.4 içindeki güncel durumuyla açıklar.

## Sürüm kaynakları

Sürüm numarası Cargo.toml dosyasındaki [workspace.package] version alanından okunur. UEFI bootloader ve kernel içindeki SBAT metadata sürümü de aynı sürüme göre güncellenmelidir. README, CHANGELOG ve ilgili durum belgeleri gerçek tamamlanma durumunu yansıtmalıdır.

## Yerel paket doğrulaması

Windows PowerShell'de depo kökünden:

    .\scripts\build.ps1
    .\scripts\New-UpdatePackage.ps1 -Version 0.3.4 -MinimumSupportedVersion 0.3.0
    .\scripts\Test-UpdatePackage.ps1 -Version 0.3.4

İlk komut UEFI imajlarını build klasörüne kopyalar ve EFI/BOOT/YVANO.VERSION üretir. İkinci komut sadece dolu ve mevcut iki EFI artifact'ını paketler; dosya boyutları ve SHA-256 değerleriyle manifest üretir. Üçüncü komut ZIP girişlerini, sürümü, manifest değerlerini ve payload hash'lerini yeniden okuyarak doğrular.

Paket:
- yvano-os-vX.Y.Z-uefi-update.zip
- manifest.json

ZIP yalnızca payload/yvano-bootloader.efi, payload/yvano-kernel.efi ve payload/YVANO.VERSION içerir. Secure Boot shim'i veya özel anahtar içermez.

## Release workflow

.github/workflows/release.yml yalnızca v* tag push olayında çalışır. Workflow:
1. Tag'in vMAJOR.MINOR.PATCH biçimini kontrol eder.
2. Tag commit'inin main dalı geçmişinde olduğunu kontrol eder. Geliştirme dalındaki bir commit doğrudan yayımlanamaz.
3. Tag sürümünün Cargo workspace sürümüyle eşleşmesini denetler.
4. x86_64-unknown-uefi için release bootloader ve kernel derler.
5. ZIP ve manifest üretir.
6. actions/attest@v4 ile ZIP ve manifest için GitHub artifact attestation üretir.
7. İki dosyayı ilgili GitHub Release asset'i olarak yayımlar.

0.3.1, 0.3.2 ve 0.3.4 değişiklikleri main dalına entegre edilmiştir. Workspace sürümü şu anda 0.3.4'tür; yeni bir Release hazırlamak için v0.3.4 etiketi main üzerindeki sürümle eşleşmelidir. Etiket henüz yayımlanmamışsa Release asset'lerinin var olduğu varsayılmamalıdır. Bu belge yayın akışını açıklar; CI'de paket üretimi ve yerel doğrulama, gerçek bir GitHub Release'in yayımlandığı anlamına gelmez.

## Yeni sürüm yayımlama kontrol listesi

- [ ] Cargo workspace sürümünü yeni semver değerine yükselt.
- [ ] Bootloader ve kernel SBAT version string değerlerini güncelle.
- [ ] CHANGELOG ve README durumunu güncelle.
- [ ] Minimum desteklenen sürümü bilinçli olarak seç.
- [ ] Build, package ve Test-UpdatePackage komutlarını çalıştır.
- [ ] PowerShell ve Rust CI testlerini geçir.
- [ ] Secure Boot USB şablonunu ve fiziksel test planını sürümle eşleştir.
- [ ] Değişiklikler main'e birleştirildikten sonra aynı commit'e vX.Y.Z tag'i koy.
- [ ] Release workflow'un başarılı olduğunu kontrol et.
- [ ] Release manifest ve ZIP asset'lerinin oluştuğunu doğrula.
- [ ] Windows USB updater üzerinde önce -WhatIf, sonra kontrollü test USB'sinde gerçek güncelleme yap.
- [ ] Gerçek USB ve fiziksel donanım testi yapılmadıysa release notlarında bu sınırı açıkça belirt.

## Yayın güvenliği

Release workflow yalnızca tagged source'un main üzerinde bulunmasını kabul eder. Workflow tarafından üretilen manifest ve ZIP GitHub artifact attestation ile ilişkilendirilir. Kullanıcı tarafında gh attestation verify, beklenen repository ve imzalayan workflow adıyla çalıştırılır. USB updater bunu dosya yazma işleminden önce uygular.

Paket manifestine `critical`, `compatibility` ve kategorili `changelog` alanları eklenmiştir. Varsayılan olarak 0.3.4 kritik olmayan güncelleme olarak işaretlenir. Güvenlik açısından kritik bir sürüm hazırlarken `-Critical $true` parametresi kullanılabilir. Sürüm notlarını değiştirmek için `-Features`, `-Fixes` ve `-SecurityNotes` dizi parametreleri verilir. Bu alanlar Release asset'ine konan manifestte yer alır; GitHub Release açıklaması için ayrıca insan tarafından okunabilir not hazırlanmalıdır.
