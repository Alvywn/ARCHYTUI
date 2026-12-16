# Diagnosis latensi Start, Deck, Rail dan Visor

Langkah 1 menambahkan observasi untuk membedakan antrean pesan yang terlambat, handler yang berjalan lama, evaluasi geometri yang terlewat, dan keputusan sah untuk tetap tampil. Belum ada sampel dari sesi desktop yang mengalami keluhan.

## Inventaris jalur panggil

Lokasi di tabel relatif terhadap `crates/`. Kolom terakhir menunjukkan konteks eksekusi. Waktu total sebuah WndProc juga mencakup panggilan sinkron dan pesan bersarang.

| Pemicu | Lokasi dan operasi | Konteks dan dampak potensial |
|---|---|---|
| Tombol Windows atau klik Start di Deck | `app/src/startmenu.rs:241,304,403` → `app/src/dock/pins.rs:20` membaca pins.txt → `platform/src/apps.rs:77` menyalin snapshot → deduplikasi dan salin hasil | UI setiap buka. Enumerasi AppsFolder yang mengisi snapshot memakai COM pada worker di `platform/src/apps.rs:20,65`. Pesan siap di `app/src/startmenu.rs:901` dapat menggambar ulang setelah tampil. |
| Start sebelum tampil, dan popup ikon tray | `app/src/startmenu.rs:407`, `app/src/traymenu.rs:126,453,467` → `platform/src/tray.rs:106,140,160` → baca registry NotifyIcon, daftar jendela terlihat, EnumWindows tambahan, iterasi seluruh PID | UI. `platform/src/wins/enumerate.rs:41,44,96,128,297` memuat operasi OpenProcess, QueryFullProcessImageName, snapshot Tool Help dan EnumWindows. Biaya tray bisa bertambah dengan jumlah proses dan jendela. |
| Gambar awal Start | `app/src/startmenu.rs:633,650` → `platform/src/icons.rs:87,101`, fit bitmap, unggah surface, bangun tree Composition dan layout teks → `app/src/popup.rs:96` | UI. Cache surface per menu mengurangi pekerjaan pada buka ulang. Pembuatan popup/Gfx pertama kali juga berada dalam total latensi. |
| Deck menerima WinEvent | `app/src/dock/mod.rs:265,936,951,963,2005,2253` → enumerate::list, prune, merge, heal_pins, rebuild bila signature berubah, lalu overlap | UI. Cek keberadaan file pin, pencarian AppsFolder dan save bila berubah. `app/src/dock/pins.rs:36,45` menulis dan memanggil sync_all. Pemuatan ikon Deck sendiri memakai worker di `app/src/dock/mod.rs:479` dan `platform/src/icons.rs:192`; membangun visual tetap di UI. |
| Deck mengikuti kursor | `app/src/dock/mod.rs:2257,2342` → `platform/src/monitor.rs:94` → enumerasi monitor dan DPI, reconfigure bila pindah monitor | UI dengan timer 120 ms pada jalur follow-cursor. Geometri bar dapat berpindah di antara dua event. |
| Klik Deck | `app/src/dock/mod.rs:213,1577,1648` → hit slot, capture, release, cabang drag atau on_click → fokus/launch atau Start | UI. with_dock dapat melewatkan callback saat state belum siap atau sudah dipinjam. Aksi yang membuka Start ikut menanggung biaya Start. Ukuran sampai dispatch aksi berakhir sebelum aplikasi target siap digunakan. |
| Rail menangani perubahan aplikasi | `app/src/menubar.rs:198,570,599,607,893` → check_overlap, refresh_app_for, pembacaan menu native di `platform/src/menus.rs:40,55,89` | UI. Debounce dan pembacaan menu adalah fase berbeda. Timer hide jendela Rail 450 ms sesudah animasi dimulai. |
| Visor menangani perubahan jendela dan konten | `app/src/notch/mod.rs:264,797,849,1605,2271` → timer 150 ms, evaluasi terhadap pill. Pada perubahan konten jalur Visor juga memuat ikon sinkron | UI. Timer hide jendela Visor 550 ms. Ikon konten bukan bagian wajib dari setiap evaluasi. |
| Overlap ketiga bar | `platform/src/wins/overlap.rs:61,249,351,383` → frame DWM, fallback GetWindowRect, filter pusat jendela per monitor, fallback EnumWindows bila perlu. `core/src/visibility/policy.rs:29` memilih hide | UI. Jendela biasa kecil perlu beririsan dengan bar. Fullscreen atau IsZoomed menghasilkan overlap pada monitor terpilih. Interaksi, edge, startup dan reveal juga dapat menahan hide. Rail dan Visor menyimpan hasil overlap dan dapat melewati penghitungan kebijakan bila nilainya sama. Timer hide Deck 320 ms di `app/src/dock/mod.rs:915`. |
| Probe tambahan dengan --debug-smart | `platform/src/wins/overlap.rs:79,110,200,237`, `app/src/smartdiag.rs:8,110` → ulangi pemilihan jendela, metadata exe, enumerasi monitor dan tulis log | UI, menambah biaya observasi. Bandingkan sesi --debug-perf saja dengan sesi memakai kedua flag. |
| Ubin Desktop | `app/src/desktop_tiles.rs:210,224,372,385,401,453,710` → baca tiles.txt, simpan/sync_all saat edit atau rekonsiliasi yang mengubah posisi, enumerasi monitor dan bangun ulang visual | UI untuk persistensi/visual. Permintaan ikon lewat worker, hasil kembali melalui pesan. Aktivitas ini bergantung pada fitur dan operasi. |
| Mode Game otomatis | `app/src/gamemode.rs:215` → `platform/src/gamemode.rs:58,74` → notifikasi Shell, cek frame kondisional, class/judul bila ada aturan → transisi memanggil callback pause/resume. `app/src/gamemode/rules.rs:32,51` baca/simpan aturan saat diperlukan | UI, tanpa enumerasi proses game dari probe. Teks identitas game tidak dimasukkan ke stream perf. Timer perf ikut berhenti selama Mode Game aktif. |
| Popup lain dan redraw | `app/src/traymenu.rs:221`, `app/src/spotlight.rs:1259`, `app/src/stage.rs:830`, `app/src/switcher.rs:287` → muat ikon. `app/src/prefs.rs:123,130` → preferensi tema dari registry | UI ketika permukaan terkait digambar. |
| Widget dan Quick Panel | `app/src/widgets.rs:155,165,346,365,627,670,1750` → file catatan, agenda lokal, direktori foto, simpan layout. Perintah bersihkan memori di `app/src/widgets.rs:1765` → `platform/src/sys.rs:189,199` iterasi PID dan OpenProcess | UI ketika fitur terkait dipanggil. Quick Panel juga menerima pesan worker; waktu handler mengukur pekerjaan sinkron penerimanya. |
| Clipboard | `platform/src/clipboard.rs:211,243,260,303,308,363,395` → retry OpenClipboard dengan sleep 12 ms, salin/dekode image atau teks | Handler clipboard memakai thread pemilik jendela. Kontensi saat aplikasi lain membuka clipboard dapat menunda pemompaan pesan. |
| Media, kalender, radio dan Bluetooth | `platform/src/media.rs:54,58,140,144,243,304,331`, `platform/src/agenda.rs:54,77,81`, `platform/src/radio.rs:28,49,61`, `platform/src/bt.rs:25,82,94` → WinRT async dengan join, notifikasi kembali ke UI | Jalur layanan memakai worker. Jangan mengatribusikan durasi join tersebut ke WndProc hanya dari kecocokan pencarian teks. |
| WMI, HTTP dan sleep worker | `platform/src/osd.rs:123`, `platform/src/brightness.rs:108,156` memulai worker WMI. `app/src/widgets.rs:1872` → `platform/src/weather.rs:31,42`; `platform/src/lyrics.rs:132,265`; `app/src/updates.rs:134,311` → `platform/src/update.rs:99,220`. Sleep lain di `platform/src/tray.rs:410,470`, `platform/src/sys.rs:227,231`, `platform/src/wins/focus.rs:124,128`, `app/src/menubar.rs:488,506` | Worker atau jalur uji. HTTP, menunggu unduhan, dan sleep ini tidak sendiri membuktikan thread UI terblokir. |
| Logging | `platform/src/log.rs:27` membuka dan menambahkan ke berkas log pada thread pemanggil | I/O sinkron juga memengaruhi pengukuran. Jumlah dan laju sampel perf dibatasi. |

