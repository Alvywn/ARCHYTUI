# Panduan Pengguna ARCHYT

ARCHYT mengganti taskbar Windows 11 dengan pengalaman desktop modern: **Deck**, **Visor (Capsule)**, **Rail**, **Quick Search**,
**Apps**, **Overview**, **Scene**, **Quick Panel**, dan **Screen Corners**, semuanya bergaya Crystal
dan ringan.

> Panduan ini berbahasa Indonesia. Ringkasan dalam bahasa Inggris, cara build, dan informasi pengembangan ada di
> [README](../README.md).

## Daftar isi

1. [Memasang dan memulai](#1-memasang-dan-memulai)
2. [Deck](#2-deck)
3. [Visor](#3-visor)
4. [Rail](#4-rail)
5. [Quick Panel](#5-quick-panel)
6. [Quick Search](#6-quick-search)
7. [Apps](#7-apps)
8. [Overview](#8-overview)
9. [Scene](#9-scene)
10. [Screen Corners](#10-screen-corners)
11. [Pengaturan](#11-pengaturan)
12. [Pintasan keyboard](#12-pintasan-keyboard)
13. [Privasi dan keamanan](#13-privasi-dan-keamanan)
14. [Pemecahan masalah](#14-pemecahan-masalah)
15. [Batasan yang diketahui](#15-batasan-yang-diketahui)
16. [Mencopot pemasangan](#16-mencopot-pemasangan)

## 1. Memasang dan memulai

**Persyaratan:** Windows 11 (build 22000 atau lebih baru), x64.

**Cara A – Installer** (`ARCHYT-Setup-<versi>.exe`, bila tersedia di halaman Releases): jalankan, ikuti petunjuk. Tidak butuh hak
Administrator; ARCHYT dipasang untuk pengguna Anda saja.

**Cara B – Zip portabel** (`ARCHYT-<versi>-win-x64.zip`): ekstrak ke folder mana pun dan jalankan `archyt.exe`. **Jaga `archyt.exe` dan
`archyt-guard.exe` tetap satu folder.**

> Berkas ARCHYT belum ditandatangani secara digital, jadi Windows SmartScreen mungkin menampilkan "Windows protected your PC".
> Pilih **More info → Run anyway** bila Anda memang mengunduhnya dari halaman resmi proyek.

Begitu `archyt.exe` dijalankan, taskbar bawaan Windows disembunyikan lalu Rail, Visor, dan Deck muncul. Deck bersembunyi sampai kursor dibawa ke tepi bawah layar.

- **Keluar:** klik kanan ikon di Deck atau ikon ARCHYT di area tray → **Keluar dari ARCHYT**. Taskbar dipulihkan otomatis.
- **Bila ARCHYT mati mendadak:** `archyt-guard.exe` otomatis memulihkan taskbar (dan jendela yang sedang diparkir Scene). Bila
  tidak, jalankan `archyt.exe` lagi lalu keluar secara normal.
- **Buka pengaturan:** klik kanan Deck → **Pengaturan ARCHYT…**, ikon roda gigi di Deck, atau logo bulat di Rail → **Pengaturan ARCHYT…**.
- **Mulai otomatis saat login:** Pengaturan → Umum → **Jalankan saat login Windows**.

Hanya satu ARCHYT yang berjalan; menjalankannya lagi hanya membangunkan yang sudah ada. Taskbar Windows tidak dimatikan selamanya: ia
hanya disembunyikan selama ARCHYT berjalan (bisa dimatikan di Pengaturan → Umum → **Sembunyikan taskbar Windows**).

## 2. Deck

- **Buka/aktifkan app:** klik ikon. Klik lagi pada app yang sedang di depan untuk meminimalkannya.
- **Tambah app:** seret berkas atau pintasan (`.exe`, `.lnk`) ke Deck; atau klik kanan Deck → **Tambah app ke Deck…**; atau klik kanan
  app yang sedang berjalan → **Simpan di Deck**. App Microsoft Store (termasuk WhatsApp) didukung.
- **Susun ulang:** seret ikon yang disematkan ke posisi lain.
- **Hapus:** klik kanan ikon → **Hapus dari Deck**, atau seret ikon keluar dari Deck.
- **Ganti ikon:** klik kanan → **Ubah ikon…** (png, jpg, ico, bmp, gif). **Kembalikan ikon asli** untuk membatalkan. Berlaku juga untuk
  **tombol Mulai** di ujung kiri Deck.
- **Tombol App Grid:** tepat setelah tombol Mulai ada ikon kisi titik berwarna. Klik untuk membuka Apps; klik kanan → **Ubah ikon…** untuk menggantinya (atau `--set-icon launchpad <gambar>`).
- **Ikon seragam:** semua ikon diberi badan squircle yang sama besar dengan bayangan lembut; ikon berbentuk bebas
  diletakkan di atas pelat putih. Matikan di Pengaturan → DECK bila ingin ikon asli Windows.
- **Pratinjau jendela:** diamkan kursor di atas ikon app yang berjalan. Klik pratinjau untuk membuka jendelanya.
- **Zoom:** ikon membesar saat kursor lewat; ukuran, jarak, zoom, dan jarak dari tepi diatur di tab **Ukuran**.
- **Paket ikon (opsional):** letakkan folder berisi PNG ikon (mis. koleksi ikon pilihanmu) di `%APPDATA%\ARCHYT\iconpack`. ARCHYT mencocokkan app Windows yang punya padanan jelas dengan nama berkas di folder itu: Explorer → `Finder`, Kalkulator → `Calculator`, Notepad → `TextEdit`, Task Manager → `Activity Monitor`, Terminal/CMD/PowerShell → `Terminal`, Pengaturan → `System Settings`, Microsoft Store → `App Store`, Mail, Calendar, Maps, Photos, Weather, dan sebagainya, serta tombol Apps → `Apps`. Browser dan app pihak ketiga tidak pernah diganti. Ikon dari paket tampil apa adanya (tanpa pelat dan gaya tambahan) di Deck, Quick Search, dan Apps. Ikon yang Anda pilih manual lewat "Ubah ikon…" selalu menang. Matikan di Pengaturan → Tampilan → "Paket ikon". ARCHYT **tidak membawa** ikon apa pun; Anda memasang paketnya sendiri dan bertanggung jawab atas lisensinya.
- **Tumpukan Unduhan** (sebelum tempat sampah): klik untuk melihat 10 berkas terbaru di folder Unduhan dan membukanya, atau pilih "Buka folder Unduhan". Berkas yang masih diunduh disembunyikan. Bisa dimatikan di Pengaturan → Deck.
- **App terakhir dipakai:** tiga app yang baru saja Anda tutup (bukan sematan) tetap muncul di akhir daftar app agar mudah dibuka lagi; daftarnya disimpan di `recents.txt`. Bisa dimatikan di Pengaturan → Deck.
- **Tooltip** nama ikon berekor kecil yang menunjuk ke ikon.
- **Tempat sampah** ada di ujung kanan Deck dengan ikon kaca: kosong, atau berisi gumpalan kertas bila Recycle Bin ada isinya (diperbarui tiap beberapa detik). Klik kanan untuk membuka atau mengosongkannya (Windows tetap meminta konfirmasi). Bila pack ikonmu punya ikon tempat sampah, ikon pack yang dipakai.
- **Mode Deck** (tetap, menimpa, sembunyi otomatis, sentuh tepi) ada di halaman **Deck**. Material permukaan (Blur, Crystal, atau Hitam buram) dan tema terang/gelap diatur sekali untuk semua permukaan di halaman **Tampilan**.
- **Penempatan Deck** ada di halaman Deck: monitor utama, monitor terpilih, atau ikuti monitor di bawah kursor saat mode Smart/Overlay.
- **Efek minimize** (Pengaturan → Deck): **Funnel** (bawaan; jendela mengalir seperti corong ke ikonnya di Deck dan keluar lagi saat ikon diklik) atau **Skala** (mengecil lurus ke ikon, lebih singkat). Animasi minimize, buka, dan tutup jendela dapat dimatikan di Pengaturan → Umum; bayangan jendela aktif di Pengaturan → Jendela.

**Gaya ikon:** Pengaturan → Tampilan → *Gaya ikon* mengubah semua ikon Deck, tombol Apps, dan grid Apps: **Gelap** menggelapkan latar ikon, **Bening** membuatnya abu-abu kaca tembus pandang, **Berwarna** memetakan warna ikon ke satu warna tint (Biru, Ungu, Merah Muda, Oranye, Hijau). Ikon yang Anda ganti sendiri tidak ikut berubah.

## 3. Visor

Klik kanan Visor untuk memulai sesi fokus 25 menit atau istirahat 5 menit, membuka timer dan Rak, atau menyalin judul dan artis media aktif. Preset tersedia setelah timer sebelumnya selesai atau direset. Klik kanan langsung pada berkas di Rak untuk tindakan berkas.

Pil kecil di tengah atas layar dengan bayangan tipis di bawahnya. Materialnya (**Blur**, **Crystal**, atau **Hitam**)
dipilih lewat *Material Visor* di Pengaturan → Tampilan; teksnya selalu putih.

Rail dan Visor memakai pilihan **Monitor utama** atau **Monitor terpilih** di Pengaturan -> Rail. Tombol **Layar terpilih** berputar di antara nama perangkat monitor yang tersambung. Jika layar terpilih dicabut, keduanya kembali ke monitor utama. Rail saat ini hanya berjalan pada satu layar; mode Rail di semua monitor belum tersedia.

Dalam mode **Pintar**, arahkan kursor ke tepi atas monitor tempat Rail berada dan tahan sekitar 200 ms. Visor ikut muncul saat Rail terungkap, termasuk di atas aplikasi layar penuh. Setelah kursor meninggalkan keduanya, kebijakan sembunyi otomatis berlaku kembali. Mode Game menjeda perilaku ini.

**Saat diam** Visor menampilkan **sapaan & info** yang berganti pelan tiap ±9 detik: sapaan ("Selamat malam, Rani",
hanya tulisan di tengah), jam, tanggal, dan baterai (ikon di kiri, nilai di kanan). Di Pengaturan → Visor → *Saat Visor
diam* → **Tampilkan** ada tiga pilihan: **Sapaan & info**, **Musik & lirik**, dan **Kosong**; di sana juga **Nama
panggilan** dan **Teks sapaan**.

**Musik & lirik:** selama ada lagu (diputar maupun dijeda), Visor diam melebar dan sedikit turun: sampul kecil dengan
ikon app pemutarnya (Spotify, browser, Media Player…) di sudutnya, tombol **mundur · putar/jeda · maju** di bawah sampul,
dan lirik di kanan dengan gaya yang sama seperti tab Putar (baris aktif tebal dengan aksen warna sampul, baris berikutnya tetap jelas, dan baris sebelumnya memudar saat lirik bergulir).
Tombolnya bisa langsung diklik; diam di atas tombol tidak membuka panel. Diam atau klik di bagian lain membuka panel
seperti biasa. Lagu tanpa lirik tersinkron menampilkan judul dan artis.

**Aktivitas** yang sedang berlangsung menggantikan sapaan, dari yang paling penting: berkas sedang diseret ke Visor → timer
yang tinggal di bawah 1 menit → unduhan → lirik → lagu (sampul + visualizer berwarna sampul) → baterai baru mulai diisi → timer
berjalan → jumlah berkas di Rak. Titik **oranye** (mikrofon) atau **hijau** (kamera) kecil muncul di tepi kanan bila ada
app yang sedang memakainya.

**Membuka panel:** diamkan kursor di Visor ±0,3 detik (atau klik, bila *Buka otomatis saat kursor di Visor* dimatikan).
Panel menutup sendiri sesaat setelah kursor keluar. Panel punya tiga tab (klik, atau gulir mouse untuk berpindah):

- **Putar**: kartu lagu (sampul, judul, artis, penggeser posisi yang bisa diseret, mundur · putar/jeda · maju) dan
  **lirik besar**: baris yang sedang dinyanyikan tebal dan terang, baris sebelum/sesudahnya redup dan sedikit buram, dan
  isinya bergulir naik saat baris berganti.
- **Rak**: berkas yang Anda taruh di Visor. Klik untuk membuka; klik kanan untuk *Tampilkan di folder*, *Salin jalur*,
  atau *Hapus dari Rak*; **Kosongkan** menghapus semuanya dari Rak. Rak hanya menyimpan **jalur** berkas (isinya tidak
  disalin) dan kosong lagi saat ARCHYT ditutup.
- **Timer**: dua kotak. Kiri: timer (−5 menit · mulai/jeda · ulang · +5 menit). Kanan: **kalender** horizontal: bulan,
  lima tanggal di sekitar tanggal terpilih (hari ini berwarna aksen), dan acara tanggal itu dari Kalender Windows
  ("Tidak ada acara hari ini" bila kosong). Klik tanggal untuk melihat acaranya; kalender kembali ke hari ini saat panel
  ditutup.

Di kanan atas panel ada baterai dan tombol Pengaturan ARCHYT.

**Menyeret berkas ke Visor:** saat berkas dari Explorer diseret ke Visor, muncul empat zona: **Simpan ke Rak**,
**Kirim** (ke HP, lihat di bawah), **Salin ke…** (pilih folder, lalu disalin dengan jendela salin Windows), dan **Buka
dengan…** (dialog "Buka dengan" Windows untuk berkas pertama).

### Kirim ke HP

Taruh berkas atau folder di zona **Kirim** (atau klik kanan berkas di Rak → **Kirim ke HP**). Folder dikemas menjadi ZIP dengan metode stored (tanpa kompresi); halaman QR menampilkan nama arsip dan jumlah berkas. Batas per folder: 5.000 berkas, total 4 GB, kedalaman 64 tingkat, dan panjang nama entri 4 KiB. Symlink/junction dilewati dan dicatat di log.
Arahkan kamera HP (Android atau iPhone, tanpa aplikasi tambahan) ke QR itu, buka tautannya, lalu ketuk **Unduh** di
halaman yang muncul. Kemajuan tampil di kartu dan di Visor tertutup (busur hijau dengan panah ke atas), lalu
"Terkirim ✓".

Jika berkas hilang, berubah, atau gagal dibaca saat arsip dibuat, entri tersebut dilewati dan ZIP menyertakan `ARCHYT-INCOMPLETE.txt` dengan hingga 200 nama yang dikecualikan; rincian lengkap ada di `archyt.log`. Arsip dikirim dengan transfer HTTP chunked; tidak ada salinan ZIP sementara yang ditulis ke disk. Subfolder kosong tidak disertakan.

- Laptop dan HP harus tersambung ke **Wi-Fi/jaringan yang sama**.
- Saat pertama dipakai, Windows Firewall bisa menanyakan izin untuk ARCHYT: pilih **Jaringan pribadi** agar HP bisa
  mengunduh.
- Sesi berakhir saat **Selesai** diklik, setelah 15 menit tanpa aktivitas, atau saat ARCHYT ditutup.
- Matikan zona ini lewat Pengaturan → Visor → Aktivitas → "Kirim ke HP lewat QR (Wi-Fi yang sama)".

Perilaku (tetap, menimpa, sembunyi otomatis, saat tertimpa) dan kebulatan sudut diatur di Pengaturan → Visor; Visor bisa
dimatikan dengan **Aktifkan Visor**.

### Unduhan di Visor

Saat ada unduhan berjalan, Visor tertutup sedikit memanjang: **ikon app pengunduh** di kiri (Microsoft Store, Steam, atau
browser yang mengunduh, mis. Brave), dan di kanan **busur hijau** yang terisi searah jarum jam dari ±jam 8 sampai ±jam 4
dengan panah unduh di tengahnya. Angka di bawahnya adalah **persen** (tanpa tanda %).

- **Microsoft Store** dan **Steam** memberi persen yang sebenarnya.
- **Browser** tidak memberi tahu ukuran total, jadi busurnya **berputar** dan angkanya menunjukkan ukuran yang sudah
  terunduh (mis. `26M`). ARCHYT mengenali berkas sementara `.crdownload` / `.part` di folder Unduhan.
- Saat selesai, busur penuh dengan tanda centang tampil ±3 detik.

Matikan lewat Pengaturan → Visor → Aktivitas → "Tampilkan unduhan (Store, Steam, peramban)".

### Lirik di Visor

Saat lagu diputar dan liriknya tersedia, Visor tertutup menampilkan **baris lirik yang sedang dinyanyikan** di tengah, di
antara sampul (kiri) dan visualizer (kanan); barisnya berganti mengikuti posisi lagu. Tab **Putar** di Visor terbuka
menampilkan beberapa baris sekaligus. Saat baris berganti, lirik bergulir naik dan baris aktif bergeser masuk sambil menjadi lebih terang. Dalam mode **Per kata** dan **Perkiraan**, kata aktif bergerak sedikit naik mengikuti waktunya. Matikan **Animasi jendela** untuk pergantian langsung. Penanda vertikal mengikuti baris aktif. Dalam mode **Per kata**, kata yang sedang dinyanyikan tampil paling terang; bila sampul tidak tersedia, Visor memakai warna aksen ARCHYT.

Sumber lirik, berurutan:
1. **Berkas `.lrc` bawaan lokal** di `%APPDATA%\ARCHYT\lyrics`, bernama `Artis - Judul.lrc` atau `Judul.lrc`.
2. **Folder lokal pilihan**, bila diaktifkan pada Pengaturan → Visor → Lirik. Pilih folder lewat tombol **Folder lirik (.lrc)**; ARCHYT hanya membaca berkas langsung di folder tersebut dengan nama yang cocok terhadap metadata trek. Tidak ada input path bebas. Berkas lebih dari 1 MiB, rusak sebagai UTF-8, atau bukan berkas biasa dilewati. Pilihan folder disimpan di `%APPDATA%\ARCHYT\lyrics_folder.txt` dan tidak ikut bundle setelan.
3. **Cache** hasil pencarian sebelumnya.
4. **LRCLIB online** (bila diizinkan, aktif bawaan). Lagu yang tidak ditemukan dicoba lagi setelah 3 hari.

Pengaturan **Mode sorotan lirik** menyediakan **Per baris** (default dan tampilan lama), **Per kata** (hanya bila LRC memiliki timestamp kata valid), dan **Perkiraan**. Perkiraan membagi durasi tiap baris ke kata menurut jumlah karakter; hasilnya heuristik, bukan sinkronisasi asli. Enhanced LRC yang timestamp-nya rusak atau mundur ditolak pada dua mode sorotan kata. Baris kosong diabaikan.

Lirik tanpa cap waktu hanya tampil di kartu Lirik. Baris lirik di Visor tertutup bisa dimatikan lewat "Tampilkan lirik di Visor".

## 4. Rail

Rail aktif secara bawaan. Matikan atau nyalakan di Pengaturan → Umum → **Aktifkan Rail**.

**Sisi kiri**
- **Logo bulat ARCHYT:** Tentang PC Ini, Pengaturan Sistem, Microsoft Store, Pengaturan ARCHYT, Aplikasi, Overview, Paksa Keluar
  (membuka Task Manager), Tidur, Mulai Ulang, Matikan, Kunci Layar. Aksi daya meminta konfirmasi lebih dulu.
- **Nama app aktif** (tebal): Tentang, Sembunyikan, Sembunyikan Lainnya, Tampilkan Semua, Keluar.
- **Menu app:** bila app aktif memiliki menu Win32 klasik (File, Edit, dst.), menu aslinya ditampilkan dan bisa diklik. App tanpa menu
  klasik (browser, app Electron, Notepad baru) memakai menu standar (Berkas, Edit, Tampilan, Jendela, Bantuan) yang mengirim pintasan
  keyboard ke app. Setelah satu menu terbuka, gerakkan kursor ke judul lain untuk berpindah tanpa klik.

**Sisi kanan** (dari kanan ke kiri): jam (klik membuka Pusat Notifikasi Windows), **Quick Panel**, **Quick Search**, Wi-Fi, baterai
(klik membuka pengaturan Windows terkait). Ada ikon Scene saat fiturnya aktif.

**Menu Wi-Fi:** klik ikon Wi-Fi untuk membuka menu: sakelar Wi-Fi, **Jaringan Dikenal** (lingkaran biru = tersambung,
ikon sinyal, gembok untuk jaringan bersandi), **Jaringan Lain** yang bisa dibuka, dan **Pengaturan Wi-Fi…**. Klik jaringan
dikenal atau jaringan terbuka untuk langsung menyambung; jaringan bersandi yang baru membuka daftar jaringan Windows agar
Anda bisa memasukkan sandinya.

> Sejak Windows 11 24H2, Windows hanya memberikan daftar jaringan sekitar kepada aplikasi desktop bila **Lokasi** aktif
> (Pengaturan Windows → Privasi & keamanan → Lokasi, termasuk "Izinkan aplikasi desktop mengakses lokasi"). Bila Lokasi mati,
> menu tetap berfungsi dalam mode terbatas: status tersambung, tombol **Nyalakan Lokasi…**, dan **Jaringan Lain…** (daftar
> jaringan Windows). ARCHYT tidak membaca atau menyimpan lokasi Anda.

**Latar Rail** (Pengaturan → Rail): **Transparan** (tanpa latar), **Terang** (putih rata), **Gelap** (hitam rata), atau **Material** (bawaan; strip yang memakai material global, mis. Blur: kabut tebal; teksnya mengikuti tema).
Warna teks menyesuaikan wallpaper atau warna latar. Tema terang/gelap tidak mengubah Rail.

**Nama app di kiri** mengikuti jendela yang terakhir Anda klik dengan mouse (juga saat jendela itu tidak berpindah fokus), dan jendela
depan bila fokus berpindah lewat keyboard atau Scene.

Secara bawaan Deck, Rail, dan Visor **selalu berada di atas semua jendela, termasuk app layar penuh**. Bila Anda lebih suka
mereka menyingkir saat layar penuh (video, game, F11), matikan Pengaturan → Umum → **Selalu di atas jendela layar penuh**.

## 5. Quick Panel

Klik ikon dua sakelar di Rail. Panel berisi modul kaca mengambang: Wi-Fi (dengan nama jaringan), Bluetooth, Berbagi Terdekat (padanan AirDrop), Playing, Scene, Overview, Mode Gelap, Tangkapan Layar, Fokus, serta slider **Suara** dan **Layar** (kecerahan). Klik modul untuk menyalakan/mematikan; seret slider untuk mengubah nilai. Pada modul **Wi-Fi** dan **Bluetooth**, klik
lingkaran ikonnya untuk menyalakan/mematikan, dan klik bagian lain modul (atau klik kanan modul bulat kecil) untuk membuka
**pemilih jaringan / perangkat**: Quick Panel menutup, lalu jendela Wi-Fi/Bluetooth muncul di pojok kanan atas dengan
animasi yang sama seperti Quick Panel (sudutnya sebesar kartu slider Suara/Layar). Menu Bluetooth menampilkan perangkat yang sudah
dipasangkan (lingkaran biru = tersambung). Klik **headphone atau speaker** untuk langsung menyambung/memutusnya (label
"Menyambung…" / "Memutus…" tampil sampai selesai, menu tetap terbuka). Perangkat lain (keyboard, mouse, ponsel) membuka
Pengaturan Bluetooth Windows; baris perangkat non-audio juga menampilkan penanda **Kelola di Windows Settings**. ARCHYT mengirim perintah sambung/putus hanya untuk perangkat audio yang dikenali, sedangkan pairing dan koneksi perangkat lain dikelola Windows. Kenop slider berupa pil putih; selama diseret ia berubah jadi kaca bening dan sedikit membesar ("tetes air"), sama seperti slider di Visor. Tombol bulat di kanan modul **Suara** membuka pemilih keluaran suara Windows (speaker/headphone, sama dengan Win+Ctrl+V).

Bila ada app yang sedang memakai **mikrofon** (titik oranye) atau **kamera** (titik hijau), namanya tampil sebagai chip kecil di atas modul. Klik chip untuk membuka pengaturan privasi mikrofon/kamera Windows. ARCHYT hanya membaca catatan pemakaian milik Windows; ia tidak mengakses mikrofon atau kamera.

**Edit Kontrol…** membuka mode edit dan galeri **Cari Kontrol**:
- badge **−** menghapus modul; seret modul ke modul lain untuk menukar urutan; **Selesai** menyimpan.
- Galeri dikelompokkan per kategori (Konektivitas, Layar & Kecerahan, Suara, dan seterusnya) dengan kolom cari dan sidebar berikon warna. Klik kontrol untuk menambahkannya.
- **Klik kanan** modul (di mode edit) untuk mengubah ukuran: **Kecil** (bulat), **Sedang** (kapsul), atau **Besar** (2×2). Slider dan Playing berukuran tetap.
- Fokus, Hotspot, Berbagi Terdekat, dan Mode Pesawat membuka halaman pengaturan Windows yang sesuai. Pada kartu berukuran sedang atau besar, statusnya bertuliskan **Buka Pengaturan Windows**.

**HUD volume dan kecerahan:** saat Anda menekan tombol volume/kecerahan, kapsul kaca muncul di kanan atas (di bawah Rail). Judulnya nama perangkat keluaran yang sedang dipakai (mis. "Headphones") atau "Layar" untuk kecerahan, di bawahnya slider tipis dengan ikon di kedua ujung dan 16 titik skala. Bisa diseret dan hilang sendiri.

## 6. Quick Search

`Ctrl+Space` atau ikon kaca pembesar di Rail. Quick Search muncul memudar sebagai kapsul "Quick Search Search". Arahkan kursor ke atasnya: kapsul memendek dan empat tombol bulat muncul di kanan (Apps, Berkas, Aksi, Papan Klip); menunjuk sebuah tombol menampilkan nama mode dan pintasannya di kapsul. Memilih mode membuat kapsul melebar menelan tombol, lalu panel tumbuh ke bawah dan isinya memudar masuk. Begitu Anda mengetik, kapsul berubah menjadi panel hasil.

Quick Search juga dapat mengonversi satuan secara lokal. Ketik `2,5 km ke m`, `1 lb to kg`, atau `32 F ke C`, lalu tekan Enter untuk menyalin hasilnya. Satuan yang tersedia adalah mm, cm, m, km, in, ft, mi, g, kg, lb, C, dan F.


**Mencari:** ketik nama aplikasi (fuzzy, inisial didukung), ekspresi hitung seperti `12*(3+4)`, nama berkas, atau nama aksi. Hasil dikelompokkan: kalkulator, aplikasi, aksi, berkas, lalu baris **Cari di web**. Chip **Aplikasi / Berkas Saya / Aksi** di bawah kolom input menyaring jenis hasil. Panah atas/bawah memilih, `Enter` membuka, `Esc` membersihkan input lalu menutup. Baris web membuka Google di browser Anda **hanya bila dipilih**; ARCHYT sendiri tidak mengirim apa pun lewat jaringan.

**Empat mode** (tombol bulat, atau `Ctrl+1` sampai `Ctrl+4`, yang berlaku di mana saja di Quick Search):

| Pintasan | Mode | Isi |
|---|---|---|
| `Ctrl+1` | **Apps** | Seksi **Saran** (app di Deck) lalu per kategori, masing-masing satu baris dengan **Lihat Semua**; ketik untuk mencari (lihat bagian 7) |
| `Ctrl+2` | **Berkas Saya** | Tanpa kata kunci: **Terbaru** (berkas yang baru Anda buka di Windows, dengan thumbnail). Chip **Gambar, Video, Dokumen, Musik** menyaring jenisnya. Dengan kata kunci: mencari nama berkas dan folder di Desktop, Dokumen, Unduhan, Gambar, Video, Musik, dan OneDrive (sampai 5 tingkat, hasil teratas 20). Bukan pencarian seluruh disk |
| `Ctrl+3` | **Aksi** | Perintah cepat: Buat Catatan, Mulai Timer, Kirim Email, Ambil Tangkapan Layar, Kunci Layar, Tampilkan Desktop, Ganti Mode Gelap, Scene, Overview, Kalkulator, Task Manager, Pengaturan, Hapus Riwayat Papan Klip |
| `Ctrl+4` | **Papan Klip** | Cari teks yang disalin; hasil pin tampil lebih dulu. Tombol pin menyimpan item sampai dilepas atau riwayat dihapus. `Enter` atau tombol salin menyalin teks kembali. Pratinjau gambar opsional tampil di mode ini. |

**Quick keys untuk Aksi:** tiap aksi bisa dijalankan dengan huruf singkat. Di mode Aksi, ketik `nn` lalu `Enter` untuk Buat Catatan. Pilih sebuah aksi lalu tekan `Tab` untuk mengisi atau mengganti quick key-nya (sampai 6 huruf/angka), `Enter` menyimpan, `Esc` membatalkan. Tersimpan di `actions.txt` pada folder konfigurasi.

**Riwayat Papan Klip** dapat dimatikan di Pengaturan → Umum → **Riwayat Papan Klip di Quick Search**. Teks biasa yang tidak dipin kedaluwarsa setelah 8 jam; pin bertahan sampai dilepas atau riwayat dihapus. Secara bawaan semuanya berada di memori dan hilang saat ARCHYT ditutup. Opsi **Simpan pin clipboard ke disk** menyimpan teks pin sebagai teks biasa di PC; opsi ini mati secara bawaan dan meminta konfirmasi saat diaktifkan. Mematikan opsi atau menghapus riwayat menghapus file pin tersimpan. Isi yang ditandai pengelola kata sandi diabaikan. Gambar hanya disimpan bila **Simpan gambar clipboard sementara** diaktifkan; batasnya 10 pratinjau kecil dalam memori, tidak pernah ditulis ke disk, dan hilang saat ARCHYT ditutup.

## 7. Apps

Tombol **Apps** di Deck (ikon kisi titik berwarna), `Ctrl+Shift+Space`, `Ctrl+1` di Quick Search, menu logo → Apps, atau screen corner. Panel kaca di tengah atas dengan judul "Applications", chip kategori (Semua, Produktivitas, Kreativitas, Hiburan, Utilitas, Sistem), dan grid 5 kolom berikon seragam.

- **Cari:** langsung ketik; grid ikut menyaring.
- **Pindah:** panah (atas/bawah/kiri/kanan) atau arahkan mouse; gulir mouse menggeser baris. `Enter` atau klik membuka.
- **Tutup:** `Esc` (pertama membersihkan pencarian, lalu kembali ke Quick Search, lalu menutup), atau klik di luar panel.

## 8. Overview

`Ctrl+↑`, menu logo, Quick Panel, atau screen corner. Semua jendela terbuka ditata dalam grid thumbnail hidup; judul muncul saat kursor
di atas jendela. Bar di atas menampilkan Virtual Desktop (klik untuk berpindah, **+** untuk membuat desktop baru). Klik jendela untuk
mengaktifkannya; `Esc` atau klik area kosong untuk keluar. Jendela yang diminimalkan tidak ikut ditampilkan.

## 9. Scene

Nyalakan di Pengaturan → **Stage** → **Aktifkan Scene**, lewat Quick Panel, atau lewat screen corner.

App yang sedang Anda pakai berada di "panggung". Jendela app lain **diparkir di luar layar** (bukan diminimalkan) dan tampil sebagai
kartu miring di strip samping layar, lengkap dengan lencana ikon. **Kartu itu hidup:** isinya adalah tangkapan jendela asli yang diperbarui terus (±20 kali per detik), jadi video YouTube di Brave/Chrome, animasi, atau jam tetap berjalan di dalam kartu.

- **Klik kartu:** menukar grup; jendela terbang dari kartu ke posisinya.
- **Shift-klik kartu:** menggabungkan app itu ke grup panggung sehingga satu panggung berisi beberapa app.
- **Seret kartu ke area layar:** lepaskan saat bingkai biru area Stage terlihat untuk menggabungkan seluruh grup kartu ke panggung. Gerakan di bawah 6 piksel tetap dianggap klik. Tekan `Esc` untuk membatalkan.
- **Strip menyingkir** bila jendela panggung menimpanya; sentuh tepi layar di sisi strip untuk memunculkannya sementara.
- **Klik wallpaper:** semua jendela masuk strip dan desktop terlihat.
- **Alt+Tab** diganti pengalih app ARCHYT (kartu jendela dengan sorotan biru). `Tab`/`Shift+Tab` atau panah memilih, `Esc` membatalkan,
  lepas `Alt` untuk berpindah. Bisa dimatikan di Pengaturan → Stage → **Ganti Alt+Tab dengan pengalih ARCHYT**.
- **Dimatikan atau ARCHYT keluar:** semua jendela dikembalikan ke posisi semula. Bila ARCHYT mati mendadak, jendela dipulihkan oleh
  `archyt-guard` atau saat ARCHYT dijalankan lagi.

**Pengaturan Scene** (tab **Stage**):
- **Posisi daftar jendela:** kiri atau kanan layar.
- **Ukuran kartu**, **jarak antar kartu**, **jumlah kartu** (grup yang melebihi batas dikembalikan ke layar), **kecepatan animasi** (50–200%).
- **Judul jendela saat hover:** nama app muncul di atas kartu yang disorot.
- **Klik wallpaper menyimpan semua jendela:** dapat dimatikan.
- **Jeda media app di latar:** media (browser, pemutar musik) milik app yang keluar panggung dijeda lalu dilanjutkan saat app kembali.
  Hanya untuk app yang mendaftarkan sesi media Windows.
- **Ikon desktop:** sembunyi, otomatis (tampil saat panggung kosong), atau tampil.
- **Program dikecualikan:** tulis potongan jalur atau nama exe (satu per baris, huruf kecil) di `stage_exclude.txt` pada folder
  konfigurasi ARCHYT (lihat [Pengaturan](#11-pengaturan)). Jendela program itu tidak pernah diparkir.

App yang berjalan sebagai Administrator tidak bisa dipindah oleh proses biasa, jadi Scene membiarkannya apa adanya.

## 10. Screen Corners

Pengaturan → Jendela → **Screen Corners**. Klik tombol tiap sudut untuk berputar antar aksi: Tidak ada, Overview, Apps,
Tampilkan Desktop, Scene, Pusat Notifikasi, Kunci Layar, susun jendela kiri/kanan, maksimalkan, dan pusatkan. Aksi berjalan setelah kursor diam di sudut sekitar 0,25 detik dan diabaikan saat tombol mouse ditekan, jadi aman saat menyeret jendela. Snap memakai area kerja monitor tempat jendela aktif berada, termasuk saat koordinat monitor bernilai negatif.
Corner yang sama aktif di tiap monitor tersambung. Quick Search dan HUD volume/kecerahan ditempatkan pada monitor yang memuat kursor.

Quick Search → **Aksi** juga menyediakan empat aksi snap tersebut. URL yang diketik pada mode Aksi dapat dipilih sebagai **Buka URL** dan hanya dibuka jika skemanya `http`, `https`, atau `mailto`; skema lain seperti `javascript:` dan `file:` ditolak. Aksi untuk menjalankan program/script dengan path dan argumen dari Settings serta layout jendela tersimpan belum tersedia.

## 11. Pengaturan

Jendela Pengaturan ARCHYT bergaya panel pengaturan modern: sidebar berikon warna di kiri dan halaman berisi kartu grup di kanan (gulir dengan roda mouse bila isinya panjang). Lampu merah di kiri atas menutup jendela; judul bisa diseret. Di sidebar ada kolom **Cari** (ketik untuk menyaring halaman; `Enter` membuka yang pertama, `Esc` menghapus) dan kartu akun Windows; tombol **◀ ▶** di bilah judul kembali/maju antar halaman yang sudah dibuka.

| Halaman | Isi |
|---|---|
| **Umum** | Bahasa (Indonesia/English), jalankan saat login, sembunyikan taskbar Windows, sembunyikan ikon desktop, selalu di atas jendela layar penuh, animasi jendela, bayangan jendela aktif; Tentang menyediakan pemeriksaan pembaruan GitHub (mati sampai disetujui) |
| **Deck** | Aktifkan Deck, perilaku, penempatan monitor, ikon seragam, ukuran ikon, jarak, zoom, jarak dari tepi, kebulatan sudut |
| **Visor** | Aktifkan Visor, perilaku, kebulatan sudut, buka otomatis saat kursor di Visor; pengaturan lirik mencakup sumber LRCLIB, folder `.lrc` lokal terpilih, dan sorotan per baris/per kata/perkiraan |
| **Rail** | Aktifkan Rail, monitor utama/terpilih, pemilih perangkat layar, latar (Transparan, Terang, Gelap, Material), jam 24 jam |
| **Tampilan** | Pratinjau **Gaya material** dan palet dengan Terapkan/Batal; kartu **Otomatis · Terang · Gelap**; **Tema**: warna aksen (Multiwarna = ikut warna aksen Windows, lalu 8 warna), kartu **gaya ikon & widget** Bawaan · Gelap · Bening · Berwarna dengan pilihan Terang · Gelap · Otomatis, warna tint, paket ikon; **Kaca**: material global (Blur, Crystal, Hitam buram), material Visor, tingkat blur, transparansi, refraksi tepi kaca; ekspor/impor tema dan paket ikon serta reset tampilan |
| **Scene** | Semua pengaturan Scene |
| **Screen Corners** | Aksi untuk empat screen corner |
| **Quick Search** | Riwayat Papan Klip |
| **Widget** | Gaya material, galeri widget, opt-in cuaca, koordinat manual dan satuan suhu |
| **Pemulihan** | Ekspor/impor setelan, pulihkan jendela/taskbar/ikon desktop, reset layout dengan backup, dan diagnosis log |

Perubahan setelan langsung berlaku; perubahan layout dari impor perlu restart ARCHYT. Di **Pengaturan → Pemulihan**, pilih **Ekspor setelan…** untuk membuat satu file `.archyt`, atau **Impor setelan…** untuk memvalidasi dan meninjau file sebelum diterapkan. Impor membuat file `*.bak` sebelum mengganti file yang ada, mempertahankan pilihan privasi/jaringan di perangkat ini, dan meminta konfirmasi tambahan bila bundle berisi path program untuk Rail. File bundle dibatasi 8 MiB; path program tidak dieksekusi saat impor.

Di **Pengaturan → Tampilan → Gaya material**, pilih Kaca, Frosted Pastel, Acrylic Tebal, Glow (Neon), atau Pixel. Pilih warna aksen secara terpisah dan periksa contoh panel. Pesan di bawah contoh memberi tahu bila warna dikoreksi agar teks, ikon atau tepi terbaca. **Terapkan** menyimpan pilihan. **Batal** membuang pratinjau. **Kembali ke bawaan** memilih Kaca di pratinjau dan mempertahankan palet. Pengaturan tersimpan berlaku setelah diterapkan.

Di **Tema dan paket ikon**, ekspor tema menyimpan pengaturan tampilan yang sudah diterapkan. Impor memvalidasi berkas `.archyt` dan menampilkan pratinjau sebelum konfirmasi. Tema lama memakai Kaca. Tema yang memakai gaya baru membawa parameter material berversi, termasuk kunci font sistem yang diizinkan. Berkas font, gambar, URL, dan path eksternal tidak diterima sebagai parameter material. Setelan fitur, perangkat, dan persetujuan jaringan tetap lokal. Tema yang dikonfirmasi disimpan di `%APPDATA%\ARCHYT\themes`. **Kembali ke tema bawaan** memulihkan seluruh tampilan setelah konfirmasi.

High Contrast dan pengurangan transparansi memakai permukaan solid. Mode aman memakai jalur Kaca bawaan. Keduanya mempertahankan pilihan tersimpan. Beban blur dan glow bergantung pada perangkat serta panel yang terbuka. [Hasil pengukuran dan batas uji](STYLE-INVENTORY.md).

Paket ikon hanya menerima PNG untuk alias ARCHYT yang dikenal; setiap file maksimal 256 KiB, sumber maksimal 512×512, dan seluruh bundle tetap dibatasi 8 MiB. Pratinjau impor menampilkan nama serta dimensi ikon. WIC harus berhasil mendekode seluruh gambar sebelum konfirmasi. Saat diterapkan, folder paket sebelumnya dipertahankan sebagai backup `*.bak`. Pengaturan **Paket ikon** tetap menentukan apakah paket aktif; impor tidak mengubah status toggle. Untuk membuat paket sendiri, letakkan PNG bernama sesuai alias di `%APPDATA%\ARCHYT\iconpack`, lalu pilih **Ekspor paket ikon…**. Tidak ada font, kode, URL, atau path eksternal di bundle.

Widget tambahan tersedia di galeri. **Jaringan** menampilkan counter interface aktif dan sparkline hanya saat window widget terlihat. **Catatan Tempel** membuka editor multiline dan menyimpan teks biasa tanpa enkripsi di `%APPDATA%\ARCHYT\notes.txt` (maksimum 64 KiB). **Kalender** menandai tanggal yang memiliki acara; **Acara Lokal** dan menu kalender membuka editor untuk baris `YYYY-MM-DD|Judul` di `%APPDATA%\ARCHYT\events.txt`. Acara tidak berulang dan tidak disinkronkan.

Widget **Cuaca** mati secara default. Di halaman **Widget**, aktifkan **Izinkan widget cuaca online**, isi latitude/longitude manual, lalu pilih Celsius/Fahrenheit. Satu permintaan HTTPS ke Open-Meteo terjadi hanya saat widget cuaca terlihat; permintaan mencakup koordinat, satuan suhu, dan parameter forecast. Tidak ada GPS atau pencarian nama kota. Hasil disimpan di memori selama 30 menit. Layanan gratis Open-Meteo hanya untuk penggunaan nonkomersial dan data memerlukan atribusi CC BY 4.0; widget menampilkan atribusi tersebut.

Berkas konfigurasi ada di folder `%APPDATA%\ARCHYT`:

| Berkas | Isi |
|---|---|
| `settings.cfg` | Pengaturan (teks `kunci=nilai`) |
| `*.archyt` | Bundle ekspor/impor yang dipilih sendiri; bukan file runtime |
| `pins.txt` | App yang disematkan di Deck |
| `widgets.txt` | Posisi widget dan nama perangkat monitor; format lama tanpa nama perangkat tetap dibaca |
| `icons.txt` dan folder `icons\` | Ikon kustom |
| `cc_layout.txt` | Susunan modul Quick Panel |
| `stage_exclude.txt` | Program yang dikecualikan dari Scene |
| `lyrics_folder.txt` | Path folder `.lrc` lokal pilihan; ditulis hanya lewat pemilih folder Windows dan tidak masuk bundle |
| `archyt.log` | Log (berguna untuk laporan bug) |

**Opsi baris perintah** yang berguna untuk pengguna: `--keep-taskbar` (jangan sembunyikan taskbar Windows), `--open-settings`,
`--safe-mode` (hanya Deck, Visor, Rail; tanpa Scene, efek jendela dan hook global), `--add-app <jalur>`, dan
`--set-icon <app|start> <gambar>`. Safe mode menjaga taskbar tetap terlihat dan tidak memuat Quick Panel, Quick Search, Scene,
Widgets, maupun overlay opsional lainnya. Variabel lingkungan `NACRE_CONFIG_DIR` memakai folder konfigurasi lain
(sekaligus menjadi instance terpisah).

### Mode Game

1. Buka **Pengaturan → Umum → Mode Game**. Pilih pemicu manual atau otomatis dan mulai ulang setelah mengubah sakelar fitur atau pemicu. Flag sesi `--game-mode` dan `--game-mode-auto` mengesampingkan pilihan tersimpan. Safe mode menonaktifkan pengendali.
2. Untuk game borderless, buka **Game saya → Tambahkan jendela aktif** saat Mode Game nonaktif. Alihkan fokus ke game dalam lima detik. Setelah jendela diambil, sisakan bagian judul yang stabil, atau kosongkan kolom untuk mencocokkan class saja. Periksa class dan judul pada konfirmasi sebelum menyimpan. **Hapus aturan** membuka daftar aturan tersimpan.
3. Auto menerima fullscreen D3D atau aturan jendela yang cocok. Class harus sama persis dan potongan judul peka huruf besar/kecil. Aturan class saja dapat ikut cocok dengan aplikasi lain yang memakai class sama. Batas lokalnya 32 aturan, 255 karakter class dan 128 karakter potongan judul. Auto menunggu sinyal masuk stabil selama 1 detik dan sinyal keluar selama 2 detik.
4. Gunakan tile Quick Panel, klik kiri ikon tray, atau hotkey opsional untuk kontrol manual. Status **Menunggu** menyertakan alasan. Klik lagi untuk membatalkan permintaan. Hotkey global mengambil kombinasi tombol dari game. Pilih **Mati** jika kombinasi tersebut diperlukan game.

**Diagnostik.** Mulai sesi baru dengan `archyt.exe --game-mode-auto --debug-game`, reproduksi transisi, lalu cari `game-debug` di `archyt.log` dalam direktori data ARCHYT. Batasnya 200 baris per sesi. Log merekam alasan perubahan status, penundaan, dan komponen yang dijeda atau dilanjutkan. Jika deteksi aturan mengambil identitas jendela, baris transisi dapat memuat class dan judul. Teks dibatasi panjangnya dan karakter kontrol di-escape. Periksa judul sebelum membagikan log. Matikan diagnostik dengan menjalankan sesi berikutnya tanpa flag.

**Batasan.** Appbar mode Tetap tetap terdaftar. Kompatibilitas semua anti-cheat dan perubahan CPU saat bermain memerlukan pengujian pada perangkat yang digunakan.

### Ubin Desktop

Aktifkan **Pengaturan → Widget desktop → Ubin desktop**, lalu pilih **Tambah ubin**. Untuk memakai Explorer, pilih **Seret dari Explorer** dan letakkan berkas lokal `.exe` atau `.lnk` pada area sementara. Ubin yang sudah ada juga menerima berkas. Setiap berkas yang diterima menjadi ubin baru di monitor tujuan, hingga batas 60 ubin. Target hasil seret meminta konfirmasi saat pertama dibuka. Untuk memakai path UNC, pilih berkas secara eksplisit lewat dialog.

- **Empat ikon dalam satu ubin.** Klik kanan ubin, pilih **Tambah aplikasi ke ubin**, lalu pilih aplikasi terpasang. Klik salah satu ikon untuk membuka aplikasinya langsung. Klik latar atau nama ubin untuk membuka seluruh folder.
- **Gabungkan aplikasi.** Seret ubin aplikasi setidaknya 6 piksel ke aplikasi lain atau ke folder yang masih memiliki ruang. Lepaskan ketika ubin tujuan disorot. Esc membatalkan. Folder menampung hingga 30 aplikasi.
- **Pindahkan atau ubah ukuran.** Klik kanan ubin dan pilih **Edit ukuran dan posisi**. Panah memindahkan ubin 4 DIP per langkah. Shift+panah mengubah lebar atau tinggi. Esc keluar. Di panel folder, gunakan panah untuk memilih aplikasi, Enter untuk membuka, dan Esc untuk menutup.
- **Ekspor dan impor.** Menu **Pemulihan** menyertakan ubin dalam ekspor setelan. Periksa peringatan sebelum membagikan berkas karena path dapat memuat nama pengguna. Jika bundel berisi ubin, impor mengganti koleksi lokal setelah konfirmasi. Setiap aplikasi impor, termasuk anggota folder, akan meminta izin ketika pertama dibuka. Target UNC perlu dipilih lagi lewat dialog pada perangkat tujuan. Bundel lama tanpa bagian ubin mempertahankan koleksi lokal. Sakelar Ubin Desktop mengikuti pilihan lokal.
- **Win+D.** Tampilan ubin mengikuti urutan jendela desktop dari Windows Shell. Hasil saat desktop ditampilkan membutuhkan pengecekan pada konfigurasi monitor yang digunakan.

## 12. Pintasan keyboard

| Pintasan | Aksi |
|---|---|
| `Ctrl+Space`, `Win+Q`, `Win+S` | Quick Search |
| `Win+A` | Quick Panel |
| `Ctrl+Shift+Space` | Apps |
| `Ctrl+↑` | Overview |
| `Alt+Tab` | Pengalih ARCHYT (hanya saat Scene aktif) |
| `` Alt+` `` / `` Alt+Shift+` `` | Pindah ke jendela berikut / sebelumnya dari app yang sama |
| `Ctrl+Alt+H` | Sembunyikan (minimalkan) semua jendela app aktif |
| `Ctrl+Alt+M` | Minimalkan jendela aktif |
| `Ctrl+Alt+Q` | Tutup semua jendela app aktif dengan sopan (app boleh bertanya "simpan?") |
| `Esc` | Menutup overlay aktif |

Pintasan lain (screen corner) diatur di Pengaturan. Bila sebuah pintasan tidak bekerja, mungkin sudah dipakai program lain (tercatat di
`archyt.log`).

## 13. Privasi dan keamanan

- **Tanpa telemetri.** ARCHYT tidak mengumpulkan atau mengirim data pemakaian. Permintaan jaringan tanpa tindakan pengguna adalah **pencarian lirik** untuk Visor: bila lagu tidak punya berkas `.lrc` lokal, ARCHYT bertanya ke
  [LRCLIB](https://lrclib.net) dengan judul, artis, album, dan durasi lagu saja, lalu menyimpan jawabannya di
  `%APPDATA%\ARCHYT\lyrics\cache`. Aktif bawaan; matikan di Pengaturan → Visor → Lirik → "Cari lirik online (LRCLIB)".
  Folder `.lrc` pilihan adalah sumber baca lokal yang terpisah; path-nya disimpan lokal, tidak ikut ekspor/impor, dan tidak dikirim ke LRCLIB atau layanan lain. Berkas dibatasi 1 MiB.
  Baris "Cari di web" di Quick Search hanya membuka browser Anda bila Anda memilihnya.
- **Pembaruan GitHub (opt-in).** Default mati. Setelah memilih Ya, ARCHYT meminta endpoint HTTPS `api.github.com` saat startup paling sering sekali per 24 jam. User-Agent dan permintaan hanya memuat versi ARCHYT; catatan rilis ditampilkan sebagai teks polos. Tombol **Perbarui sekarang** mengunduh setup dan manifest dari `github.com` serta host aset GitHub `release-assets.githubusercontent.com`/`objects.githubusercontent.com`. Setup dijalankan hanya setelah signature manifest dan SHA-256 setup tervalidasi dan Anda mengonfirmasi pemasangan. Pengguna ZIP portable hanya membuka halaman rilis. Safe mode tidak menjalankan pemeriksaan.
- **Widget cuaca (opt-in terpisah).** Default mati dan request hanya berjalan saat widget terlihat. ARCHYT mengirim latitude/longitude yang Anda ketik dan satuan suhu melalui HTTPS ke `api.open-meteo.com`; penyedia menerima alamat IP normal dari koneksi internet. Tidak ada GPS, nama kota, akun, atau identifier perangkat. Cache berada di memori sekitar 30 menit. Layanan gratis dibatasi penggunaan nonkomersial dan atribusi CC BY 4.0; baca [syarat Open-Meteo](https://open-meteo.com/en/terms).
- **Catatan dan acara lokal.** `notes.txt` serta `events.txt` tidak dikirim. Catatan merupakan teks biasa tanpa enkripsi.
- **Data lokal.** Pengaturan, sematan, dan log disimpan di `%APPDATA%\ARCHYT`. Tidak ada data yang dikumpulkan.
- **Unduhan di Visor.** ARCHYT hanya membaca nama dan ukuran berkas sementara di folder Unduhan, antrean pemasangan Microsoft
  Store milik Windows, dan berkas status Steam (`appmanifest_*.acf`); isi berkas tidak dibuka dan tidak ada yang dikirim.
- **Wi-Fi dan Bluetooth.** Daftar jaringan dan perangkat dibaca dari Windows saat menunya dibuka dan tidak disimpan.
- **Kirim ke HP.** Selama sesi Kirim, ARCHYT membuka server web kecil sementara di alamat jaringan lokal laptop (port
  acak, tautan berisi kode acak). Hanya berkas yang Anda taruh atau file di folder yang Anda jatuhkan bisa diunduh; folder
  disusun sebagai ZIP streamed di memori buffer kecil dan tidak disalin ke arsip sementara di disk. Hanya dari perangkat di jaringan
  lokal, dan servernya mati saat sesi berakhir. Tidak ada yang lewat internet atau server luar.
- **Kalender.** Kartu kalender di tab Timer membaca judul dan jam acara satu tanggal dari Kalender Windows (hanya baca)
  saat kartu itu terlihat; tidak ada yang disimpan atau dikirim.
- **Hook keyboard.** Saat Scene dan pengalih Alt+Tab aktif, ARCHYT memasang hook keyboard tingkat rendah semata-mata untuk
  menelan kombinasi `Alt+Tab` dan menampilkan pengalihnya. Ketikan tidak dicatat, disimpan, atau dikirim. Hook dilepas saat fitur
  dimatikan.
- **Hook mouse** dipakai singkat untuk menutup panel saat Anda mengeklik di luarnya.
- **Pintasan cepat** hanya memakai `RegisterHotKey` dan pesan jendela standar (WM_CLOSE, minimalkan); tidak ada yang disuntikkan ke app lain. Bisa dimatikan di Pengaturan → Umum.
- **Perintah sistem** (kunci layar, kalkulator, dsb.) dijalankan dari jalur absolut `System32`, bukan lewat PATH, sehingga tidak bisa dibajak oleh berkas dengan nama sama.
- **Memindahkan jendela.** Scene memindahkan jendela app lain ke luar layar dan mengembalikannya. Tidak ada isi jendela yang
  disimpan di disk selain daftar posisi sementara (`parked.txt`) agar jendela bisa dipulihkan.
- **Mulai otomatis** memakai nilai `ARCHYT` di `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (tanpa hak Administrator); bisa
  dimatikan dari Pengaturan ARCHYT atau Pengaturan Windows → Aplikasi → Startup.
- Perangkat lunak ini disediakan **apa adanya** tanpa jaminan (lihat [LICENSE](../LICENSE.md)). Kode sumbernya terbuka untuk
  diperiksa.

## 14. Pemecahan masalah

| Masalah | Solusi |
|---|---|
| Taskbar hilang setelah ARCHYT mati | Jalankan `archyt.exe` lalu keluar normal, atau biarkan `archyt-guard.exe` memulihkannya. Pastikan kedua berkas satu folder. |
| Ada jendela yang "hilang" | Kemungkinan diparkir Scene. Jalankan ARCHYT lagi (ia memulihkan jendela terparkir saat mulai), atau matikan Scene. |
| Pemulihan manual | Settings → **Pemulihan** → **Pulihkan jendela dan taskbar**. Halaman ini juga dapat membuat backup lalu mereset layout, menyalin diagnosis, dan membuka folder data. |
| Menjalankan tanpa hook global | Tutup ARCHYT, lalu jalankan `archyt.exe --safe-mode`. Taskbar tetap terlihat; fitur tambahan tidak dimuat. |
| Pintasan tidak bekerja | Program lain mungkin memakai kombinasi yang sama; cek `archyt.log`. |
| Menu app tidak muncul di Rail | App itu tidak memakai menu Win32 klasik, jadi menu standar dipakai. |
| Rail/Deck tidak terlihat di layar penuh | Aktifkan Pengaturan → Umum → **Selalu di atas jendela layar penuh** (bawaan aktif). Game dengan layar penuh eksklusif tidak bisa ditimpa. |
| Ikon desktop tidak terlihat | Pengaturan → Umum → matikan **Sembunyikan ikon desktop saat ARCHYT berjalan**. Ikon kembali saat ARCHYT ditutup. |
| Ikon Deck terlihat berbeda dari aslinya | Matikan **Ikon seragam** di tab DECK dan setel **Gaya ikon** ke Bawaan. |
| App dari Ikon Tersembunyi tidak muncul | Pilih ikonnya sekali lagi. ARCHYT mencoba memulihkan jendela utama dan memeriksa hasilnya sekitar 400 ms kemudian; bila belum terlihat, ARCHYT meminta app dibuka sekali lagi dan memeriksa sekitar 1,5 detik setelahnya. App yang tidak menyediakan jendela utama standar mungkin tetap perlu dibuka dari ikon tray Windows. |
| Kursor tetap bulat setelah ARCHYT mati | Jalankan ARCHYT lagi dan keluar normal, atau biarkan `archyt-guard.exe` memulihkannya; bisa juga dengan Pengaturan Windows → Bluetooth & perangkat → Mouse → Penunjuk mouse. |
| Melaporkan bug | Sertakan versi Windows, langkah mengulang, dan isi `archyt.log` pada Issues proyek. |

## 15. Batasan yang diketahui

- Scene hanya aktif pada satu monitor; sambungkan lebih dari satu monitor dan Scene memulihkan jendela yang dikelolanya. Kartu hidup memakai Windows.Graphics.Capture, jadi
  memerlukan Windows 10 versi 1903 atau lebih baru (Windows 11 sudah memenuhi).
- App yang dijalankan sebagai Administrator tidak bisa dikelola Scene.
- Fokus, Hotspot, dan Mode Pesawat di Quick Panel hanya membuka halaman pengaturan Windows yang sesuai.
- Isi menu klasik yang diisi "malas" oleh app (misalnya daftar berkas terbaru) tidak tampil di Rail.
- "Paksa Keluar" membuka Task Manager.
- Setelah Windows melaporkan perubahan layar atau skala pada Rail, Visor, HUD, atau widget, jendela ARCHYT yang hampir seluruhnya di luar semua layar tersambung dipindahkan ke area kerja monitor utama.
- Scene dinonaktifkan sementara ketika lebih dari satu monitor tersambung. Jika monitor kedua dipasang saat Scene aktif, Scene keluar dan memulihkan jendela yang dikelolanya agar tidak memarkir jendela di luar monitor.
- Overview hanya menampilkan jendela yang titik tengahnya berada di monitor utama. Overview yang terbuka ditutup saat konfigurasi monitor berubah agar tidak memakai geometri layar lama.
- Rail pada semua monitor belum tersedia; Rail memakai satu window. Monitor terpilih yang tidak lagi tersambung fallback ke monitor utama.
- Penempatan Deck, Quick Search, HUD, widget, dan Screen Corners sudah memakai monitor target/kursor sesuai keterangannya di atas. Ukuran elemen belum diuji pada konfigurasi DPI campuran.
- Jam Dunia memakai ID zona waktu IANA dan data zona waktu Windows, sehingga DST serta offset setengah/seperempat jam mengikuti tanggal. Layout widget lama tetap dibaca.
- Network Monitor menjumlahkan counter semua interface aktif; adapter virtual yang saling bertumpuk dapat membuat total lebih tinggi. Pengukuran lintas adapter/DPI masih mengikuti skala widget global yang ada.
- Acara lokal tidak berulang, tidak mengimpor ICS, dan tidak membaca Kalender Windows. Catatan disimpan tanpa enkripsi. Cache cuaca hilang saat ARCHYT ditutup; cuaca bergantung pada ketersediaan Open-Meteo dan penggunaan gratisnya hanya nonkomersial.
- Snap jendela memakai area kerja monitor aktif; layout bernama dan aksi untuk menjalankan program/script belum tersedia. URL hanya bisa dibuka dari Quick Search dengan skema yang diizinkan.
- Perilaku monitor fisik masih perlu uji manual pada Windows: satu monitor, dua monitor beda DPI, hot-plug, dan sleep/resume.
- Safe mode tidak memuat Quick Panel, Quick Search, Scene, Widgets, dan overlay opsional lain. Reset layout baru diterapkan setelah ARCHYT dimulai ulang.

## 16. Mencopot pemasangan

- **Installer:** Pengaturan Windows → Aplikasi → ARCHYT → Copot. Installer menghentikan ARCHYT, memulihkan taskbar, dan menghapus entri
  mulai otomatis.
- **Zip portabel:** matikan **Jalankan saat login Windows** di Pengaturan ARCHYT, keluar dari ARCHYT (taskbar kembali), lalu hapus
  foldernya.
- Opsional: hapus `%APPDATA%\ARCHYT` untuk membuang semua pengaturan.
