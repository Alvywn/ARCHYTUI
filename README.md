<p align="center">
  <img src="assets/logo-rounded.png" alt="ARCHYT" width="220">
</p>

<h1 align="center">ARCHYT</h1>

<p align="center">
  <b>A modern liquid-glass desktop for Windows 11.</b><br>
  Deck · Visor · Rail · Quick Panel · Quick Search · Scene · Widgets — native Rust, ~15 MB RAM.
</p>

<p align="center">
  <img alt="Windows 11" src="https://img.shields.io/badge/Windows-11-1A6DFF?style=for-the-badge&logo=windows11&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-Native-FF9F43?style=for-the-badge&logo=rust&logoColor=white">
  <img alt="Telemetry" src="https://img.shields.io/badge/Telemetry-None-0EA5E9?style=for-the-badge">
  <img alt="License" src="https://img.shields.io/badge/License-PolyForm%20NC-2563EB?style=for-the-badge">
</p>

<p align="center">
  <a href="#-install">Install</a> ·
  <a href="#-how-to-use-each-feature">How to use</a> ·
  <a href="#-modular-turn-off-what-you-dont-want">Modular</a> ·
  <a href="#-privacy">Privacy</a> ·
  <a href="#-built-with">Built with</a> ·
  <a href="#-build-from-source">Build</a>
</p>

> [!IMPORTANT]
> **Disclaimer.** ARCHYT is an independent, fan‑made project. It is **not affiliated with, endorsed by or sponsored by
> Apple Inc.** in any way. ARCHYT uses its own names (Deck, Visor, Rail, Scene, Quick Search, Quick Panel, Crystal and so on).
> “Apple”, “macOS”, “Tahoe”, “Liquid Glass”, “Dynamic Island”, “Stage Manager”, “Mission Control”, “Spotlight”,
> “Launchpad”, “AirDrop”, “AirPlay” and related names are trademarks of Apple Inc. ARCHYT ships no Apple code, icons,
> fonts or other assets.

---

## ✨ What is ARCHYT?

ARCHYT turns Windows 11 into a clean, modern desktop:

- a magnifying **Deck** for your apps,
- a **Visor** at the top of the screen that shows what is going on (music with live lyrics, downloads, timers, files),
- a **Rail** with real app menus, Wi‑Fi and battery,
- a **Quick Panel** for toggles and sliders, **Quick Search**, **Scene**, **Overview** and desktop **Widgets**,

all drawn with a frosted glass material and springy animations.

It is one small native program: no Electron, no web view, no background services, no account. At idle it uses about
**15 MB** of private memory.

<p align="center">
  <img src="assets/screenshots/desktop.png" alt="ARCHYT desktop: Deck, Rail, Visor and widgets" width="900">
</p>

### Unreleased

- **Recovery tools**: restore parked windows, the Windows taskbar and desktop icons; reset Deck, Quick Panel and widget
  layouts after creating backups; inspect recent logs, copy a diagnostics report, and export/import settings bundles.
- **Safe mode**: start with `archyt.exe --safe-mode` to load the Deck, Visor and Rail without Scene, window effects or
  global hooks. The Windows taskbar stays visible.
- **Display recovery**: after Windows reports a display change or a DPI change to a supported control window, visible
  ARCHYT windows left mostly off-screen are moved back onto the primary display.
- **Window snapping**: Screen Corners and Quick Search can place the active window left, right, maximized to the monitor work area, or centered. Quick Search opens typed URLs only for `http`, `https` and `mailto` schemes.
- **Clipboard history**: pin and search copied text; image previews are optional and memory-only. Saving pinned text to disk is a separate opt-in, off by default.
- **Settings bundles**: export and import configuration from *Settings → Recovery* with versioned `.archyt` files, validation, a preview, local privacy preservation, and `*.bak` backups.
- **Shareable themes and icon packs**: appearance-only themes and PNG icon packs use the same versioned `.archyt` container. Imports are previewed, checked against allowlists, and kept local; theme values exclude device and privacy choices.
- **Desktop widgets**: add Network Monitor (interface throughput and sparkline), Sticky Notes, Local Events with a week-number calendar, and optional Weather. Notes and events stay local; each widget is enabled by adding it from the gallery and disabled by removing it.
- **Weather widget**: off by default. It queries Open-Meteo over HTTPS only after opt-in and while visible, using manually entered coordinates, temperature units, and a 30-minute in-memory cache. Weather data requires CC BY 4.0 attribution; the free API is for non-commercial use.
- **Lyrics word highlighting**: choose line highlighting (the default), enhanced per-word LRC timing, or a character-weighted estimate. A separate local-source toggle lets you pick an `.lrc` folder with the Windows folder dialog.

