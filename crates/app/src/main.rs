#![windows_subsystem = "windows"]

mod controlcenter;
mod appearance_bundle;
mod bundle_io;
mod dock;
mod desktop_tiles;
mod fx;
mod gamemode;
mod hud;
mod power;
mod prefs;
mod recovery;
mod settings_bundle;
mod settings_win;
mod services;
mod notch;
mod hotcorners;
mod keyosd;
mod launchpad;
mod menubar;
mod menulogo;
mod widgets;
mod widget_editor;
mod netmenu;
mod mission;
mod motion;
mod spotlight;
mod stage;
mod startmenu;
mod switcher;
mod traymenu;
mod tray_open;
mod mainwin;
mod paths;
mod popup;
mod strip;
mod topmost;
mod macshortcuts;
mod single_instance;
mod updates;
mod smartdiag;
mod smart_watch;
mod perf;

use nacre_core::visibility::policy::Mode;
use nacre_platform::{log, shell::taskbar};
use nacre_ui::glass::Tier;
use windows::core::{w, BOOL};
use windows::Win32::Foundation::HINSTANCE;
use windows::Win32::System::Console::{SetConsoleCtrlHandler, CTRL_BREAK_EVENT, CTRL_CLOSE_EVENT, CTRL_C_EVENT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::*;

struct Args {
    hide_taskbar: bool,
    demo_surface: bool,
    no_dock: bool,
    no_island: bool,
    no_hud: bool,
    appbar: bool,
    dock_mode: Option<Mode>,
    island_mode: Option<Mode>,
    keep_taskbar: bool,
    open_settings: bool,
    open_widgets: bool,
    add_app: Option<String>,
    set_icon: Option<(String, String)>,
    glass: Option<Tier>,
    exit_after: Option<u32>,
    safe_mode: bool,
    debug_game: bool,
    debug_smart: bool,
    debug_perf: bool,
    debug_tray: bool,
    game_mode: bool,
    game_mode_auto: bool,
}

fn flag_value(v: &[String], name: &str) -> Option<String> {
    v.iter().position(|a| a == name).and_then(|i| v.get(i + 1)).cloned()
}

fn parse_args() -> Args {
    let v: Vec<String> = std::env::args().skip(1).collect();
    Args {
        hide_taskbar: v.iter().any(|a| a == "--hide-taskbar"),
        demo_surface: v.iter().any(|a| a == "--demo-surface"),
        no_dock: v.iter().any(|a| a == "--no-dock"),
        no_island: v.iter().any(|a| a == "--no-island"),
        no_hud: v.iter().any(|a| a == "--no-hud"),
        appbar: v.iter().any(|a| a == "--appbar"),
        island_mode: flag_value(&v, "--island-mode").and_then(|s| Mode::parse(&s)),
        dock_mode: flag_value(&v, "--dock-mode").and_then(|s| Mode::parse(&s)),
        add_app: flag_value(&v, "--add-app"),
        set_icon: v.iter().position(|a| a == "--set-icon").and_then(|i| Some((v.get(i + 1)?.clone(), v.get(i + 2)?.clone()))),
        open_settings: v.iter().any(|a| a == "--open-settings"),
        open_widgets: v.iter().any(|a| a == "--open-widgets"),
        keep_taskbar: v.iter().any(|a| a == "--keep-taskbar"),
        glass: flag_value(&v, "--glass").and_then(|s| match s.as_str() {
            "full" => Some(Tier::Full),
            "light" => Some(Tier::Light),
            "solid" => Some(Tier::Solid),
            _ => None,
        }),
        exit_after: v.iter().position(|a| a == "--exit-after").and_then(|i| v.get(i + 1)).and_then(|s| s.parse().ok()),
        safe_mode: v.iter().any(|a| a == "--safe-mode"),
        debug_game: v.iter().any(|a| a == "--debug-game"),
        debug_perf: v.iter().any(|a| a == "--debug-perf"),
        debug_smart: v.iter().any(|a| a == "--debug-smart"),
        debug_tray: v.iter().any(|a| a == "--debug-tray"),
        game_mode: v.iter().any(|a| a == "--game-mode"),
        game_mode_auto: v.iter().any(|a| a == "--game-mode-auto"),
    }
}


fn register_game_components() {
    use gamemode::register;

    register("deferred display and settings", || {}, mainwin::resume_after_game);
    register("surface materials", || prefs::refresh_material(true), || prefs::refresh_material(false));
    register("dismiss", || nacre_platform::input::set_suspended(true), || nacre_platform::input::set_suspended(false));
    register("shortcuts", macshortcuts::shutdown, macshortcuts::resume_after_game);
    register("spotlight", spotlight::pause_for_game, spotlight::resume_after_game);
    register("mission", mission::pause_for_game, mission::resume_after_game);
    register("start", startmenu::pause_for_game, startmenu::resume_after_game);
    register("switcher", switcher::pause_for_game, switcher::resume_after_game);
    register("hot corners", hotcorners::pause_for_game, hotcorners::raise);
    register("flyouts", || { controlcenter::pause_for_game(); netmenu::pause_for_game(); traymenu::hide(); }, || {});
    register("tray", tray_open::pause_for_game, || {});
    register("updates", updates::pause_for_game, updates::resume_after_game);
    register("deck", dock::pause_for_game, dock::resume_after_game);
    register("rail", menubar::pause_for_game, menubar::resume_after_game);
    register("visor", notch::pause_for_game, notch::resume_after_game);
    register("widgets", widgets::pause_for_game, widgets::resume_after_game);
    register("hud", hud::pause_for_game, hud::resume_after_game);
    register("key osd", keyosd::pause_for_game, keyosd::resume_after_game);
    register("scene", stage::pause_for_game, stage::resume_after_game);
    register("fx", fx::pause_for_game, fx::resume_after_game);
    register("z-order", topmost::pause_for_game, topmost::request_raise);
    register("clipboard", || nacre_platform::clipboard::set_suspended(true), || nacre_platform::clipboard::set_suspended(false));
    register("smart visibility", smart_watch::pause, smart_watch::resume);
    register("window tracker", || nacre_platform::wins::tracker::set_suspended(true), || nacre_platform::wins::tracker::set_suspended(false));
    register("Explorer enforcer", || taskbar::set_enforcer_paused(true), || taskbar::set_enforcer_paused(false));
    register("WMI", || nacre_platform::gamemode::set_wmi_paused(true), || nacre_platform::gamemode::set_wmi_paused(false));
}

fn release_all(why: &str) {
    log::line("exit", why);
    nacre_platform::shell::appbar::release();
    log::line("exit", "appbar ok");
    fx::restore_all();
    log::line("exit", "fx ok");
    nacre_platform::desktopicons::set_visible(true);
    log::line("exit", "desktopicons ok");
    taskbar::restore();
    log::line("exit", "taskbar ok");
}

unsafe extern "system" fn ctrl_handler(t: u32) -> BOOL {
    if t == CTRL_C_EVENT || t == CTRL_BREAK_EVENT || t == CTRL_CLOSE_EVENT {
        release_all("ctrl-handler");
    }
    BOOL(0)
}

struct ExitGuard;
impl Drop for ExitGuard {
    fn drop(&mut self) {
        release_all("drop");
    }
}

fn main() {
    let args = parse_args();

    nacre_platform::wins::tracker::set_enabled(!args.safe_mode);
    nacre_platform::input::set_suspended(args.safe_mode);
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    log::init(paths::log());
    log::configure_smart_diagnostics(args.debug_smart && !args.safe_mode);
    nacre_platform::log::configure_tray_diagnostics(args.debug_tray);

    let (mutex, event) = match single_instance::acquire() {
        single_instance::Role::Secondary => return,
        single_instance::Role::Primary(m, e) => (m, e),
    };
    let _keep = mutex;
    gamemode::diagnostics::configure(args.debug_game && !args.safe_mode);
    log::line("start", &format!("hide={} demo={} safe={} debug_smart={} debug_tray={}", args.hide_taskbar, args.demo_surface, args.safe_mode, args.debug_smart, args.debug_tray));

    taskbar::recover_leftover(&paths::marker());
    if args.safe_mode {
        let restored = nacre_platform::recovery::restore_files(&paths::config_dir());
        log::line("safe-mode", &format!("recovered parked={} opening={}", restored.parked, restored.opening));
    }

    std::panic::set_hook(Box::new(|info| {
        log::line("panic", &info.to_string());
        gamemode::request_exit_on_panic();
        release_all("panic");
    }));
    unsafe {
        let _ = SetConsoleCtrlHandler(Some(ctrl_handler), true);
    }
    let _exit = ExitGuard;

    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
    }

    prefs::init(args.safe_mode);
    gamemode::rules::allow_capture(!args.safe_mode);
    let pref = prefs::get();
    let game_trigger = nacre_core::gamemode::session_trigger(args.safe_mode, args.game_mode, args.game_mode_auto, pref.game_mode, pref.game_mode_auto);
    if game_trigger.is_some() { nacre_platform::gamemode::enable_pausable_wmi(); }
    let host = match nacre_ui::host::Host::new() {
        Ok(h) => h,
        Err(e) => {
            log::line("host", &format!("gagal: {e}"));
            return;
        }
    };

    let Ok(main_hwnd) = mainwin::create() else { return };
    smart_watch::init(!args.safe_mode);
    perf::init(main_hwnd, args.debug_perf);
    single_instance::listen(event, main_hwnd);
    mainwin::add_tray(main_hwnd);
    updates::init(main_hwnd, args.safe_mode);
    if let Some(s) = args.exit_after {
        mainwin::set_exit_timer(main_hwnd, s);
    }

    if !args.no_dock {
        let created = dock::Dock::create(&host, main_hwnd, dock::Options {
            appbar: args.appbar || (args.dock_mode.is_none() && pref.dock.reserves()),
            mode: args.dock_mode.unwrap_or(pref.dock.mode()),
            glass: args.glass,
        });
        match created {
            Ok(h) => dock::cli_commands(h, args.add_app.clone(), args.set_icon.clone()),
            Err(e) => log::line("dock", &format!("gagal dibuat: {e}")),
        }
    }

    if !args.no_island {
        if let Err(e) = notch::Notch::create(&host, notch::Options {
                glass: args.glass,
                mode: args.island_mode.unwrap_or(pref.notch.mode()),
                reserve: args.island_mode.is_none() && pref.notch.reserves(),
            }) {
            log::line("notch", &format!("gagal dibuat: {e}"));
        }
    }

    if args.open_settings {
        settings_win::open(&host.compositor);
    }
    if !args.safe_mode {
        if let Err(e) = mission::init(&host.compositor) {
            log::line("mission", &format!("gagal: {e}"));
        }
        if let Err(e) = launchpad::init(&host.compositor) {
            log::line("launchpad", &format!("gagal: {e}"));
        }
    }
    if nacre_platform::cursors::recover_leftover(&paths::config_dir().join("cursors_replaced.flag")) {
        log::line("cursor", "kursor sistem dipulihkan");
    }
    if !args.safe_mode {
        if let Err(e) = macshortcuts::init() {
            log::line("macshortcuts", &format!("gagal: {e}"));
        }
        if let Err(e) = nacre_platform::clipboard::init() {
            log::line("clipboard", &format!("gagal: {e}"));
        }
        if let Err(e) = spotlight::init(&host.compositor) {
            log::line("spotlight", &format!("gagal: {e}"));
        }
        if let Err(e) = startmenu::init(&host.compositor) {
            log::line("startmenu", &format!("gagal: {e}"));
        }
        if let Err(e) = stage::init(&host.compositor) {
            log::line("stage", &format!("gagal: {e}"));
        }
        if let Err(e) = controlcenter::init(&host.compositor, game_trigger.is_some()) {
            log::line("controlcenter", &format!("gagal: {e}"));
        }
        if let Err(e) = switcher::init(&host.compositor) {
            log::line("switcher", &format!("gagal: {e}"));
        }
    }
    if let Err(e) = menubar::init(&host.compositor, !args.safe_mode) {
        log::line("menubar", &format!("gagal: {e}"));
    }
    if !args.safe_mode {
        if let Err(e) = topmost::init() {
            log::line("topmost", &format!("gagal: {e}"));
        }
        if let Err(e) = hotcorners::init() {
            log::line("hotcorner", &format!("gagal: {e}"));
        }
        if let Err(e) = keyosd::init(&host.compositor) {
            log::line("keyosd", &format!("gagal: {e}"));
        }
        if let Err(e) = fx::init(&host) {
            log::line("fx", &format!("gagal: {e}"));
        }
        if let Err(e) = widgets::init(&host.compositor) {
            log::line("widgets", &format!("gagal: {e}"));
        }
    }
    nacre_platform::sys::trim_later(20_000);
    if args.open_widgets && !args.safe_mode {
        widgets::open_gallery();
    }
    if !args.safe_mode {
        services::init();
    }
    let _hud = if args.no_hud || args.safe_mode { None } else { hud::Hud::create(&host, args.glass).ok() };

    smartdiag::snapshot("startup");

    let demo = if args.demo_surface && !args.safe_mode { demo_surface(&host).ok() } else { None };

    mainwin::TAKEOVER_ALLOWED.store(!args.safe_mode && !args.no_dock && !args.keep_taskbar, std::sync::atomic::Ordering::Relaxed);

    if !args.safe_mode {
        desktop_tiles::configure(&host.compositor);
    }
    prefs::listen(main_hwnd);
    if pref.autostart {
        mainwin::apply_autostart();
    }
    if !args.safe_mode && (args.hide_taskbar || (pref.takeover && pref.dock_enabled && !args.no_dock && !args.keep_taskbar)) {
        mainwin::set_taskbar_hidden(true);
    }


    if let Some(automatic) = game_trigger {

        register_game_components();
        if args.debug_perf { gamemode::register("performance diagnostics", perf::pause, perf::resume); }
        if let Some(demo) = &demo { gamemode::register_demo(demo.hwnd); }
        gamemode::init(main_hwnd, automatic);
    }
    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if gamemode::suppress_message(&msg, main_hwnd) { continue; }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    smart_watch::pause();
    perf::shutdown();
    gamemode::shutdown();
    desktop_tiles::shutdown();
    nacre_platform::wins::tracker::set_suspended(true);
    nacre_platform::input::set_suspended(true);
    updates::shutdown();
    startmenu::shutdown();
    menubar::shutdown();
    nacre_platform::osd::stop_wmi();
    nacre_platform::brightness::stop_wmi();
    switcher::shutdown();
    stage::shutdown();
    nacre_platform::clipboard::shutdown();
    macshortcuts::shutdown();
    spotlight::shutdown();
    mission::shutdown();
    release_all("exit");
    updates::launch_pending_installer();
    unsafe {
        let _ = windows::Win32::System::Threading::TerminateProcess(windows::Win32::System::Threading::GetCurrentProcess(), 0);
    }
    std::process::exit(0);
}

