# Laporan Pengerjaan ARCHYT 0.4.x

Laporan ini merangkum pekerjaan bertahap sesuai permintaan proyek. Versi aplikasi tidak dinaikkan ke 0.5.0.

## Ringkasan status

| Langkah | Status | Ringkasan |
| --- | --- | --- |
| 1. Mode aman dan pemulihan | Selesai | Menambahkan alat pemulihan di Settings dan flag `--safe-mode`. |
| 2. Toggle sistem Quick Panel | Sebagian | API publik yang diperlukan tidak dapat digunakan dalam model distribusi saat ini; kontrol tetap membuka Windows Settings dan diberi label yang jelas. |
| 3. Pusat notifikasi | Tidak layak saat ini | `UserNotificationListener` mensyaratkan capability manifest paket, sementara ARCHYT merupakan executable unpackaged. Implementasi dilewati sesuai instruksi. |
| 4a. Inventaris dan abstraksi monitor | Selesai | Mencatat asumsi layar utama dan menambah inventaris monitor Windows serta geometri murni. |
| 4b. Perubahan layar dan DPI | Implementasi selesai; perlu uji manual | Menambahkan debounce pesan perubahan, sinkronisasi appbar/taskbar, dan pemulihan jendela ARCHYT yang nyaris di luar layar. |
| 4c. Rail dan Visor | Sebagian | Monitor utama/terpilih tersedia; mode Rail di semua monitor memerlukan refaktor state multi-window. |
| 4d. Deck | Implementasi tersedia; perlu uji manual | Monitor utama/terpilih atau ikuti kursor untuk Smart/Overlay; taskbar dan guard tetap berlaku untuk semua monitor. |
| 4e. Widgets, overlay | Sebagian besar diimplementasikan; perlu uji manual | Routing monitor untuk Quick Search, HUD, Screen Corners, dan widget; skala widget per-monitor DPI belum tervalidasi. |
| 4f. Scene dan Overview | Selesai dengan pembatasan | Scene dinonaktifkan pada konfigurasi multi-monitor; Overview dibatasi ke monitor utama. |
| Kenyamanan harian 1. World Clock DST | Selesai | Zona IANA mengikuti DST Windows; `widgets.txt` lama tetap terbaca. |
| Kenyamanan harian 2. Aksi Screen Corners/Quick Search | Sebagian | Snap aktif-window dan validasi URL tersedia; konfigurasi skrip dan layout bernama belum tersedia. |
| Bagian B. Ekspor/impor setelan | Selesai implementasi; uji manual diperlukan | Bundle `.archyt` berversi, validasi ketat, pratinjau, konfirmasi path Rail, dan backup sebelum impor. |

## Langkah 1 — Mode aman dan pemulihan

**Status: Selesai.** Commit: `3b57402 feat(recovery): add manual recovery tools and safe mode`.

Settings kini memiliki halaman Pemulihan dengan tombol untuk memulihkan jendela/taskbar/ikon desktop, mereset layout setelah membuat backup `*.bak`, melihat versi dan status guard, membaca hingga 50 baris log terakhir, menyalin diagnosis, serta membuka folder data.

Flag `--safe-mode` memuat Rail, Visor, dan Deck tanpa Scene, animasi jendela, hook global, dan overlay opsional lainnya. Taskbar tetap terlihat. Pemulihan juga dapat memberi tahu aplikasi yang masih berjalan; guard menulis PID sementara agar halaman diagnosis dapat menunjukkan statusnya.

Dokumentasi diperbarui di `README.md` dan `docs/PANDUAN.md`. Tidak ada perubahan skema `settings.cfg`.

**Verifikasi otomatis:** `cargo check --workspace`, `cargo test --workspace`, dan `cargo build --release` lulus. Saat verifikasi ini, tes core: 200 lulus, 1 diabaikan; platform: 18 lulus, 1 diabaikan. `git diff --check` lulus. Clippy penuh gagal pada tiga error lama `approx_constant` di `nacre-core` (`symbols.rs` dan `trash.rs`); tidak ditemukan warning baru pada file recovery yang diubah.

**Belum diuji manual:** pemulihan dari kondisi jendela terparkir/taskbar atau ikon desktop tersembunyi, serta perilaku visual Safe Mode pada Windows nyata.

## Langkah 2 — Toggle sistem Quick Panel

**Status: Sebagian.** Commit: `2f43748 feat(control-center): clarify system settings controls`.

Studi kelayakan dicatat di [QUICK-PANEL-TOGGLE-FEASIBILITY.md](QUICK-PANEL-TOGGLE-FEASIBILITY.md) sebelum kode diubah.

| Kontrol | Hasil studi | Keputusan |
| --- | --- | --- |
| Focus | Tidak ditemukan API publik yang sesuai untuk mengubah atau membaca status Focus Windows. | Tetap membuka halaman Settings. |
| Hotspot | `NetworkOperatorTetheringManager` dapat mengontrol dan membaca status tethering, tetapi memerlukan capability `wiFiControl` pada manifest paket. ARCHYT tidak memiliki package manifest. | Tetap membuka halaman Settings. |
| Nearby Sharing | Tidak ditemukan API publik yang sesuai untuk mengubah atau membaca sakelar sistem. | Tetap membuka halaman Settings. |
| Airplane mode | `Windows.Devices.Radios.Radio` mengontrol radio individual, bukan status Airplane mode secara keseluruhan, dan namespace tersebut memerlukan capability `radios` di manifest paket. | Tetap membuka halaman Settings. |

Status pada kartu sedang/besar keempat kontrol kini menjelaskan **“Buka Pengaturan Windows” / “Open Windows Settings”**. Dokumentasi juga diperbarui di README dan panduan.

**Verifikasi otomatis:** `cargo check --workspace`, `cargo test --workspace`, `cargo build --release`, dan `git diff --check` lulus. Tes saat itu: core 200 lulus dan 1 diabaikan; platform 18 lulus dan 1 diabaikan. Clippy penuh tetap gagal pada tiga error lama `approx_constant` di `nacre-core`.

**Keputusan desain:** tidak menambahkan toggle langsung selama ARCHYT belum memiliki model package identity/capability yang dibutuhkan API tersebut. Perilaku Windows nyata belum diuji manual.

## Langkah 3 — Pusat notifikasi

**Status: Tidak layak untuk model distribusi saat ini; implementasi dilewati.** Tidak ada source code yang diubah untuk langkah ini.

`UserNotificationListener` adalah API publik untuk membaca, mengambil, dan menghapus notifikasi. Microsoft mensyaratkan capability `userNotificationListener` di manifest paket; executable ARCHYT saat ini unpackaged dan tidak memiliki package manifest. API ini juga meminta izin eksplisit pengguna melalui UI thread, dan akses dapat dicabut lewat Windows Settings.

Referensi resmi:

- [Notification listener](https://learn.microsoft.com/en-us/windows/apps/develop/notifications/app-notifications/notification-listener)
- [App capability declarations](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/app-capability-declarations)
- [UserNotificationListener](https://learn.microsoft.com/en-us/uwp/api/windows.ui.notifications.management.usernotificationlistener?view=winrt-28000)

Sesuai instruksi, tab notifikasi, permintaan izin, riwayat, dan DND internal tidak dibuat. Langkah dilewati menuju 4a.

## Langkah 4a — Inventaris dan abstraksi monitor

**Status: Selesai.** Commit dokumentasi: `eb8bff3 docs(monitor): inventory primary-screen assumptions`. Commit kode: `1d97f5c feat(platform): add monitor inventory and geometry`.

Inventaris dan rencana dicatat sebelum source code diubah di [MULTI-MONITOR-INVENTORY.md](MULTI-MONITOR-INVENTORY.md). Dokumen itu mencantumkan asumsi monitor utama di Rail/Deck/Visor, Scene, widgets, HUD, Screen Corners, Quick Search, menu, taskbar, dan jalur pemulihan jendela.

Ditambahkan:

- `nacre-platform::monitor::Monitor` dengan handle Win32, batas layar, work area, DPI, status primary, dan nama perangkat.
- Enumerasi monitor memakai `EnumDisplayMonitors` dan `GetMonitorInfoW`; DPI memakai API Windows terdokumentasi dengan fallback 96 DPI jika gagal.
- Geometri murni di `nacre-core::monitor`: seleksi monitor berdasar titik, fallback primary, dan clamp jendela ke work area.
- Empat tes geometri yang mencakup koordinat negatif dan batas monitor.

Pada tahap ini pemanggil posisi UI belum dimigrasikan. Perilaku UI aktual pada banyak monitor belum diuji manual.

**Verifikasi otomatis:** `cargo check --workspace`, `cargo test --workspace`, `cargo build --release`, dan `git diff --check` lulus. Tes saat itu: core 204 lulus dan 1 diabaikan; platform 18 lulus dan 1 diabaikan. Clippy penuh tetap gagal pada error lama `approx_constant`.

## Langkah 4b — Perubahan layar dan DPI

**Status: Implementasi selesai; perlu uji manual.** Commit: `bac787e feat(monitor): recover windows after display changes`.

Main window tersembunyi kini menggabungkan pesan `WM_DISPLAYCHANGE` dan `WM_DPICHANGED` menggunakan timer debounce 750 ms. Dock dan Visor mempertahankan timer tata ulang 500 ms yang sudah ada dan memberi tahu main window; HUD serta jendela widget juga meneruskan pesan perubahan layar/DPI.

Setelah debounce, ARCHYT membaca ulang daftar monitor dan menyinkronkan appbar Deck. Jika taskbar sedang disembunyikan, ARCHYT menegakkan ulang status sembunyi pada semua taskbar. Jendela ARCHYT yang terlihat tetapi memiliki kurang dari 48×48 piksel terlihat pada monitor mana pun dipindahkan ke work area monitor utama. Hanya jendela milik proses ARCHYT yang diperiksa; jendela tersembunyi dan minimized dilewati. Jumlah jendela yang dipindahkan dicatat ke `archyt.log`.

Dokumentasi diperbarui di README, `docs/PANDUAN.md`, dan inventaris monitor.

**Verifikasi otomatis:** `cargo check --workspace`, `cargo test --workspace` (core 205 lulus, 1 diabaikan; platform 18 lulus, 1 diabaikan), `cargo build --release`, dan `git diff --check` lulus. Clippy untuk crate yang berubah lulus ketika lint lama `clippy::approx_constant` diizinkan. Tidak ditemukan warning baru pada jalur yang ditambahkan.

**Belum diuji manual:** cabut/pasang monitor, dua monitor dengan DPI berbeda, sleep/resume, serta pemulihan posisi jendela pada perangkat Windows nyata. Jendela yang tidak lagi cukup terlihat diarahkan ke monitor utama; pemilihan monitor per fitur belum tersedia.

## Langkah 4c - Rail dan Visor

**Status: Sebagian.** Pilihan monitor utama (bawaan) dan monitor terpilih kini disimpan di `settings.cfg`. Pemilih menampilkan nama perangkat yang tersambung; bila monitor terpilih hilang, Rail dan Visor fallback ke monitor utama. Geometri Rail, Visor, appbar, dan deteksi overlap memakai koordinat monitor, termasuk koordinat negatif.

Rail tetap satu window. Pilihan 'Semua monitor' belum disediakan karena Rail memakai satu state `Bar` global/thread-local dan callback yang diasumsikan satu HWND. Implementasi yang benar memerlukan pemisahan state dan routing event per monitor; pilihan UI tidak dibuat untuk menghindari konfigurasi semu.

File: `crates/core/src/settings.rs`, `crates/core/src/i18n.rs`, `crates/platform/src/monitor.rs`, `crates/platform/src/shell/appbar.rs`, `crates/platform/src/wins/overlap.rs`, `crates/app/src/settings_win.rs`, `crates/app/src/menubar.rs`, `crates/app/src/notch/mod.rs`, `README.md`, `docs/PANDUAN.md`.

## Langkah 4d - Deck

**Status: Implementasi tersedia; perlu uji manual.** Settings menyediakan monitor utama (bawaan), monitor terpilih, dan ikuti kursor untuk mode Smart/Overlay. Deck menghitung ukuran dan posisi dari work area monitor, memindahkan window ketika target monitor berubah, dan meresinkronkan appbar pada monitor tersebut. Jalur taskbar dan guard yang memulihkan seluruh taskbar utama/sekunder tetap memakai implementasi 4b.

Risiko: koordinat work area dan perilaku mengikuti kursor perlu diverifikasi pada Windows nyata, terutama saat perpindahan kursor antar layar beda DPI. Timer pengikut kursor memeriksa monitor setiap 120 ms ketika Deck tidak Fixed.

File utama: `crates/app/src/dock/mod.rs`, serta pengaturan dan terjemahan yang disebut di 4c.

## Langkah 4e - Widgets, Screen Corners, HUD, Quick Search

**Status: Sebagian besar implementasi selesai; perlu uji manual.** Quick Search dibuka pada monitor kursor. HUD volume/kecerahan ditampilkan di pojok kanan atas work area monitor kursor. Screen Corners dibuat di setiap monitor tersambung dan dibangun ulang setelah perubahan konfigurasi monitor. Posisi widget disimpan bersama nama perangkat monitor dalam `widgets.txt`; format lama tiga kolom tetap dapat dibaca dan dianggap berada di monitor utama. Ketika monitor yang menyimpan widget hilang, pemulihan posisi memindahkan widget ke monitor utama dan menyimpan nama perangkat aktual.

Risiko: widget manager masih menggunakan satu skala DPI bersama. Ukuran widget pada monitor dengan DPI berbeda belum dipastikan. Pemilihan monitor untuk widget memakai monitor di bawah kursor saat penambahan dan tujuan tempat widget dijatuhkan.

File: `crates/core/src/widgets.rs`, `crates/app/src/widgets.rs`, `crates/app/src/hotcorners.rs`, `crates/app/src/hud.rs`, `crates/app/src/spotlight.rs`, `crates/app/src/mainwin.rs`, `README.md`, `docs/PANDUAN.md`.

## Langkah 4f - Scene dan Overview

**Status: Selesai dengan pembatasan konservatif.** Commit: `0fb614a fix(stage): disable scene on multi-monitor setups`. Scene dinonaktifkan saat konfigurasi multi-monitor agar jendela monitor lain tidak diparkir. Overview hanya menampilkan jendela pada monitor utama dan ditutup saat konfigurasi monitor berubah.

## Verifikasi 4c-4e

**Otomatis:** `cargo check --workspace` lulus; `cargo test --workspace` lulus (app 10, core 206, platform 18; core 1 dan platform 1 diabaikan); `cargo build --release` lulus; `git diff --check` lulus. Build menampilkan warning workspace/core/app yang sudah ada, termasuk import/field mati di app. Skrip `installer/build-installer.ps1` lulus, termasuk pemeriksaan bahwa binary tidak memuat path lokal atau nama pengguna; Inno Setup menghasilkan installer dan ZIP versi 0.4.1.

**Perlu uji manual:** satu monitor dan dua monitor beda DPI; pilih monitor kedua lalu cabut; pindahkan kursor lintas layar dalam mode Smart/Overlay; widget fallback setelah monitor dicabut; Screen Corners di tiap sudut; HUD dan Quick Search pada monitor kedua; sleep/resume; pemulihan taskbar ketika guard menangani proses yang berhenti. Perilaku Windows nyata belum diuji.

## Pekerjaan tersisa

- 4c mode Rail di semua monitor membutuhkan refaktor multi-window/state; pilihan belum ditambahkan.
- DPI widget per-monitor masih perlu desain dan validasi.
- Checklist umum langkah sebelumnya: pemulihan jendela terparkir, Safe Mode, dan kontrol sistem yang membuka Settings.

Versi aplikasi tetap 0.4.x.


## Kenyamanan harian - Langkah 1: World Clock dengan DST

**Status: Selesai.** Studi kelayakan dicatat di [`WORLD-CLOCK-FEASIBILITY.md`](WORLD-CLOCK-FEASIBILITY.md). Dipilih `Windows.Globalization.Calendar`: dokumentasi Microsoft menyatakan ID zona waktu IANA diterima langsung, dan API ini mengembalikan komponen kalender serta status DST. Ini menghindari mapping IANA-ke-Windows dan tidak menambah dependensi crate atau sumber jaringan.

Katalog zona di `nacre-core` memakai ID IANA, label dua bahasa, urutan terlokalisasi, pemetaan nama lama, aritmetika UTC, dan format offset `+HH:MM`. Zona lama yang terlihat di widget tetap dipertahankan: Jakarta, Singapura, Tokyo, dan Dubai. Format posisi di `widgets.txt` tidak berubah. Windows Calendar disimpan per ID pada thread pemanggil, sehingga hands memakai data DST zona aktual tanpa aktivasi ulang setiap detik.

File diubah: `crates/core/src/widgets.rs`, `crates/core/src/i18n.rs`, `crates/platform/src/time.rs`, `crates/platform/src/timezone.rs`, `crates/platform/src/lib.rs`, `crates/platform/Cargo.toml`, `crates/app/src/widgets.rs`, `README.md`, `docs/PANDUAN.md`, dan `docs/WORLD-CLOCK-FEASIBILITY.md`.

Commit: `1377083 feat(widgets): use IANA time zones for world clock`.

**Verifikasi otomatis:** `cargo check --workspace` lulus; `cargo test --workspace` lulus (app 10, core 209, platform 19; core 1 dan platform 1 diabaikan); `cargo build --release` lulus; `cargo clippy -p nacre-core -p nacre-platform -p nacre-app --all-targets -- -A clippy::approx_constant` selesai. Ada warning lama di workspace, core, dan app; tidak ada warning yang berasal dari kode baru zona waktu. Unit test platform memakai tanggal UTC tetap dan API Calendar Windows untuk transisi London 2026-03-29 00:59/01:00 UTC, New York 2026-03-08 06:59/07:00 UTC, Jakarta, Kolkata (+05:30), dan Kathmandu (+05:45). Tes core juga memeriksa kalender UTC, sorting/label, offset pecahan, serta pemetaan nama lama.

**Perlu uji manual:** tampilkan widget World Clock dan pastikan label/jam terbaca; bandingkan satu zona DST dengan jam Windows di sekitar perubahan DST aktual. Unit test memverifikasi konversi API pada timestamp tetap, tetapi tampilan aplikasi belum diklik manual. Aturan zona yang tersedia mengikuti database Windows yang terpasang.

## Kenyamanan harian - Langkah 2: Screen Corners dan Quick Search

**Status: Sebagian.** Aksi snap kiri, kanan, maksimum pada work area, dan tengah ditambahkan ke rotasi Screen Corners serta daftar Actions di Quick Search. Perhitungan geometri murni di `nacre-core` mencakup work area monitor dengan koordinat negatif. Implementasi Win32 menggunakan monitor tempat jendela foreground berada dan mengabaikan jendela milik ARCHYT supaya tidak mengganggu mekanisme pemulihan internal.

URL bertipe skema hanya dibuka melalui allowlist `http`, `https`, dan `mailto`. Skema lain (termasuk `javascript:` dan `file:`), URL dengan whitespace/control characters, host kosong, dan URL dengan kredensial ditolak. Path program punya validator core yang mempertahankan spasi dan menolak path kosong, relatif, UNC, device, dan karakter pemisah shell yang berbahaya. Validator path tersebut belum dihubungkan ke Settings atau eksekusi karena editor Settings yang tersedia belum memiliki input path/argumen yang aman. Karena itu fitur run-script/program dan konfirmasi satu kali belum dibuat. Layout bernama dengan posisi relatif juga belum dibuat.

Format pilihan lama di `settings.cfg` dan quick-key `actions.txt` tidak berubah; pilihan snap baru disimpan dengan key baru. Quick Search tetap menerima file path drive absolut untuk aksi pembuka file, dan URL berskema melewati validator sebelum dibuka.

File diubah: `crates/core/src/monitor.rs`, `crates/core/src/settings.rs`, `crates/core/src/spotlight.rs`, `crates/core/src/i18n.rs`, `crates/platform/src/window_actions.rs`, `crates/platform/src/launch.rs`, `crates/platform/src/lib.rs`, `crates/app/src/hotcorners.rs`, `crates/app/src/settings_win.rs`, `crates/app/src/spotlight.rs`, `README.md`, dan `docs/PANDUAN.md`.

**Verifikasi otomatis:** `cargo check --workspace` lulus; `cargo test --workspace` lulus (app 10, core 213, platform 19; 1 tes platform diabaikan); `cargo build --release` lulus; `cargo clippy --workspace --all-targets -- -A clippy::approx_constant` selesai. Warning yang tercetak berasal dari file/kode lama; kode baru tidak menambah warning yang teramati. Unit test meliputi zona URL aman/berbahaya, path Windows dengan spasi dan path terlarang, serta geometri snap pada monitor dengan koordinat negatif.

**Perlu uji manual:** pilih setiap aksi snap dari Settings → Jendela → Screen Corners dan dari Quick Search → Aksi; uji aplikasi foreground pada monitor utama dan monitor kedua (termasuk monitor di kiri dengan koordinat negatif); pastikan URL `https://example.com` terbuka dan `javascript:`/`file:` tidak. Eksekusi skrip/program dan layout tersimpan belum dapat diuji karena belum diimplementasikan. Perilaku snap Windows nyata belum diverifikasi manual.

## Build setup ARCHYT 0.4.1

**Status: Selesai.** Installer dan paket portable dibangun dengan `installer\build-installer.ps1`. Script menjalankan `cargo build --release` dengan remap path source, lalu memeriksa `archyt.exe` dan `archyt-guard.exe` agar tidak memuat nama pengguna atau path lokal. Pemeriksaan privasi lulus.

Inno Setup 6.7.3 menyelesaikan compile dengan hasil `Successful compile`. Arsip ZIP juga berhasil dibuka untuk pemeriksaan isi.

Artefak yang dihasilkan di `dist/`:

- `ARCHYT-Setup-0.4.1.exe` — 3.881.582 byte.
- `ARCHYT-0.4.1-win-x64.zip` — 2.329.095 byte; berisi `archyt.exe`, `archyt-guard.exe`, `LICENSE.md`, dan font Inter beserta lisensinya.

Versi tetap 0.4.1. Source tidak diubah oleh proses build; laporan ini mencatat hasilnya. Installer berhasil dikompilasi, tetapi belum dijalankan untuk menguji alur instalasi Windows.

## Langkah 3 - Manajer clipboard

**Status: Implementasi selesai; uji interaksi Windows masih diperlukan.** Riwayat teks mendukung pin yang melewati retensi 8 jam, pencarian Unicode tanpa membedakan kapitalisasi, dan urutan pin lebih dahulu. Memori dibatasi 100 teks. Penyimpanan pin ke file teks biasa adalah opt-in terpisah, mati secara bawaan, dan meminta konfirmasi; menonaktifkannya atau menghapus riwayat menghapus file pin. Isi clipboard yang ditandai sensitif oleh Windows tetap diabaikan.

Pratinjau gambar juga opt-in dan mati secara bawaan. DIB hanya dibaca setelah pemeriksaan privasi, dibatasi 4 MiB per sumber, dikecilkan menjadi maksimal 128×128, dan hanya bitmap pratinjau yang tinggal di memori. Maksimum 10 pratinjau; payload pikselnya paling banyak 655.360 byte (di luar overhead alokasi). Gambar tidak ditulis ke disk dan hilang saat proses keluar.

Perubahan utama berada di `crates/core/src/clipboard.rs`, `crates/platform/src/clipboard.rs`, `crates/core/src/settings.rs`, `crates/app/src/settings_win.rs`, `crates/app/src/spotlight.rs`, serta terjemahan dan panduan. Pengelola clipboard hanya menangkap teks bila riwayat clipboard utama aktif; gambar memerlukan sakelar gambar tambahan.

**Verifikasi otomatis:** `cargo check --workspace`, `cargo test --workspace` (core 216 lulus, 1 diabaikan; platform 20 lulus, 1 diabaikan), dan `cargo build --release` lulus. `cargo clippy --workspace` gagal pada tiga error `approx_constant` di `crates/core/src/symbols.rs` dan `crates/core/src/trash.rs`, semuanya di luar file perubahan. Tidak ada warning Clippy pada file fitur clipboard yang diubah.

**Perlu uji manual:** salin teks multibaris dan gambar, cari teks beraksen, pin item lalu tutup/buka ARCHYT saat opsi simpan pin aktif, nonaktifkan opsi dan pastikan file pin terhapus, uji batas dan pembersihan pratinjau, serta pastikan isi dari password manager tetap tidak muncul.

## Langkah 4 - Bluetooth

**Status: Selesai untuk kemampuan yang didukung; uji manual perangkat nyata masih diperlukan.** Matriks API publik dan batasan implementasi tercatat di [BLUETOOTH-FEASIBILITY.md](BLUETOOTH-FEASIBILITY.md) sebelum source diubah. Menu mempertahankan daftar snapshot perangkat paired dan status tersambung, dengan perangkat tersambung diurutkan lebih dahulu. Baris perangkat non-audio kini menjelaskan bahwa pengelolaan berlangsung melalui Windows Settings dan klik langsung membuka halaman Bluetooth Windows. Radio mati dan status radio tidak tersedia mendapat pesan singkat; kegagalan enumerasi dicatat di log dan keadaan daftar kosong diberi label yang tidak memastikan penyebabnya. Perintah sambung/putus yang sudah ada tetap hanya untuk perangkat audio yang dikenali; tidak ada jalur koneksi HID generik atau pairing khusus di ARCHYT.

**Verifikasi otomatis:** `cargo check --workspace`, `cargo test --workspace` (app 10, core 217 lulus/1 diabaikan, platform 20 lulus/1 diabaikan), dan `cargo build --release` lulus. Tes core memeriksa penggabungan, klasifikasi dan urutan status. `cargo clippy --workspace` masih gagal pada tiga `approx_constant` lama di `crates/core/src/symbols.rs` dan `crates/core/src/trash.rs`; `cargo clippy --workspace --all-targets -- -A clippy::approx_constant` selesai sukses. Uji menu/native Windows dan kondisi radio/perangkat nyata belum dilakukan.

## Langkah 5 - Kirim folder lewat Send to phone

**Status: Implementasi selesai; uji unduh Android/iPhone pada jaringan nyata masih diperlukan.** Zona Send menerima folder yang dijatuhkan. Server memindai manifest sebelum sesi dimulai, menolak batas yang terlampaui (5.000 file, total ukuran 4 GiB, kedalaman 64, nama entri 4 KiB), dan melewati symlink/reparse point sambil mencatatnya di log. Manifest path relatif murni berada di `crates/core/src/notch/zip.rs`; nama absolut, drive, `..`, traversal, dan entri duplikat ditolak.

**Commit implementasi:** `a9ea96ec96e747a8fa402933ccbcb57087185abd` (`feat(send): stream folders as ZIP to phone`).

ZIP memakai format stored tanpa dependensi baru. Header data descriptor memungkinkan file dibaca per buffer 64 KiB dan dikirim langsung dengan HTTP chunked, tanpa memuat folder atau membuat ZIP sementara di disk. Pembacaan dibatasi ke handle yang jalur finalnya berada di dalam folder yang dipilih. Jika file hilang/berubah/gagal dibaca, entri itu dikeluarkan dari central directory dan `ARCHYT-INCOMPLETE.txt` memberi tanda pada arsip; log mencatat rincian. Halaman QR menampilkan nama `.zip` dan jumlah file. File biasa tetap memakai `Content-Length`; pemeriksaan indeks `usize`, IP LAN/loopback, batas header 8 KiB, dan maksimum 32 koneksi dipertahankan.

**Verifikasi otomatis:** `cargo check --workspace`, `cargo test --workspace` (app 10, core 223 lulus/1 diabaikan, platform 24 lulus/1 diabaikan), dan `cargo build --release` lulus. Tes core meliputi traversal, jalur berakar/drive, Unicode, folder kosong, batas jumlah/ukuran/kedalaman/nama, serta informasi jumlah file di halaman QR. Tes platform memeriksa ZIP kosong, file berubah dan penanda, nama Unicode, serta endpoint chunked. Arsip hasil tes dibuka dengan Python `zipfile`: `testzip()` menghasilkan `None` dan payload terbaca. `cargo clippy --workspace` tetap gagal karena tiga error `approx_constant` yang sudah ada di `crates/core/src/symbols.rs` dan `crates/core/src/trash.rs`; `cargo clippy --workspace --all-targets -- -A clippy::approx_constant` lulus, tanpa temuan baru pada kode fitur.

**Risiko dan uji manual:** belum diverifikasi pada Android/iPhone atau jaringan Wi-Fi nyata. Uji folder kecil dan besar, nama Unicode, subfolder dalam, folder kosong, lebih dari batas file/ukuran/kedalaman, folder dengan symlink/junction, dan ubah/hapus berkas setelah QR dibuat. Folder mengarsipkan file; subfolder kosong tidak direpresentasikan sebagai entri ZIP. ZIP tidak dikompresi dan tidak memakai ZIP64; batas ZIP32 membatasi arsip efektif sedikit di bawah 4 GiB.

**Keputusan desain:** pakai stored ZIP streamed dengan transfer chunked supaya tidak memerlukan dependensi kompresi atau salinan arsip sementara di disk. Tolak nama ZIP berakar/drive/traversal, dan kecualikan file berubah sambil menambahkan penanda arsip. Tidak ada bagian Langkah 5 yang dibatalkan.

## Langkah 6 - Seret kartu Scene ke panggung

**Status: Implementasi selesai; verifikasi interaksi pada desktop Windows masih diperlukan.** Inventaris fungsi dan jalur pemulihan dibuat sebelum perubahan source pada [SCENE-DRAG-INVENTORY.md](SCENE-DRAG-INVENTORY.md).

Kartu Scene kini mendukung seret ke area panggung. Ambang 6 piksel menjaga klik biasa, indikator bingkai biru menandai area drop, dan pelepasan kartu memindahkan seluruh grup melalui alur `Stage::add_to_stage` yang sudah ada. Shift-klik tetap bekerja. Tekan `Esc` untuk membatalkan; perubahan model hanya terjadi setelah drop yang valid. Drop di luar panggung, kartu yang sudah berubah, atau jendela sumber yang hilang/keluar dari status parked membatalkan gesture tanpa memindahkan jendela.

**Pemulihan dan batasan:** saat diseret, jendela tidak dipindahkan atau diparkir ulang. Perubahan Stage baru diproses sesudah drop melalui `apply`, yang mempertahankan penyimpanan `parked.txt` dan animasi/unpark yang ada; jika proses mati ketika jendela masih parked, guard tetap memakai alur pemulihan sebelumnya. Tidak ada perubahan pada `opening.txt`, mekanisme guard, atau jalur park/unpark. Scene tetap dinonaktifkan pada konfigurasi multi-monitor.

**Verifikasi otomatis:** `cargo check -p nacre-app`, `cargo test --workspace` (app 10, core 226 lulus/1 diabaikan, platform 24 lulus/1 diabaikan), `cargo build --release`, dan `cargo clippy --workspace --all-targets -- -A clippy::approx_constant` lulus. Clippy menghasilkan warning lama di workspace; pengecualian `approx_constant` menghindari tiga temuan lama yang sebelumnya membuat clippy standar gagal. Tes core baru meliputi batas ambang klik/drag, drop zone, pembatalan, Shift-klik, dan pemindahan anggota grup. Uji mouse/overlay, Esc saat drag, hilangnya jendela, crash dan pemulihan guard perlu dilakukan manual pada desktop Windows.

**Commit implementasi:** `1461b8f` (`feat(scene): drag strip cards to stage`). Commit laporan menyusul.

## Bagian A1 - Pemeriksaan versi dan notifikasi GitHub

**Status: Selesai; unduh/verifikasi/pemasangan A2 belum dimulai.** Keputusan desain: persetujuan diperlukan sebelum startup-check, dan tombol manual diperlakukan sebagai permintaan eksplisit; A1 tidak mengunduh atau menjalankan installer. Tidak ada bagian A1 yang dibatalkan; A2 dan bagian B-E menunggu checkpoint berikutnya. Pemeriksaan kelayakan mengonfirmasi endpoint rilis terbaru GitHub API publik mendukung akses tanpa autentikasi dan mengembalikan rilis stabil terbaru; batas publik tanpa token adalah 60 permintaan per jam per alamat IP. Jadwal lokal satu kali per 24 jam dan permintaan manual berada jauh di bawah batas tersebut. Sumber: [Get the latest release](https://docs.github.com/en/rest/releases/releases#get-the-latest-release) dan [rate limits](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api#primary-rate-limit-for-unauthenticated-users). Tidak ada dependensi baru; parsing JSON memakai Windows.Data.Json.

Preferensi lama tetap kompatibel. Kunci baru `update_check` default mati, disertai status persetujuan, waktu cek, versi yang dilewati, dan status terakhir. Sesudah jeda 30 detik, kartu nonmodal meminta persetujuan sekali; Ya mengaktifkan pemeriksaan, Tidak/penutupan tanpa pilihan menyimpan keadaan mati. Permintaan manual merupakan tindakan eksplisit. Safe mode melewati timer dan permintaan. Jadwal tidak memakai polling: satu timer startup memicu paling banyak satu permintaan, lalu timer dihentikan. Pemeriksaan memakai HTTPS ke `api.github.com`, `User-Agent: ARCHYT/<versi>`, `Accept: application/vnd.github+json`, timeout 8 detik dan batas respons 512 KiB. Kegagalan dicatat singkat tanpa retry otomatis. Rilis draft/prarilis tidak dipakai oleh endpoint latest; tag tetap divalidasi sebagai versi.

Catatan rilis dibersihkan dari karakter kontrol, dibatasi 600 karakter, dan ditampilkan sebagai teks polos. Tombol Perbarui sekarang memvalidasi URL HTTPS `github.com/Alvywn/ARCHYTUI/releases/tag/<tag>` lalu membuka browser; A1 tidak menjalankan berkas unduhan. Versi yang dilewati disimpan dan tidak ditampilkan lagi sampai versinya berbeda. Satu versi hanya dinotifikasikan sekali per sesi.

**Perbaikan prasyarat Clippy:** commit `adf6c7e` (`fix(core): use standard pi constants`) mengganti tiga pendekatan konstanta Pi lama di `symbols.rs` dan `trash.rs`. **Commit A1:** `8e150aa` (`feat(update): add opt-in GitHub release checks`). File implementasi: `crates/core/src/update.rs`, `crates/core/src/settings.rs`, `crates/core/src/i18n.rs`, `crates/platform/src/update.rs`, `crates/platform/Cargo.toml`, `crates/platform/src/lib.rs`, `crates/app/src/updates.rs`, `crates/app/src/main.rs`, `crates/app/src/mainwin.rs`, `crates/app/src/settings_win.rs`, `crates/core/src/lib.rs`, `README.md`, dan `docs/PANDUAN.md`.

**Verifikasi otomatis:** `cargo check --workspace`, `cargo test --workspace` (core 233 lulus/1 diabaikan, app 10 lulus, platform 24 lulus/1 diabaikan), `cargo build --release`, dan `cargo clippy --workspace --all-targets` lulus. Clippy masih menampilkan warning lama pada file lain di workspace; tidak ada dependensi baru dan tidak ada warning baru yang tersisa pada file A1 setelah koreksi.

**Risiko/uji manual:** belum diuji pada Windows desktop untuk waktu kartu, interaksi klik, lalu lintas jaringan sebelum/sesudah persetujuan, perilaku offline/rate limit, dan membuka halaman browser. Status pemeriksaan terakhir disimpan lokal di `settings.cfg`; tidak dikirim ke GitHub. Tidak ada identifier pengguna atau perangkat dalam permintaan.

## Bagian A2 - Unduh, verifikasi, dan pasang

**Status: Selesai untuk implementasi dan verifikasi otomatis; uji rilis nyata/VM masih perlu dilakukan.** Inventaris dan studi kelayakan dicatat di [`UPDATE-A2-INVENTORY.md`](UPDATE-A2-INVENTORY.md). Probe aset rilis publik mengonfirmasi redirect GitHub ke `release-assets.githubusercontent.com`; allowlist juga mencakup `objects.githubusercontent.com` yang dipakai GitHub untuk aset rilis. Karena repo `Alvywn/ARCHYTUI` belum memiliki rilis stabil `latest` saat studi, alur lengkap unduh dari rilis repo sendiri belum dapat diuji.

### A2.1 - Instalasi dan portable

**Status: Selesai.** Instalasi Inno Setup dikenali melalui `unins000.exe` di samping executable. Tombol pada ZIP portable hanya membuka halaman rilis dan tidak mengunduh atau menjalankan setup.

### A2.2 - Unduh aman

**Status: Selesai.** Download hanya menerima HTTPS dan host tepat `github.com`, `release-assets.githubusercontent.com`, atau `objects.githubusercontent.com`. Redirect diperiksa manual, dibatasi lima hop, dan gagal bila tujuan keluar allowlist. Installer dibatasi 100 MiB; manifest dan signature juga dibatasi. Unduhan menampilkan progres, tombol Batal membatalkan operasi WinRT, dan file kerja lama dibersihkan dari `%LOCALAPPDATA%\ARCHYT\update\` saat startup.

### A2.3 - Integritas

**Status: Selesai.** SHA-256 setup harus cocok dengan satu entri nama persis pada `SHA256SUMS.txt`. Byte manifest diverifikasi memakai ECDSA P-256/SHA-256 melalui Windows CNG dan public key yang ditanam di aplikasi. Signature rusak, signature dari kunci berbeda, hash tidak cocok, file berubah satu byte, atau aset hilang semuanya menghentikan pemasangan dan menghapus installer kerja. Tes platform mencakup vektor signature tetap valid/rusak/salah-kunci dan hash berbeda setelah satu byte berubah. Tidak ada crate baru.

Keputusan algoritme: CNG dipilih karena ARCHYT khusus Windows, API CNG terdokumentasi Microsoft, dan feature Windows Cryptography telah digunakan oleh workspace. Generator menyimpan private key di luar repo pada `%LOCALAPPDATA%\ARCHYT\release-signing\private-key.xml`; isi private key tidak dicetak atau ditambahkan ke repo. `.gitignore` menolak pola `*private-key.xml`.

### A2.4 - Konfirmasi dan shutdown

**Status: Selesai.** Setelah verifikasi berhasil, kartu konfirmasi menyatakan ARCHYT akan ditutup dan installer dibuka. Pilihan Pasang menyimpan path absolut dari direktori update milik ARCHYT, menutup aplikasi melalui jalur shutdown normal dan pemulihan taskbar/ikon, lalu menjalankan setup tanpa argumen dan tanpa mode senyap. Kegagalan verifikasi menawarkan tautan ke halaman rilis.

### A2.5 - Artefak dan petunjuk rilis

**Status: Selesai.** `installer\build-installer.ps1` menghasilkan `SHA256SUMS.txt` untuk setup dan ZIP. Jika `ARCHYT_UPDATE_SIGNING_KEY` menunjuk ke private key yang sesuai dengan public key di binary, skrip membuat `SHA256SUMS.txt.sig`; jika tidak, signature lama dihapus dan skrip memberi peringatan. [`RELEASE.md`](RELEASE.md) menjelaskan pembuatan, penyimpanan, penggunaan, dan rotasi kunci. README Privacy serta panduan Indonesia mencantumkan host dan data jaringan.

Build `0.4.1` berhasil menghasilkan `dist\ARCHYT-Setup-0.4.1.exe`, `dist\ARCHYT-0.4.1-win-x64.zip`, manifest, dan signature. Pemeriksaan privasi binary Inno Setup lulus. Hash kedua artefak cocok dengan manifest dan signature manifest valid terhadap public key aplikasi.

### A2.6 - Tes

**Status: Selesai otomatis.** Core menguji pemilihan nama setup persis, hash hex, parser manifest, host/redirect allowlist, signature hex, serta batas ukuran. Platform menguji CNG SHA-256 dan signature P-256. Hasil seluruh workspace: `cargo check --workspace` lulus; `cargo test --workspace` lulus (273 tes lulus, 2 diabaikan); `cargo clippy --workspace --all-targets` selesai. Warning yang masih tampil berasal dari kode lama di workspace; file A2 yang baru tidak menambah warning. `cargo build --release` di dalam skrip build setup serta kompilasi Inno Setup berhasil.

### Commit A2

- `59e2ce1` - `feat(update): add release integrity policies`
- `1685df0` - `feat(update): verify and download release assets`
- `7c8a280` - `feat(update): install verified releases after confirmation`
- `06c421e` - `build(release): sign update manifests`

**Perlu uji manual:** belum diuji dengan klik UI pada desktop Windows atau VM; belum ada rilis ARCHYT di GitHub untuk menguji redirect, pembatalan, portable-vs-installer, dan instalasi sampai halaman installer terbuka. Untuk rilis publik, unggah empat aset dengan tag yang sama: setup, ZIP portable, `SHA256SUMS.txt`, dan `SHA256SUMS.txt.sig`.

**Keputusan desain akhir:** kegagalan signature/hash selalu fail-closed. Build rilis tanpa private key tetap diizinkan untuk distribusi manual, tetapi aplikasi tidak memasang otomatis. Rotasi public key membuat binary lama menolak signature baru, sehingga pengguna lama perlu memperbarui manual satu kali. Tidak ada fitur A2 yang dibatalkan.

## Bagian B - Ekspor dan impor setelan

**Status: Selesai implementasi; uji alur UI pada Windows nyata masih perlu dilakukan.** Studi kelayakan menemukan semua data konfigurasi yang diminta sudah berupa file teks lokal. Tidak perlu dependensi baru atau jaringan. Dialog ekspor memakai `IFileSaveDialog`; impor memakai `IFileOpenDialog`. `actions.txt` saat ini hanya menyimpan shortcut untuk ID aksi yang dikenal, tanpa URL atau perintah bebas, sehingga importer menerima hanya ID dan tombol yang ada di allowlist. Path program di `pins.txt` divalidasi; importer meminta konfirmasi terpisah sebelum menambahkannya. Path tidak dijalankan saat impor.

Format `ARCHYT-BUNDLE 1` mendukung deklarasi `type=settings|theme|iconpack`, hingga 16 bagian, batas 8 MiB total dan 4 MiB per bagian, baris maksimal 4 KiB, batas nama/kunci/nilai, validasi UTF-8, karakter kontrol, dan nama bagian unik. Versi masa depan ditolak secara eksplisit. Bundle setelan mencakup `settings.cfg`, `cc_layout.txt`, `widgets.txt`, `actions.txt`, dan `pins.txt`; entri tak dikenal pada skema setelan/aksi diabaikan. Nilai kunci yang dikenal harus cocok dengan nilai hasil parse kanonis (termasuk rentang). File kosong, terpotong, duplikat, UTF-8 rusak, besar, kunci berbahaya, dan path jaringan/relatif ditolak.

Ekspor mengecualikan riwayat dan pin clipboard, `lyrics_online`, semua `update_*`, pilihan monitor, catatan, log, `parked.txt` dan `opening.txt`. Impor mempertahankan seluruh nilai privasi/jaringan dan monitor lokal, memperlihatkan jumlah setelan yang berubah, kemudian meminta persetujuan sebelum menulis. Semua isi ditulis ke file sementara lebih dulu; file lama disalin sebagai `*.bak`, lalu tiap file dipindahkan melalui rename. Jika langkah rename gagal, penggantian yang sudah berjalan dipulihkan. Karena NTFS tidak menyediakan transaksi atomik lintas beberapa file, rollback best-effort menjadi risiko yang tersisa bila proses Windows mati tepat di tengah commit beberapa file. Setelah sukses, pengaturan aktif dimuat ulang dan aplikasi meminta restart untuk layout serta daftar Rail.

**File berubah:** `crates/core/src/bundle.rs`, `crates/core/src/lib.rs`, `crates/app/src/settings_bundle.rs`, `crates/app/src/main.rs`, `crates/app/src/prefs.rs`, `crates/app/src/settings_win.rs`, `crates/platform/src/pick.rs`, `crates/core/src/i18n.rs`, `README.md`, `docs/PANDUAN.md`, dan laporan ini.

**Verifikasi otomatis:** `cargo check --workspace`, `cargo test --workspace` (core 241 lulus/1 diabaikan, app 10 lulus, platform 26 lulus/1 diabaikan), `cargo build --release`, dan `cargo clippy --workspace --all-targets` selesai dengan kode keluar 0. Clippy tetap menampilkan warning lama di banyak file yang tidak diubah untuk Bagian B; tak ada warning baru dari parser, importer, atau pemilih file. Tes core mencakup round-trip, perlindungan nilai lokal, kunci asing/berbahaya, input rusak, ukuran, duplikasi, dan path pin tak aman.

**Risiko/uji manual:** dialog Windows, konfirmasi overwrite ekspor, backup file lama, gagal tulis, dan restart setelah impor belum diuji melalui klik UI. Uji pada dua instance konfigurasi perlu memastikan export-import mempertahankan setting yang dapat dibagikan, tidak pernah mengaktifkan update/lirik online, serta menolak file rusak tanpa mengubah file aktif.

**Commit implementasi:** `8447297` (`feat(settings): export and import settings bundles`). Tidak ada fitur Bagian B yang dibatalkan. Keputusan konservatif: path Rail hanya diimpor sesudah persetujuan khusus; informasi monitor dan pilihan privasi tetap berasal dari perangkat lokal.

## Bagian C - Tema dan paket ikon

**Status: Selesai implementasi dan verifikasi otomatis; uji alur UI pada Windows desktop masih perlu dilakukan.** Inventaris dibuat dan di-commit sebelum perubahan kode di [`THEME-INVENTORY.md`](THEME-INVENTORY.md), commit `b927c1e` (`docs(theme): inventory shareable appearance settings`). Inventaris menemukan preferensi font tidak tersedia di Settings, sehingga tidak ada font yang diekspor. Skala UI, monitor, toggle fitur, jaringan, layout, dan aset eksternal tetap lokal.

### C.1 - Ekspor/impor tema

Tema memakai format bundle `type=theme` dengan satu bagian `appearance` dan allowlist nilai tampilan yang sudah dipetakan dari Settings: mode, aksen bawaan, material Deck/Visor/Rail, blur, transparansi, radius, refraksi, pelat ikon, gaya/tint/varian ikon, dan gaya widget. Aksen sistem `255` tidak diekspor. Impor menolak kunci tak dikenal, nilai nonkanonis, duplikasi, dan nilai di luar rentang; ia menggabungkan hanya kunci tampilan ke setelan perangkat. Pratinjau menampilkan jumlah dan ringkasan nilai sebelum persetujuan. Reset mengembalikan kunci tema ke bawaan tanpa mengganti pengaturan fitur, privasi, aksesibilitas, atau perangkat.

Tema yang disetujui disimpan lokal di `%APPDATA%\\ARCHYT\\themes`. Penulisan aktif menggunakan overlay yang menjaga baris konfigurasi lokal/masa depan, serta helper transaksi dan backup dari Bagian B. Tidak ada impor kode, skrip, URL, atau path aset.

### C.2 - Ekspor/impor paket ikon

Bundle `type=iconpack` menyimpan byte PNG dalam chunk hex dan hanya menerima slug yang dipetakan ke alias ikon internal ARCHYT. Setiap PNG dibatasi 256 KiB dan 512×512 piksel; input bundle tetap dibatasi 8 MiB. Import memeriksa signature, dimensi frame, dan dekode melalui WIC sebelum menampilkan pratinjau nama/dimensi dan meminta persetujuan. UI belum menampilkan thumbnail. Ekspor hanya membaca file reguler yang dikenal, menolak symlink, dan menjalankan validasi WIC. Tidak ada path file bebas di bundle.

Impor menulis ikon ke folder staging, menyimpan folder lama sebagai backup, lalu mengganti direktori dengan rename. Cache loader dan tampilan Dock dimuat ulang setelah sukses. Pengaturan aktif/nonaktif paket tidak berubah. Backup lama dipertahankan lokal; bila penggantian staging gagal, kode mencoba memulihkan direktori lama. Bundle teks dan batas per-bagian parser berarti kapasitas byte gambar efektif lebih rendah daripada batas 8 MiB keseluruhan.

### File dan verifikasi

**File implementasi:** `crates/core/src/bundle.rs`, `crates/platform/src/wic.rs`, `crates/platform/src/iconpack.rs`, `crates/app/src/appearance_bundle.rs`, `crates/app/src/dock/mod.rs`, `crates/app/src/settings_bundle.rs`, `crates/app/src/settings_win.rs`, `crates/app/src/main.rs`, `crates/core/src/i18n.rs`, `README.md`, `docs/PANDUAN.md`, serta inventaris tema.

**Tes otomatis:** `cargo check --workspace` dan `cargo build --release` berhasil; `cargo test --workspace --quiet` lulus dengan 282 tes lulus dan 2 diabaikan; `cargo clippy --workspace --all-targets` selesai dengan kode keluar 0. Tes core Bagian C meliputi round-trip tema/ikon, perlindungan setelan privat/lokal, reset tema, allowlist nama ikon, chunk PNG, dimensi, ukuran, duplikasi, dan kunci yang ditolak. Pemeriksaan `git diff --check` bersih. Ini belum menggantikan uji klik UI Windows.

**Risiko/uji manual:** verifikasi pada Windows desktop diperlukan untuk dialog file, pratinjau/konfirmasi, penerapan tema dan reset, backup/rollback folder ikon, serta refresh ikon pada Dock yang sedang berjalan. Pratinjau paket ikon saat ini hanya menampilkan metadata; gambar didekode oleh WIC tetapi tidak ditampilkan sebagai thumbnail. Tidak ada koneksi jaringan atau dependensi baru.

**Commit implementasi Bagian C:** `4cf86e5a5a7e313207d035534b692b37b83697db` (`feat(theme): add shareable themes and icon packs`). Tidak ada item Bagian C yang dibatalkan.

## Bagian D - Widget tambahan

**Status: Selesai untuk implementasi dan verifikasi otomatis; pengujian interaksi di Windows desktop belum dilakukan.** Inventaris sumber dan keputusan kelayakan dicatat lebih dahulu di [`WIDGETS-D-INVENTORY.md`](WIDGETS-D-INVENTORY.md), commit `2f20ac6` (`docs(widgets): study additional widget sources`). Kalender sistem tidak dipakai karena integrasi dependensi/kapabilitas aplikasi yang ada tidak menyediakan kontrak kalender yang dapat diandalkan; sebagai fallback, widget Kalender membaca acara lokal dari `events.txt`.

### Fitur

- **Network Monitor:** membaca total byte antarmuka yang sedang aktif melalui `GetIfTable2`, menghitung laju kirim/terima, dan menampilkan riwayat ringkas. Sampling berjalan hanya ketika widget terlihat; tabel API dibebaskan dengan `FreeMibTable`. Adapter virtual dapat membuat total tumpang tindih.
- **Sticky Notes:** editor lokal mendukung teks multiline dengan batas 64 KiB. Nilai divalidasi, perubahan disimpan ke file sementara lalu rename ke `%APPDATA%\\ARCHYT\\notes.txt`; isi teks tidak dikirim melalui jaringan.
- **Calendar:** menampilkan kalender bulanan, nomor minggu ISO, titik penanda acara, dan daftar acara mendatang. Format satu acara per baris adalah `YYYY-MM-DD|Judul`, dengan tanggal valid dan judul maksimal 100 karakter. Data disimpan di `%APPDATA%\\ARCHYT\\events.txt`; belum ada pengulangan, impor ICS, atau sinkronisasi sistem.
- **Weather (opsional):** mati secara default. Pengguna harus mengaktifkan widget dan mengisi koordinat lintang/bujur secara manual; tidak ada GPS atau geocoding. Permintaan HTTPS hanya menuju `api.open-meteo.com`, memilih Celsius/Fahrenheit, memiliki deadline 8 detik dan batas respons 16 KiB. Hasil di-cache di memori selama 30 menit; cache hilang ketika aplikasi ditutup. Label atribusi Open-Meteo ditampilkan pada widget. Permintaan membawa koordinat dan satuan; seperti koneksi HTTPS biasa, alamat IP terlihat oleh penyedia. Layanan gratis Open-Meteo ditujukan untuk penggunaan nonkomersial dan datanya memakai CC BY 4.0; rilis komersial perlu paket yang sesuai dan peninjauan ulang persyaratan. Rujukan: [ketentuan Open-Meteo](https://open-meteo.com/en/terms) dan [dokumentasi Forecast API](https://open-meteo.com/en/docs).

Preferensi cuaca tidak ikut bundle setelan/tema karena merupakan pilihan jaringan lokal. Widget tambahan terhubung ke mekanisme daftar lama dan tetap kompatibel dengan baris `widgets.txt` yang sudah ada. String UI baru mencakup bahasa Inggris/Indonesia. Tidak ada crate baru.

### File dan verifikasi

**File implementasi:** `crates/core/src/widget_data.rs`, `crates/core/src/island/calendar.rs`, `crates/core/src/settings.rs`, `crates/core/src/widgets.rs`, `crates/core/src/bundle.rs`, `crates/core/src/i18n.rs`, `crates/platform/src/sys.rs`, `crates/platform/src/weather.rs`, `crates/platform/Cargo.toml`, `crates/app/src/widgets.rs`, `crates/app/src/widget_editor.rs`, `crates/app/src/settings_win.rs`, `crates/app/src/main.rs`, `README.md`, `docs/PANDUAN.md`, dan `docs/RELEASE.md`.

`cargo check --workspace` lulus. `cargo test --workspace --quiet` lulus: 288 tes berhasil dan 2 diabaikan. `cargo build --workspace --release` lulus. `cargo clippy --workspace --all-targets` berakhir dengan kode keluar 0; masih ada warning workspace yang sudah ada (termasuk warning unused/dead code dan saran Clippy di modul lain). `git diff --check` bersih. Tidak ada warning baru yang tersisa pada logika core baru, klien cuaca, dan editor widget.

**Uji manual yang masih perlu dilakukan pada Windows:** tunjukkan/sembunyikan Network Monitor untuk memastikan sampling berhenti saat tidak terlihat dan cek saat adapter terputus; buat, simpan, buka ulang, dan validasi Sticky Notes termasuk file rusak/batas ukuran; ubah bulan Kalender, minggu ISO, dan acara tanggal kabisat serta input acara tidak valid; pastikan data `widgets.txt` lama tetap dimuat; verifikasi cuaca tidak membuat permintaan saat default mati atau widget tersembunyi, kemudian uji opt-in, koordinat batas, pergantian satuan, cache, kegagalan/offline, domain tujuan, dan atribusi. UI desktop dan lalu lintas jaringan belum diperiksa secara langsung dalam sesi ini.

**Commit implementasi Bagian D:** `a8f207ea699237d8f3106da5c263db2a5a29f46c` (`feat(widgets): add network notes events and weather`). **Tidak ada item Bagian D yang dibatalkan.** Bagian E dikerjakan terpisah.

## Bagian E - Lirik dan sorotan kata

**Status: Selesai implementasi dan verifikasi otomatis; uji interaksi UI pada Windows desktop masih perlu dilakukan.** Inventaris sumber lirik dan keputusan kelayakan dicatat di [`LYRICS-E-INVENTORY.md`](LYRICS-E-INVENTORY.md), commit `be89186f288a195bb5ed72c030393ae387bc3680` (`docs(lyrics): inventory part e sources`). Dokumentasi LRCLIB menjelaskan API dan batas penggunaan, tetapi tidak memberi dasar yang cukup jelas untuk menambahkan sumber jaringan baru beserta kewajiban penayangan lirik. Syarat API Musixmatch memerlukan peninjauan lisensi dan kredensial. Karena itu Bagian E tidak menambah provider online atau host baru; [dokumen API LRCLIB](https://lrclib.net/docs.txt), [dokumentasi API Musixmatch](https://developer.musixmatch.com/documentation), dan [ketentuan Musixmatch](https://about.musixmatch.com/apiterms) menjadi referensi evaluasi.

### E.1 - Parser dan sorotan

Parser enhanced LRC menangani timestamp baris dan token kata, offset, baris kosong, dan urutan waktu. Tag rusak, waktu yang mundur, data tanpa timestamp baris, ukuran berlebih, serta jumlah baris/token melewati batas ditolak. Parser lama tetap tersedia untuk mode bawaan. Pengguna dapat memilih sorotan per baris (default), per kata, atau **perkiraan**. Mode perkiraan membagi durasi antarbaris berdasarkan jumlah karakter dan diberi label jelas; ini bukan sinkronisasi dari sumber.

### E.2 - Lirik lokal

Pengguna dapat memilih folder memakai dialog folder Windows (`IFileOpenDialog`); path tidak diketik bebas. Saat diaktifkan, pencarian mempertimbangkan `Artis - Judul.lrc` dan `Judul.lrc`. Folder harus berupa direktori lokal yang valid, bukan UNC/jaringan atau reparse directory. LRC dibatasi 1 MiB, UTF-8, hingga 10.000 baris dan 50.000 token kata. Pilihan folder disimpan di file lokal `lyrics_folder.txt` dan tidak masuk bundle pengaturan. Folder bawaan ARCHYT tetap berfungsi.

**Keputusan E.2b:** sumber online tambahan tidak dibuat karena lisensi, kewajiban penayangan, dan kebutuhan API belum memenuhi dasar yang cukup jelas untuk implementasi aman. Pencarian online yang sudah ada tetap tunduk pada pengaturan lama.

### File dan verifikasi

**File implementasi:** `crates/core/src/notch/lyrics.rs`, `crates/core/src/settings.rs`, `crates/core/src/bundle.rs`, `crates/core/src/i18n.rs`, `crates/platform/src/lyrics.rs`, `crates/app/src/notch/mod.rs`, `crates/app/src/notch/views.rs`, `crates/app/src/settings_win.rs`, `README.md`, `docs/PANDUAN.md`, dan `docs/RELEASE.md`.

Tes parser khusus lirik lulus (11 tes). Tes workspace melaporkan core 259 lulus/1 diabaikan, app 10 lulus, dan platform 28 lulus/1 diabaikan. `cargo check --workspace`, `cargo clippy --workspace --all-targets`, dan `cargo build --release` selesai dengan kode keluar 0. Clippy masih mengeluarkan warning lama di workspace. Skrip `installer\build-installer.ps1 -Version 0.4.1` berhasil membangun `dist\ARCHYT-Setup-0.4.1.exe` dan ZIP portable; pemeriksaan privasi binary lulus dan Inno Setup berhasil mengompilasi installer. Skrip memperingatkan `ARCHYT_UPDATE_SIGNING_KEY` tidak tersedia, jadi signature manifest update tidak dibuat dan klien menolak pemasangan otomatis dari manifest itu.

**Uji manual yang masih perlu dilakukan pada Windows:** pilih/batalkan folder lirik, cocokkan nama artis/judul, uji folder/path tidak valid dan file di atas batas, periksa lirik enhanced dengan token waktu, mode bawaan dan perkiraan, perilaku input malformed/urutan mundur, perubahan folder saat lagu berjalan, serta pastikan folder/path tetap lokal saat ekspor bundle. Pengujian klik UI dan pemutaran nyata belum dilakukan dalam sesi ini.

**Commit implementasi Bagian E:** `2cff0e5abb9ec417f3801826a89f4b3ea0c6d69a` (`feat(lyrics): add word highlighting and local LRC folder`). Tidak ada dependensi baru dan tidak ada fitur lokal yang dibatalkan; provider online tambahan dilewati dengan alasan kelayakan di atas. Tidak ada push.
