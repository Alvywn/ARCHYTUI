# Inventaris mode Pintar: Rail dan Visor

## Status Langkah 1

**Dugaan utama tidak terbukti untuk mode Pintar.** Pada konfigurasi Smart, Rail dan Visor tidak meminta reservasi appbar. Jalur hide/show tidak mengirim `ABM_REMOVE`, tetapi karena appbar tidak terdaftar saat Smart aktif, tidak ada reservasi appbar milik bar Smart yang tertinggal untuk dilepas. Kode tetap memakai deteksi overlap jendela dan aturan visibilitas yang berbeda dari reservasi ruang kerja.

Ini adalah kesimpulan dari inspeksi kode, bukan reproduksi pada desktop Windows. Bila masalah layar terpotong terlihat saat Smart aktif, penyebabnya belum dapat dipastikan hanya dari bukti ini. Reservasi lain yang aktif (misalnya Dock dengan opsi appbar, bar yang masih Fixed, atau appbar aplikasi lain) dapat tetap membatasi `rcWork` monitor.

## Rail (menubar)

- Inisialisasi di `crates/app/src/menubar.rs` membaca `menubar_behavior`. Bar meminta reservasi atas hanya jika `Behavior::reserves()` bernilai benar.
- `crates/core/src/settings.rs`: `Behavior::reserves()` hanya benar untuk `Fixed`. `Smart` memetakan ke `Mode::AutoHide` dan tidak memesan ruang. Tes kebijakan setelan memeriksa `Fixed` benar-benar reserve, sedangkan `Overlay` dan `Smart` tidak.
- Pergantian preferensi menjalankan `apply_behavior()`. Jika status reserve berubah, Rail memanggil `reserve_top_on(...)` atau `release_top()`. Penghapusan Rail karena dinonaktifkan atau dibuat ulang untuk monitor/DPI juga memanggil `release_top()`.
- Smart menyembunyikan Rail bila `should_hide(Mode::AutoHide, inputs)` benar. `overlap::evaluate_on` menganggap jendela `IsZoomed` sebagai overlap; fullscreen dikenali bila frame menutupi monitor dan bukan jendela maximized bercaption. Pengecekan dipicu oleh perubahan foreground/jendela serta timer aplikasi.
- Hide menggeser Rail keluar, lalu timer menyembunyikan HWND setelah 450 ms. Jalur ini tidak mengubah status appbar.

## Visor

- Saat dibuat dan saat preferensi diterapkan, Visor meminta appbar atas hanya jika `s.notch.reserves()` benar, Visor aktif, dan Rail tidak sedang memesan appbar.
- Ketika status reserve berubah, `set_reserved(true)` memakai `reserve_top_on(...)`; `set_reserved(false)` memakai `release_top()`.
- Dalam mode Smart, preferensi Visor tidak meminta reservasi tetap. Visor memakai `should_hide` dengan hasil overlap yang sama; perubahan jendela diproses melalui tracker dengan timer 150 ms. Hide menganimasikan isi ke atas dan menyembunyikan HWND setelah 550 ms. Hide/show tidak mengubah appbar.
- Rail dan Visor berbagi slot appbar atas (`TOP`) di platform. Kode Visor mencegah reservasi bersamaan ketika Rail sudah memesan sisi atas.

## Appbar dan work area

- `crates/platform/src/shell/appbar.rs` mengelola slot atomik TOP/BOTTOM. `reserve(...)` melakukan `ABM_REMOVE` untuk handle berbeda, lalu `ABM_NEW`, `ABM_QUERYPOS`, dan `ABM_SETPOS`. `release_top()`/`release_bottom()` mengirim `ABM_REMOVE` dan mengosongkan slot lokal.
- Aplikasi memanggil `release()` saat shutdown normal, handler kontrol, panic, dan startup mode aman. Jalur ini membersihkan pendaftaran pada jalur keluar teratur. Perilaku Windows setelah crash/kill paksa belum diverifikasi dalam sesi ini, jadi laporan ini tidak menganggapnya sebagai hasil uji.
- Microsoft mendefinisikan `ABM_REMOVE` sebagai pelepasan appbar sehingga sistem tidak lagi mencegah aplikasi lain memakai area tersebut ([ABM_REMOVE](https://learn.microsoft.com/en-us/windows/desktop/shell/abm-remove)). `GetMonitorInfo` menyediakan `rcWork` yang merepresentasikan work area monitor ([MONITORINFO](https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-monitorinfo)). Dengan demikian appbar yang tetap terdaftar dapat membatasi work area; tetapi inspeksi ini tidak menemukan pendaftaran Rail/Visor saat keduanya berada di Smart.
- Windows dapat menata ukuran/posisi jendela maximized berdasarkan monitor dan work area. Perilaku serta waktunya untuk setiap aplikasi pihak ketiga setelah perubahan appbar tidak diverifikasi di sesi ini; perlu uji manual dengan jendela yang benar-benar maximized.

## Batas bukti dan langkah selanjutnya

Belum dijalankan uji desktop untuk browser, Steam, Explorer, fullscreen video/game, beberapa monitor, sleep/resume, DPI, atau kill proses saat bar tersembunyi. Langkah 2 tidak boleh langsung menerapkan pelepasan appbar pada Smart sebelum kondisi yang mereproduksi masalah ditemukan; saat ini pelepasan itu tidak punya reservasi Smart untuk dilepas. Sumber yang perlu ditelusuri berikutnya adalah konfigurasi appbar lain pada monitor yang sama dan reproduksi ukuran frame/work area ketika laporan terjadi.

## File yang diperiksa

- `crates/app/src/menubar.rs`
- `crates/app/src/notch/mod.rs`
- `crates/platform/src/shell/appbar.rs`
- `crates/platform/src/wins/overlap.rs`
- `crates/core/src/settings.rs`
- `crates/core/src/visibility/policy.rs`
- `crates/app/src/dock/mod.rs` (pemeriksaan awal kemungkinan reservasi Dock)
- `crates/app/src/main.rs` (pemulihan appbar saat keluar/mode aman)
