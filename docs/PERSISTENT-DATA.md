# YVANO OS — Kalıcı veri deposu

## Tasarım

Kalıcı veri katmanı, `crates/platform-core/src/persistence.rs` içindeki `PersistentStore` üzerinden FAT32 kök dizinine kayıt yazar. Yalnızca volume label tam olarak `YVANO DATA` olduğunda mount işlemi başarılı olur; başka bir etiket için yazma API'si sunulmaz. Bu, masaüstü EFI bölümü ve kullanıcının diğer dosya sistemlerine otomatik yazmayı engelleyen açık bir opt-in sınırıdır.

- FAT32 512-byte sektör, legacy MBR FAT32 primary partition (0x0B/0x0C) veya başlangıç LBA 0 superfloppy.
- 16 bağımsız slot; her slot iki adet 32 KiB bank dosyası kullanır.
- Payload sınırı 32,744 bayt. Her kayıtta magic, generation ve CRC-32 bulunur.
- Save işlemi en eski/eksik bankayı günceller ve yeni bankayı geri okuyup doğrular.
- Kernel slot 0'da açılış sayacını, slot 1'de Dosya Yöneticisi RAMFS anlık görüntüsünü saklar. Dosya oluşturma, düzenleme, yeniden adlandırma, kopyalama, taşıma ve silme işlemlerinden sonra snapshot kaydedilir; açılışta doğrulanarak geri yüklenir. Snapshot biçimi `YVFS0001` sürüm imzası, sınır kontrolleri ve ebeveyn dizin doğrulaması kullanır. Kullanıcı hesabı, parola ve profil fotoğrafı henüz bu depoya bağlanmamıştır.

## Donanım ve güvenilirlik sınırları

Şu anda yalnızca primary IDE master, ATA PIO, LBA28 desteklenir. GPT partition discovery, AHCI, NVMe, SATA native-mode, USB mass storage, LFN, alt dizin ve journaling yoktur. Banka dönüşümü bir önceki geçerli kaydı korumaya yardımcı olur; FAT kopyalarının veya dizin metadatasının güç kesilmesinde tamamen atomik olduğunu garanti etmez.

YVANO DATA hacmi ayrı bir veri diski/bölümü olarak hazırlanmalıdır. Otomatik biçimlendirme veya bölüm oluşturma yapılmaz. QEMU CI yalnızca geçici test diskini biçimlendirir ve aynı diski ikinci açılışta tekrar kullanarak kaydın kaldığını sınar. Gerçek cihaz testi ayrıca yapılmalıdır.
