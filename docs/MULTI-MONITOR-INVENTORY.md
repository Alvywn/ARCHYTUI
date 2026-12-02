# Multi-monitor inventory — Step 4a

Inventory and implementation plan recorded before changing source code. ARCHYT currently treats `nacre_platform::sys::screen_size()` as the primary display's `(width, height)` and several callers place windows relative to the origin `(0, 0)`. There is no general monitor enumeration abstraction yet.

## Current assumptions

| File and functions | Current monitor assumption | Planned direction |
| --- | --- | --- |
| `crates/platform/src/sys.rs`: `screen_size` | `SM_CXSCREEN` / `SM_CYSCREEN` returns one screen size; callers treat it as the whole usable display. | Keep compatibility for now. Add `Monitor` inventory API with handle, monitor rectangle, work rectangle, DPI and primary flag. |
| `crates/app/src/main.rs`: `demo_surface` | Demo surface size comes directly from `SM_CXSCREEN` / `SM_CYSCREEN`. | Use the selected/default primary monitor rectangle through the new abstraction in a later placement pass. |
| `crates/app/src/hotcorners.rs`: `apply` | Corner triggers are placed at the four corners of the primary screen. | Resolve corners from the chosen monitor rectangle when monitor targeting is implemented. |
| `crates/app/src/keyosd.rs`: `Osd::present` | HUD position is calculated from primary screen width/height. | Use the monitor containing the cursor or active window in the later HUD pass. |
| `crates/app/src/hud.rs`: `Hud::init` / `show` | Stores primary screen dimensions and positions volume/brightness overlay relative to them. | Select target monitor at display time; use its work area and DPI. |
| `crates/app/src/fx.rs`: `init`, `openable`, `Fx::play` | Full-screen animation dimensions and validity checks use primary screen dimensions. | Scope animation surfaces and bounds to the monitor containing the animated window; retain conservative fallback. |
| `crates/app/src/menubar.rs`: `create`, `apply_prefs` | Rail/menubar is created using primary display dimensions and DPI from its window. | Step 4c will place one rail on primary/selected/all monitors; 4b will refresh on display and DPI change. |
| `crates/app/src/dock/mod.rs`: `Dock::new`, layout/reposition paths (`create`, `apply_prefs` and screen-dependent sizing) | Deck dimensions and edge positioning use primary size and current window DPI. | Step 4d will select a monitor or cursor monitor; use monitor work area/DPI while preserving primary as default. |
| `crates/app/src/stage.rs`: stage create/reconfigure/resize and `strip` placement | Scene/stage dimensions, parking bounds and strip placement use primary width/height. | Step 4f will keep Scene constrained to the selected monitor or disabled in multi-monitor mode; avoid changing window parking here. |
| `crates/app/src/mission.rs`: `create` | Overview/Mission surface is sized and positioned against primary display. | Step 4f will constrain to the selected monitor or disable in multi-monitor mode. |
| `crates/app/src/controlcenter.rs`: `Cc::build`, menu creation | Quick Panel top/right placement and nested menu bounds use primary screen width. | Place relative to its invoking Rail/window monitor in a later follow-up. |
| `crates/app/src/netmenu.rs`: menu creation/refresh | Nested network menu receives primary screen dimensions. | Derive bounds from the anchor window's monitor. |
| `crates/app/src/settings_win.rs`: settings popup creation | Settings placement is centered using primary screen dimensions. | Use primary work area for now; ensure it remains on-screen after topology changes. |
| `crates/app/src/spotlight.rs`: `geo`, `open` | Quick Search geometry is based on primary size. | Step 4e will choose cursor/active-window monitor, then clamp to its work area. |
| `crates/app/src/startmenu.rs`: start menu open/placement paths | Menu placement/clamping uses primary width and height. | Anchor to the invoking Rail/taskbar/cursor monitor and clamp to its work area. |
| `crates/app/src/switcher.rs`: switcher creation/placement | Switcher size and location use primary screen dimensions. | Place on active-window monitor and clamp to its work area. |
| `crates/app/src/widgets.rs`: initialization, add/place, snapping and gallery/menu placement | Default positions, snapping bounds and chooser menus use primary screen dimensions; widget positions are not keyed by monitor device name. | Step 4e will persist monitor device identity and fall back to primary when a monitor disappears. |
| `crates/app/src/notch/mod.rs`: Notch creation, `on_reconfigure`, `pill_screen_rect`, overlap checks | Visor/notch is centered at x=0-relative primary top edge; overlap logic sees only primary screen dimensions. | Step 4c will target one selected monitor; 4b refreshes after topology/DPI changes. |
| `crates/app/src/traymenu.rs`: `place_and_draw` | Tray menu placement/clamping uses primary size. | Anchor to the tray icon's monitor and clamp to that work area. |
| `crates/app/src/mainwin.rs`: `tray_icon` | Reads `SM_CXSMICON` / `SM_CYSMICON` for icon raster dimensions, not for display placement. | No monitor targeting change planned; retain system icon metric. |
| `crates/platform/src/wins/overlap.rs`: `evaluate`, `eval_window` | Full-screen overlap decision receives only primary screen dimensions. | Accept monitor bounds (or work bounds) for the monitor occupied by the target overlay. |
| `crates/platform/src/wins/snapshot.rs`: `capture` | Uses window DPI, which is appropriate for the captured window, but does not expose monitor association. | Reuse target window's monitor DPI; no independent monitor-selection logic needed. |
| `crates/platform/src/wins/park.rs`: `park`, `unpark`, `restore_file` | Parking uses a far-off coordinate; restoration uses saved coordinates without checking if that monitor still exists. | Step 4e/4f must clamp/fallback parked windows when their saved monitor is gone; preserve audited park behavior in this step. |
| `crates/platform/src/shell/taskbar.rs`: `primary`, `secondaries`, marker and restore functions | Already distinguishes primary and secondary taskbar windows and stores per-taskbar rectangles. | Review in later recovery pass to ensure all monitor taskbars recover after unplug; do not alter recovery semantics in 4a. |

