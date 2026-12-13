# Laporan Mode Game dan Ubin Desktop ARCHYT

14 Desember 2026 · Implementasi hingga Langkah 4D · Windows 11

**Mode Game tersedia dari Pengaturan, Quick Panel, dan tray.** Auto juga menerima aturan class dan judul foreground. Flag `--debug-game` merekam transisi dan penundaan. Pengukuran CPU dan pengujian fokus saat bermain masih diperlukan.

[Status Mode Game](#status-per-langkah) | [Inventaris lengkap Ubin Desktop](#inventaris-ubin-desktop-archyt)

## Status per langkah

| Langkah | Status | Commit | Hasil |
|---|---|---|---|
| 1. Inventaris dan desain | Selesai | `66bb669` | Memetakan hook, timer, watcher, animasi, pekerjaan jaringan, transaksi yang harus selesai, serta urutan jeda dan pemulihan. |
| 2. Logika keputusan | Selesai | `af9368b` | State machine Rust murni menerima status Shell, hasil pemeriksaan fullscreen, override dan waktu yang dapat disuntikkan. |
| 3. Integrasi Windows | Selesai pada tingkat implementasi | `e309e02` | Probe foreground, pengendali thread UI, kontrol tray, registrasi komponen, serta jalur shutdown dan pemulihan. |
| Integrasi Ubin Desktop | Tersambung | `1097803` | Ubin mendaftar melalui callback yang sama. Pengelola menutup interaksi, menjeda worker ikon dan menyembunyikan host. Setelah keluar, posisi dan tampilan dihitung ulang. |
| 4A. Preferensi sesi | Selesai | `bb81d7c` | Sakelar dan pemicu persisten, prioritas flag sesi, serta ekspor yang mempertahankan pilihan lokal saat impor. |
| 4B. Kontrol dan umpan balik | Diimplementasikan | `6026c2b` | Tile dan tooltip tray menampilkan status serta alasan penundaan. Hotkey pilihan pengguna tetap tersedia saat mode aktif. |
| 4C. Game saya | Selesai | `353a07c` | Aturan foreground lokal, konfirmasi setelah lima detik, dan masa hidup timer Menunggu. |
| 4D. Diagnostik dan panduan | Selesai | `feat(game): add bounded transition diagnostics and game mode guide` | Log opt-in, panduan reproduksi dan batasan penggunaan. |

## Perkembangan terbaru setelah integrasi Mode Game

Lima commit berikut menambahkan **Ubin Desktop** ke ARCHYT. Kaitannya dengan Mode Game adalah saat permainan dimulai dan berakhir. Setelah pengendali mengizinkan transisi masuk, pengelola ubin menutup panel folder dan area drop sementara, mengakhiri interaksi, serta menyembunyikan ubin. Saat keluar, pengelola menghitung ulang posisi pada monitor yang tersedia dan menampilkan kembali koleksi.

| Commit | Perubahan Ubin Desktop |
|---|---|
| `53bc3af` | Inventaris dan desain menetapkan satu jendela host per monitor yang berisi ubin. |
| `a87d62a` | Model menyimpan urutan item, status konfirmasi, posisi dan ukuran dalam `tiles.txt` versi 1. Batasnya 60 ubin per profil dan 30 aplikasi per folder. |
| `1097803` | Ubin aplikasi bisa ditambah dari dialog file atau daftar aplikasi terpasang, lalu dipindah dan diubah ukurannya sesuai DPI monitor. Pengelola ubin mendaftar ke mekanisme jeda dan pemulihan Mode Game. |
| `6b65ff7` | Folder mendapat pratinjau ikon dan panel grid. Pengguna dapat membuka aplikasi dengan panah dan Enter, mengeluarkannya ke desktop, atau menghapus entri dari folder. |
| `d9cd216` | Seret antarubin sejauh 6 piksel untuk mulai menggabungkan aplikasi. Explorer dapat menambahkan EXE atau LNK lokal. Dalam mode edit, panah memindahkan ubin 4 DIP dan Shift+panah mengubah ukurannya. Ekspor/impor setelan kini mencakup koleksi ubin. |

Aplikasi hasil drop atau impor meminta konfirmasi saat pertama dibuka. Ekspor menampilkan peringatan karena berkas dapat memuat path lokal dan nama pengguna. Bundel lama tanpa bagian ubin mempertahankan koleksi yang sudah ada. Sakelar Ubin Desktop mengikuti pilihan lokal.

**Verifikasi integrasi yang masih diperlukan:** buka panel folder, alihkan fokus ke game, lalu keluar dari game. Periksa bahwa ubin kembali ke monitor yang sesuai, panel lama tetap tertutup, dan panel yang dibuka kembali menerima input keyboard serta klik luar. Ulangi dengan area drop Explorer terbuka. Hasil otomatis dan pemeriksaan privasi kedua EXE tercatat dalam [laporan Ubin Desktop](#inventaris-ubin-desktop-archyt).

## Cara memakai versi saat ini

Buka **Pengaturan → Umum → Mode Game**, aktifkan fitur, pilih pemicu, lalu mulai ulang ARCHYT. Default instalasi lama dan baru adalah mati dengan pemicu manual. Kedua flag berikut mengesampingkan preferensi untuk satu sesi. Safe mode mengabaikan keduanya.

Pada layout bawaan, tile muncul ketika fitur diaktifkan untuk sesi tersebut. Pada layout kustom, tambahkan **Mode Game** melalui **Edit Kontrol → Utilitas**. Ketika tile menampilkan *Menunggu*, alasannya muncul bersama status. Permintaan diperiksa kembali setiap detik selama tertunda. Klik lagi untuk membatalkan. Saat mode aktif, Quick Panel ditutup dan status dapat dibaca melalui tooltip tray.

Hotkey default mati. Pengaturan menawarkan **Ctrl+Shift+G** atau **Ctrl+Alt+G**. Windows memeriksa ketersediaan ketika kombinasi didaftarkan. Jika penggantian berbenturan, pintasan sebelumnya tetap tersedia dan Settings menampilkan pesan. Selama Mode Game, hotkey yang berhasil didaftarkan ini dapat digunakan untuk keluar.

| Perintah | Perilaku |
|---|---|
| `archyt.exe --game-mode` | Menyiapkan kontrol manual. Klik kiri ikon ARCHYT di tray untuk masuk, lalu klik lagi untuk keluar. Mode manual tidak memasang timer deteksi. |
| `archyt.exe --game-mode-auto` | Mengaktifkan pemeriksaan otomatis sekali per detik. Klik kiri tray memberi override manual. Setelah mode nonaktif, menu tray dapat mengembalikan sesi ke Auto. |

Jika ikon tray sulit dijangkau saat mode aktif, jalankan `archyt.exe` sekali lagi. Mekanisme satu instance memberi sinyal kepada ARCHYT yang berjalan untuk keluar dari Mode Game. Untuk game borderless yang tidak memicu deteksi otomatis, gunakan kontrol manual atau aturan jendela.

## Keputusan masuk dan keluar

- **Masuk otomatis** menerima kecocokan aturan jendela atau kombinasi status Shell `QUNS_RUNNING_D3D_FULL_SCREEN` dan geometri foreground fullscreen. Sinyal harus stabil minimal 1 detik. Status sibuk, presentasi, atau geometri fullscreen saja tidak cukup. Pendekatan ini mengurangi salah deteksi pada browser F11 dan dapat melewatkan game borderless.
- **Keluar otomatis** memerlukan hilangnya kondisi game selama minimal 2 detik. Transisi otomatis juga memiliki interval minimum 2 detik. Sinyal yang berbalik, jam mundur, sampel yang terputus lebih dari 3 detik, dan resume daya membuang pengamatan tertunda. Waktu yang terlihat pengguna juga bergantung pada waktu sampel timer.
- **Masuk manual** melewati penundaan deteksi, tetapi tetap menunggu kondisi aman. Pengendali menunda jeda bila ARCHYT memegang mouse capture, jendela ARCHYT sedang aktif, terdapat dialog edit, atau ada transaksi seperti Scene yang memarkir jendela, animasi pembukaan FX, transfer Send, maupun pemasangan pembaruan. Permintaan manual yang tertunda dicoba kembali selama masih diminta.
- **Pemulihan** menjalankan callback dalam urutan terbalik. Nama registrasi mencegah duplikasi. Komponen yang mendaftar ketika mode sudah aktif langsung dijeda. Saat shutdown, pengendali melepas timer dan menyerahkan cleanup kepada pemilik komponen.

## Cakupan jeda dan pekerjaan yang tersisa saat aktif

| Komponen | Dampak selama Mode Game |
|---|---|
| Rail, Visor, Deck, widget, Ubin Desktop, HUD dan animasi | Permukaan ARCHYT disembunyikan, pemicu visual dan timer terkait dijeda, termasuk timer Deck yang mengikuti kursor. Popup lama tidak dibuka kembali saat resume. |
| Input, hotkey dan pelacak jendela | Hook klik luar popup, shortcut global, hot corners, listener clipboard, WinEvent tracker dan pemantau Explorer memakai jalur suspend masing-masing. Klik di luar popup dan hotkey perlu diverifikasi lagi sesudah resume. |
| Quick Search, Start, switcher, Overview, Quick Panel dan flyout tray | Panel aktif ditutup atau pemicunya ditahan. Pengendali menyaring pesan input dan timer untuk jendela ARCHYT terkait. |
| WMI, cuaca, lirik, pembaruan dan pemindaian unduhan | Pekerjaan baru ditahan. Sesi opt-in memakai subscription WMI yang dapat dibatalkan. Operasi HTTP yang mendukung pembatalan dan cleanup COM dapat membutuhkan waktu untuk selesai. |
| Scene, FX, taskbar dan appbar | Mode Game menunggu transaksi yang dapat memengaruhi jendela eksternal. Reservasi appbar dan marker takeover dipertahankan. Game borderless yang memakai work area masih dapat menyisakan ruang di sisi layar. |

Auto tetap memerlukan satu timer pendeteksi. Langganan audio/media pasif dan penunggu instance tunggal juga dapat tetap ada. Desain ini menekan aktivitas latar belakang, tetapi angka CPU dan memori saat bermain masih memerlukan pengukuran.

## Batas keamanan dan pemulihan

Probe Mode Game membaca status notifikasi Shell dan metadata jendela foreground melalui API Windows. Jalur probe tidak memerlukan handle proses game, pembacaan memori, injeksi DLL, atau enumerasi daftar proses game. Ini merupakan temuan dari kode. Kompatibilitas dengan produk anti-cheat tertentu belum diverifikasi.

Saat terjadi panic dalam mode aktif, ARCHYT meminta thread UI menutup instance. Pemulihan taskbar, ikon desktop, dan jendela mengikuti mekanisme ARCHYT yang sudah ada. Guard otomatis terkait dengan konfigurasi takeover. Penghentian paksa, jalur tanpa takeover, dan `archyt-guard --restore` tetap perlu diuji terpisah.

## Bukti verifikasi

| Sumber | Hasil | Cakupan |
|---|---|---|
| Dijalankan saat menyusun laporan pada `d9cd216` | `cargo test --workspace gamemode`: **9 lulus, 0 gagal** | Delapan tes keputusan dan satu tes registrasi. Meliputi sinyal sintetis game berhenti, Alt+Tab, F11, override manual, batas laju, perubahan waktu, resume, urutan callback dan duplikasi. |
| Catatan historis Langkah 3 pada `e309e02` | Check workspace, Clippy dan build release berhasil. Tes workspace: **318 lulus, 2 diabaikan**. | Hasil integrasi saat Langkah 3 diselesaikan. |
| Catatan historis workspace pada `d9cd216` | Check, Clippy dan build release berhasil. Tes workspace: **341 lulus, 2 diabaikan**. | Mencakup fitur ARCHYT lain. Hasil ini tidak mengukur kinerja game atau membuktikan perilaku Windows interaktif. |

### Pemeriksaan Langkah 4A dan 4B

| Langkah | Pemeriksaan workspace | Hasil tes | File implementasi |
|---|---|---|---|
| 4A | Cargo check, test, Clippy semua target, build release | 343 lulus, 2 diabaikan | `app/src/{main,settings_win}.rs` dan `core/src/{settings,bundle,gamemode,i18n}.rs` |
| 4B | Cargo check, test, Clippy semua target, build release | 344 lulus, 2 diabaikan | `app/src/{main,mainwin,controlcenter,settings_win,gamemode}.rs`, `app/src/gamemode/hotkey.rs` dan `core/src/{settings,bundle,controls,gamemode,i18n}.rs` |

Lokasi kode pada tabel relatif terhadap `crates/`. Langkah 4B juga memperbarui laporan ini. Jumlah peringatan Clippy per target sama dengan baseline. Tes baru mencakup prioritas flag dan safe mode, preservasi preferensi lokal saat impor, kombinasi hotkey yang didukung, serta pembatalan permintaan tertunda. Pemeriksaan otomatis tersebut belum mengukur perubahan fokus, bentrok hotkey sistem, atau kinerja saat game berjalan.

### Hasil Langkah 4C dan 4D

| Langkah | Pemeriksaan otomatis | File yang berubah |
|---|---|---|
| 4C | Check workspace, tes workspace, Clippy semua target dan build release. 348 tes lulus, 2 diabaikan. | Core: `gamemode.rs`, `gamemode/rules.rs`, `i18n.rs`. Platform: `gamemode.rs`. App: `main.rs`, `mainwin.rs`, `settings_win.rs`, `gamemode.rs`, `gamemode/rules.rs`, `desktop_tiles.rs`, `desktop_tiles/dialog.rs`. |
| 4D | Cargo check, check workspace, tes workspace, Clippy semua target dan build release. 349 tes lulus, 2 diabaikan. | App: `main.rs`, `gamemode.rs`, `gamemode/diagnostics.rs`. Dokumen: README, panduan pengguna dan laporan ini. |

Tes timer memakai jendela khusus pesan dan memeriksa bahwa registrasi sudah dilepas sesudah pembatalan dan penghancuran pemilik. Pengendali melepas timer retry ketika status Menunggu berakhir, termasuk saat keluar dan shutdown. Pesan timer yang tersisa di antrean diperiksa terhadap registrasi yang masih aktif. Timer sampling Auto memiliki masa hidup tersendiri.

Aturan disimpan di `game_windows.txt` dalam direktori konfigurasi lokal. Judul dan class hanya diambil dari jendela foreground eksternal. Diagnostik mencatat perubahan, bukan setiap sampel. Angka CPU tetap menunggu pengukuran yang bisa dibandingkan.

## Uji penerimaan Windows yang masih diperlukan

| Skenario | Yang perlu diamati |
|---|---|
| Game fullscreen eksklusif, borderless dan video browser F11 | Auto masuk dan keluar pada game yang memenuhi syarat. F11 tidak memicu aktivasi hanya karena ukuran jendela. Kontrol manual tetap dapat dipakai pada borderless. |
| Alt+Tab cepat, game crash, sleep/resume dan dua monitor | Tidak ada kedipan berulang. Setelah sinyal benar-benar hilang, bar, widget dan ubin kembali pada monitor yang tepat. |
| Aturan game borderless | Pilih jendela lewat hitung mundur, konfirmasi potongan judul, lalu uji judul berubah, class mirip, Alt+Tab dan penghapusan aturan. |
| Fokus, hook dan hotkey | Selama game, gerakan ke hot corner serta hotkey ARCHYT tidak membuka UI. Sesudah keluar, hotkey, Deck yang mengikuti kursor, dan penutupan popup lewat klik luar kembali berfungsi. |
| Preferensi dan impor | Mulai ulang dengan pemicu manual dan otomatis. Periksa prioritas flag sesi dan safe mode. Impor bundel dengan pemicu yang berbeda ke profil lokal yang mati dan aktif. |
| Tile, tray dan hotkey | Tunda aktivasi dengan dialog terbuka. Periksa alasan, pembatalan, pemulihan, fokus dan status tray. Uji saat kombinasi dimiliki program lain dan setelah ARCHYT berhenti. |
| Task Manager dan pemulihan worker | Bandingkan CPU ARCHYT sebelum, selama, dan setelah Mode Game dengan widget serta konfigurasi yang sama. Periksa WMI, cuaca dan lirik dapat melanjutkan pembaruan. |
| Penghentian paksa dengan dan tanpa takeover | Periksa taskbar, ikon desktop, marker Scene/FX dan hasil pemulihan guard. Catat hasil tiap konfigurasi secara terpisah. |

## Referensi proyek

- [Inventaris lengkap dan hasil historis Mode Game](GAME-MODE-INVENTORY.md)
- [State machine dan tes keputusan](../crates/core/src/gamemode.rs)
- [Probe Windows dan kendali pekerjaan latar belakang](../crates/platform/src/gamemode.rs)
- [Pengendali dan tes urutan callback](../crates/app/src/gamemode.rs)
- [Registrasi komponen saat startup](../crates/app/src/main.rs) dan [kontrol tray](../crates/app/src/mainwin.rs)
- [Implementasi Ubin Desktop](../crates/app/src/desktop_tiles.rs) dan [laporan verifikasi workspace](#inventaris-ubin-desktop-archyt)

## Inventaris Ubin Desktop ARCHYT

13 Desember 2026 · Langkah 1 · Baseline `e309e02`

### Sistem widget saat ini

| Area | Perilaku berdasarkan kode |
|---|---|
| Jendela dan render | Manager di `crates/app/src/widgets.rs:391` memakai satu HWND untuk pesan kontrol dan timer. Setiap widget punya HWND dan permukaan Windows Composition sendiri, dibuat oleh `Mgr::spawn` di `crates/app/src/widgets.rs:691`. `Popup::new` memakai `WS_POPUP`, `WS_EX_NOREDIRECTIONBITMAP`, `WS_EX_TOOLWINDOW`, `WS_EX_TOPMOST`, dan `WS_EX_NOACTIVATE`. Jalur widget biasa tidak memakai `WS_EX_LAYERED`. |
| Urutan jendela | Widget dipindah ke `HWND_BOTTOM` sebelum tampil lewat `SW_SHOWNOACTIVATE`. Handler `WM_WINDOWPOSCHANGING` mempertahankan posisi bawah pada perubahan z-order selama `FLOAT` mati. Saat drag, widget sementara naik dan kembali ke bawah setelah diletakkan. `WM_MOUSEACTIVATE` mengembalikan `MA_NOACTIVATE`. Perilaku ini mengikuti z-order jendela desktop. [SetWindowPos](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowpos) |
| Penyimpanan | `widgets.txt` menyimpan `jenis x y [nama_perangkat]` per baris. `x` dan `y` adalah posisi absolut piksel layar dan dapat negatif. Nama perangkat adalah kunci opsional. Pembaca lama melewati baris rusak dan menerima format tiga kolom. Ukuran berasal dari jenis widget dan skala yang dipakai manager. `crates/core/src/widgets.rs:173`, `crates/app/src/widgets.rs:626`. |
| Posisi dan monitor | Saat muat, manager mencari monitor tersimpan, memilih posisi grid terdekat pada monitor terkait, dan menulis ulang posisi yang disesuaikan. Nama monitor yang sudah tidak ditemukan jatuh ke monitor utama dengan offset awal. Saat konfigurasi berubah, jalur pusat memulihkan jendela ARCHYT yang keluar layar, lalu manager memperbarui asosiasi perangkat dari posisi aktual. `crates/app/src/mainwin.rs:117`, `crates/app/src/widgets.rs:514`. |
| Drag dan menu | Mouse down menyimpan offset grab dan mengambil capture. Gerak lebih dari 4 px mulai menggeser widget. Mouse up melepaskan capture dan menjalankan snap/penyimpanan. Drag lama juga dapat dimulai di luar mode edit. Klik kanan memakai `dock::menu::Menu`, dengan aksi khusus widget, Edit, dan Hapus. Dismissal membedakan HWND menu dari HWND manager yang menerima notifikasi. `crates/app/src/widgets.rs:2218`, `crates/app/src/widgets.rs:2751`, `crates/app/src/dock/menu.rs:486`. |
| Win+D | Widget tidak punya handler khusus untuk Show Desktop. Perilaku menyembunyikan, menampilkan dan mengurutkan ulang bergantung pada Shell dan aturan z-order widget. Visibilitas sebenarnya setelah Win+D perlu diuji manual. |
| Scene dan Mode Game | Scene punya kebijakan visibilitas ikon desktop tersendiri di `crates/app/src/stage.rs:221`. Widget tidak mengikuti kebijakan itu. Mode Game sudah memiliki callback widget yang menghentikan timer, menutup galeri dan menyembunyikan HWND hingga resume. `crates/app/src/widgets.rs:474`, `crates/app/src/main.rs:128`. |
| DPI, layar, sleep/resume | Proses mengatur Per Monitor V2 saat startup, tetapi manager widget menyimpan satu `GetDpiForSystem()/96` untuk semua widget. WndProc meneruskan `WM_DISPLAYCHANGE` dan `WM_DPICHANGED` ke debounce pusat 750 ms. Timer widget 1 detik menghitung ulang widget setelah message loop berjalan lagi. Pada baseline ini handler daya pusat mereset observasi Mode Game, sementara widget tidak memiliki jalur resume daya tersendiri. `crates/app/src/main.rs`, `crates/app/src/widgets.rs:391`, `crates/app/src/mainwin.rs:286`. |

### Ikon dan peluncuran

- `crates/platform/src/icons.rs:87` mencoba override, paket ikon, lalu Shell. Untuk Shell, `IShellItemImageFactory` meminta `(2 × px).clamp(128, 256)` piksel dan memanggil `fit` untuk mengecilkan bitmap ke kebutuhan pemanggil. `fit` mempertahankan ukuran asli bila bitmap lebih kecil. Jalur ini bisa memperoleh sumber resolusi besar, tetapi tidak menyimpan kumpulan 32/64/128/256 untuk tiap aplikasi.
- Deck memberi worker satu ukuran untuk setiap instance worker, lalu menyimpan permukaan Composition berdasarkan path. Start Menu dan Spotlight juga memuat ukuran sesuai kebutuhan tampilan dengan cache permukaan mereka sendiri. Override global di modul ikon memetakan path ke gambar kustom. Tidak ada cache bitmap multiukuran lintas fitur yang bisa langsung dipakai oleh Ubin Desktop. `crates/platform/src/icons.rs:192`, `crates/app/src/dock/mod.rs:478`, `crates/app/src/startmenu.rs:628`, `crates/app/src/spotlight.rs:1258`.
- Daftar Start Menu menggabungkan pin dari konfigurasi dan snapshot AppsFolder. Untuk pemilih Ubin Desktop, pakai snapshot `nacre_platform::apps` sebagai sumber aplikasi terpasang. Pin hasil impor dapat muncul di Start Menu dan bukan bukti asal tepercaya. `crates/platform/src/apps.rs:16`, `crates/app/src/startmenu.rs:300`.
- `launch::open` menghapus sufiks mulai dari `?`, menangani beberapa target sistem dan AppsFolder, lalu menyerahkan path lain ke Shell tanpa argumen bebas. Ini jalur dispatch umum. Semua target ubin harus lolos validasi sebelum diserahkan ke sana. `crates/platform/src/launch.rs:172`.
- `pick::open_file` sudah memakai `IFileOpenDialog` dengan filter file dan hasil filesystem. Ia belum menyetel `FOS_NODEREFERENCELINKS`. Pada pemilih baru, setel opsi itu dan periksa ekstensi hasil dialog agar `.lnk` disimpan sebagai shortcut itu sendiri. `crates/platform/src/pick.rs:25`. [Opsi dialog file](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/ne-shobjidl_core-_fileopendialogoptions)

### Arsitektur yang dipilih

| Pilihan | Dampak |
|---|---|
| Satu HWND per ubin | Hit testing dan clipping mengikuti batas alami HWND. Dengan 60 ubin, jumlah HWND dan target Composition juga dapat mencapai 60. Pengelolaan urutan jendela, DPI, dan penghancuran resource diulang untuk setiap ubin. |
| **Satu host per monitor yang punya ubin** | Gunakan satu HWND dan satu target Composition per monitor terisi, dengan satu visual ringan per ubin. Model ubin tetap terpisah dari host. Host membutuhkan region input dari gabungan rect ubin serta hit testing berdasarkan urutan gambar saat ubin saling tumpang tindih. Ini pilihan tahap berikutnya. |

- Buat host kosong hanya sebagai state Rust. HWND dibuat saat monitor mendapatkan ubin pertama dan dihancurkan saat ubin terakhir dipindah atau dihapus. Gunakan `WS_EX_NOACTIVATE` dan z-order bawah melalui API Win32 publik. Hit testing memakai region gabungan ubin dan pegangan aktif, supaya ruang kosong tetap dapat diklik oleh Explorer. Gunakan `SetWindowRgn` pada perubahan geometri saja. Setelah API sukses, Windows memiliki HRGN. Jalur gagal membebaskan HRGN dan menyembunyikan host sampai region valid. Hindari bitmap sebesar satu monitor dan redraw/polling saat idle. Hubungan z-order dengan wallpaper dan ikon Explorer menjadi uji penerimaan, karena kode widget lama saja belum membuktikan perilaku tersebut di semua konfigurasi Windows 11. [SetWindowRgn](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowrgn)
- Simpan posisi dan ukuran dalam DIP relatif terhadap pojok kiri atas work area monitor. Kunci tetap nama perangkat. Gunakan DPI aktual HWND host melalui `GetDpiForWindow` setelah ditempatkan, dan perbarui dengan pesan `WM_DPICHANGED`. Gabungkan pesan DPI dan perubahan layar melalui debounce yang ada. Rekonsiliasi manager ubin menjadi sumber geometri host, sehingga pemulihan jendela umum tidak membuat host bolak-balik monitor. Ubin yang kehilangan monitor berpindah ke monitor utama, lalu diclamp sebelum dikonversi ke piksel layar bertanda. Pindah lintas monitor mempertahankan ukuran DIP, menggunakan DPI host tujuan, dan menyimpan posisi baru sekali saat drag selesai. Jika work area terlalu kecil untuk memenuhi kedua batas ukuran, tampilkan kembali saat tersedia posisi yang sah. [WM_DPICHANGED](https://learn.microsoft.com/en-us/windows/desktop/hidpi/wm-dpichanged)
- Hitung resize delapan arah dan clamp di core dengan aritmetika yang tidak meluap. Grid 8 DIP opsional dan mati secara default. Gambar ikon sekitar 60% dari sisi pendek dengan label bila muat. Pratinjau folder memakai 1×1, 2×2, atau 3×3. Panel folder adalah satu popup milik manager dengan fokus keyboard hanya setelah pengguna membukanya secara eksplisit. Mode edit juga dapat memakai kontrol kecil yang menerima keyboard secara eksplisit, agar Esc tersedia tanpa hook keyboard. Klik biasa pada host tetap berjalan tanpa mengaktifkan host.
- Pakai cache ikon khusus ubin, dibagi antar ubin dengan target sama. Indeks dengan identitas target dan ukuran 32/64/128/256. Muat malas lewat worker on demand, deduplikasi permintaan dan batasi total byte dengan penggusuran cache. Pilih hasil riil terdekat yang memenuhi ukuran, atau tampilkan aset lebih kecil pada ukuran aslinya. Tahan hasil worker lama ketika DPI, target atau generasi UI berganti. Lepaskan HBITMAP dan DC di semua jalur. Hindari ekstraksi remote dan pemanggilan provider Shell pada path tidak terkonfirmasi. Ubin UNC dan shortcut yang bisa mengarahkan Shell ke jaringan dapat memakai ikon generik tanpa resolving target di latar belakang. [IShellItemImageFactory::GetImage](https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-ishellitemimagefactory-getimage)
- Dismiss popup ubin melalui satu owner dengan `begin_dismiss`/`end_dismiss`. Pakai HWND popup yang sedang terlihat sebagai POPUP dan HWND manager sebagai NOTIFY. Tutup popup lama sebelum menggantinya. Escape, kehilangan capture, disable, perubahan monitor, pause Game Mode, dan shutdown harus membersihkan state pada owner. Bila klik luar datang setelah popup diganti, abaikan notifikasi lama. Tidak diperlukan hook global tambahan.
- Daftarkan callback `desktop tiles` pada `crates/app/src/gamemode.rs:45` dari lifecycle modul ubin. Pause menutup menu, menghentikan drag, menahan hasil ikon, dan menyembunyikan host lewat `SW_HIDE`. Resume mengoreksi monitor dan menampilkan host yang sah lewat `SW_SHOWNOACTIVATE` tanpa membuka kembali panel lama. Disable dan safe mode meninggalkan desktop dalam kondisi normal. Scene dan Mode Game tidak mengubah pengaturan ikon desktop Windows melalui fitur ubin.

### Penyimpanan dan kepercayaan

Gunakan **`tiles.txt` terpisah dan berversi** di direktori data ARCHYT. Header `format=1` membedakan versi dan mengizinkan penolakan versi yang belum didukung. Rekaman ubin dan item folder menyimpan ID stabil dan urutan item. Pakai encoding bidang dengan pemisah yang eksplisit untuk nama Unicode. Lewati rekaman rusak atau referensi yatim, abaikan kunci tambahan pada versi yang didukung, dan tolak duplikat ID. File yang hilang berarti belum ada ubin. Simpan dengan file sementara dan replace agar file lama bisa dipertahankan bila penulisan gagal. File utama `widgets.txt` tetap mengikuti skema widget lama.

- Terapkan cap sebelum parsing dan alokasi besar, dengan batas core 60 ubin, 30 item per folder, tanpa folder bersarang, nama 64 karakter dan path 1024 karakter. Bersihkan kontrol dan karakter arah yang bisa menyamarkan label. Clamp tiap sisi dari 56 DIP sampai 60% dimensi work area yang bersangkutan. Parser dan layout harus diuji terhadap koordinat negatif serta nilai ekstrem.
- Bedakan target path lokal `.exe`/`.lnk` dan identitas AppsFolder dari daftar Shell. Tolak path relatif, traversal, namespace perangkat, alternate data stream, kontrol dan path yang dapat ditafsirkan ulang oleh `launch::open`. UNC hanya boleh diterima melalui dialog file yang memang dipakai untuk memilihnya. Akses jaringan yang mungkin dilakukan Windows sesudah pengguna memilih dan menjalankan shortcut atau path remote tetap tindakan eksplisit. Ubin tidak membutuhkan telemetri, server, atau poller jaringan.
- Saat impor di Langkah 5, paksa status `Unconfirmed` pada setiap entri termasuk item folder, meski file menyatakan `Trusted`. Jangan gunakan konfirmasi lokal untuk target yang sudah berubah. Minta konfirmasi ketika pertama kali akan membuka target, tampilkan target sesuai kebutuhan keputusan pengguna, dan kirim `.lnk` sebagai file shortcut ke Shell. File ekspor sebaiknya memakai identitas aplikasi portabel jika tersedia. Jika tetap memuat path lokal, tampilkan pemberitahuan sebelum ekspor. Log dan laporan tidak menyalin path target.

### Uji manual yang masih diperlukan

- Win+D berulang, klik di sela ubin, overlay Explorer, Scene, sleep/resume, dan penghentian paksa ARCHYT. Periksa khususnya z-order host dan pastikan ikon desktop Windows masih berperilaku seperti sebelumnya.
- DPI 100%/150%, perpindahan dua arah antar monitor termasuk monitor kiri/atas, monitor dicabut, dan perubahan resolusi. Periksa bentuk region, ketajaman ikon, dan apakah posisi tetap di work area.
- Drag/resize dalam mode edit, Esc dan klik luar, klik biasa tanpa fokus host, shortcut rusak dan item hilang, serta pergantian cepat antara folder, Start, tray dan Quick Panel.
- Batas 60 ubin, folder 1/4/9/30 item, penggunaan memori dan CPU idle, kebocoran handle setelah tambah/hapus berulang, dan pemulihan host setelah Mode Game. Uji juga fitur mati dan safe mode pada profil tanpa ubin.
- Pemilihan `.lnk` yang mempertahankan file shortcut, input impor yang meminta persetujuan, serta tidak adanya ekstraksi ikon remote pada fase preview. Inventaris ini tidak menjalankan skenario Windows interaktif tersebut.

### Hasil otomatis Langkah 1

| Perintah | Hasil |
|---|---|
| `cargo check --workspace` | Lulus. |
| `cargo test --workspace` | 318 lulus, 2 diabaikan, 0 gagal. |
| `cargo clippy --workspace --all-targets` | Lulus dengan peringatan baseline. |
| `cargo build --release` | Lulus. |

Langkah ini mengubah dokumen inventaris saja. Hasil otomatis di atas memeriksa baseline kode.

### Implementasi Langkah 3

Di Settings → Widget desktop, aktifkan **Ubin desktop**, lalu pilih **Tambah ubin**. Dua sumbernya adalah file aplikasi atau pintasan melalui dialog dan daftar aplikasi terpasang Windows. Klik kiri membuka aplikasi. Klik kanan menampilkan Buka, Edit ukuran dan posisi, Ubah nama ubin, dan Hapus ubin. Dalam mode edit, geser bagian tengah ubin untuk memindahkannya atau tarik salah satu dari delapan pegangan. Escape dan klik luar menutup edit. Kontrol edit menerima fokus hanya setelah pengguna memilih Edit.

- `crates/app/src/desktop_tiles.rs` mengelola host non-topmost per monitor terisi, dengan satu target Composition dan region klik gabungan rect ubin. Penggeseran z-order tetap memakai aturan desktop bawah. Klik biasa tidak mengaktifkan host. Ubin baru mencari ruang kosong di monitor kursor sebelum memakai posisi cadangan. Perpindahan lintas monitor memakai DPI host tujuan. Perubahan DPI, layar, dan resume daya memakai debounce yang sudah ada.
- Posisi, nama dan ukuran disimpan ke `tiles.txt` melalui file sementara. Header rusak atau versi yang tidak didukung menyebabkan inisialisasi dibatalkan, sehingga file tidak tertimpa oleh keadaan kosong. Ubin yang kehilangan monitor dipasang pada work area tujuan melalui clamp core. Modul ini tidak memakai pengaturan visibilitas ikon desktop Windows.
- `crates/platform/src/desktop_tiles.rs` menangani dialog yang tidak mengurai pintasan, host dan region Win32, serta worker ikon. Cache ikon meminta 32/64/128/256 piksel sesuai kebutuhan, memakai ukuran bitmap aktual, dan membatasi cache berdasarkan biaya piksel. Ekstraksi latar belakang dibatasi pada executable drive tetap yang lolos pengecekan reparse serta ikon AppsFolder yang tersedia di cache Shell. Pintasan dan UNC memakai ikon generik agar preview tidak menyelesaikan target jaringan. Klik pengguna menyerahkan target yang dikonfirmasi ke Shell, termasuk pintasan sebagai file `.lnk`. Jalur ubin tidak menjalankan pencarian task berdasarkan nama executable dan tidak mencatat path target.
- `crates/core/src/settings.rs` dan `i18n.rs` menyimpan toggle default mati dan teks Indonesia/English. Mode aman menonaktifkan modul. Callback Mode Game menutup popup, melepaskan capture, menghentikan worker ikon, dan menyembunyikan host. Resume menempatkan ulang host dan menampilkannya tanpa aktivasi. `input.rs` menambahkan ID pesan dismissal opt-in untuk popup ubin, termasuk pergantian pemilik, melalui hook yang sudah ada.
- Folder, drop dari Explorer, dan impor/ekspor ubin berada pada langkah selanjutnya. Model sudah dapat menolak target yang tidak valid dan menandai target tak terkonfirmasi. Jika entri tak terkonfirmasi ada di penyimpanan lokal, ubin aplikasi meminta persetujuan sebelum dibuka. UI impor belum tersedia.

#### Uji Windows yang masih diperlukan

- Uji urutan host terhadap wallpaper, ikon Explorer, jendela aplikasi, dan widget saat Win+D, Scene, sleep/resume, dan penghentian paksa ARCHYT.
- Uji DPI 100%/150%, drag lintas monitor, monitor negatif atau dicabut, serta klik pada ruang kosong di antara ubin. Ukur beban pada 60 ubin.
- Uji buka EXE dan peluncuran `.lnk`, delapan pegangan, Escape, klik di luar, konflik antar-popup, dan pemulihan setelah Mode Game. Periksa juga tidak ada ubin pada default mati dan safe mode.

#### Hasil otomatis Langkah 3

| Perintah | Hasil |
|---|---|
| `cargo check --workspace` | Lulus. |
| `cargo test --workspace` | 332 lulus, 2 diabaikan, 0 gagal. Tes baru mencakup toggle opt-in dan penempatan awal tanpa tumpang tindih bila ruang tersedia. |
| `cargo clippy --workspace --all-targets` | Lulus dengan jumlah peringatan per target sama dengan baseline. |
| `cargo build --release` | Lulus. |

### Langkah 4 — Folder dan panel grid

Klik kanan ubin aplikasi, pilih **Buat folder dari ubin lain**, lalu pilih ubin kedua. Folder menggantikan ubin pertama pada posisi dan ukuran yang sama. Urutan awal mengikuti ubin yang diklik, lalu ubin yang dipilih. Gunakan **Ubah nama ubin** untuk mengganti nama folder.

Menu folder menyediakan **Tambah ubin ke folder**, **Keluarkan item ke desktop**, dan **Hapus item dari folder**. Mengeluarkan item memerlukan satu slot desktop kosong. Menghapus item hanya menghapus entri ARCHYT. Folder tetap tersedia ketika item terakhir dikeluarkan. Batasnya 30 item per folder dan 60 ubin desktop. Perubahan anggota disimpan sebagai satu perubahan di `tiles.txt` versi 1. Status konfirmasi mengikuti aplikasi saat dipindah.

Klik folder untuk membuka panel. Tombol panah memindahkan pilihan, Enter membuka aplikasi, dan Esc menutup panel. Klik di luar panel diteruskan ke kontrol yang diklik. Pada layar pendek, roda mouse atau panah menampilkan baris berikutnya. Panel mengikuti DPI dan area kerja monitor ubin. Pratinjau memakai hingga sembilan ikon. Saat folder dibuka, ARCHYT meminta ulang ikon anggotanya. Berkas lokal yang hilang mendapat ikon generik dan entrinya tetap bisa dihapus. Jika berkas dihapus selama panel terbuka, gambar yang sudah dimuat dapat bertahan sampai folder dibuka lagi.

| File | Perubahan |
|---|---|
| `crates/app/src/desktop_tiles/folder.rs` | Menu pengelolaan anggota, panel, navigasi, dan peluncuran item |
| `crates/app/src/desktop_tiles.rs` | Pratinjau, integrasi cache dan siklus hidup popup, konfirmasi target |
| `crates/core/src/tiles.rs` | Pengelompokan, posisi panel, sel yang terlihat, navigasi, dan tes |
| `crates/core/src/i18n.rs` | Teks menu dan status dalam bahasa Indonesia dan Inggris |
| `crates/platform/src/input.rs` | Klik luar panel dan tes pergantian pemilik popup |
| `docs/DESKTOP-TILES-INVENTORY.md` | Petunjuk dan hasil verifikasi Langkah 4 |

#### Verifikasi otomatis

`cargo check --workspace` berhasil. `cargo test --workspace` menghasilkan 336 tes lulus dan 2 diabaikan. Tes baru mencakup pengelompokan, navigasi pada monitor pendek, posisi panel di tepi monitor berkoordinat negatif, serta pesan penutupan saat pemilik popup berganti cepat. Tes popup menggunakan jendela khusus pesan dengan identitas pemilik sintetis. `cargo clippy --workspace --all-targets` berhasil dengan jumlah peringatan per target yang sama seperti Langkah 3.

Build release berhasil dengan `cargo build --release`.

#### Perlu uji manual pada Windows

- Buka folder berisi 1, 4, 9, dan 30 item pada dua monitor dengan DPI berbeda. Periksa pratinjau, label, posisi di sudut layar, dan akses ke baris terakhir.
- Berganti cepat antara folder, Start, tray, dan Quick Panel dengan klik dan pintasan. Periksa fokus keyboard, klik pertama di luar panel, dan penutupan popup berikutnya.
- Hapus atau pindahkan berkas aplikasi, buka kembali folder, lalu hapus entrinya. Uji juga konfirmasi pertama untuk item yang belum dipercaya.
- Keluar dan masuk Mode Game ketika panel terbuka, lalu periksa pemulihan ubin dan klik di luar popup.

### Langkah 5 — Seret-lepas, keyboard, dan transfer setelan

Ubin tujuan berubah ke warna aksen ketika aplikasi bisa digabungkan. Ambang gerakan dihitung dalam piksel fisik. Pengelompokan disimpan saat tombol mouse dilepas dan dapat dibatalkan dengan Esc. Di luar mode edit, melepaskan aplikasi pada ruang kosong mempertahankan posisinya. Panel folder menyertakan nama item terpilih dalam judul jendela agar tersedia bagi alat aksesibilitas yang membaca judul Windows.

**Keputusan desain.** Drop dari Explorer memakai area ubin yang sudah ada atau jendela sementara yang dipilih pengguna saat belum memiliki ubin. Berkas lokal hasil drop dan impor memerlukan konfirmasi pada peluncuran pertama. Folder tetap memakai `tiles.txt` versi 1. Bundel dengan ubin memakai bagian opsional `[tiles]`. Bundel lama mempertahankan koleksi lokal, dan impor menghormati pilihan aktif atau mati di perangkat tujuan. Ekspor menampilkan peringatan tentang path lokal. UNC perlu dipilih kembali melalui dialog file.

| File | Perubahan |
|---|---|
| `crates/core/src/tiles.rs` | Ambang seret 6 piksel, langkah keyboard 4 DIP, tes batas dan validasi target |
| `crates/core/src/bundle.rs` | Bagian ubin opsional, normalisasi kepercayaan, kompatibilitas dan tes opt-in lokal |
| `crates/core/src/i18n.rs` | Petunjuk dan peringatan dalam dua bahasa |
| `crates/platform/src/desktop_tiles.rs` | Pembacaan drop Windows berbatas, koordinat tujuan dan pelepasan handle |
| `crates/app/src/desktop_tiles.rs` | Seret antarubin, indikator, pembatalan, simpan koleksi dan muat ulang hasil impor |
| `crates/app/src/desktop_tiles/gestures.rs` | Area drop sementara, penerimaan file dan keyboard mode edit |
| `crates/app/src/desktop_tiles/folder.rs` | Nama folder dan item terpilih pada judul panel |
| `crates/app/src/settings_bundle.rs` | Peringatan ekspor, pratinjau impor dan penerapan koleksi |
| `README.md`, `docs/PANDUAN.md`, `docs/DESKTOP-TILES-INVENTORY.md` | Cara memakai fitur, batasan dan hasil verifikasi |

**Uji manual Windows yang masih diperlukan**

- Klik biasa, seret tepat di sekitar ambang, lepas di ruang kosong, Esc, folder penuh, serta seret menyeberangi dua monitor dengan DPI berbeda.
- Drop beberapa EXE dan LNK lokal dari Explorer ke ubin serta ke area sementara pada profil kosong. Uji tipe yang tidak didukung, konfirmasi pertama, dan batas 60 ubin.
- Periksa gerakan panah dan Shift+panah di tepi monitor, lalu baca judul ketika pilihan panel berubah menggunakan pembaca layar.
- Ekspor dari satu profil dan impor pada profil lain. Periksa peringatan, status aktif lokal, konfirmasi setiap anggota folder, dan pemulihan dari cadangan.
- Jalankan checklist lintas langkah di atas untuk Win+D, sleep/resume, monitor dicabut, pergantian popup, Mode Game, penghentian paksa, CPU idle dan memori saat ada 60 ubin.

**Verifikasi otomatis.** `cargo check`, `cargo check --workspace`, dan `cargo clippy --workspace --all-targets` berhasil. Jumlah peringatan Clippy per target sama dengan Langkah 4. Dari `cargo test --workspace`, 341 tes lulus dan 2 diabaikan. Tes tambahan memeriksa bahwa bagian ubin yang hanya berisi target tidak portabel atau entri rusak mempertahankan koleksi lokal.

Build dengan `cargo build --release` dan opsi remap dari skrip installer berhasil. Blok pemeriksaan privasi installer lulus untuk `archyt.exe` dan `archyt-guard.exe`.