### 🆕 New in 0.4.1

- **GitHub update checks**: opt-in version checks. No request is made until you choose Yes or press Check now. Each HTTPS GET to `api.github.com` sends only the ARCHYT version, including its User-Agent. A1 only opens the release page; verified downloads and installation are a later step.

- **New look out of the box**: a fresh install now starts with the Rail, Visor and Deck together, with an auto‑hiding
  Deck. Settings you already changed are kept.
- **Fixes**: the Visor battery percentage keeps updating instead of freezing after the first reading, and the Wi‑Fi and
  Bluetooth controls in the Quick Panel open their menus again instead of closing straight away.

- **World Clock** uses Windows timezone data through IANA IDs, including daylight saving transitions and half-hour or quarter-hour UTC offsets. Existing widget layout files continue to load unchanged.
- **Send to phone** can send a dropped folder as a streamed, uncompressed ZIP. The QR page shows the archive name and file count; folder links use chunked transfer and do not create a temporary archive on disk.

### In 0.4.0

- **Desktop widgets**: Clock, World Clock, Today, Month, Digital Clock, Battery and System Monitor, in the **Original** or
  **Crystal** material. Add them from a widget gallery; they snap to a tidy grid with a placeholder while you drag.
- **Capsule**: an optional floating, pill‑shaped Visor.
- **Global scale** (100 · 125 · 150%) for the Deck, Visor, Rail and Quick Panel.
- **Quick Panel editing**: drag controls to rearrange them (neighbours slide out of the way) and drag the glass corner
  handle to resize any control — Wi‑Fi down to a single circle, sliders vertical or wide, Playing from a play button up
  to a large card.
- **Wi‑Fi**: connect to your saved networks without location access, live signal strength, and new Wi‑Fi and battery icons
  in the Rail with the battery percentage inside, outside or hidden.
- **Windows** open and close with an animation; Scene cards fly in from where they sit.
- **Settings** redesigned with a floating glass sidebar, and your own image as the Rail logo.
- **Own names** for every part: Deck, Visor, Rail, Scene, Quick Search, Quick Panel, Overview and App Grid.
- **Fixes**: Deck pins survive app updates (Microsoft Store and auto‑updating apps), closed apps can be removed from the
  Deck, opening apps no longer freezes ARCHYT, the Visor and Deck always stay above other windows, and text can no longer be
  garbled by third‑party fonts.
- **Lighter**: about a third of the memory of the previous development build.

<details>
<summary><b>In 0.3.0</b></summary>

- A brand‑new Visor with **Play**, **Shelf** and **Timer** tabs, live lyrics, a music idle mode and download progress.
- **Send to phone**: drop files on the Visor and scan a QR code with any Android or iPhone.
- Wi‑Fi and Bluetooth pickers, the ARCHYT app icon and a **Buy me a coffee** button.
</details>

---

## 🧩 Modular: turn off what you don’t want

**Material styles.** Open **Settings → Appearance → Material style** to preview Glass, Frosted Pastel, Thick Acrylic, Glow (Neon), or Pixel with a separate accent palette. Select **Apply** to save. **Restore default** previews Glass and keeps the palette. The preview flags automatic contrast corrections. Importing a theme opens a preview before confirmation. Older themes open as Glass.

Every part of ARCHYT is independent. Keep only the pieces you like:

| Part | Where to turn it off |
|---|---|
| Deck | *Settings → Deck → Enable Deck* |
| Visor | *Settings → Visor → Enable Visor* |
| Rail | *Settings → Rail → Enable Rail* |
| Game Mode | *Settings → General → Game Mode* (off by default, manual trigger). Restart ARCHYT after changing the enable switch or trigger. |
| Desktop tiles | *Settings → Desktop widgets → Desktop tiles* (off by default) |
| Widgets | Right‑click a widget → *Remove Widget* |
| Weather network access | *Settings → Widgets → Allow online weather widget* (off by default) |
| Local lyrics folder | *Settings → Visor → Lyrics* (off until selected and enabled) |
| Lyric highlighting | *Settings → Visor → Lyrics → Lyric highlight mode* (per line by default) |
| Scene | *Settings → Scene*, or the Quick Panel control |
| Screen Corners | *Settings → Screen Corners* (set each corner to “None”) |
| Windows taskbar | *Settings → General → Hide the Windows taskbar* (turn off to keep your taskbar) |
| Window animations | *Settings → General → Window animations* |
| Recent apps in the Deck | *Settings → Deck → Recent apps* |
| Recovery and settings export/import | *Settings → Recovery* |
| Themes and icon packs | *Settings → Appearance → Themes and icon packs* |
| GitHub update checks | Settings → General → About (off by default) |
| Send to phone | *Settings → Visor → Activity → Send to phone over QR* |

Use only the Deck with your normal taskbar, only the Visor, only the Rail — any mix works.

---

## 🚀 Install

> Requires **Windows 11** (build 22000 or newer), 64‑bit.

Download from the **Releases** page:

| File | Best for |
|---|---|
| `ARCHYT-Setup-0.4.1.exe` | Most people. Per‑user install, **no administrator rights**, optional Start menu shortcut and “launch at sign‑in”, clean uninstall from *Windows Settings → Apps*. |
| `ARCHYT-0.4.1-win-x64.zip` | Portable. Extract anywhere and keep `archyt.exe`, `archyt-guard.exe` and the `fonts` folder **together**. |

### Installer

1. Run `ARCHYT-Setup-0.4.1.exe`.
2. Windows SmartScreen may warn about an unsigned app: choose **More info → Run anyway** (only for files from this repository).
3. Pick the options you want (Start menu shortcut, launch at sign‑in) and finish. ARCHYT starts.

### Portable

1. Extract the zip to a folder you keep, for example `Documents\ARCHYT`.
2. Double‑click `archyt.exe`.

### First run

- The Windows taskbar hides and the Rail, Visor and Deck appear. The Deck hides itself until you move the pointer to the
  bottom of the screen (turn the takeover off in *Settings → General* if you prefer your taskbar).
- Open **Settings**: right‑click the Deck → **ARCHYT Settings…**, or click the logo in the Rail.
- Language: *Settings → General → Language* (**English** or **Indonesia**).

### Updating from an older version

Install 0.4.1 over the old version. Your settings, pinned apps and Quick Panel layout are kept.

### Quit and uninstall

- **Quit**: right‑click an empty part of the Deck (or the Start icon) → **Quit ARCHYT**. The taskbar comes back automatically.
  If ARCHYT is ever killed, `archyt-guard.exe` restores the taskbar and any windows it moved.
- **Uninstall**: *Windows Settings → Apps → Installed apps → ARCHYT → Uninstall* (installer), or quit ARCHYT and delete the folder
  (portable). Your settings are in `%APPDATA%\ARCHYT`; delete that folder too for a clean removal.

---

## 📖 How to use each feature

<details open>
<summary><b>🎛 Deck</b></summary>

- **Open / switch apps**: click an icon. Running apps have a dot. Hover to magnify; hover a running app for live window previews.
- **Keep / remove**: right‑click an app → *Keep in Deck* / *Remove from Deck*. Drag icons to reorder.
- **Recent apps** you closed appear on the right; right‑click → *Remove from Deck*, or turn them off in *Settings → Deck*.
- **Close an app**: right‑click it → **Close**. **Quit ARCHYT** appears when you right‑click an empty area or the Start icon.
- **Minimize** a window and it flies into the Deck with a **Funnel** (or **Scale**) effect.
- **App Grid** button, a **Downloads** stack and a glass **Trash** (right‑click → *Empty Trash*).
- **Custom icons**: right‑click an app → *Change icon…*.
- **Size, magnification, behaviour (Fixed · Overlay · Smart)**: *Settings → Deck*.
</details>

<details open>
<summary><b>🕳 Visor</b></summary>

