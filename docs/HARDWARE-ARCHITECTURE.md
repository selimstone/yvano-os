# YVANO OS Hardware Core

## Amaç ve katman sınırı

Hardware Core, işletim sisteminin donanımı nasıl tanıdığını sürücülerin donanımı nasıl çalıştırdığından ayırır. Bus discovery katmanı ham kimlik ve konum bilgisi toplar. Hardware Core bu kayıtları sabit kapasiteli bir envantere dönüştürür, PCI sınıf kodlarını sınıflandırır ve yalnızca açıkça izin verilen tam kimlik eşleşmelerine sürücü adayı atar. Eşleştirme donanıta register yazmaz, BAR değiştirmez ve sürücü başlatmaz.

## İlk uygulanan katman

- kernel/src/pci.rs: x86 PCI Configuration Mechanism #1 üzerinden bus/device/function taraması. Yalnızca configuration-space okur.
- crates/platform-core/src/hardware.rs: no_std cihaz modeli, sınıflandırma, kapasite sınırı, bilinmeyen class-code koruması ve allowlist tabanlı driver matching.
- kernel/src/hardware.rs: PCI Discovery sonucunu platform-core envanter modeline bağlar.
- kernel/src/main.rs: cihaz kimliklerini COM1 seri günlüğüne yazar; yalnızca DriverId eşleşmesi olan e1000 aygıtını mevcut e1000 sürücüsüne iletir.

## Güvenlik ilkeleri

1. Bilinmeyen PCI vendor/device/class/subclass/programming-interface değerleri ham halleriyle saklanır.
2. Bilinmeyen sınıf kodları Other(code) olur; keşif aşaması bunları hata veya panic olarak ele almaz.
3. Sürücü adayları exact vendor ID, device ID, class ve subclass allowlist'iyle seçilir.
4. Driver matching yalnızca aday döndürür. Register erişimi ve DMA/Bus Master etkinleştirme sadece sürücünün kendi açık unsafe başlatma yolunda gerçekleşir.
5. Eşleşmeyen aygıtlara sürücü başlatma çağrısı yapılmaz. Başarısız driver init hata mesajı üretir; keşif aşaması durmaz.
6. Envanter 128 PCI işleviyle sınırlıdır; aşılırsa truncated bayrağı ve log kaydı üretilir.

## Genişletme planı

Sonraki bus provider'ları ACPI/MCFG, USB ve platform/firmware aygıtlarını aynı genel cihaz modeliyle envantere ekleyebilir. CPU ve RAM kaynak keşfi PCI aygıt sürücülerinden ayrı system-resource provider'ları olarak eklenmelidir. Depolama, Wi-Fi, batarya ve grafik sürücüleri yalnızca kimlik eşleştirmesi ve gerçek sürücü doğrulaması tamamlandıktan sonra desteklenen olarak işaretlenmelidir.

## Bilinen sınırlar

İlk aşama yalnızca PCI Configuration Mechanism #1 ile x86 PCI function enumeration yapar. PCIe ECAM, ACPI, USB endpoint discovery, PCI power management, MSI/MSI-X, IOMMU, DMA isolation, hotplug, class/vendor database metin isimleri ve genel driver lifecycle manager henüz yoktur. QEMU testleri sanal PCI bus üzerinde kanıt sağlar; gerçek laptop donanım testi yerine geçmez.