## Membaca jejak

Keluar dari instance lama, lalu jalankan `archyt.exe --debug-perf`. Baca baris `perf:` di `%APPDATA%\ARCHYT\archyt.log`. Untuk metadata pemilihan kandidat dan slot appbar, ulangi dengan `archyt.exe --debug-perf --debug-smart`. Jalankan satu skenario per sesi bila batas tercapai.

- `heartbeat gap_ms` mengukur interval aktual timer 100 ms yang melewati 200 ms. Timer pesan berprioritas rendah juga dapat terlambat karena antrean penuh. `handler` mencatat WndProc di atas 40 ms. Cocokkan kelas, ID pesan dan tick. Hitungan `suppressed` merangkum sampel sekelompok yang dilewati. Maksimum 400 baris perf per sesi.
- `start first_show` mengukur dari timestamp input Windows sampai kembali dari show_active dan mengecek visibilitas HWND. Klik menggunakan timestamp pesan pemicu, tombol Windows menggunakan timestamp key-up. Fase apps, tray, ikon cache-miss, layout tanpa ikon, dan show memakai mikrodetik. Sisa waktu mencakup antrean dan pekerjaan lain. `first_paint` mencatat WM_PAINT pertama yang teramati sesudah show bila pesan itu datang. Presentasi piksel DWM bisa menyusul dan perlu pengukuran eksternal.
- `deck hit-test/down/up/action` membedakan hit-test native, hit slot, press yang tersimpan, dan dispatch aksi. Lihat capture milik Deck, status popup/hook, umur pesan dan waktu sejak down. `down-skipped/up-skipped` menandai callback yang tidak memperoleh state Deck. Hit-test bisa timbul karena gerakan mouse. Ketiadaan pesan klik hanya menunjukkan Deck tidak mengamatinya.
- `geometry` memakai hasil evaluate_on yang sungguh dipakai, sebelum preferensi above_fullscreen. `decision` memuat input efektif, HWND foreground saat keputusan, class, rect Win32, IsZoomed, IsIconic dan should_hide. Policy dapat memakai overlap tersimpan. `hide-start` menandai pemanggilan animasi. Bandingkan tick, monitor tiap bar dan pasangan rcMonitor/rcWork yang diperiksa tiap detik.
- `late=true` menandai keputusan pertama yang berkorelasi setelah 400 ms. `no-decision` berarti tidak teramati evaluasi geometri yang berkorelasi untuk instance bar Pintar sebelum batas atau sebelum foreground berikutnya. Geometri yang sama dapat menghasilkan baris geometry tanpa keputusan baru. `source=heartbeat` menandai foreground eksternal yang teramati lewat sampling; umurnya dihitung sejak sampel. Event yang sangat cepat dapat lolos di antara sampel. Dalam safe-mode tracker normal dinonaktifkan.
- Perf mengamati kelas foreground, tanpa judul, path executable, atau isi clipboard. Timer dan observer diagnostik berhenti mengumpulkan data selama Mode Game aktif.

