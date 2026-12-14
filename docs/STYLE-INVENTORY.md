# Inventaris Gaya Material ARCHYT

Langkah 1, berdasarkan kode pada `a7e5f99`. Mengganti latar popup bersama akan menjangkau sebagian besar panel utama. Pekerjaan terbesar ada pada isi panel yang menggambar sendiri, terutama Ubin Desktop, folder, serta tepi Visor ketika ukurannya berubah.

## Peta permukaan

Lokasi pada tabel relatif terhadap `crates/app/src`. “Popup” merujuk ke `popup.rs`, yang membuat jendela, memasang host Composition, lalu menempatkan `GlassPanel` di belakang konten. Memakai Popup hanya menjamin material pada latarnya.

| Permukaan | Jalur gambar saat ini | Bagian yang perlu ditangani |
| --- | --- | --- |
| Rail | `menubar.rs` membuat Popup dengan tampilan khusus bar | Teks, logo, indikator, hover dan menu turunan memiliki gambar sendiri. Pertahankan ukuran area klik dan tepi monitor. |
| Visor | `notch/body.rs` memakai GlassPanel langsung. `notch/draw.rs`, `views.rs`, `ears.rs` dan `shadow.rs` menggambar isi, telinga dan bayangan | Siluet, klip, bayangan dan ukuran animasi harus bergerak bersama, termasuk keadaan terbuka. |
| Deck | `dock/mod.rs` memakai GlassPanel langsung. `dock/view.rs` menyusun ikon dan pelat | Terapkan gaya ke badan, pelat, indikator dan fokus. Pertahankan gambar ikon pengguna dan target klik. |
| Quick Panel dan kartu turunannya | `controlcenter.rs` memakai Popup dan GlassPanel tambahan | Ubah kartu, tombol, slider, status dan ikon bersama latar. Hitung anggaran efek untuk seluruh panel. |
| Start | `startmenu.rs` memakai Popup | Daftar, pilihan, label dan glyph memakai penggambaran konten lokal. |
| Quick Search, pencarian aplikasi dan Launchpad | `spotlight.rs` memakai Popup dan panel internal. `launchpad.rs` membuka Spotlight dalam mode Apps | Sinkronkan bidang pencarian, kartu hasil, pilihan keyboard dan label dengan gaya induk. |
| Menu Deck, tooltip, pratinjau | `dock/menu.rs`, `tooltip.rs`, `preview.rs` memakai Popup. `netmenu.rs` memakai menu Deck | Ganti bingkai, baris dan teks. Jaga warna isi thumbnail dan ikon asli. |
| Daftar ikon tersembunyi dan menu tray | `traymenu.rs` memakai Popup. Menu konteks ikon ARCHYT di `mainwin.rs` memakai menu Win32 | Gaya meliputi baris daftar buatan ARCHYT. Menu sistem mempertahankan tema, fokus dan navigasi Windows. |
| Settings | `settings_win.rs` memakai Popup | Pilihan, swatch, teks dan indikator perlu token yang sama dengan pratinjau. Dialog turunan native masuk jalur terpisah. |
| HUD volume/kecerahan dan OSD tombol | `hud.rs` dan `keyosd.rs` memakai Popup | Meter, ikon dan label lokal perlu kontras sendiri. Jaga perilaku notifikasi dan dismiss. |
| Widget, galeri dan slot penempatan | `widgets.rs` membuat Popup untuk permukaan tersebut dan menggambar isi sesuai widget | Migrasikan kartu, jam, grafik dan teks. Editor data di `widget_editor.rs` memakai kontrol Win32. |
| Ubin Desktop dan mode penempatan | `desktop_tiles.rs` membuat host per monitor dan menggambar latar, ikon dan label pada visual Composition. Interaksi ada di `desktop_tiles/gestures.rs` | Terapkan geometri dan warna pada penggambar ubin. Untuk 60 ubin gunakan garis tepi tanpa efek bercahaya per ikon. Pertahankan transformasi koordinat dan hit-test. |
| Panel folder ubin | `desktop_tiles/folder.rs` membuat jendela dan surface sendiri. Tipe Popup di modul ubin menyimpan keadaan jendela | Bingkai, latar daftar, seleksi keyboard dan label memerlukan migrasi eksplisit. Dialog pilih/ubah nama di `desktop_tiles/dialog.rs` memakai Win32. |
| Switcher dan Overview | `switcher.rs` dan `mission.rs` memakai Popup dan menggambar kartu jendela | Terapkan kontras pada judul dan batas pilihan tanpa mewarnai konten pratinjau. |
| Stage | `stage.rs` memakai Popup untuk strip, target drop dan flyout | Tangani konten serta bingkai tiap keadaan. Bedakan dari `strip.rs`, jendela pendeteksi tepi. |
| Overlay transisi dan permukaan bantu | `fx.rs` mengelola efek transisi jendela, `main.rs` memiliki permukaan demo. Strip pendeteksi dan HWND khusus pesan menangani masukan atau koordinasi | Pertahankan snapshot, animasi fungsional, area masukan, urutan jendela dan registrasi. Gunakan demo untuk inspeksi terpisah dari UI pengguna. |
| Kartu pembaruan, pemilih file, pesan sistem | `updates.rs` membangun jendela dengan kontrol Win32. Dialog shell dan kotak konfirmasi digambar Windows | Pertahankan tema sistem, aksesibilitas, modalitas dan pemilik jendela. |

