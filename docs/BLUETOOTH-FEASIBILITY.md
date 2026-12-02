# Kelayakan Bluetooth ARCHYT

Catatan ini dibuat sebelum perubahan source Langkah 4. Batas kemampuan merujuk pada API Windows publik dan implementasi yang ada di `crates/platform/src/bt.rs` serta `crates/app/src/netmenu.rs`.

## Matriks kemampuan

| Kebutuhan | API/kemampuan Windows | Status ARCHYT dan batasan |
|---|---|---|
| Daftar perangkat yang telah dipasangkan | `DeviceInformation.FindAllAsync` dengan AQS `BluetoothDevice.GetDeviceSelectorFromPairingState(true)` dan padanannya untuk BLE; `BluetoothDevice.FromIdAsync` / `BluetoothLEDevice.FromIdAsync` | Sudah dipakai untuk snapshot saat menu dibuka. Hanya perangkat berpasangan yang ditampilkan. Enumerasi dapat menunggu perangkat/jaringan selesai merespons dan hasil API dapat gagal. |
| Status tersambung | `BluetoothDevice.ConnectionStatus` dan `BluetoothLEDevice.ConnectionStatus` | Sudah dipakai; hasil digabung dan diurutkan di `nacre-core`: tersambung dahulu, lalu nama. |
| Klasifikasi perangkat | Classic: `ClassOfDevice`; BLE: `Appearance` | Sudah dipakai untuk mengidentifikasi headphone, keyboard, dan mouse. Perangkat yang tidak dikenal tetap terlihat sebagai perangkat lain. |
| Sambung/putus perangkat audio | Tidak ada operasi universal yang dipakai aplikasi ini; endpoint audio Windows mengekspos jalur `IKsControl`/Bluetooth audio KS | Implementasi saat ini hanya mengirim perintah one-shot pada endpoint audio yang dikenali. Hasil koneksi tetap ditentukan oleh snapshot status Windows. |
| Sambung/putus HID atau perangkat umum | `BluetoothDevice`/`BluetoothLEDevice` memberi model perangkat dan status; tidak menyediakan padanan generik yang setara dengan perintah KS audio untuk memaksa koneksi semua jenis perangkat | Jangan meniru koneksi melalui protokol perangkat atau memanggil antarmuka driver yang tidak didukung. Klik perangkat non-audio membuka halaman Bluetooth Windows. |
| Pairing / unpairing | `DeviceInformation.Pairing.PairAsync` dan `UnpairAsync`; pairing interaktif memerlukan alur pairing dan konfirmasi pengguna | Secara teknis tersedia untuk aplikasi, tetapi ARCHYT menyerahkan discovery, pairing, PIN/passkey, dan pemulihan error ke UI Settings Windows. |
| Radio mati / izin atau enumerasi gagal | Operasi asinkron mengembalikan kegagalan; capability Bluetooth berlaku untuk model aplikasi yang mendeklarasikannya | Radio mati saat ini menyembunyikan daftar. Error enumerasi tidak boleh mematikan proses; snapshot kosong dapat berarti tidak ada perangkat atau kegagalan sehingga perlu pesan UI yang tidak mengklaim penyebab tertentu. |
| Frekuensi refresh | `FindAllAsync` adalah snapshot; `DeviceWatcher` dapat memantau perubahan | ARCHYT meminta snapshot saat menu Bluetooth dibuka. Tidak ada polling berkala; setelah perintah audio ada dua refresh status terbatas. |

## Sumber Microsoft

- [BluetoothDevice class](https://learn.microsoft.com/en-us/uwp/api/windows.devices.bluetooth.bluetoothdevice?view=winrt-22621)
- [BluetoothLEDevice class](https://learn.microsoft.com/en-us/uwp/api/windows.devices.bluetooth.bluetoothledevice?view=winrt-22621)
- [DeviceInformation class](https://learn.microsoft.com/en-us/uwp/api/windows.devices.enumeration.deviceinformation?view=winrt-19041)
- [DeviceInformationPairing class](https://learn.microsoft.com/en-us/uwp/api/windows.devices.enumeration.deviceinformationpairing?view=winrt-26100)
- [Enumerate devices](https://learn.microsoft.com/en-us/windows/uwp/devices-sensors/enumerate-devices)

## Keputusan Langkah 4

Pertahankan snapshot daftar/status saat menu dibuka, pengurutan status tersambung lebih dahulu, dan tindakan koneksi audio yang sudah tersedia. Beri penanda jelas pada baris non-audio bahwa pengelolaannya dilakukan melalui Windows Settings; klik baris tersebut membuka halaman Bluetooth Windows. Jangan menambahkan kontrol koneksi HID generik atau pairing buatan sendiri. Peningkatan pelaporan error radio/enumerasi memerlukan status hasil yang lebih kaya daripada `Vec<Device>`; pada langkah ini hindari menafsirkan daftar kosong sebagai diagnosis yang pasti.
