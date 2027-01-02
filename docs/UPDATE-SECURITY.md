# YVANO OS Güncelleme Güvenliği ve Kurtarma

> **Dal kapsamı (MVP 0.3.2):** Bu dal 0.1.0–0.3.1 masaüstü temeli üzerine platform-core ağ/depolama modüllerini, QEMU e1000 + DHCP/ARP/DNS yolunu, primary IDE ATA PIO ve sınırlı FAT32 root işlemlerini, A/B boot-control kaydını ve Windows host-side USB güncelleyicisini ekler. Kernel içinden/Settings üzerinden otomatik güncelleme, TLS/HTTPS doğrulaması, USB HID ve fiziksel depolama sürücüleri tamamlanmış değildir.

## Üç farklı doğrulama katmanı

1. GitHub artifact attestation: Manifest ve ZIP'in izin verilen GitHub repository/workflow bağlamında üretildiğini doğrular.
2. SHA-256: İndirilen ZIP ve içindeki her payload dosyasının manifestte kayıtlı içerikle byte-byte aynı olduğunu doğrular.
3. Secure Boot Authenticode: Secure Boot USB'sine kopyalanacak YVANO bootloader ve kernel imajlarının o medyanın MOK sertifikasıyla imzalandığını doğrular.

Bunlar birbirinin yerine geçmez. Hash değeri, imzasız bir manifestin yayıncı kimliğini tek başına kanıtlamaz. Secure Boot imzası ise Release workflow provenance'ını doğrulamaz.

## Güvenli kaynak ve Release politikası

Güncelleyici yalnızca selimstone/yvano-os repository'sinin kararlı GitHub Release'lerini kabul eder. Taslak ve prerelease reddedilir. Manifest repository, tag, sürüm, mimari, firmware, kanal, minimum desteklenen sürüm ve beklenen indirme adresiyle eşleşmelidir. Paket adı ve payload yolları sabit allowlist ile denetlenir. Beklenmeyen ZIP girdileri ve traversal benzeri yollar reddedilir.

Attestation kontrolünde GitHub CLI 2.49.0 veya üzeri ve doğru GitHub CLI oturumu gerekir. Kontrol başarısızsa USB'ye yazılmaz.

## Secure Boot davranışı

Mevcut güven zinciri:
- Microsoft imzalı shim: EFI/BOOT/BOOTX64.EFI
- Fedora imzalı MokManager: EFI/BOOT/mmx64.efi
- Yerel MOK ile imzalı YVANO bootloader: EFI/BOOT/grubx64.efi
- Yerel MOK ile imzalı YVANO kernel: EFI/BOOT/YVANO.EFI

USB updater shim, MokManager ve public MOK sertifikasına dokunmaz. MOK özel anahtarı USB'ye veya Git repository'sine koyulmaz; ilgili Windows kullanıcısının certificate store'unda bulunmalıdır. İki yeni YVANO EFI dosyası bu anahtarla yeniden imzalanır. Sertifika eşleşmez veya imza okunamazsa yazma işlemi başlamaz. Windows host aracı firmware içindeki MOK enrollment listesini güvenilir biçimde sorgulamaz; hedef bilgisayarda bu MOK daha önce enroll edilmiş olmalıdır. Enroll edilmediyse ilk sonraki açılışta shim/MokManager üzerinden public YVANO-MOK.cer anahtarı enroll edilmelidir.

## USB koruma kontrolleri

Güncelleyici:
- Sürücünün gerçek Disk BusType değerinin USB olmasını ister.
- Boot/system disklerini reddeder.
- FAT32 dosya sistemini ve beklenen EFI/BOOT yapısını ister.
- Mevcut sürümü YVANO.VERSION dosyasından okur; 3.0 gibi eski medya için kullanıcıdan açık değer ister.
- Downgrade ve aynı sürümün yeniden uygulanmasını engeller.
- Yeterli boş alanı denetler.
- USB'yi biçimlendirmez.
- Sadece YVANO bootloader, kernel ve sürüm marker dosyalarını değiştirir.

## Yedekleme ve kurtarma sınırı

Güncelleme öncesinde değiştirilecek EFI dosyaları USB'deki YVANO-UPDATE-BACKUPS klasörüne kopyalanır. İşlem sırasında hata yakalanırsa script yedekleri geri yüklemeyi dener. Geri yükleme de başarısızsa yedek klasörünün yeri hata mesajında gösterilir.

Bu bir A/B veya atomik güncelleme değildir. USB çıkarılırsa veya güç kesilirse rollback kodunun çalışması mümkün olmayabilir. Bu nedenle:
- Güncelleme sırasında USB'yi çıkarmayın.
- Bilgisayarı kapatmayın.
- Kritik medyada önce tam USB yedeği alın.
- Gerçek kullanıcı medyasından önce ayrı test USB'sinde doğrulayın.
- Başarısız önyüklemede yedek klasöründeki önceki EFI dosyalarını Windows'tan manuel geri kopyalayın.

Gelecekte gerçek atomik kurtarma için A/B EFI/system slot, boot-attempt sayacı ve başarılı açılış onayı gerekir. Mevcut kernel bunları sağlayacak kalıcı storage ve boot manager altyapısına sahip değildir.

Manifestteki `critical` alanı tek başına güven kararı değildir. Güncelleme kritik olarak işaretlense bile repository/workflow attestation, ZIP ve payload SHA-256 doğrulaması, Secure Boot MOK imza kontrolü ve USB hedef korumaları aynen uygulanır. UI ileride kritik güncellemeyi görsel olarak önceliklendirebilir; güvenlik kontrollerini atlayamaz.