## Jalur Kaca yang harus menjadi acuan

1. `crates/core/src/settings.rs` menghitung `Look` dari tema terang/gelap/sistem, material komponen, blur, transparansi dan `BlurStyle` lama (Frosted, Clear, Vivid). `bar_look` menangani Rail. `app/src/prefs.rs` memilih peran Dock, Notch, Themed atau Dark dan menyelesaikan aksen sistem/palet. Notch memakai setelan material Visor dengan dasar gelap.
2. `prefs::apply` menyalin sigma, saturasi, tint, rim, warna solid, highlight dan liquify ke `GlassParams` sambil mempertahankan ukuran dan radius pemanggil. Catat nilai akhir per peran, DPI dan tingkat efek sebelum memperkenalkan adapter. Satu preset numerik seragam akan menghilangkan variasi ini.
3. `crates/ui/src/glass/effect_graph.rs` mengikat `CreateBackdropBrush` sebagai sumber Gaussian blur, lalu menerapkan saturasi D2D. Graph lama menjepit sigma ke 0,5–100 dan saturasi ke 0–2. `panel.rs` menyusun backdrop, tint, sorotan gradien dan garis tepi dengan fringe. Panel memakai klip membulat serta geometri rim terpisah. Perubahan ukuran selama animasi juga memperbarui geometri.
4. Pada tingkat Full, brush memakai sigma dan saturasi penuh. Light mengalikan keduanya dengan 0,4 dan 0,8. Solid atau kegagalan membuat efek memilih brush warna solid, menyembunyikan tint dan membagi dua opasitas sorotan. Jalur Kaca lama perlu mempertahankan susunan visual, nilai dan fallback tersebut.

## Tema berkas dan batas kompatibilitas

`crates/core/src/bundle.rs` menulis header `ARCHYT-BUNDLE 1`, `type=theme`, lalu satu bagian `[appearance]` berisi pasangan kunci dan nilai. `plan_theme_import` memeriksa jenis, jumlah dan nama bagian, duplikasi, daftar kunci serta nilai. Batas parser umum mencakup 8 MiB per bundel, 16 bagian dan 4.096 byte per baris tema. Daftar kunci tema sekarang:

`theme`, `accent`, `dock_material`, `notch_material`, `blur`, `transparency`, `dock_round`, `notch_round`, `menubar_material`, `menubar_style`, `refraction`, `dock_plates`, `icon_style`, `icon_tint`, `icon_variant`, `widget_style`.

