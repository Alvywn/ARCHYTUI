# ARCHYT White-Box Security & Functional Bug Audit — Round 3

> [!NOTE]
> - **Engagement Mode:** White-box Security + Functional Bug Audit, Round 3 (read-only)
> - **Target:** ARCHYT `0.4.1`, `Alvywn/ARCHYTUI`; `ec333b0..1650cef01bfc2c4213062595820cb4b08a884054` (`HEAD`)
> - **Audit Date:** `2026-12-04`
> - **Validation Bar:** 7-question gate: concrete trigger, exact location, real impact, reachability, traceable code path or test, concrete fix, and non-speculative/non-duplicate.

## Executive Summary

Reviewed the changes since `ec333b0` and the regression paths for BH-01..BH-16. Three findings passed the reporting gate. Findings below are based on code tracing; no Windows behavior is represented as runtime-tested. Existing draft leads that did not pass the gate are listed as retracted or needing manual verification.

| Severity | Count | IDs | Summary |
|---|---:|---|---|
| High | 0 | — | — |
| Medium-High | 0 | — | — |
| Medium | 2 | BH-17, BH-19 | User-selected large settings bundle is fully read before its parser limit; malformed local LRC can make synchronous parsing take quadratic time. |
| Low-Medium | 0 | — | — |
| Low | 0 | — | — |
| Informational / Functional | 1 | BH-18 | Quick Search Snap actions target the Spotlight window and are rejected. |
| Verified Safe / Retracted | 8 controls / 12 leads reviewed | Appendix | Security checks and unconfirmed leads are separated below. |

## Phase 0 — Inventory

### (a) Changed and New Files by Area

The baseline diff contains 100 changed files (`+18,148 / -1,593` lines). The changes cover:

- **Updater and release tooling:** `crates/core/src/update.rs`, `crates/platform/src/update.rs`, `crates/app/src/updates.rs`, `installer/`.
- **Settings, appearance, and icon bundles:** `crates/core/src/bundle.rs`, `crates/app/src/settings_bundle.rs`, `crates/app/src/appearance_bundle.rs`, `crates/platform/src/iconpack.rs`, `crates/platform/src/wic.rs`.
- **Send ZIP:** `crates/core/src/notch/{send,zip}.rs`, `crates/platform/src/{sendzip,sendsrv}.rs`.
- **Clipboard and Spotlight actions:** `crates/core/src/clipboard.rs`, `crates/platform/src/{clipboard,launch,window_actions}.rs`, `crates/app/src/spotlight.rs`.
- **Widgets and time:** `crates/core/src/{widgets,widget_data}.rs`, `crates/platform/src/{weather,timezone,sys,time}.rs`, `crates/app/src/{widgets,widget_editor}.rs`.
- **Lyrics:** `crates/core/src/notch/{lyrics,lrclib}.rs`, `crates/platform/src/lyrics.rs`, `crates/app/src/notch/`.
- **Window, shell, network menu, tray, recovery, and diagnostics:** changes in `crates/core`, `crates/platform`, `crates/app`, and `crates/guard` including `stage.rs`, `monitor.rs`, `tray.rs`, `input.rs`, `log.rs`, and `smartdiag.rs`.
- **Shared settings and UI wiring:** `crates/core/src/settings.rs`, `crates/app/src/{main,mainwin,prefs,settings_win,fx}.rs`, plus related UI files.
- **Other changed files:** workspace manifests/lockfile, documentation, assets, and installer scripts. Full filenames are available from `git diff --name-only ec333b0..HEAD`.

### (b) New or Changed `unsafe`

The diff adds or changes unsafe blocks in these Rust files (counts are added `unsafe` lines from the baseline diff; count is a triage aid, not a count of distinct blocks):

