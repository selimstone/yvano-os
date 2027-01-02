# YVANO OS — GDT, IDT ve Kesmeler

> **Kapsam:** Güncel main, MVP 0.3.4 masaüstünü 0.1.0–0.3.2 çekirdek ve platform temeli üzerinde taşır. Bu belge, ilgili teknik alanın uygulama durumunu ve sınırlarını açıklar.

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