Usulan pembaca baru menerima bentuk lama sebagai Glass, termasuk saat pengguna sedang memakai Pixel. Untuk gaya baru, tambahkan tepat satu bagian opsional `[material]` dengan `version=1`, `style` dan parameter opsional dalam daftar izin. Pertahankan validasi ketat per jenis bundel, tolak versi, bagian dan kunci asing, serta batasi ukuran sebelum mengalokasikan lapisan. Validasi seluruh tema dan tampilkan pratinjau sebelum menyimpan. Penggabungan hanya menyentuh setelan tampilan. Pembaca lama akan menolak berkas dua bagian. Ekspor Glass standar dalam bentuk lama agar berkas tersebut tetap bisa dibuka versi lama. Gunakan `material_style` di settings.cfg karena `style` sudah memilih BlurStyle.

## Kontrak model dan preset yang diusulkan

`MaterialParams` di core menyimpan jenis sudut (Round, Square, Stepped), radius 0–32 DIP, tebal garis 0–8 DIP, blur 0–64 DIP, peran warna isi/teks/garis dan opasitas 0–1, noise boolean, kunci font, dan paling banyak empat lapisan. Setiap lapisan memiliki jenis bayangan/cahaya, offset bertanda (usulan −32 sampai 32 DIP per sumbu), blur, warna dan opasitas. Semua angka harus hingga sebelum penjepitan. Gunakan enum untuk gaya, peran warna dan font. Tolak jalur, URL, kode, aset dan font asing. Font yang diizinkan ialah Segoe UI, Consolas, Cascadia Mono dan Courier New dengan fallback sistem.

Nilai berikut adalah titik awal desain untuk panel besar, belum diimplementasikan atau diukur. Palet dipilih terpisah. Peran warna mengambil nilai dari palet saat tampilan diselesaikan.

| Pilihan | Radius / garis / blur (DIP) | Isi, efek dan huruf |
| --- | --- | --- |
| Kaca bawaan | Nilai aktual per pemanggil | Delegasikan ke GlassParams lama. Bandingkan parameter dan susunan layer sebelum dan sesudah untuk setiap peran. |
| Frosted Pastel | 24 / 1 / 24 | Aksen dicampur dasar terang atau gelap, isi semi-transparan, garis terang, satu bayangan lembut, Segoe UI. |
| Acrylic Tebal | 16 / 2 / 40 | Isi lebih rapat, satu noise 64×64 deterministik ber-seed tetap yang dibagi per compositor dan dilepas saat gaya berganti. |
| Glow (Neon) | 12 / 2 / 8 | Isi gelap, garis aksen dan satu glow per panel besar. Kurangi ke satu glow total ketika anggaran terlampaui. Ikon, ubin dan item folder memakai outline. |
| Pixel (8-bit) | Stepped / 3 / 0 | Isi opak, bayangan keras tanpa blur, font monospace sistem. Hitung undakan dan tepi pada piksel fisik bulat per monitor, termasuk skala 125% dan 150%. |

Core perlu memeriksa teks terhadap isi pada 4,5:1 serta ikon dan garis penting pada 3:1. Untuk isi tembus pandang, uji komposit di atas dasar terang dan gelap, lalu naikkan opasitas atau koreksi warna bila perlu. Pratinjau menampilkan koreksi. High Contrast atau kurangi transparansi memilih Solid aman selama kondisi berlaku. Safe mode memilih jalur Glass bawaan. Keduanya mempertahankan pilihan tersimpan.

## Urutan migrasi dan verifikasi

1. Bekukan acuan input Glass untuk Rail, Visor, Deck dan Popup, termasuk animasi, fallback dan DPI. Siapkan adapter core → renderer. Bandingkan nilai serta tangkapan layar pada mesin yang sama.
2. Migrasikan Popup dan panel langsung beserta kartu bersarang. Teruskan token kontras dan geometri ke penggambar isi dalam tabel. Untuk Visor, periksa sambungan telinga, badan dan bayangan pada keadaan diam, terbuka dan saat transisi.
3. Migrasikan penggambar ubin dan folder bersama. Hitung anggaran efek di tingkat permukaan induk. Putuskan efek dan hentikan animasi material saat tersembunyi atau Mode Game aktif, lalu bangun kembali secara idempoten. Lepaskan brush, tekstur dan visual lama juga saat pembuatan pengganti gagal.
4. Uji manual setiap baris tabel pada dua monitor, DPI 100/125/150%, wallpaper terang/gelap, High Contrast dan kurangi transparansi. Periksa klik luar POPUP/NOTIFY, mode game masuk/keluar, penghentian proses, 50 pergantian gaya dan jumlah handle/memori. Coba impor NaN, infinity, nilai ekstrem dan font asing serta tema lama dengan setelan pengguna lama.
5. Ukur setiap gaya pada perangkat dan resolusi yang sama. Catat CPU proses dan GPU engine idle selama 60 detik setelah pemanasan, tiga pengulangan. Ulangi dengan 60 ubin, Quick Panel dan Start sejauh dapat dibuka bersamaan. Catat kombinasi yang benar-benar terlihat, serta bandingkan dengan keadaan tersembunyi dan Mode Game. **CPU/GPU: belum diukur.** Pemeriksaan Cargo tidak menguji keluaran visual.

