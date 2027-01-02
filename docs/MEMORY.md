# YVANO OS — Bellek Yönetimi

> **Dal kapsamı (MVP 0.3.2):** Bu dal 0.1.0–0.3.1 masaüstü temeli üzerine platform-core ağ/depolama modüllerini, QEMU e1000 + DHCP/ARP/DNS yolunu, primary IDE ATA PIO ve sınırlı FAT32 root işlemlerini, A/B boot-control kaydını ve Windows host-side USB güncelleyicisini ekler. Kernel içinden/Settings üzerinden otomatik güncelleme, TLS/HTTPS doğrulaması, USB HID ve fiziksel depolama sürücüleri tamamlanmış değildir.

## Mevcut 0.2.0 geliştirme aşaması

Kernel, ExitBootServices sonrasında dönen son UEFI bellek haritasını okur. İlk fiziksel frame allocator yalnızca `EfiConventionalMemory` olarak bildirilen bölgeleri değerlendirir.

- Sayfa boyutu: 4 KiB.
- İlk 1 MiB adres alanı atlanır.
- En fazla 128 ayrı fiziksel bellek bölgesi tutulur.
- Her çağrı bir fiziksel frame adresi döndürür.
- Toplam, kullanılabilir ve tahsis edilmiş frame sayaçları tutulur.
- Bölge sayısı ayrıca raporlanır; sınırı aşan bölgeler güvenli şekilde atlanır.
- Loader, runtime, ACPI, MMIO ve diğer ayrılmış bölgeler serbest bellek sayılmaz.
- Frame allocator heap kullanmaz ve sabit boyutlu bir bölge dizisiyle çalışır.

## Açılış öz denetimi

QEMU seri çıktısında iki frame arka arkaya tahsis edilir. Öz denetim; adreslerin 4 KiB hizalı ve birbirinden farklı olmasını, tahsis sayacının iki artmasını ve kullanılabilir + tahsis edilmiş frame toplamının başlangıç toplamına eşit kalmasını doğrular.

Bu test frame içeriğine yazmaz; sayfa tablolarının kurulduğunu veya fiziksel adreslerin sanal adrese eşlendiğini kanıtlamaz.

## Güvenlik ve sınırlar

Bu aşamadaki allocator yalnızca fiziksel adres ayırır. Döndürdüğü adresi dereference etmez ve o fiziksel adresin sanal adres uzayında eşlendiğini varsaymaz. Kendi sayfa tablolarımız ve sanal bellek yöneticimiz henüz yoktur.

Bu nedenle bu kod henüz genel amaçlı heap allocator, sanal bellek yöneticisi veya tam fiziksel bellek yöneticisi değildir. Ayrılmış frame'ler henüz kernel heap'ine bağlanmaz ve serbest bırakma işlemi henüz uygulanmamıştır.

## Sonraki adımlar

1. UEFI bellek haritasının descriptor sürümünü ve bölgelerini doğrulamak.
2. Bootloader/kernel imajlarının kapladığı bölgeleri açıkça rezerve etmek.
3. CPU exception'larını güvenli şekilde yakalamak.
4. Kernel page table oluşturmak ve gerekli RAM/MMIO aralıklarını eşlemek.
5. Frame allocator'a güvenli serbest bırakma ve sahiplik takibi eklemek.
6. Kernel heap allocator eklemek ve tahsis/serbest bırakma testleri yazmak.