## Checklist manual dan lembar ukur

- [ ] Buka/tutup Start 20 kali. Pisahkan klik Deck dan tombol Windows, bedakan pembukaan pertama dan cache hangat. Simpan sampel per pemicu dan catat median/maksimum.
- [ ] Mode Pintar, jendela kecil jauh dari bar, lalu seret hingga beririsan. Ulangi dengan maximize, custom-frame dan video F11. Catat monitor, work area, input kebijakan, decision, dan hide-start tiap bar.
- [ ] Alt+Tab cepat, klik Deck saat popup terbuka dan setelah ditutup. Catat apakah ada down, up, capture dan action.
- [ ] Dua monitor dengan DPI berbeda. Aktifkan Deck ikuti-kursor, pindahkan kursor dan foreground antar-monitor. Catat bila pusat jendela dan bar ada di monitor berbeda.
- [ ] Ulangi dengan `--safe-mode --debug-perf` sebagai pembanding pada permukaan yang tersedia. Ulangi normal dengan Ubin Desktop dan Mode Game masing-masing mati/aktif. Sesudah keluar Mode Game, cek heartbeat kembali tanpa menjumlahkan waktu jeda.
- [ ] Untuk mencocokkan angka dengan keluhan visual, rekam layar dan input. Tandai frame pertama menu terlihat dan bandingkan dengan first_show/first_paint.