- App: `appearance_bundle.rs` (1), `dock/mod.rs` (5), `fx.rs` (2), `hud.rs` (2), `mainwin.rs` (2), `menubar.rs` (3), `notch/mod.rs` (2), `settings_bundle.rs` (1), `settings_win.rs` (5), `spotlight.rs` (2), `stage.rs` (8), `tray_open.rs` (2), `traymenu.rs` (1), `updates.rs` (14), `widget_editor.rs` (3), `widgets.rs` (5).
- Platform: `clipboard.rs` (8), `launch.rs` (1), `lyrics.rs` (1), `monitor.rs` (11), `pick.rs` (1), `recovery.rs` (1), `sendzip.rs` (1), `sys.rs` (3), `time.rs` (1), `timezone.rs` (2), `tray.rs` (5), `update.rs` (9), `wic.rs` (1), `window_actions.rs` (5), `wins/enumerate.rs` (2), `wins/overlap.rs` (10).

Several changed blocks have local `// SAFETY:` explanations; comments do not establish correctness by themselves. The reviewed WIC paths at `crates/platform/src/wic.rs:28-109` lack local safety comments on the decode blocks and perform dimension-derived arithmetic. The large set of Win32 callbacks and COM code was inspected by changed area, but not every API contract was independently validated against live Windows. No new `static mut` declaration was found in the diff.

### (c) Network Endpoints

| Host / endpoint | Code location | Trigger |
|---|---|---|
| `api.github.com/repos/Alvywn/ARCHYTUI/releases/latest` | `crates/platform/src/update.rs` | Update check setting / user update flow. |
| `github.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com` | `crates/core/src/update.rs`, `crates/platform/src/update.rs` | Release metadata and user-started asset download; HTTPS allowlist. |
| `api.open-meteo.com` | `crates/platform/src/weather.rs` | Enabled, visible weather widget. |
| `lrclib.net` | `crates/core/src/notch/lrclib.rs`, `crates/platform/src/lyrics.rs` | Online lyrics lookup when enabled and no local/cache result exists. |
| LAN HTTP server bound to a selected local IPv4 address and ephemeral port | `crates/platform/src/sendsrv.rs` | User starts Send. Client checks restrict accepted peers to loopback/private LAN ranges. |

No network test was sent during this audit.

### (d) App Data Files

