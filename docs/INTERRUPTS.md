# YVANO OS — GDT, IDT ve Kesmeler

> **Dal kapsamı (MVP 0.3.2):** Bu dal 0.1.0–0.3.1 masaüstü temeli üzerine platform-core ağ/depolama modüllerini, QEMU e1000 + DHCP/ARP/DNS yolunu, primary IDE ATA PIO ve sınırlı FAT32 root işlemlerini, A/B boot-control kaydını ve Windows host-side USB güncelleyicisini ekler. Kernel içinden/Settings üzerinden otomatik güncelleme, TLS/HTTPS doğrulaması, USB HID ve fiziksel depolama sürücüleri tamamlanmış değildir.

## Mevcut uygulama

Kernel, UEFI Boot Services kapandıktan ve COM1 seri tanılama açıldıktan sonra:

- Null, ring-0 64-bit code ve ring-0 data segmentlerinden oluşan küçük bir GDT yükler.
- Code segmentini far return ile yeniden yükler; DS/ES/SS segmentlerini kernel data selector değerine geçirir.
- 256 girişli bir IDT kurar.
- Her IDT girişini aynı fail-safe halt stub'ına yönlendirir.
- Kesmeleri `cli` ile kapalı tutar; `sti` çağrısı yapılmaz.

QEMU seri çıktısındaki `GDT/IDT initialization: PASS` satırı kurulum fonksiyonunun tamamlandığını gösterir.

## Bilinen sınırlar

Bu, tam exception veya interrupt yönetimi değildir:
- Exception vektör numarası ve hata kodu çözülmez.
- Page fault adresi (CR2) kaydedilmez.
- Handler CPU'yu kalıcı olarak durdurur.
- PIC/APIC yapılandırması ve IRQ yönlendirme yoktur.
- Timer interrupt ve scheduler yoktur.
- NMI gelirse fail-safe stub CPU'yu durdurur.

Böylece bilinmeyen firmware handler'ına geri dönülmez; ancak hata ayıklama ve kesme işleme altyapısı sonraki aşamadır.