| Skenario | n | Median trigger → show (ms) | Maksimum (ms) | Fase dominan / gap / keputusan |
|---|---:|---:|---:|---|
| Start klik, dingin/hangat | | | | |
| Start tombol Windows, dingin/hangat | | | | |
| Deck / Rail / Visor | | | | |

H1 memiliki jalur sinkron yang terkonfirmasi dalam kode; kontribusinya terhadap keluhan belum diukur. H2 berlaku untuk jendela biasa dengan pengecualian kebijakan di atas. H3 dan H4 masih memerlukan korelasi dari sesi reproduksi. Tidak ada perubahan penjadwalan tracker, kebijakan hide/show, pemuatan ikon, atau aksi klik pada langkah ini.


## Langkah 2 - perubahan untuk uji pembanding

Gunakan commit diagnostik `459ada4` sebagai pembanding. Tabel inventaris di atas merekam jalur sebelum perbaikan. Jalankan skenario yang sama di kedua build dengan konfigurasi, monitor, metode input, dan flag log yang sama.

- **Start** (`ec15dbe`). Menu dapat tampil saat satu worker menyiapkan daftar aplikasi tray dan bitmap ikon yang belum ada di cache. Tombol aplikasi dan pencarian memakai daftar yang sudah tersedia. Ikon sementara memakai glyph, lalu worker mengirim satu pemberitahuan per batch. Surface Composition tetap dibuat di UI. Guard pekerjaan latar mencegah enumerasi proses bersamaan dengan Mode Game aktif. Waktu `tray_us` dan `icons_us` pada `first_show` hanya mencakup pekerjaan UI sebelum tampil. Durasi penyelesaian worker terpisah dari angka tersebut.
- **Mode Pintar**. Event tracker yang sudah ada menjadwalkan satu pemeriksaan geometri setelah 40 ms. Event berikutnya membiarkan tenggat pertama berjalan. Pemeriksaan pengaman setiap 1 detik mengambil foreground aktual, lalu memeriksa geometri bar yang mengaktifkan mode Pintar. Ketika foreground milik ARCHYT, evaluasi memakai foreground eksternal tersimpan. Pemeriksaan Deck ini tidak membangun ulang daftar aplikasi. Safe-mode melewati penjadwalan tambahan dan Mode Game menjedanya.
- **Geometri**. Unit test menjalankan fungsi yang dipakai oleh evaluator produksi dan diagnostik. Kasus mencakup frame kustom dengan dan tanpa irisan, maximized bercaption, fullscreen, dan Deck berpindah antara monitor berkoordinat negatif dan positif.
- **Uji manual tambahan**. Buka Start untuk pertama kali lalu langsung ketik pencarian, tutup dan buka lagi selama ikon masuk. Pastikan pilihan tetap benar. Saat kursor berpindah monitor, ulangi maximize tanpa menggerakkan kursor lebih lanjut. Periksa jejak geometry dan hide-start pada monitor tujuan. Tabel pengukuran di atas belum diisi.
