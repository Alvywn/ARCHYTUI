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

## Diagnostik opt-in `--debug-smart`

Diagnostik tidak aktif secara default. Tutup ARCHYT yang sedang berjalan lebih dulu, lalu jalankan `archyt.exe --debug-smart` dari terminal atau ubah shortcut sementara untuk menambahkan argumen tersebut. `--safe-mode` menonaktifkan diagnostik walaupun kedua flag diberikan. Entri bertag `smart:` ditulis ke `%APPDATA%\ARCHYT\archyt.log`; bila `NACRE_CONFIG_DIR` dipakai, gunakan `archyt.log` pada direktori itu. Maksimal 200 entri Smart per proses. Setelah itu logging Smart berhenti hingga proses berikutnya.

### Langkah reproduksi

1. Jalankan ARCHYT dengan `--debug-smart`, pastikan Rail dan Visor memakai mode Pintar, lalu buka browser dan maksimalkan jendelanya.
2. Catat apakah browser mencapai tepi fisik monitor atau berhenti pada area kerja; ulangi dengan restore, video fullscreen (F11), dan bila relevan aplikasi berbingkai kustom.
3. Tutup aplikasi secara normal setelah reproduksi. Ambil `archyt.log`; cari `smart: decision`, `animation`, `snapshot`, `appbar-state`, dan `appbar-workarea`. Jangan sertakan log ke laporan publik tanpa memeriksa path `exe` karena dapat memuat nama akun atau lokasi instalasi.

### Membaca entri

- `decision` mencatat bar, mode Rail/Visor/Deck, `rcMonitor`, `rcWork`, selisih tiap sisi, metadata foreground dan kandidat yang dipakai evaluator (class, exe, rect, `IsZoomed`, `IsIconic`, style, caption/thickframe), hasil evaluator mentah, hasil overlap efektif yang dipakai bar, alasan klasifikasi, dan `should_hide`.
- `fullscreen`, `captioned-maximized`, `zoomed-no-caption`, dan `custom-frame-maximized-heuristic` adalah label diagnostik. Label custom-frame adalah heuristik: frame yang meliputi `rcWork` saat `IsZoomed=false` tidak membuktikan aplikasi memang berada dalam status maximize.
- `animation ... hide-start` dan `hide-finished` menunjukkan awal perubahan dan waktu timer diagnostik yang menandai akhir perkiraan animasi 90 ms. Timer Windows dapat terlambat; ini bukan callback selesai dari Composition API.
- `appbar-state` mencatat handle slot TOP/BOTTOM yang dicatat ARCHYT. Slot BOTTOM menunjukkan reservasi Deck bila Deck menjadi pemiliknya; `taskbar_hidden` adalah status hide taskbar. Taskbar Windows dikelola Shell, bukan registrasi appbar ARCHYT.
- `appbar-workarea`, `snapshot`, dan event `WM_SETTINGCHANGE` mencatat persegi monitor serta work area setelah start, perubahan posisi/registrasi appbar, broadcast setting, serta perubahan display/DPI.

Contoh format (nilai contoh, bukan hasil uji desktop):

```text
1733200000123 pid=1234 smart: decision bar=Rail rail=Smart/reserve:false visor=Smart/reserve:false deck=AutoHide/enabled:true/appbar:false rcMonitor=0,0,1920,1080 rcWork=0,40,1920,1040 work_delta=L0 R0 T40 B40 source=foreground raw_overlap=false raw_fullscreen=false effective_overlap=false effective_fullscreen=false class=custom-frame-maximized-heuristic reason="bar_intersection=false" should_hide=false forced_off=false foreground=[hwnd=0x123,pid=5678,class="ExampleWindow",exe="C:\\Apps\\example.exe",rect=0,40,1920,1040,IsZoomed=false,IsIconic=false,style=0x0,caption=false,thickframe=false,exstyle=0x0] evaluated=[...]
```

`evaluate_on_diagnostic` mengulang pemeriksaan yang sama untuk mengambil metadata; hasilnya hanya dicatat dan tidak menjadi input keputusan. Klasifikasi diagnostik pure di `nacre-core::smart_diag` diuji untuk fullscreen penuh, jendela maximized bercaption, zoomed tanpa caption, dan frame kustom yang memenuhi work area.
