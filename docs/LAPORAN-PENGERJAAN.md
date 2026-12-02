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
| 4c–4f | Belum dimulai | Pemilihan monitor dan penempatan per fitur masih tertunda. |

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

## Langkah 4c-4f - Implementasi aman yang sudah dilakukan

**Status keseluruhan: Sebagian.** Commit Scene: `0fb614a fix(stage): disable scene on multi-monitor setups`.

- 4c belum diimplementasikan. Rail memakai satu `Bar` thread-local dan Visor satu window/state global; pilihan "semua monitor" membutuhkan pemisahan state dan callback per HWND. Menampilkan pilihan yang belum diterapkan akan membuat konfigurasi seolah berfungsi.
- 4d: jalur `nacre-platform::shell::taskbar` yang sudah ada mengambil posisi taskbar utama dan sekunder, menyembunyikan semuanya, lalu meminta guard memulihkan semuanya saat proses berhenti/crash. Ini diverifikasi dari implementasi, bukan uji crash manual. Deck masih dibuat pada layar utama; pilihan monitor atau mengikuti kursor belum dibuat.
- 4e belum diimplementasikan. Widgets memakai satu `widgets.txt` dengan koordinat tanpa identitas monitor; Screen Corners, HUD, dan Quick Search belum memilih monitor berdasarkan kursor/jendela aktif. Migrasi format widget harus mempertahankan file lama.
- 4f: saat lebih dari satu monitor tersambung, sinkronisasi Scene menolak aktivasi. Jika konfigurasi monitor berubah ketika Scene aktif, sinkronisasi mematikannya dan jalur deaktivasi mengembalikan jendela yang dikelola. Overview menyaring jendela berdasarkan titik tengah ke monitor utama dan ditutup ketika konfigurasi monitor berubah.

File 4f: `crates/app/src/stage.rs`, `crates/app/src/mission.rs`, `crates/app/src/mainwin.rs`, `README.md`, dan `docs/PANDUAN.md`. Tidak ada konfigurasi baru sehingga `settings.cfg` lama tetap kompatibel.

**Verifikasi otomatis:** `cargo check --workspace`, `cargo test --workspace` (core 205 lulus, 1 diabaikan; platform 18 lulus, 1 diabaikan), `cargo build --release`, dan `git diff --check` lulus. Build mengeluarkan warning lama pada workspace/core/app; tidak ada warning baru pada perubahan 4f.

**Belum diuji manual:** Scene saat monitor dicabut/dipasang, Overview pada monitor kedua, guard saat crash, dua layar beda DPI, dan sleep/resume. Perlu uji pada Windows dengan monitor kedua.

## Pekerjaan yang masih tertunda

- Langkah 4c: pilihan primary/terpilih/semua untuk Rail dan Visor dengan UI yang benar-benar diterapkan.
- Langkah 4d: menempatkan Deck pada monitor terpilih atau mengikuti kursor untuk Smart/Overlay; jalur pemulihan semua taskbar sudah ada tetapi perlu uji crash nyata.
- Langkah 4e: routing berdasarkan kursor/jendela aktif untuk Widgets, Screen Corners, HUD, dan Quick Search; simpan posisi widget per device name dan fallback ke primary.
- Checklist uji manual akhir: pemulihan jendela terparkir, Safe Mode, kontrol sistem yang tetap membuka Settings, hot-plug, skala 100%/150%, dan sleep/resume.
- Pemeriksaan skrip `installer\build-installer.ps1`, termasuk pemeriksaan tidak ada path lokal dalam binary, belum dijalankan.

Tidak ada klaim bahwa perilaku Windows nyata telah diuji. Versi tetap 0.4.x.