The glass pill at the top center of the screen. Choose **Visor** (attached to the top edge) or **Capsule** (floating) in
*Settings → Visor → Shape*.

<p align="center">
  <img src="assets/screenshots/visor-capsule.png" alt="The Visor in the Capsule shape" width="480">
</p>

- **Hover** to peek, **rest the cursor ~0.3 s** (or click) to open the panel. Scroll the mouse wheel to switch tabs.
- **When idle**: a greeting with the time, date and battery; **music & lyrics** while a song is loaded; or just the pill.

<p align="center">
  <img src="assets/screenshots/notch-idle-greeting.png" alt="Visor idle: greeting" width="300">
  <img src="assets/screenshots/notch-music-lyrics.png" alt="Visor idle: music & lyrics" width="480">
</p>

- **Play tab**: song card (artwork, title, seekable progress, controls) and big **lyrics** that scroll with the song.
  Put your own `Artist - Title.lrc` files in `%APPDATA%\ARCHYT\lyrics`, or let ARCHYT look them up on [LRCLIB](https://lrclib.net).

<p align="center">
  <img src="assets/screenshots/notch-play.png" alt="Visor Play tab with song card and lyrics" width="560">
</p>

- **Downloads**: Microsoft Store, Steam and browser downloads with a progress ring.
- **Shelf tab**: drag files onto the Visor and drop them on **Keep on Shelf** · **Send** · **Copy to…** · **Open with…**.

<p align="center">
  <img src="assets/screenshots/notch-drop-zones.png" alt="Drop zones when dragging files onto the Visor" width="480">
</p>

- **Send to phone (Android & iPhone, no app)**: drop files on **Send**, scan the QR code with your phone’s camera and tap
  **Download**. Both devices must be on the **same Wi‑Fi**; allow ARCHYT on **Private networks** if Windows Firewall asks.

<p align="center">
  <img src="assets/screenshots/notch-send-qr.png" alt="Send to phone: QR code and progress" width="560">
</p>

- **Timer tab**: a timer next to a calendar strip with your Windows calendar events.
</details>

<details open>
<summary><b>📋 Rail</b></summary>

- **Logo menu**: About this PC, System Settings, Microsoft Store, ARCHYT Settings, App Grid, Overview, Force Quit, Sleep,
  Restart, Shut Down, Lock Screen. Use your own image as the logo in *Settings → Rail → Rail logo*.
- **App name and menus**: the active app’s real menus (File, Edit…) when it has classic menus.
- **Right side**: battery, **Wi‑Fi**, Quick Search, Quick Panel and the clock. The Wi‑Fi icon shows live signal strength;
  the battery percentage can sit inside the icon, next to it, or be hidden (*Settings → Rail*).
- **Background**: transparent (with a soft shade), light, dark or the glass material.


- **Wi‑Fi menu**: a switch, your **saved networks** (click one to connect) and live signal strength for the current one.
  Windows only lists *nearby* networks to apps when **Location** is allowed; ARCHYT asks with a button and never reads or
  stores your location.

</details>

<details open>
<summary><b>🎚 Quick Panel</b></summary>

- Click the two‑switch icon in the Rail.
- **Wi‑Fi / Bluetooth**: click the round icon to switch on/off; click the rest to open the network / device picker.
  Bluetooth **headphones and speakers connect with one click**.
- **Display / Sound sliders**, a **sound output** button, Playing, Dark Mode, Scene, Overview, Screenshot and more.

<p align="center">
  <img src="assets/screenshots/quick-panel.png" alt="Quick Panel" width="320">
</p>

- **Edit Controls…**:
  - remove a control with **−**,
  - **drag** a control to a new place — the others slide out of the way,
  - **drag the glass corner handle** horizontally, vertically or diagonally to resize it,
  - add more from the searchable gallery.

<p align="center">
  <img src="assets/screenshots/quick-panel-edit.png" alt="Quick Panel in Edit Controls mode with resize handles and the gallery" width="820">
</p>
</details>

<details open>
<summary><b>🧱 Widgets</b></summary>

- Open the gallery from *Settings → Widgets → Add widgets*, or right‑click a widget → *Edit Widgets…*.
- **Click** a widget in the gallery to add it, or **drag** it onto the desktop; a placeholder shows the grid slot it will snap to.
- Drag widgets to move them, click one to open the matching app, right‑click → *Remove Widget*.
- Material: **Original** (solid light and dark cards) or **Crystal** (glass), in *Settings → Widgets*.
- Widgets only show the time, your calendar date, battery and CPU/memory usage. They read no personal data.

<p align="center">
  <img src="assets/screenshots/widgets-desktop.png" alt="Widgets in the Original material" width="360">
  <img src="assets/screenshots/widgets-crystal.png" alt="Widgets in the Crystal material" width="360">
</p>
</details>

<details>
<summary><b>🔍 Quick Search</b></summary>

- `Ctrl` + `Space` opens it. Type to search **Apps**, **Files**, **Actions** and **Clipboard** (switch with `Ctrl` + `1`…`4`).
- Built‑in calculator, recent files with thumbnails, file‑type filters and “Show more”.
- **Actions**: your own quick keys (*Settings → Quick Search*). Clipboard history supports pinned text, Unicode search, and optional memory-only image previews.

<p align="center">
  <img src="assets/screenshots/quick-search.png" alt="Quick Search" width="560">
</p>
</details>

<details>
<summary><b>🎬 Scene</b></summary>

- Turn it on from the Quick Panel or *Settings → Scene*.
- Other windows become **live, tilted cards** in a side strip; click one to fly it back to the stage, Shift‑click to group.
- Click the wallpaper to tuck everything away. `Alt` + `Tab` shows ARCHYT’s switcher while it is on.

</details>

<details>
<summary><b>🪟 Overview, App Grid, Screen Corners, HUD</b></summary>

- **Overview** (`Ctrl` + `↑`): every window and your virtual desktops at a glance.
- **App Grid** (`Ctrl` + `Shift` + `Space` or the Deck button): a full‑screen grid of installed apps.
- **Screen Corners**: move the pointer into a screen corner to run an action, including left/right snap, maximize, or center for the active window.
- **Volume & brightness HUD**: a glass card with your output device name.

<p align="center">
  <img src="assets/screenshots/apps.png" alt="App Grid" width="560">
</p>
</details>

<details>
<summary><b>🎨 Appearance & ⚙️ Settings</b></summary>

- *Settings → Appearance*: Auto · Light · Dark, accent color, icon style (Default · Dark · Clear · Tinted), the glass
  material (**Blur**, **Crystal** or **Black**), a separate Visor material, blur, transparency, the **scale** of the Deck,
  Visor, Rail and Quick Panel, and an optional **icon pack** (`%APPDATA%\ARCHYT\iconpack`, nothing is bundled).
- Settings has a floating glass sidebar with search, back / forward buttons, English and Indonesian.
- **Quick shortcuts**: `` Alt+` `` cycles windows of the same app, `Ctrl+Alt+H` hides, `Ctrl+Alt+M` minimizes,
  `Ctrl+Alt+Q` quits the active app (*Settings → General*).

<p align="center">
  <img src="assets/screenshots/settings.png" alt="ARCHYT Settings" width="640">
</p>
</details>

### Keyboard shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl` + `Space` | Quick Search |
| `Ctrl` + `Shift` + `Space` | App Grid |
| `Ctrl` + `1` … `4` | Inside Quick Search: Apps · Files · Actions · Clipboard |
| `Ctrl` + `↑` | Overview |
| `Alt` + `Tab` | ARCHYT window switcher (while Scene is on) |
| `Esc` | Close the active overlay |

The complete guide in Indonesian is in [`docs/PANDUAN.md`](docs/PANDUAN.md).

---

## 🔒 Privacy

**ARCHYT has no telemetry, analytics, account or ads.** Optional network features are off unless separately enabled and are described below. Local settings and widget data stay on your PC in `%APPDATA%\ARCHYT`.

- **Lyrics** are the only internet request made without the separate update opt-in: if a song has no local `.lrc` file, ARCHYT asks
  [LRCLIB](https://lrclib.net) using only the title, artist, album and length. You can turn it off (*Settings → Visor*).
  A user-selected local `.lrc` folder is opt-in, read-only, stored under `%APPDATA%\ARCHYT\lyrics_folder.txt`, and never sent to a service. Files are matched by track metadata and limited to 1 MiB.
- **Update checks and downloads** are opt-in (off by default). After consent, ARCHYT makes one HTTPS GET to `api.github.com` at startup, at most once per 24 hours. The request and User-Agent contain only the ARCHYT version; no account or device identifier is sent. Selecting Update now downloads the installer, SHA-256 manifest, and signature from `github.com` and GitHub's release asset hosts `release-assets.githubusercontent.com` or `objects.githubusercontent.com`. The installer is launched only after the manifest signature and installer hash pass verification and the user confirms. Portable ZIP users are sent to the release page.
- **Weather** is separately opt-in (off by default) and requested only while a Weather widget is visible. One HTTPS request goes to `api.open-meteo.com` with the manually entered latitude/longitude and temperature unit; no city name, GPS reading, account, or device identifier is sent. The normal network connection exposes the device IP to the service. Results are cached in memory for 30 minutes. The free service is limited to non-commercial use and its data is CC BY 4.0; ARCHYT displays attribution in the widget. See [Open-Meteo Terms](https://open-meteo.com/en/terms) and [Forecast API docs](https://open-meteo.com/en/docs).
- **Send to phone** runs a tiny temporary web server on your **local network only**, under a random link, serving only the files
  you dropped. It stops when you click Done, after 15 idle minutes, or when ARCHYT quits.
- **Read‑only, on demand**: saved Wi‑Fi network names and signal strength, Bluetooth devices, calendar events, download
  progress (file names and sizes only), and which apps use the microphone / camera. ARCHYT does not read GPS; only the opt-in Weather widget sends coordinates that you enter manually.
- **Settings bundles** stay on your PC. Export omits clipboard data, notes, logs, window recovery markers, device-specific monitor selection, and network/privacy consent. Import validates each value, asks before applying, asks again before importing Rail program paths, and keeps the device's network/privacy choices.
- **Themes and icon packs** stay on your PC under `%APPDATA%\ARCHYT\themes` and `%APPDATA%\ARCHYT\iconpack`. Theme files contain only allowlisted appearance values. Icon pack files contain PNG bytes for known ARCHYT aliases; imports are decoded by WIC and do not accept paths, scripts, or network URLs. No data is sent online.
- **Sticky Notes and Local Events** stay in `%APPDATA%\ARCHYT\notes.txt` and `events.txt`. Notes are plain text without encryption; local events are simple dated titles without synchronization or recurrence.
- **Clipboard history** is optional. Unpinned text stays in memory for 8 hours; pins stay until unpinned or cleared. Saving pins as plain text requires a separate opt-in and confirmation, off by default. Optional image previews stay in memory only (up to 10 thumbnails) and are removed when ARCHYT exits. Password-manager clipboard entries remain excluded.
- A keyboard hook is used **only** to catch `Alt+Tab` while Scene is on. Keystrokes are never logged or sent.
- Release builds are checked so that they contain no paths or user names from the developer’s PC.

---

## 🛠 Built with

- **[Rust](https://www.rust-lang.org)** — the whole app, in five crates.
- **[windows‑rs](https://github.com/microsoft/windows-rs)** — direct access to Win32 and WinRT APIs.
- **Windows.UI.Composition** — GPU‑composited visuals, springs and blur for the glass materials and all animations, with
  one shared graphics device for the whole app.
- **Win32 / WinRT platform APIs** — WASAPI, System Media Transport Controls, WLAN, Bluetooth, network information, WIC,
  GDI text rendering, OLE drag and drop.
- **[Inno Setup](https://jrsoftware.org/isinfo.php)** — the installer.
- Bundled font: **[Inter](https://rsms.me/inter/)** (SIL Open Font License), with Segoe UI Variable as the fallback.
  ARCHYT never uses fonts you installed yourself, so a broken third‑party font can’t garble its text.

No Electron, no web view, no .NET runtime. Self‑written pieces include the QR‑code encoder, the LRC lyrics parser and the
small HTTP server for *Send to phone*.

---

## 🛠 Build from source

<details>
<summary><b>Step by step</b></summary>

### 1. Install the toolchain

1. Install **Rust** with [rustup](https://rustup.rs) and select the MSVC toolchain:
   ```powershell
   rustup default stable-x86_64-pc-windows-msvc
   ```
2. Install **Visual Studio Build Tools** with the workload **Desktop development with C++** (includes `link.exe` and the Windows 11 SDK).
3. Install **Git**.

### 2. Clone and build

```powershell
git clone https://github.com/<your-username>/archyt.git
cd archyt
cargo build --release
.\target\release\archyt.exe
```

You get `archyt.exe` and `archyt-guard.exe` in `target\release\`.

> **“link.exe not found”?** Install the C++ workload above, or create a local `.cargo\config.toml` that points Cargo at `rust-lld`
> and your MSVC / Windows SDK library folders. `.cargo/` is git‑ignored because it holds machine‑specific paths.

### 3. Tests and release build

```powershell
cargo test --workspace

winget install JRSoftware.InnoSetup                            # once
powershell -File installer\build-installer.ps1 -Version 0.4.1
```

The release script rebuilds ARCHYT with local paths stripped, **refuses to continue** if a binary still contains your user
name or a local path, and writes `dist\ARCHYT-Setup-0.4.1.exe` and `dist\ARCHYT-0.4.1-win-x64.zip`.

### 4. Safe experiments

Run an **isolated** instance that does not touch your real settings:

```powershell
$env:NACRE_CONFIG_DIR = "$PWD\target\cfg-test"
.\target\release\archyt.exe --keep-taskbar --exit-after 30
```

Useful flags: `--keep-taskbar`, `--safe-mode`, `--no-dock`, `--no-island`, `--no-hud`, `--open-settings`, `--open-widgets`,
`--exit-after <seconds>`, `--add-app <path>`, `--set-icon <app|start|launchpad> <image>`.

> With Scene on, ARCHYT moves your real windows. Let a test instance exit normally (`--exit-after`) instead of killing it.

</details>

### Project layout

| Path | Contents |
|---|---|
| `crates/core` | Pure, unit‑tested logic: Visor state, lyrics, QR codes, Deck layout, widgets, settings, i18n, icons |
| `crates/platform` | Win32 / WinRT wrappers: windows, media, audio, Wi‑Fi, Bluetooth, downloads, icons, text, local send server |
| `crates/ui` | The glass materials on `Windows.UI.Composition`, the shared graphics device and live window capture |
| `crates/app` | The `archyt` app: Deck, Visor, Rail, Quick Panel, Quick Search, Scene, Widgets, Settings |
| `crates/guard` | `archyt-guard`, the watchdog that restores the taskbar and moved windows |
| `docs/` · `installer/` · `tools/` | Indonesian user guide, installer and release script, taskbar safety test |

Internal crates are named `nacre-*` (the former codename), and some internal names (settings keys, window classes, flags such
as `--no-dock`) keep their original words so existing settings keep working.

---

## ⚙️ Configuration & troubleshooting

Settings live in `%APPDATA%\ARCHYT\settings.cfg` (plain `key=value`), next to `pins.txt` (Deck), `icons.txt` (custom icons),
`cc_layout.txt` (Quick Panel), `widgets.txt` (widget positions), `actions.txt` (Quick Search quick keys),
`stage_exclude.txt`, `lyrics\`, the optional `lyrics_folder.txt`, and `archyt.log`. Set `NACRE_CONFIG_DIR` to use another folder.

- **Taskbar missing after a crash** — start `archyt.exe` and quit normally, or let `archyt-guard.exe` do it.
- **A window seems to have vanished** — Scene parked it. Start ARCHYT again; it restores parked windows.
- **Phone can’t open the Send link** — same Wi‑Fi on both? Allow ARCHYT in Windows Firewall for Private networks.
- **Wi‑Fi menu shows only saved networks** — Windows needs *Location* allowed before apps can see nearby networks.
- **A hotkey does nothing** — another program owns the shortcut (see `archyt.log`).

**Game Mode limitations.** Exclusive D3D fullscreen can trigger Auto. For a borderless game, use manual control or add its foreground window under **My games**. Rules match the window class exactly and can require a case-sensitive substring of the title. ARCHYT checks window metadata without injecting code or reading game process memory. Compatibility with every anti-cheat system is not guaranteed.

An enabled global Game Mode hotkey reserves its combination in Windows and consumes it before the game can receive it, even while Game Mode is active. Leave the hotkey off if your game uses that combination. Fixed-mode bars keep their appbar reservations, so a game sized to the work area may leave a gap. CPU claims require measured values from comparable runs. Record the game, settings, sample duration and average ARCHYT CPU load.

| Measurement | Game Mode off | Game Mode active |
|---|---|---|
| Average ARCHYT CPU (%) | — | — |

**Desktop tile limits.** A profile holds up to 60 tiles and each folder holds up to 30 applications. Win+D visibility depends on the Windows Shell and the desktop window order. To add the first tile from Explorer, choose **Add tile → Drag from Explorer** and drop a local EXE or shortcut onto the temporary window. Existing tiles also accept drops. Imported and dropped applications ask for confirmation on first launch. Settings exports with tiles can include absolute paths and user names.

**Material rendering limitations.** Transparency, blur and glow costs depend on the GPU, driver, number of visible surfaces and other desktop activity. High Contrast or reduced transparency selects a solid fallback and preserves the saved choice. Safe mode uses the default Glass rendering path. Native Windows dialogs use system styling. See the [material inventory and measured CPU/GPU samples](docs/STYLE-INVENTORY.md).

**Known limitations**: Enhanced LRC parsing accepts strictly ordered word timestamps; line-level files can use the optional character-weighted estimate, which is heuristic. Local `.lrc` files are limited to 1 MiB; no second online lyrics provider is enabled because its display rights and terms were not clear enough. theme sharing covers the curated settings listed in [`THEME-INVENTORY.md`](docs/THEME-INVENTORY.md); fonts and external image paths are not included. Icon packs support only the built-in alias allowlist, PNG files up to 256 KiB each, and bundle-size limits. Network Monitor sums active interface counters and may include overlapping virtual adapters. Calendar events have no recurrence or ICS import. Weather depends on Open-Meteo availability, is limited to non-commercial use, and coordinates must be entered manually; the in-memory cache resets when ARCHYT exits. Notes are saved as plain text. Saved window layouts and configured script/program actions are not implemented yet; URL entry is limited to Quick Search typed URLs. Automatic update installation requires a signed `SHA256SUMS.txt` release manifest; releases built without `ARCHYT_UPDATE_SIGNING_KEY` only notify and link to the release page. Scene cards can be dragged onto the stage on a single monitor; Focus, Hotspot,
Nearby Sharing and Airplane mode open the matching Windows Settings page (medium and large Quick Panel cards label this
action); only Bluetooth audio devices connect from the menu;
*Send to phone* sends folders as stored (uncompressed) ZIP archives, limited to 5,000 files, 4 GB, and 64 levels; changed or missing files are omitted, with up to 200 names in `ARCHYT-INCOMPLETE.txt` and details in `archyt.log`. Empty subfolders are not represented and ZIP64 is not supported. Hidden tray apps are restored through eligible top-level windows and checked asynchronously; if no window becomes visible ARCHYT makes at most one `launch::open` request. Apps with unusual single-instance behavior may still need to be opened through their Windows tray icon. World Clock rules come from the Windows timezone database; tested on Windows 11
with a single primary display. Rail and Visor can target a selected display; Deck can target the primary or selected display, or follow the cursor in Smart/Overlay mode. Quick Search and volume/brightness HUD open on the cursor display; Screen Corners are available on each connected display. Widget positions now include the display device name and fall back to the primary display when it is disconnected. Rail on every display is not available yet. Scene is disabled with multiple displays to avoid parking windows across displays; Overview is limited to windows centered on the primary display. Multi-display hardware testing is still pending. Layout resets take effect after restarting ARCHYT. Safe mode does not load Quick Panel, Quick
Search, Scene, Widgets or the other optional overlays.

---

## 📄 License

[PolyForm Noncommercial License 1.0.0](LICENSE.md). You may use, study, modify and share ARCHYT for **noncommercial** purposes;
commercial use needs written permission from the copyright holder. This is a *source‑available* license, not an OSI‑approved open
source license. The bundled **Inter** font is © The Inter Project Authors, under the SIL Open Font License 1.1
(`assets/fonts/Inter-LICENSE.txt`).

Required Notice: Copyright (c) 2026 Abdee Alfarizi