Configuration defaults to the application config directory (overridable by `NACRE_CONFIG_DIR`). Changed code reads/writes settings, pins/recents/actions, widget and layout data, notes/events, clipboard pins, lyrics and cache files, icon/theme bundles, recovery markers (`parked.txt`, `opening.txt`), and `archyt.log`. The updater uses `%LOCALAPPDATA%\ARCHYT\update\` for partial and final installer/checksum files. Release tooling refers to `release-signing/private-key.xml`; only the filename was considered. The audit did not read any signing-key contents.

### (e) Untrusted Parsers / Inputs

Reviewed parser boundaries include update version/checksum/signature/URL/release-note parsing; GitHub and weather JSON; `.archyt` settings/theme/icon bundles; ZIP path and HTTP request parsing; clipboard DIB and pin records; action URL/program paths; widget notes/events; LRC/enhanced timestamps and LRCLIB JSON; local image decoding; device/window names; and recovery/config files.

### (f) Process Launch Sites

Launch paths include `crates/platform/src/launch.rs` (`ShellExecuteExW`, `ShellExecuteW`, `schtasks.exe`), updater installer spawn in `crates/app/src/updates.rs`, guard spawn in settings/`crates/platform/src/shell/guard_spawn.rs`, tray and recovery paths, and Quick Search actions in `crates/app/src/spotlight.rs`. `launch::open` is the generic shell-opening boundary; URL-specific callers should use the URL validator.

### (g) Dependencies, Windows Features, and Tooling

- No new third-party crate dependency was identified in the workspace manifest/lockfile diff.
- Windows feature additions include `Win32_UI_WindowsAndMessaging` for `archyt-guard`, and platform features for HTTP filters, IP Helper, JSON/data, Tool Help, and globalization.
- `cargo audit` was unavailable (`cargo-audit` command not installed), so it was not run.
- The requested Clippy triage command completed with exit code 0. It emitted many warnings across workspace crates; warnings were treated as triage signals, not findings. No source files were changed.
- History filename scan found `installer/new-release-key.ps1` and names containing “key” for ordinary key-handling code. It did not show a tracked private-key filename (`private-key.xml`, `.pem`, `.p12`, `.pfx`). The script was not opened for secret values and no key material was read.

## Phase 2 — Regression Review (`BH-01..BH-16`)

| ID | Status | Review |
|---|---|---|
| BH-01 | Tidak ada regresi | Clipboard DIB reads continue to validate global-memory size and lock results; no new regression was demonstrated. |
| BH-02 | Perbaikan tidak lengkap | Guard spawn is tied to taskbar takeover; panic cleanup gap is recorded as a lead in the Appendix, not reported without a reproduced shell-state failure. |
| BH-03 | Perbaikan tidak lengkap | Recovery paths cover persisted markers; panic cleanup for parked windows needs Windows failure-path testing. Retracted pending proof. |
| BH-04 | Tidak ada regresi | Dismiss hook still uses the popup/notify separation; no confirmed new mismatch found in reviewed popup calls. |
| BH-05 | Tidak ada regresi | Poisoned mutex recovery remains present in reviewed shared-state paths. ZIP implementation did not establish a concrete poison-related regression. |
| BH-06 | Tidak ada regresi | Shutdown calls for reviewed global hooks remain wired. |
| BH-07 | Tidak ada regresi | No concrete new GDI leak found in the changed paths reviewed. |
| BH-08 | Tidak ada regresi | WMI stop flags remain checked in polling/backoff paths. |
| BH-09 | Tidak ada regresi | Reviewed popup callers pass their own visible popup HWND and notification target. |
| BH-10 | Perlu uji manual | Process handles are closed in the quit worker. PID reuse before opening the handle is a narrow race, not reproduced and not reported. |
| BH-11 | Tidak ada regresi | UTF-8 boundary handling uses checked string access in the reviewed helper. |
| BH-12 | Tidak ada regresi | Tool Help snapshot setup and close paths are present. |
| BH-13 | Tidak ada regresi | WMI brightness worker retains its stop checks and shutdown wiring. |
| BH-14 | Tidak ada regresi | Tray refresh timer is killed/visibility-checked in the reviewed paths. |
| BH-15 | Tidak ada regresi | Reviewed Unicode slicing changes use character boundaries. |
| BH-16 | Tidak ada regresi | Spotlight and Mission shutdown calls remain connected to application exit. |

## Findings

### [BH-17] Malformed LRC Can Make Synchronous Parsing Quadratic — **Medium**

- **Bug Class:** CWE-407 (Inefficient Algorithmic Complexity), CWE-400 (Uncontrolled Resource Consumption)
- **CVSS 3.1:** `5.5` (`CVSS:3.1/AV:L/AC:L/PR:N/UI:R/S:U/C:N/I:N/A:H`)
- **Location:** `crates/core/src/notch/lyrics.rs:71-88,90-91`; UI parse calls at `crates/app/src/notch/mod.rs:1352,2040`; local lookup at `crates/platform/src/lyrics.rs:44-58,208-218`.
- **Evidence:** Terbukti (bacaan kode). No runtime stress test was run.
- **Reachability:** Input is bounded to 1 MiB. The parser runs on default online lyric responses. A hostile local `.lrc` requires enabling local lyrics (opt-in); hostile content from the online route requires the remote service to return it. No unauthenticated public attacker path was demonstrated.

**Summary & Root Cause**  
`strip_word_stamps` searches for the next `>` from each successive `<`. For a long string containing many `<` characters and no closing `>`, each loop rescans most of the remaining suffix. `parse` permits up to `MAX_LRC_BYTES` and is called synchronously by the UI message/settings paths, so one bounded local lyric can occupy the UI thread for an excessive time.

**Steps to Reproduce**

1. With online lyrics enabled, request lyrics for a playing track (default online setting), or enable local lyrics and place a matching `.lrc` file in its configured folder.
2. Supply a lyrics response/file containing a long line of repeated `<` characters with no `>`, up to the accepted size limit.
3. The parser loops over the line on the UI thread; this audit traced the cost from code and did not run the scenario.

**Impact**  
A malformed lyric can make the application UI unresponsive while parsing. For a file attacker, local lyrics must be enabled and the matching track played. No code execution or data disclosure is involved.

**Recommended Fix**  
Scan once with a cursor, or find the next `<`/`>` pair without rescanning the same suffix. Add a worst-case complexity test and keep the input size cap.

### [BH-18] Quick Search Snap Actions Reject the Spotlight Window — **Informational / Functional**

- **Bug Class:** CWE-393 (Return of Wrong Status Code / failure handling; functional classification)
- **CVSS 3.1:** `0.0` (`CVSS:3.1/AV:L/AC:L/PR:N/UI:R/S:U/C:N/I:N/A:N`)
- **Location:** `crates/app/src/spotlight.rs:2467-2470,2653-2655`; `crates/platform/src/window_actions.rs:10-24`.
- **Evidence:** Terbukti (bacaan kode). Not exercised on Windows.
- **Reachability:** The Quick Search Snap actions are available when invoking those actions. No security privilege is needed.

**Summary & Root Cause**  
On Enter, Spotlight calls `close()` and immediately calls `perform(run)`. `close()` starts a fade and schedules final close for a later timer; it does not synchronously remove the foreground window. `snap_foreground()` reads the current foreground HWND and returns `false` when its PID is ARCHYT's own process. Thus the action can select Spotlight itself and abort before arranging the intended foreground application.

**Steps to Reproduce**

1. Open Quick Search while another application is active.
2. Choose `Snap Left`, `Snap Right`, `Snap Maximize`, or `Snap Center` and press Enter.
3. The call chain above closes Spotlight asynchronously, then immediately runs the snap operation, whose self-process guard can reject it.

**Impact**  
Snap actions invoked from Quick Search fail to arrange the previously active application. This is a functional defect only; the action returns no user-visible error.

**Recommended Fix**  
Capture the intended target HWND before closing Spotlight and pass that validated HWND to the snap operation, or defer the operation until the popup has relinquished foreground state. Preserve the guard against snapping ARCHYT's own windows.

### [BH-19] Settings Import Reads the Entire File Before Enforcing the 8 MiB Limit — **Medium**

- **Bug Class:** CWE-789 (Memory Allocation With Excessive Size Value), CWE-400 (Uncontrolled Resource Consumption)
- **CVSS 3.1:** `5.5` (`CVSS:3.1/AV:L/AC:L/PR:N/UI:R/S:U/C:N/I:N/A:H`)
- **Location:** `crates/app/src/settings_bundle.rs:184-201`; parser limit at `crates/core/src/bundle.rs:5,108-115`.
- **Evidence:** Terbukti (bacaan kode). No large-file runtime test was run.
- **Reachability:** Requires the user to select a settings bundle through the import dialog. The feature is user-initiated.

**Summary & Root Cause**  
`settings_bundle::import` calls `fs::read(path)`, which allocates and reads the whole selected file. Only afterward does `parse_bundle` reject input larger than 8 MiB. The 8 MiB parser cap therefore does not limit the read/allocation in this caller.

**Steps to Reproduce**

1. Create or obtain a settings file larger than 8 MiB.
2. Select it through the settings import dialog.
3. The file is read fully before the parser returns `TooLarge`; sufficiently large input can use substantial memory or exhaust available memory.

**Impact**  
A user-selected oversized file can cause high memory use and potentially terminate or freeze the application. This is a local user-interaction issue, not a remote trigger.

**Recommended Fix**  
Open the file and read at most `MAX_BUNDLE_BYTES + 1` bytes (or check a safe file size and still use a bounded read) before parsing, matching the bounded read used by appearance bundle import.

## Appendix — Verified-Safe Controls & Retracted Leads

| Area | Signal checked | Result |
|---|---|---|
| Update asset hosts | Host allowlist, HTTPS, redirect handling | Code paths restrict hosts/scheme and bound redirects; no bypass established in this audit. |
| Update integrity | Checksum/signature and installer size caps | Verification and size checks are present. Installer-file replacement between verification and launch remains a race lead; no safe exploit path was established here, so it is not counted. |
| Bundle parser | 8 MiB parser cap, section/key/value bounds, UTF-8 | Parser rejects oversized bytes and enforces structural limits; caller-side settings read issue is BH-19. |
| Appearance bundle | File read cap before parsing | Bounded read is present; not affected by BH-19. |
| URL validation | Scheme/host validation for explicit URL calls | Rejects several malformed and non-HTTPS cases in code/tests. No broad “all shell inputs are safe” claim. |
| ZIP sender | Path normalization, count/size/depth caps, private-peer checks | Reviewed controls present; no reproducible traversal or peer-bypass finding retained. Large-boundary ZIP behavior needs manual testing. |
| Clipboard | DIB bounds and privacy checks | Reviewed size/lock/filter checks remain present; no new concrete bypass established. |
| LRC parser | Input size bound | 1 MiB bound is present; it does not prevent the quadratic scan in BH-17. |
| `clearclip` persistence | Whether “clear” must delete saved pins | Semantics are ambiguous with the separate “saved pins” option; retracted pending product requirement. |
| Local lyric device names / junctions | DOS device alias behavior and ancestor reparse traversal | Requires Windows-specific proof and a concrete reachable impact; not reported. |
| WIC decompression / dimension overflow | WIC decode dimensions and derived allocation arithmetic | Suspicious unchecked arithmetic exists, but a reliable triggering image and impact were not tested; retracted pending minimal Windows test. |
| Settings import protections | Whether `autostart` and paths must be excluded from import | Import has explicit confirmation, and policy intent is unclear; no finding retained. |
| Program-path/URL bundle entries | Relative paths, ADS, validator behavior | No demonstrated execution without the required user action; retracted. |
| Diagnostics path disclosure/log growth | Copy action, logger caps | Existing copy is user-triggered and logger has initialization/line limits; no actionable privacy issue established. |
| Safe mode global hook | `WH_MOUSE_LL` startup and popup use | Needs explicit product contract and Windows failure-path test; not reported. |
| Tray PID reuse / focus fallback | Stale PID and HWND lifecycle | Narrow race/fallback behavior not reproduced; no finding retained. |
| World Clock hour/calendar behavior | Calendar defaults and timezone conversion | Needs Windows locale/calendar manual verification; not reported. |
| Network widget counter/sparkline | Counter wrap and drawing coordinates | Draft lead was not independently verified against rendered geometry; retracted pending visual test. |
| ZIP32 estimate | Estimated archive size vs actual output | Boundary impact not demonstrated; retracted pending tests with near-limit metadata. |
| Recovery panic path | `release_all` and parked windows | A code-path concern exists, but no verified state-loss scenario was reproduced; BH-02/BH-03 marked incomplete/manual above. |
| Private signing key | Git history filenames only | No private-key artifact filename found in scanned history. Key contents were not accessed. |

## Cakupan dan keterbatasan

- Scope was the baseline diff and the listed regression call paths. This report is a code audit, not a full Windows runtime or penetration test.
- No tests, builds, installer runs, external requests, LAN requests, or registry changes were performed. The only requested tool validation run was Clippy; it completed successfully with warnings.
- Manual Windows verification is still needed for UI foreground timing, LRC worst-case responsiveness, WIC malformed-image behavior, shell recovery after panic, tray PID reuse, locale/calendar behavior, and ZIP boundary behavior.
- `cargo audit` was not run because `cargo-audit` was unavailable.
- The only repository file written for this task is this report. No source/configuration/script files were changed, and nothing was committed.