Kontrol Win32, dialog shell, gambar thumbnail, snapshot aplikasi lain dan HWND penerima input tetap di luar renderer material. Ubin, panel folder dan bayangan Visor memerlukan integrasi tersendiri sebelum gaya baru dapat dinilai lengkap.

## Pengukuran otomatis Acrylic Tebal (Langkah 4)

Satu proses release dengan konfigurasi sementara per gaya, 60 folder kosong tersusun terpisah, taskbar Windows dipertahankan. Uji memeriksa HWND panel terlihat dan mendapatkan 60 persegi dari region host ubin. Quick Panel menutup Start, dan Start menutup Quick Panel, sehingga keduanya diukur bergantian. Setelah jeda tiga detik, setiap baris memakai 12 sampel counter Windows dengan interval satu detik.

| Gaya | Panel terbuka bersama 60 ubin | CPU ARCHYT (%) | GPU ARCHYT (%) | GPU DWM (%) |
| --- | --- | ---: | ---: | ---: |
| Kaca | Quick Panel | 0,072 | 0,005 | 4,037 |
| Kaca | Start | 0,032 | 0,005 | 2,144 |
| Acrylic Tebal | Quick Panel | 0,043 | 0,005 | 3,927 |
| Acrylic Tebal | Start | 0,042 | 0,007 | 2,003 |

CPU adalah selisih waktu prosesor dibagi waktu nyata dan jumlah prosesor logis. GPU adalah rata-rata utilisasi engine tersibuk per sampel untuk PID masing-masing. Angka DWM mencakup seluruh desktop. Ini satu pengambilan otomatis per kondisi pada satu mesin. Selisihnya belum cukup untuk menyimpulkan biaya umum atau akurasi tampilan. Verifikasi visual, pengulangan lebih panjang dan perbandingan lintas perangkat masih terbuka.

## Gaya yang tersedia sampai Langkah 5

Untuk mencoba satu gaya, ubah nilai `material_style` di `settings.cfg`, lalu mulai ulang ARCHYT. Pilih `frosted_pastel`, `acrylic_thick`, `glow`, `pixel`, atau `glass`. Palet aksen tetap dapat dipilih terpisah. Tema lama memilih Kaca secara otomatis. Pilihan visual tersedia di Settings → Tampilan → Gaya material.

| Langkah | Hasil | Tes workspace (lulus / diabaikan) |
| --- | --- | --- |
| 3 · Frosted Pastel | Palet pastel mengikuti aksen dan peran terang/gelap, dengan radius, tepi, serta satu bayangan lembut. Commit `f55ef11`. | 354 / 2 |
| 4 · Acrylic Tebal | Blur kuat dan grain 64×64 berulang. Compositor berbagi satu brush. Beralih gaya atau masuk mode Solid melepaskan referensi cache. Commit `4decf2e`. | 355 / 3 |
| 5 · Glow | Isi gelap dan tepi aksen. Panel besar mendapat satu cahaya tepi. Start dan Quick Panel dapat menambahkan satu cahaya judul bila jumlah elemen yang dinilai paling banyak 12. Ubin, item folder dan kartu kecil memakai garis tepi. | 357 / 4 |

