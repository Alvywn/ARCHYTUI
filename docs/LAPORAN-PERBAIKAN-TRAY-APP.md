# Laporan Perbaikan Pemulihan App dari Tray

**Tanggal:** 3 Desember 2026  
**Versi proyek:** 0.4.1  
**Commit:** `da74c032549209212688f09ff7557b49d9fe78ca` (`fix(tray): restore hidden tray app windows`)

## Ringkasan

Perbaikan Langkah 2 mengubah cara ARCHYT memilih dan memulihkan jendela app yang dipilih dari panel **Ikon Tersembunyi**. Pemilihan sekarang memakai metadata HWND dan PID, menyertakan jendela top-level yang tersembunyi, serta mencari proses turunan bila proses target tidak menyediakan kandidat jendela yang layak.

Sesudah aktivasi, ARCHYT memverifikasi status app menggunakan timer. Bila belum ada jendela yang terlihat setelah sekitar 400 ms, ARCHYT meminta `launch::open` paling banyak sekali, kemudian memeriksa lagi sekitar 1,5 detik kemudian. UI thread tidak memakai `Sleep` atau menunggu panjang.

## Diagnosis

Akar masalah **belum terbukti melalui reproduksi Windows**. Dari bacaan kode, jalur yang mungkin adalah filter lama hanya memilih jendela terlihat. Jendela Steam yang tersembunyi dapat terlewat, sehingga ARCHYT menjalankan `steam.exe` lagi tanpa memulihkan jendela yang sedang ada.

Perbaikan menangani jalur tersebut dan menghindari pemilihan HWND dari proses lain hanya karena executable path-nya sama. Pemilihan kandidat langsung dibatasi pada PID yang tercatat di `app.pids`; proses turunan dicari hanya bila PID target tidak memiliki kandidat layak.

## Perubahan utama

- Selektor murni di `crates/core/src/tray.rs` memberi skor kandidat dan tie-break deterministik berdasarkan PID lalu HWND.
- Jendela helper/IME umum, ber-owner, tool-window, cloaked, off-screen, tanpa judul, atau lebih kecil dari 80×60 tidak dipilih.
- `EnumWindows` mengumpulkan jendela top-level yang terlihat maupun tersembunyi.
- PID proses turunan dikumpulkan melalui snapshot Tool Help yang terdokumentasi.
- `focus::activate` dicatat hasilnya; status aktual diperiksa lagi dengan timer 400 ms.
- Fallback `launch::open` maksimal satu kali, kemudian status diperiksa sekali setelah sekitar 1,5 detik.
- Panduan pengguna dan catatan diagnosis diperbarui.

## Berkas yang diubah

- `crates/core/src/lib.rs`
- `crates/core/src/tray.rs`
- `crates/platform/src/tray.rs`
- `crates/platform/src/wins/enumerate.rs`
- `crates/app/src/main.rs`
- `crates/app/src/mainwin.rs`
- `crates/app/src/startmenu.rs`
- `crates/app/src/traymenu.rs`
- `crates/app/src/tray_open.rs`
- `README.md`
- `docs/PANDUAN.md`
- `docs/DIAGNOSIS-STEAM-ARCHYT.md`

## Verifikasi otomatis

Semua perintah berikut selesai dengan exit code 0:

- `cargo check --workspace`
- `cargo test --workspace`
- `cargo clippy --workspace --all-targets`
- `cargo build --release`

Tujuh tes baru di `nacre-core` memeriksa jendela 0×0 dan kelas IME/helper, jendela tersembunyi bertitle, jendela minimized, pemeringkatan beberapa kandidat, pembatasan PID, keputusan mencari proses turunan, dan batas satu fallback.

Clippy masih menampilkan sejumlah peringatan yang sudah ada pada kode workspace. Tidak ada peringatan baru pada selektor atau kode timer yang ditambahkan.

## Uji manual yang diperlukan

Uji di Windows belum dilakukan. Sebelum menyatakan bug selesai, periksa:

1. Sembunyikan Steam ke tray lalu pilih dari panel **Ikon Tersembunyi**.
2. Ulangi saat Steam sedang minimized dan saat proses Steam berjalan tanpa jendela utama terbuka.
3. Ulangi untuk Discord, Spotify, dan app tray lain.
4. Uji app elevated, Chrome/Edge dengan banyak proses, dan dua monitor.
5. Bandingkan jumlah proses `steam.exe` sebelum/sesudah klik dan pastikan tidak ada proses tambahan tertinggal atau jendela off-screen.

Karena langkah manual belum dijalankan, keberhasilan pada Steam dan app lain belum dikonfirmasi.

## Status installer

Build release dan installer setup berhasil dibuat dari commit tersebut. Pemeriksaan privasi skrip rilis lulus: binary tidak memuat path lokal atau nama pengguna.

- Setup: `dist/ARCHYT-Setup-0.4.1.exe` (3,688,535 byte)
- ZIP portable: `dist/ARCHYT-0.4.1-win-x64.zip` (2,280,546 byte)
- Manifest checksum: `dist/SHA256SUMS.txt`

SHA-256 setup: `5e0ab04e204f5adf644116561be253b08037a85c5770f0ca596051d9daa7e484`  
SHA-256 ZIP: `55477e00279ce0b49fa9e65ff9d5a3ac6677ac7fe9f998012c0170f1481200f5`

Kunci `ARCHYT_UPDATE_SIGNING_KEY` tidak disetel, jadi signature manifest tidak dibuat. Skrip memperingatkan bahwa update otomatis akan menolak pemasangan sampai manifest ditandatangani. Setup dan ZIP tetap berhasil dibuat.
