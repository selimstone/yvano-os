# YVANO OS Hardware Core

## Amaç ve sınır

Hardware Core, firmware/bus discovery ile aygıt sürücülerini birbirinden ayırır. Keşif katmanı ham donanım kimliklerini ve bus konumlarını toplar; platform-core bu kayıtları sabit kapasiteli, sürücüden bağımsız bir envantere dönüştürür. Sınıflandırma veya driver-candidate eşleştirmesi tek başına aygıtı başlatmaz.

## ACPI firmware discovery

- `kernel/src/hardware.rs`, UEFI System Configuration Table içindeki ACPI 2.0 GUID'ini tercih eder; yoksa ACPI 1.0 girdisini arar.
- `crates/platform-core/src/acpi.rs`, RSDP, RSDT/XSDT, SDT, MCFG ve MADT yapıları için sınırlandırılmış parser sağlar. İmzalar, uzunluklar, checksum'lar, ECAM bus aralıkları ve çakışmalar kontrol edilir.
- Firmware tabloları ExitBootServices öncesinde okunur. Geçersiz veya erişilemeyen alt tablolar sayılır ve atlanır; bozuk bir alt tablo bütün envanteri geçersiz kılmaz.
- MADT yalnızca topoloji metadata'sı olarak saklanır. AML yorumlayıcısı, APIC başlatma, interrupt routing ve ACPI güç yönetimi bu sürümün parçası değildir.

## PCI discovery

- MCFG bölgeleri mevcutsa PCIe ECAM üzerinden segment/bus/device/function taranır.
- Segment 0 için MCFG bölgesi bulunmuyorsa legacy x86 PCI Configuration Mechanism #1 (0xcf8/0xcfc) yedek olarak taranır.
- Paylaşılan `scan_pci_region` yalnızca kimlik, class/subclass/programming-interface ve header alanlarını okur. BAR, command register, bus mastering veya interrupt routing değiştirmez.
- Envanter 128 PCI function ile sınırlıdır; kapasite taşması `truncated` olarak raporlanır.
- Bilinmeyen vendor/device/class değerleri ham halleriyle korunur; bilinmeyen sınıflar `Other(code)` olarak tutulur.
- Driver candidate eşleştirmesi tam allowlist kullanır. QEMU Intel 82540EM (8086:100e) e1000 yolu mevcut sürücüyle eşleşir; eşleşmeyen aygıtlar için sürücü başlatılmaz.

## Güvenlik ve erişim varsayımları

1. Firmware tablosu imzaları, uzunluklar ve checksum'lar doğrulanmadan alanları kullanılmaz.
2. ACPI table pointer'ları UEFI config table'dan gelir; keşif ExitBootServices öncesinde yapılır.
3. ECAM MMIO şu an fiziksel adresin kernel'in doğrudan/identity-mapped adres alanında erişilebilir olmasını varsayar. Genel sanal bellek yöneticisi olmadığı için tüm firmware yerleşimleri garanti edilmez.
4. PCI config erişimi discovery aşamasında read-only'dir. Driver matching hiçbir register yazmaz.
5. Bilinmeyen donanım bilgileri atılmaz ve beklenmeyen sınıf kodları panic nedeni yapılmaz.

## Henüz bulunmayanlar

- ACPI AML yorumlayıcısı, APIC/IOAPIC initialization ve interrupt routing.
- Genel virtual memory manager, ECAM mapping service, IOMMU ve DMA isolation.
- PCI hotplug, MSI/MSI-X, PCI power management ve genel driver lifecycle manager.
- USB endpoint/HID/Mass Storage, AHCI, NVMe, Wi-Fi, pil/EC telemetrisi ve genel aygıt sürücüleri.
- Gerçek laptop donanımında doğrulama; CI'daki QEMU testleri sanal aygıtlar için kanıttır, fiziksel donanım uyumluluğu değildir.