Setiap langkah menjalankan `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets`, dan `cargo build --release`. Tes Composition yang diabaikan secara default dijalankan terpisah. Tes pertama memeriksa identitas brush bersama dan pembentukan brush baru setelah cache dilepas. Tes kedua melakukan 50 siklus pemilihan gaya, sembunyi/tampil, Solid, dan kembali ke Kaca pada panel yang sama. Pemeriksaan ini mencakup status renderer. Kesamaan piksel, fokus, jumlah handle sistem serta pemulihan seluruh aplikasi tetap memerlukan uji manual.

### Sampel kinerja setelah integrasi ubin dan Glow

Metodenya sama dengan pengukuran Langkah 4. Kolom GPU berisi rata-rata engine tersibuk PID tersebut per sampel. Setiap baris memakai 60 region ubin, satu panel terlihat dan 12 sampel. Konfigurasi uji sementara terpisah dari profil pengguna.

| Gaya | Panel | CPU ARCHYT (%) | GPU ARCHYT (%) | GPU DWM (%) |
| --- | --- | ---: | ---: | ---: |
| Kaca | Quick Panel | 0,042 | 0,007 | 3,892 |
| Kaca | Start | 0,043 | 0,004 | 2,138 |
| Frosted Pastel | Quick Panel | 0,062 | 0,006 | 3,867 |
| Frosted Pastel | Start | 0,053 | 0,003 | 1,987 |
| Acrylic Tebal | Quick Panel | 0,064 | 0,005 | 4,204 |
| Acrylic Tebal | Start | 0,042 | 0,002 | 2,115 |
| Glow | Quick Panel | 0,053 | 0,005 | 6,920 |
| Glow | Start | 0,064 | 0,003 | 1,987 |

DWM mencapai rata-rata tertinggi pada Quick Panel dengan Glow dalam pengambilan ini. Karena counter DWM juga mencakup jendela lain dan setiap kondisi hanya diukur sekali, atribusi biaya ke Glow memerlukan pengulangan dalam kondisi desktop yang terkendali.

### Uji manual yang masih terbuka

- Periksa sambungan telinga, badan dan bayangan Visor saat membuka/menutup, juga bentuk klip serta kontras teks sekunder pada popup dan widget di wallpaper terang/gelap.
- Pindahkan panel antara dua monitor dengan DPI berbeda. Periksa tepi ubin, seleksi folder, serta judul Glow pada tata letak padat dan renggang.
- Aktifkan High Contrast atau matikan transparansi. Periksa Solid aman, kemudian pulihkan setelan Windows dan periksa gaya tersimpan. Ulangi dengan Mode Game masuk/keluar ketika panel terbuka dan ketika tersembunyi.
- Bandingkan tangkapan layar Kaca dengan build sebelum migrasi. Pantau memori/handle saat mengganti gaya 50 kali. Dialog sistem dan kontrol Win32 tetap digambar Windows; bayangan luar dan telinga Visor memiliki jalur gambar tersendiri.

## Langkah 6 - Pixel (8-bit)

Pilih `material_style=pixel` di `settings.cfg` lalu mulai ulang ARCHYT. Bingkai memakai isi opak, dua undakan di setiap sudut, garis 3 DIP secara bawaan (rentang 2-4 DIP), dan bayangan keras. Setiap ukuran dibulatkan satu kali ke piksel fisik. Pada skala 125% dan 150%, garis bawaan menjadi 4 dan 5 piksel. Ubin dan isi folder memakai bingkai tanpa bayangan. Kaca tetap menjadi pilihan bawaan.

Font monospace dipilih dari Consolas, Cascadia Mono dan Courier New yang terpasang, dengan Segoe UI sebagai cadangan terakhir. Font piksel khusus hanya boleh ditambahkan nanti bila berlisensi OFL dan salinan lisensinya disertakan. Gaya ini membentuk sudut saat runtime, tanpa berkas font atau gambar tambahan.

Untuk uji visual, buka Start, Quick Panel, Rail, Visor, Deck dan folder ubin, pindahkan ke monitor pada 125% dan 150%, lalu periksa tepi saat jendela diam dan ketika ukuran berubah. Periksa label serta ikon simbol setelah kembali ke Kaca. Dialog Windows dan bagian Visor yang digambar khusus tetap memerlukan pemeriksaan tersendiri.

