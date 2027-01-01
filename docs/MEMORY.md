# YVANO OS — Bellek Yönetimi

## Mevcut 0.2.0 geliştirme aşaması

Kernel, ExitBootServices sonrasında dönen son UEFI bellek haritasını okur. İlk fiziksel frame allocator yalnızca `EfiConventionalMemory` olarak bildirilen bölgeleri değerlendirir.

- Sayfa boyutu: 4 KiB.
- İlk 1 MiB adres alanı atlanır.
- En fazla 128 ayrı fiziksel bellek bölgesi tutulur.
- Her çağrı bir fiziksel frame adresi döndürür.
- Loader, runtime, ACPI, MMIO ve diğer ayrılmış bölgeler serbest bellek sayılmaz.
- Frame allocator heap kullanmaz ve sabit boyutlu bir bölge dizisiyle çalışır.

## Güvenlik ve sınırlar

Bu aşamadaki allocator yalnızca fiziksel adres ayırır. Döndürdüğü adresi dereference etmez ve o fiziksel adresin sanal adres uzayında eşlendiğini varsaymaz. Kendi sayfa tablolarımız ve sanal bellek yöneticimiz henüz yoktur.

Bu nedenle bu kod henüz genel amaçlı heap allocator, sanal bellek yöneticisi veya tam fiziksel bellek yöneticisi değildir. Ayrılmış frame'ler henüz kernel heap'ine bağlanmaz.

## Sonraki adımlar

1. UEFI bellek haritasının descriptor sürümünü ve bölgelerini doğrulamak.
2. Bootloader/kernel imajlarının kapladığı bölgeleri açıkça rezerve etmek.
3. GDT ve IDT kurmak; CPU exception'larını güvenli şekilde yakalamak.
4. Kernel page table oluşturmak ve gerekli RAM/MMIO aralıklarını eşlemek.
5. Frame allocator'ı sanal bellek yöneticisiyle entegre etmek.
6. Kernel heap allocator eklemek ve tahsis/serbest bırakma testleri yazmak.

QEMU seri çıktısındaki frame sayısı ve ilk frame tahsis denemesi, yalnızca allocator metadata yolunu doğrular; fiziksel frame içeriğine yazma testi değildir.