`rg` inventory found no existing calls to `MonitorFromPoint`, `MonitorFromWindow`, `GetMonitorInfo`, or `EnumDisplayMonitors` in app/platform code. The direct `GetSystemMetrics` display uses are the demo surface dimensions in `main.rs` and system icon dimensions in `mainwin.rs`.

## Step 4a implementation plan

1. Add pure monitor geometry types and helpers under `crates/core/src/monitor.rs`; cover monitor selection by point, primary fallback, rectangle intersection, and clamping a window rectangle into work bounds with unit tests. Keep coordinates signed because secondary displays may be left/above the primary.
2. Export the module from `crates/core/src/lib.rs`.
3. Add `crates/platform/src/monitor.rs` with a `Monitor` record containing the Win32 `HMONITOR`, monitor rectangle, work rectangle, DPI, primary flag, and stable device name. Enumerate via documented `EnumDisplayMonitors` and `GetMonitorInfoW`; obtain DPI using a documented per-monitor API and fall back safely to 96 DPI. Keep unsafe blocks local and documented.
4. Export the platform module. Do not migrate placement callers in 4a; that is larger behavior work scheduled in 4b–4f. Preserve the existing one-monitor default and record all callers above for those passes.

## Deferred work

- 4b (implemented): the hidden main window debounces display/DPI notifications for 750 ms. Dock and Visor keep their own 500 ms layout timers and notify the main window; HUD and floating widgets also forward their DPI/display notifications. After the debounce, ARCHYT refreshes monitor data, resyncs the Deck appbar and Windows taskbars, then moves visible windows with less than 48×48 pixels visible on any connected monitor onto the primary monitor work area. Enumeration and position failures are handled safely; the number of moved windows is written to `archyt.log`.
- 4c–4f: monitor selection and placement for Rail, Deck, Visor, widgets, HUD, Quick Search and Scene, plus unplug fallback and guard recovery validation.
- Manual scenarios (one display, two displays at 100%/150%, unplug, sleep/resume) require Windows hardware/UI testing and are not claimed as tested here.