Verifikasi otomatis Langkah 6: `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets` dan `cargo build --release` berhasil. Ada 359 tes lulus dan 4 diabaikan pada suite standar. Dua tes Composition dijalankan terpisah dan lulus. Tes memeriksa brush nine-grid, ukuran inset fisik dan posisi sprite setelah pergantian gaya. Pemeriksaan biner dengan kriteria privasi skrip installer juga lulus untuk ARCHYT dan guard.

Pengukuran idle Pixel memakai build release, profil sementara, 60 folder kosong, tanpa popup terbuka, Deck, Visor atau HUD. Region host berisi 60 persegi saat pengukuran dimulai dan berakhir. Dari 60 sampel counter berinterval satu detik, CPU ARCHYT ternormalisasi adalah 0,026%, GPU ARCHYT 0,003%, dan GPU DWM 0,052%. GPU dihitung sebagai rata-rata engine tersibuk per PID per sampel. Angka ini khusus skenario desktop idle tersebut.

## Langkah 7 - Pengaturan dan pertukaran tema

Halaman Tampilan menggambar contoh dengan renderer panel, warna aksen dan font pilihan. Memilih gaya, palet, atau Kembali ke bawaan hanya mengubah pratinjau sampai Terapkan ditekan. Batal, menutup Settings, atau berpindah halaman membuang pilihan tertunda. Ekspor membaca setelan yang sudah diterapkan. Impor memvalidasi seluruh bundel, menampilkan contoh dan jumlah perubahan, lalu meminta konfirmasi sebelum menulis. Dalam mode aman, Settings menampilkan nama gaya yang dipilih dan mempertahankan rendering Kaca. Dialog native dan telinga/bayangan luar Visor tetap memakai jalur khususnya.

### Verifikasi otomatis Langkah 7

- `cargo check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets`, dan `cargo build --release`. Suite workspace mencatat 361 lulus dan 4 diabaikan. Dua tes Composition dijalankan terpisah dan lulus.
- Pemeriksaan privasi dengan kriteria skrip installer lulus untuk kedua biner release, ARCHYT dan guard.
- Uji Settings dengan profil sementara memilih Pixel dan aksen, membatalkan, menerapkan, lalu memulihkan Kaca. Pemeriksaan membaca kembali `settings.cfg` untuk memverifikasi saat penulisan, palet yang dipertahankan dan kelangsungan kunci lokal di luar skema.
- Tes core dan renderer mencakup tema lama, perjalanan ekspor/impor dengan parameter, nilai rusak, penjepitan ekstrem, perhitungan kontras, dan pemisahan aksen pratinjau dari sesi aktif. Dialog pemilih berkas serta hasil visual semua permukaan tercakup dalam daftar manual di bawah.

### Checklist uji manual akhir

- [ ] Bandingkan Kaca pengguna lama dengan build sebelum perubahan di Rail, Visor, Deck, Quick Panel, Start, Quick Search, menu, Settings, HUD, widget, switcher/Overview, ubin, dan panel folder. Ulangi di semua permukaan untuk keempat gaya tambahan.
- [ ] Coba tiap gaya dengan palet berbeda di dua monitor pada 100%, 125%, dan 150%. Periksa tepi, teks, ikon, dan peringatan kontras di wallpaper terang dan gelap.
- [ ] Uji pilih, batal, terapkan, kembali ke bawaan, mulai ulang, lalu ekspor/impor. Coba tema lama, versi material asing, NaN, infinity, nilai ekstrem, URL, dan font asing. Periksa setelan opt-in lokal.
- [ ] Aktifkan High Contrast, kurangi transparansi dan mode aman secara bergantian. Periksa Solid/Kaca dan pemulihan pilihan pengguna.
- [ ] Ganti gaya 50 kali sambil mengamati memori/handle, ukur CPU/GPU idle dengan 60 ubin, dan buka folder penuh. Catat perangkat, panel terlihat, durasi, serta jumlah sampel.
- [ ] Masuk/keluar Mode Game, sembunyikan/tampilkan popup, lalu hentikan proses ARCHYT saat gaya aktif dan mulai ulang. Periksa fokus, hook klik luar, taskbar, widget, ubin, dan pemulihan gaya.
