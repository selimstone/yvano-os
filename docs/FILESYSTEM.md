# YVANO OS — Dosya Sistemi Durumu

> **Dal kapsamı (MVP 0.2.0):** Bu dal, 0.1.0 UEFI tabanı üzerine GOP framebuffer masaüstü prototipini, PS/2 polling girişini, Başlat menüsünü ve pencere yöneticisini ekler. Inter/RTC/RAMFS File Manager, 0.3.x güncelleme altyapısı, USB HID ve kalıcı depolama bu dalda yoktur.

## Mevcut durum

YVANO OS 0.1.0 kernel'i kendi dosya sistemi sürücüsüne sahip değildir. Bootloader, kernel imajını bulmak için UEFI SimpleFileSystem hizmetini kullanır. Bu yalnızca UEFI boot aşamasında dosya yükleme yoludur; kernel'in kendi FAT32 sürücüsü veya yazılabilir kalıcı depolama katmanı değildir.

0.2.0 grafik geliştirme dalında da kernel FAT32 mount etmez, dosya oluşturmaz, dosya silmez veya dosya kaydetmez.

| Özellik | Durum |
|---|---|
| UEFI boot dosyası okuma | Mevcut |
| Kernel içinden block device | Yok |
| GPT/MBR bölüm keşfi | Yok |
| USB Mass Storage BOT | Yok |
| FAT32 okuma | Yok |
| FAT32 yazma | Yok |
| Dizin listeleme ve gezinme | Yok |
| Dosya oluşturma/silme/yeniden adlandırma | Yok |
| Yeniden başlatma sonrası veri kalıcılığı | Test edilmedi / desteklenmiyor |

## Hedef mimari

1. Block-device trait: sektör boyutu, sektör sayısı, read/write.
2. USB xHCI ve USB Mass Storage Bulk-Only Transport.
3. SCSI komutları: INQUIRY, TEST UNIT READY, READ CAPACITY, READ(10), WRITE(10).
4. MBR/GPT bölüm tablosu keşfi ve FAT32 bölüm doğrulama.
5. FAT32 BPB, FAT zinciri, dizin girdileri ve uzun dosya adları için kontrollü okuma.
6. Yazma işlemlerinde FAT kopyaları, dizin güncellemeleri ve hata durumlarını tutarlı yönetme.
7. QEMU disk imajında dosya oluşturma, yeniden başlatma ve içeriği tekrar okuma testi.

## Güvenlik sınırı

Geliştirme aşamasında Windows'un dahili diski otomatik bağlanmayacak veya yazılmayacak. Kalıcı yazma testleri yalnızca ayrı QEMU disk imajı ve açıkça seçilmiş test USB belleği üzerinde yapılacak. Fiziksel USB testi, doğru aygıtın kullanıcı tarafından seçilmesini gerektirir.
