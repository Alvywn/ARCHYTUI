# Inventaris Scene drag ke Stage

Inventaris dibuat sebelum perubahan source untuk Langkah 6.

## Alur yang ada

| File | Fungsi/tanggung jawab |
|---|---|
| `crates/app/src/stage.rs` | `ensure_strip` membuat popup strip non-aktif; `rebuild` membentuk kartu dan `Slot` berisi grup app, rect kartu, serta visual Composition. `strip_proc` menangani hover melalui `WM_MOUSEMOVE`; `WM_LBUTTONUP` memanggil fokus biasa atau Shift-click. `apply` menjalankan park/unpark dan animasi; `start_fly`, `finish_fly`, `kill_dying` mengelola animasi kartu. `unpark_apps` memulihkan jendela lalu menyimpan kembali daftar parkir. |
| `crates/core/src/stage.rs` | `Stage::focus`, `add_to_stage`, `remove_from_stage`, `desktop`, dan `prune` mengubah grup serta menghasilkan `Change { park, show }`. `add_to_stage` memindahkan seluruh grup dari strip berdasarkan app yang dipilih. |
| `crates/platform/src/wins/park.rs` | `park` menyimpan HWND, posisi awal, dan status maximize sebelum memarkir; `unpark` memulihkan; `save`/`restore_file` mengelola `parked.txt` dan menghindari pemulihan ulang bila HWND sudah tidak berada pada posisi parkir. |
| `crates/platform/src/recovery.rs`, `crates/guard/src/main.rs` | Saat proses induk mati, guard membaca `parked.txt` dan `opening.txt`. `opening.txt` dipakai oleh alur pembukaan jendela di `crates/app/src/fx.rs`; Langkah 6 tidak mengubah alur tersebut. |

## Keputusan dan risiko

Drag tidak memindahkan atau memarkir jendela selama tombol masih ditekan. Model Scene baru berubah setelah drop valid ke area Stage; drop di tempat lain, Escape, perubahan capture, atau hilangnya HWND hanya membatalkan gesture. Commit drop menggunakan `Stage::add_to_stage` dan jalur `apply`/`unpark_apps` yang sudah ada, tanpa mengubah algoritme parkir. `parked.txt` tetap menjadi sumber pemulihan sampai jendela dipulihkan; guard mengabaikan HWND yang sudah tidak parkir. `opening.txt` tidak disentuh.

Scene sudah dinonaktifkan saat monitor lebih dari satu; batas ini tetap berlaku. Ambang gerak 6 px membedakan klik dari drag. Target adalah area layar utama di luar strip, dengan indikator visual overlay yang tidak mengaktifkan jendela dan meneruskan hit-test. Risiko dinilai dapat dikelola karena input baru hanya membuat keputusan gesture dan perubahan jendela tetap melewati alur pemulihan yang ada. Jika capture lepas atau validasi grup gagal, tidak ada perubahan state dan semua jendela tetap pada posisi sebelumnya.
