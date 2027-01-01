# Changelog

## [0.2.0] — geliştirme aşaması (henüz yayın değil)

- Ring-0 GDT ve fail-safe IDT kurulur; maskable interrupts kapalı kalır ve tüm IDT vektörleri güvenli halt stub'ına yönlenir.
- UEFI GOP framebuffer adresi, boyutu, çözünürlüğü, stride ve piksel sırası Boot Services kapanmadan önce yakalanır.
- GOP protokolü ExitBootServices öncesinde bırakılır; sonrasında UEFI protokol çağrısı yapılmaz.
- Sınır kontrollü piksel ve dikdörtgen çizimi eklendi.
- Temel 5x7 bitmap metin çizimi eklendi.
- Kernel'den doğrudan framebuffer'a statik grafik doğrulama ekranı çizilir.
- Bu ara aşama etkileşimli masaüstü, native USB HID, pencere yöneticisi veya kalıcı dosya sistemi içermez.

## [0.1.0] — ilk UEFI MVP

- Rust UEFI bootloader, aynı EFI bölümündeki `\\EFI\\BOOT\\YVANO.EFI` kernel imajını bulup UEFI `LoadImage` / `StartImage` servisleriyle başlatır.
- Ayrı Rust `no_std` kernel EFI imajı eklendi.
- Kernel, açılış mesajını UEFI konsoluna yazar, UEFI Boot Services'i sonlandırır ve COM1 seri porta doğrulama mesajı gönderir.
- Kernel, MVP kapsamında scheduler bulunmadığı için `hlt` döngüsünde kalır.
- Windows PowerShell build ve QEMU başlatma betikleri eklendi.
- USB üzerinden, dahili diske dokunmadan deneme yönergesi eklendi.

0.1.0, masaüstü işletim sistemi veya kalıcı disk kurulum aracı değildir.