struct DemoSurface {
    hwnd: windows::Win32::Foundation::HWND,
    _surface: nacre_ui::host::Surface,
    _panel: nacre_ui::glass::GlassPanel,
}
fn demo_surface(host: &nacre_ui::host::Host) -> windows::core::Result<DemoSurface> {
    unsafe {
        let hi: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("NacreDemo");
        unsafe extern "system" fn dp(h: windows::Win32::Foundation::HWND, m: u32, w: windows::Win32::Foundation::WPARAM, l: windows::Win32::Foundation::LPARAM) -> windows::Win32::Foundation::LRESULT {
            DefWindowProcW(h, m, w, l)
        }
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(dp), hInstance: hi, lpszClassName: class, ..Default::default() });
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let (w_, h_) = (520, 72);
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
            w!("nacre-demo"),
            WS_POPUP | WS_VISIBLE,
            sw / 2 - w_ / 2, sh - 12 - h_, w_, h_,
            None, None, Some(hi), None,
        )?;
        let surface = host.attach(hwnd, (w_ as f32, h_ as f32))?;
        let panel = nacre_ui::material::glass_panel(
            &host.compositor,
            &surface.root,
            nacre_ui::glass::GlassParams::light((w_ as f32, h_ as f32), 24.0),
        )?;
        Ok(DemoSurface { hwnd, _surface: surface, _panel: panel })
    }
}
