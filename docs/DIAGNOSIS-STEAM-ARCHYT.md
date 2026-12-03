# Laporan Diagnosis Steam Tidak Menampilkan Jendela saat ARCHYT Berjalan

**Tanggal:** 3 Desember 2026  
**Jenis:** Diagnosis kode dan instrumentasi, tanpa perubahan perilaku

## Gejala

Steam dapat menampilkan jendelanya ketika ARCHYT tidak digunakan. Saat ARCHYT berjalan, Steam terlihat aktif di latar belakang melalui panel **Ikon Tersembunyi**, tetapi jendela utamanya tidak muncul. Perbedaan ini mengarah pada kemungkinan interaksi antara panel tray ARCHYT dan Steam.

## Temuan dari kode

Panel **Ikon Tersembunyi** adalah menu tray ARCHYT. Ketika pengguna memilih sebuah ikon, handler di `crates/app/src/traymenu.rs` memanggil `tray::open_or_focus(&a)` ([traymenu.rs](../crates/app/src/traymenu.rs#L434)).

Fungsi `open_or_focus` di `crates/platform/src/tray.rs` melakukan hal berikut ([tray.rs](../crates/platform/src/tray.rs#L215)):

1. Mencari jendela aplikasi yang terdaftar dalam daftar jendela ARCHYT.
2. Jika menemukan jendela dengan path executable yang cocok, mencoba mengaktifkannya.
3. Jika tidak menemukan jendela, menjalankan executable aplikasi lagi.

Dalam kondisi Steam masih berjalan di latar belakang atau jendelanya tidak masuk daftar jendela yang ditemukan ARCHYT, alur ini dapat menjalankan `steam.exe` tanpa meminta ikon tray Steam yang sudah ada untuk memulihkan jendela utamanya. Ini merupakan penjelasan yang masuk akal untuk gejala yang dilaporkan.

### Pemeriksaan lebih rinci

`enumerate::list(own_pid)` bukan enumerasi semua HWND milik aplikasi target. Daftarnya hanya menyertakan jendela yang terlihat dan tidak dicloak, memiliki judul (dengan pengecualian khusus Explorer), bukan jendela helper tertentu, serta lolos filter tool-window/no-activate dan owner. Fungsi ini mengaitkan setiap HWND ke path executable dari PID pemilik HWND. Ia tidak berjalan ke proses turunan.

`running()` menyusun `TrayApp.pids` dari PID aktif yang executable path-nya sama setelah dikelompokkan per executable. Untuk ikon tray terdaftar, daftar PID ini adalah proses yang cocok dengan executable ikon; daftar itu tidak menjamin mencakup child process dengan executable berbeda. `open_or_focus` memilih kecocokan path pertama dari daftar jendela terlihat ARCHYT, tanpa memeriksa bahwa jendela itu milik salah satu PID `app.pids`. Jika tidak ada kecocokan, ia memanggil `launch::open(&app.exe)`. Nilai balik `focus::activate` sebelumnya diabaikan; fungsi ini mencoba menampilkan/memulihkan HWND dan fokus, tetapi tidak memastikan aplikasi menampilkan jendela utamanya. `launch::open` mengembalikan `()` dan sebagian pekerjaannya berjalan di thread lain.

Dengan bukti kode ini, **skenario A lebih cocok dengan jalur tray tersembunyi** karena jendela tersembunyi dikeluarkan dari `enumerate::list` dan akan membawa alur ke `launch::open`. Skenario B juga mungkin jika ada jendela helper yang lolos filter daftar terlihat dengan executable path yang sama: kode memilih kecocokan pertama tanpa validasi kelas atau PID grup ikon. Belum ada bukti runtime untuk memastikan jalur Steam yang terjadi.

## Diagnostik Langkah 1

Flag `--debug-tray` mengaktifkan diagnostik khusus tray. Baris ditulis ke `archyt.log`, menggunakan pembatas maksimum 100 baris per sesi. Tanpa flag, enumerasi tambahan dan pencatatan diagnostik ini tidak dijalankan. Flag ini juga dapat dipakai bersama mode lain; ia tidak mengubah keputusan pemilihan, aktivasi, atau peluncuran.

Setiap pemanggilan `open_or_focus` mencatat executable dan PID target, HWND yang dipilih beserta alasan kecocokan, serta setiap jendela top-level milik PID target yang ditemukan Windows: class, judul, rect, style, extended style, status `WS_VISIBLE`, `WS_EX_TOOLWINDOW`, owner, cloak, off-screen relatif terhadap virtual desktop, dan minimized. Baris hasil mencatat apakah aktivasi dicoba (termasuk nilai balik dan status visible/minimized setelahnya) atau `launch::open` diminta. Karena `launch::open` tidak menyediakan hasil, log menyebut permintaan dan bukan keberhasilan launch.

### Cara mengambil log

1. Tutup ARCHYT yang sedang berjalan agar argumen diterapkan ke proses utama.
2. Jalankan ARCHYT dengan argumen `--debug-tray`.
3. Sembunyikan Steam ke tray, buka panel **Ikon Tersembunyi**, lalu pilih Steam sekali.
4. Periksa `archyt.log` di direktori konfigurasi ARCHYT. Cari baris `tray: open`, `tray: window`, `tray: windows_summary`, dan `tray: result` dengan PID sesi yang sama.
5. Kirim baris tersebut untuk membedakan apakah ARCHYT memilih HWND lalu aktivasi gagal/tidak memunculkan UI, atau tidak menemukan kandidat dan meminta peluncuran ulang.

Contoh bentuk baris (format ilustratif, bukan rekaman dari sesi Windows):

```text
1790000000 pid=1234 tray: ts_ms=1790000000000 open exe="C:\\Program Files (x86)\\Steam\\steam.exe" target_pids=[5678] selected=none selected_reason=no_enumerate_list_path_match
1790000000 pid=1234 tray: ts_ms=1790000000001 window pid=5678 hwnd=0x123456 class="SDL_app" title="" rect=0,0,0,0 style=0x0 exstyle=0x0 visible=false WS_VISIBLE=false WS_EX_TOOLWINDOW=false owner=0x0 cloaked=false cloak_query_ok=true offscreen=true minimized=true
1790000000 pid=1234 tray: ts_ms=1790000000002 result action=launch_open_requested exe="C:\\Program Files (x86)\\Steam\\steam.exe" call_return=void_no_success_status
```

Pencatatan berhenti setelah 100 baris dalam satu sesi, sehingga jika log mencapai batas sebelum baris `result`, ulangi reproduksi dengan sesi ARCHYT baru.

## Kesimpulan sementara

Dugaan utama adalah handler generik ikon tray ARCHYT tidak memulihkan jendela Steam yang sedang tersembunyi, lalu memilih menjalankan executable Steam. Temuan ini cocok dengan perbedaan perilaku Steam saat ARCHYT tidak berjalan.

Diagnostik menambah bukti pada reproduksi berikutnya, tetapi **belum membuktikan penyebab secara langsung**. Perilaku Steam perlu diamati di Windows pengguna.

## Pemeriksaan lanjutan yang disarankan

Untuk memastikan alurnya, amati apakah memilih Steam dari panel **Ikon Tersembunyi** ARCHYT membuat proses Steam tambahan atau hanya mempertahankan proses yang ada. Bandingkan dengan membuka Steam melalui ikon tray Steam Windows saat ARCHYT tidak berjalan. Catat apakah jendela Steam muncul pada masing-masing kondisi.

Log Langkah 1 tetap tersedia untuk membandingkan jalur sebelum dan sesudah perbaikan.

## Langkah 2 — Pemulihan jendela tray

Pemilihan jendela kini memakai metadata HWND murni di `nacre-core`. Kandidat dibatasi ke PID `TrayApp.pids`; bila tidak ada kandidat layak, ARCHYT memeriksa proses turunannya. `EnumWindows` menyertakan HWND top-level yang tersembunyi. Selektor menolak jendela ber-owner, tool-window, cloaked, off-screen, kelas IME/helper umum, judul kosong, serta ukuran di bawah 80×60. Kandidat diberi skor dengan tie-break PID dan HWND deterministik.

Setelah `focus::activate`, ARCHYT mencatat nilai balik dan status jendela, lalu timer memeriksa sekitar 400 ms kemudian apakah jendela yang layak sudah terlihat, tidak minimized, tidak cloaked, dan tidak off-screen. Jika belum, ARCHYT meminta `launch::open` paling banyak sekali dan memeriksa lagi setelah sekitar 1,5 detik. Jika sejak awal tidak ada kandidat pada PID target maupun turunannya, permintaan launch menjadi satu-satunya fallback. Semua pemeriksaan menggunakan timer; UI thread tidak tidur atau menunggu.

### Akar masalah dan kepastian

Akar masalah tetap **dugaan**, belum terbukti: filter `enumerate::list` memang mengecualikan jendela tersembunyi dan dapat memicu launch ulang. Namun belum ada log reproduksi Steam yang membuktikan jalur yang terjadi. Perbaikan menangani jalur tersebut serta memastikan HWND yang dipilih berasal dari PID target atau turunannya. Keberhasilan aplikasi nyata masih perlu diuji manual.

### Skenario uji manual

- Sembunyikan Steam ke tray, lalu pilih dari **Ikon Tersembunyi**.
- Uji Steam yang sedang minimized dan Steam yang masih berjalan tanpa jendela utama terbuka.
- Ulangi dengan Discord, Spotify, dan aplikasi tray lain.
- Uji aplikasi elevated, Chrome/Edge dengan banyak proses, dan dua monitor.
- Bandingkan jumlah proses `steam.exe` sebelum dan sesudah klik; pastikan tidak ada proses tambahan yang tertinggal atau jendela off-screen.

Skenario tersebut belum dijalankan dalam sesi ini.

## Berkas yang diubah

- Langkah 1 mengubah `crates/app/src/main.rs`, `crates/platform/src/log.rs`, dan `crates/platform/src/tray.rs` untuk flag serta diagnostik terbatas.
- Langkah 2 mengubah seleksi HWND, enumerasi PID turunan, pemulihan bertimer, tes murni, `README.md`, dan `docs/PANDUAN.md`.
- Perilaku pemulihan berubah pada Langkah 2; uji manual Windows masih diperlukan.
