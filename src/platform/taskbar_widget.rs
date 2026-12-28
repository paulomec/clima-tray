#[cfg(windows)]
mod win {
    use std::cell::RefCell;
    use std::mem::{size_of, zeroed};
    use std::path::PathBuf;
    use std::ptr::{null, null_mut};
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
    use std::thread;
    use std::time::Duration;

    use windows_sys::Win32::Foundation::{
        BOOL, CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT,
        SIZE, WPARAM,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetMonitorInfoW,
        MonitorFromWindow, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER,
        BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

    extern "system" {
        fn CreateMutexW(
            lp_mutex_attributes: *const std::ffi::c_void,
            b_initial_owner: i32,
            lp_name: *const u16,
        ) -> windows_sys::Win32::Foundation::HANDLE;
    }
    use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
    use windows_sys::Win32::UI::HiDpi::{
        GetDpiForWindow, SetProcessDpiAwarenessContext,
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
        DispatchMessageW, EnumChildWindows, EnumWindows, FindWindowExW, FindWindowW,
        GetClassNameW, GetCursorPos, GetForegroundWindow, GetMessageW, GetWindow, GetWindowRect,
        IsWindow, IsWindowVisible, LoadCursorW, MessageBoxW, PostMessageW, PostQuitMessage,
        RegisterClassW, RegisterWindowMessageW, SetForegroundWindow, SetTimer, SetWindowPos,
        ShowWindow, TrackPopupMenu, TranslateMessage, UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW,
        GW_HWNDPREV, HWND_TOPMOST, IDC_ARROW, MB_ICONINFORMATION, MB_YESNO, MF_CHECKED, MF_GRAYED,
        MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
        TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, ULW_ALPHA, WM_APP, WM_DESTROY, WM_LBUTTONUP,
        WM_MOUSEMOVE, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };

    use crate::core::config::{default_config_path, Config};
    use crate::core::renderer::{Color, ResolvedTheme, RgbaImage};
    use crate::core::updater::{self, ReleaseInfo};
    use crate::core::weather::format_tooltip;
    use crate::core::{build_http_agent, load_weather, LoadOptions, LoadedWeather};
    use crate::platform::autostart;
    use crate::platform::theme::resolve_theme;
    use crate::popup::settings_win32 as settings;
    use crate::popup::win32 as popup;

    const TIMER_REPOSITION: usize = 1;
    const REPOSITION_INTERVAL_MS: u32 = 150;
    const WM_APP_WEATHER_UPDATED: u32 = WM_APP + 1;
    const WM_APP_CONFIG_UPDATED: u32 = WM_APP + 2;
    const WM_APP_UPDATE_READY: u32 = WM_APP + 3;
    const ID_OPEN_POPUP: usize = 1000;
    const ID_REFRESH: usize = 1001;
    const ID_SETTINGS: usize = 1002;
    const ID_AUTOSTART: usize = 1003;
    const ID_ABOUT: usize = 1005;
    const ID_INSTALL_UPDATE: usize = 1006;
    const ID_CHECK_UPDATE: usize = 1007;
    const ID_QUIT: usize = 1004;
    const ID_SHIFT_LEFT: usize = 1010;
    const ID_SHIFT_RIGHT: usize = 1011;
    const ID_SHIFT_RESET: usize = 1012;
    const OFFSET_STEP_PX: i32 = 40;
    const REPO_URL: &str = "https://github.com/paulomec/clima-tray";
    const IDYES: i32 = 6;

    enum WorkerCmd {
        Refresh(Config),
        Quit,
    }

    struct WidgetState {
        hwnd: HWND,
        config: Config,
        loaded: LoadedWeather,
        theme: ResolvedTheme,
        hovering: bool,
        menu_open: bool,
        taskbar_created_msg: u32,
        last_rect: RECT,
        last_tooltip: String,
        dpi_scale: f32,
        worker_tx: Sender<WorkerCmd>,
        weather_rx: Receiver<LoadedWeather>,
        update_rx: Receiver<ReleaseInfo>,
        available_update: Option<ReleaseInfo>,
    }

    thread_local! {
        static STATE: RefCell<Option<WidgetState>> = const { RefCell::new(None) };
    }

    pub fn run_widget(config: Config, cache_path: PathBuf) -> Result<(), String> {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }

        // Impede múltiplas instâncias simultâneas e integra com AppMutex do instalador Inno Setup.
        let mutex = unsafe {
            let name = to_wide("Local\\ClimaTraySingleInstance");
            let handle = CreateMutexW(null(), 0, name.as_ptr());
            if handle.is_null() {
                null_mut()
            } else if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(handle);
                return Ok(());
            } else {
                handle
            }
        };

        let initial_loaded = load_weather(
            &config,
            &cache_path,
            LoadOptions {
                force_refresh: false,
                simulate_offline: false,
            },
        )?;
        let theme = resolve_theme(config.theme);
        let initial_tooltip = format_tooltip(
            &initial_loaded.location.display_name(),
            &initial_loaded.snapshot,
            initial_loaded.offline_fallback,
        );

        unsafe {
            let hinstance = GetModuleHandleW(null());
            let class_name = to_wide("ClimaTrayTaskbarWidget");

            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: null_mut(),
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: class_name.as_ptr(),
            };
            RegisterClassW(&wc);

            let taskbar_created_msg = RegisterWindowMessageW(to_wide("TaskbarCreated").as_ptr());

            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                class_name.as_ptr(),
                to_wide(&initial_tooltip).as_ptr(),
                WS_POPUP,
                0,
                0,
                110,
                40,
                null_mut(),
                null_mut(),
                hinstance,
                null(),
            );

            if hwnd.is_null() {
                return Err("Falha ao criar janela do widget na barra de tarefas.".to_string());
            }

            let (worker_tx, worker_rx) = mpsc::channel::<WorkerCmd>();
            let (weather_tx, weather_rx) = mpsc::channel::<LoadedWeather>();
            let (update_tx, update_rx) = mpsc::channel::<ReleaseInfo>();

            let mut worker_config = config.clone();
            let worker_cache = cache_path.clone();
            let mut poll_interval = Duration::from_secs(config.effective_interval_secs());
            let hwnd_val = hwnd as isize;
            let auto_update_start = config.auto_update;
            let update_tx_bg = update_tx.clone();

            if auto_update_start {
                thread::spawn(move || {
                    let agent = build_http_agent();
                    if let Ok(Some(rel)) =
                        updater::check_latest_release(&agent, env!("CARGO_PKG_VERSION"))
                    {
                        if update_tx_bg.send(rel).is_ok() {
                            PostMessageW(hwnd_val as HWND, WM_APP_UPDATE_READY, 0, 0);
                        }
                    }
                });
            }

            let worker_handle = thread::spawn(move || loop {
                let should_fetch = match worker_rx.recv_timeout(poll_interval) {
                    Ok(WorkerCmd::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                    Ok(WorkerCmd::Refresh(new_cfg)) => {
                        poll_interval = Duration::from_secs(new_cfg.effective_interval_secs());
                        worker_config = new_cfg;
                        true
                    }
                    Err(RecvTimeoutError::Timeout) => true,
                };
                if should_fetch {
                    if let Ok(fresh) = load_weather(
                        &worker_config,
                        &worker_cache,
                        LoadOptions {
                            force_refresh: true,
                            simulate_offline: false,
                        },
                    ) {
                        if weather_tx.send(fresh).is_ok() {
                            PostMessageW(hwnd_val as HWND, WM_APP_WEATHER_UPDATED, 0, 0);
                        }
                    }
                }
            });

            STATE.with(|cell| {
                *cell.borrow_mut() = Some(WidgetState {
                    hwnd,
                    config,
                    loaded: initial_loaded,
                    theme,
                    hovering: false,
                    menu_open: false,
                    taskbar_created_msg,
                    last_rect: zeroed(),
                    last_tooltip: initial_tooltip,
                    dpi_scale: 1.0,
                    worker_tx,
                    weather_rx,
                    update_rx,
                    available_update: None,
                });
            });

            update_position_and_paint(true);
            SetTimer(hwnd, TIMER_REPOSITION, REPOSITION_INTERVAL_MS, None);

            let mut msg: MSG = zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            popup::close();
            STATE.with(|cell| {
                if let Some(s) = cell.borrow().as_ref() {
                    let _ = s.worker_tx.send(WorkerCmd::Quit);
                }
            });
            drop(worker_handle);
        }

        STATE.with(|cell| {
            *cell.borrow_mut() = None;
        });

        if !mutex.is_null() {
            unsafe {
                CloseHandle(mutex);
            }
        }

        Ok(())
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let is_taskbar_created = STATE.with(|cell| {
            cell.borrow()
                .as_ref()
                .map(|s| s.taskbar_created_msg == msg && msg != 0)
                .unwrap_or(false)
        });
        if is_taskbar_created {
            update_position_and_paint(true);
            return 0;
        }

        match msg {
            WM_APP_CONFIG_UPDATED => {
                let maybe_cfg = Config::load_or_create(&default_config_path()).ok();
                if let Some(new_cfg) = maybe_cfg {
                    STATE.with(|cell| {
                        if let Some(s) = cell.borrow_mut().as_mut() {
                            s.theme = resolve_theme(new_cfg.theme);
                            s.config = new_cfg.clone();
                            let _ = s.worker_tx.send(WorkerCmd::Refresh(new_cfg));
                        }
                    });
                    update_position_and_paint(true);
                }
                0
            }
            WM_APP_UPDATE_READY => {
                STATE.with(|cell| {
                    if let Some(s) = cell.borrow_mut().as_mut() {
                        while let Ok(rel) = s.update_rx.try_recv() {
                            s.available_update = Some(rel);
                        }
                    }
                });
                0
            }
            WM_APP_WEATHER_UPDATED => {
                let mut updated = false;
                STATE.with(|cell| {
                    if let Some(s) = cell.borrow_mut().as_mut() {
                        while let Ok(fresh) = s.weather_rx.try_recv() {
                            s.last_tooltip = format_tooltip(
                                &fresh.location.display_name(),
                                &fresh.snapshot,
                                fresh.offline_fallback,
                            );
                            s.loaded = fresh;
                            updated = true;
                        }
                    }
                });
                if updated {
                    update_position_and_paint(true);
                }
                0
            }
            WM_TIMER => {
                if wparam == TIMER_REPOSITION {
                    update_position_and_paint(false);
                }
                0
            }
            WM_LBUTTONUP => {
                toggle_popup();
                0
            }
            WM_MOUSEMOVE => {
                let mut changed = false;
                STATE.with(|cell| {
                    if let Some(s) = cell.borrow_mut().as_mut() {
                        if !s.hovering {
                            s.hovering = true;
                            changed = true;
                        }
                    }
                });
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut tme);
                if changed {
                    update_position_and_paint(true);
                }
                0
            }
            WM_MOUSELEAVE => {
                let mut changed = false;
                STATE.with(|cell| {
                    if let Some(s) = cell.borrow_mut().as_mut() {
                        if s.hovering {
                            s.hovering = false;
                            changed = true;
                        }
                    }
                });
                if changed {
                    update_position_and_paint(true);
                }
                0
            }
            WM_RBUTTONUP => {
                show_context_menu(hwnd);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe fn toggle_popup() {
        if popup::is_open() {
            popup::close();
            return;
        }
        let maybe_data = STATE.with(|cell| {
            let b = cell.borrow();
            let s = b.as_ref()?;
            Some((s.loaded.clone(), s.theme, s.last_rect, s.dpi_scale))
        });
        let Some((loaded, theme, anchor, dpi_scale)) = maybe_data else {
            return;
        };
        let taskbar = FindWindowW(to_wide("Shell_TrayWnd").as_ptr(), null());
        let mut tb_rect: RECT = zeroed();
        let screen_right = if !taskbar.is_null() && GetWindowRect(taskbar, &mut tb_rect) != 0 {
            tb_rect.right
        } else {
            anchor.right
        };
        popup::show(&loaded, theme, anchor, dpi_scale, screen_right);
    }

    unsafe fn show_context_menu(hwnd: HWND) {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }

        let (status_text, tooltip_text, available_update) = STATE.with(|cell| {
            let b = cell.borrow();
            let Some(s) = b.as_ref() else {
                return (String::new(), String::new(), None);
            };
            let temp = s.loaded.snapshot.current.temperature_2m.round() as i32;
            let unit = s.loaded.snapshot.units.symbol();
            let offline = if s.loaded.offline_fallback {
                " (offline)"
            } else {
                ""
            };
            (
                format!("{}{offline} • {temp}{unit}", s.loaded.location.display_name()),
                s.last_tooltip.clone(),
                s.available_update.clone(),
            )
        });

        AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, to_wide(&status_text).as_ptr());
        if !tooltip_text.is_empty() {
            AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, to_wide(&tooltip_text).as_ptr());
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        if let Some(rel) = &available_update {
            AppendMenuW(
                menu,
                MF_STRING,
                ID_INSTALL_UPDATE,
                to_wide(&format!("★ Atualizar para v{} agora", rel.version)).as_ptr(),
            );
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
        }
        AppendMenuW(menu, MF_STRING, ID_OPEN_POPUP, to_wide("Abrir previsão").as_ptr());
        AppendMenuW(menu, MF_STRING, ID_REFRESH, to_wide("Atualizar agora").as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());

        let pos_menu = CreatePopupMenu();
        if !pos_menu.is_null() {
            AppendMenuW(
                pos_menu,
                MF_STRING,
                ID_SHIFT_LEFT,
                to_wide("Mover para esquerda (−40 px)").as_ptr(),
            );
            AppendMenuW(
                pos_menu,
                MF_STRING,
                ID_SHIFT_RIGHT,
                to_wide("Mover para direita (+40 px)").as_ptr(),
            );
            AppendMenuW(pos_menu, MF_SEPARATOR, 0, null());
            AppendMenuW(
                pos_menu,
                MF_STRING,
                ID_SHIFT_RESET,
                to_wide("Resetar posição (auto)").as_ptr(),
            );
            AppendMenuW(
                menu,
                MF_POPUP,
                pos_menu as usize,
                to_wide("Posição na barra").as_ptr(),
            );
        }

        AppendMenuW(
            menu,
            MF_STRING,
            ID_SETTINGS,
            to_wide("Configurações...").as_ptr(),
        );
        let auto_flag = if autostart::is_enabled() {
            MF_CHECKED
        } else {
            MF_UNCHECKED
        };
        AppendMenuW(
            menu,
            MF_STRING | auto_flag,
            ID_AUTOSTART,
            to_wide("Iniciar com o Windows").as_ptr(),
        );
        AppendMenuW(
            menu,
            MF_STRING,
            ID_CHECK_UPDATE,
            to_wide("Verificar atualizações...").as_ptr(),
        );
        AppendMenuW(
            menu,
            MF_STRING,
            ID_ABOUT,
            to_wide(&format!("Sobre (v{})...", env!("CARGO_PKG_VERSION"))).as_ptr(),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, ID_QUIT, to_wide("Sair").as_ptr());

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        STATE.with(|cell| {
            if let Some(s) = cell.borrow_mut().as_mut() {
                s.menu_open = true;
            }
        });
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_LEFTALIGN | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            null(),
        ) as usize;
        STATE.with(|cell| {
            if let Some(s) = cell.borrow_mut().as_mut() {
                s.menu_open = false;
            }
        });
        DestroyMenu(menu);

        match cmd {
            ID_OPEN_POPUP => {
                toggle_popup();
            }
            ID_REFRESH => {
                STATE.with(|cell| {
                    if let Some(s) = cell.borrow().as_ref() {
                        let _ = s.worker_tx.send(WorkerCmd::Refresh(s.config.clone()));
                    }
                });
            }
            ID_SHIFT_LEFT => {
                adjust_offset_x(OFFSET_STEP_PX);
            }
            ID_SHIFT_RIGHT => {
                adjust_offset_x(-OFFSET_STEP_PX);
            }
            ID_SHIFT_RESET => {
                set_offset_x(0);
            }
            ID_SETTINGS => {
                let maybe_data = STATE.with(|cell| {
                    let b = cell.borrow();
                    let s = b.as_ref()?;
                    Some((s.config.clone(), s.last_rect))
                });
                if let Some((cfg, anchor)) = maybe_data {
                    let taskbar = FindWindowW(to_wide("Shell_TrayWnd").as_ptr(), null());
                    let mut tb_rect: RECT = zeroed();
                    let screen_right = if !taskbar.is_null() && GetWindowRect(taskbar, &mut tb_rect) != 0 {
                        tb_rect.right
                    } else {
                        anchor.right
                    };
                    settings::open(hwnd, &cfg, WM_APP_CONFIG_UPDATED, anchor, screen_right);
                }
            }
            ID_AUTOSTART => {
                let _ = autostart::toggle();
            }
            ID_INSTALL_UPDATE => {
                if let Some(rel) = available_update {
                    let agent = build_http_agent();
                    match updater::download_and_launch_update(&agent, &rel) {
                        Ok(()) => PostQuitMessage(0),
                        Err(err) => {
                            MessageBoxW(
                                hwnd,
                                to_wide(&err).as_ptr(),
                                to_wide("Erro ao atualizar").as_ptr(),
                                MB_ICONINFORMATION,
                            );
                        }
                    }
                }
            }
            ID_CHECK_UPDATE => {
                let agent = build_http_agent();
                match updater::check_latest_release(&agent, env!("CARGO_PKG_VERSION")) {
                    Ok(Some(rel)) => {
                        let msg = format!(
                            "Nova versão disponível: v{} (atual: v{}).\n\nDeseja baixar e atualizar agora? O Clima Tray será reiniciado automaticamente.",
                            rel.version,
                            env!("CARGO_PKG_VERSION")
                        );
                        if MessageBoxW(
                            hwnd,
                            to_wide(&msg).as_ptr(),
                            to_wide("Atualização disponível").as_ptr(),
                            MB_YESNO | MB_ICONINFORMATION,
                        ) == IDYES
                        {
                            match updater::download_and_launch_update(&agent, &rel) {
                                Ok(()) => PostQuitMessage(0),
                                Err(err) => {
                                    MessageBoxW(
                                        hwnd,
                                        to_wide(&err).as_ptr(),
                                        to_wide("Erro ao atualizar").as_ptr(),
                                        MB_ICONINFORMATION,
                                    );
                                }
                            }
                        } else {
                            STATE.with(|cell| {
                                if let Some(s) = cell.borrow_mut().as_mut() {
                                    s.available_update = Some(rel);
                                }
                            });
                        }
                    }
                    Ok(None) => {
                        let msg = format!(
                            "Você já está na versão mais recente (v{}).",
                            env!("CARGO_PKG_VERSION")
                        );
                        MessageBoxW(
                            hwnd,
                            to_wide(&msg).as_ptr(),
                            to_wide("Clima Tray").as_ptr(),
                            MB_ICONINFORMATION,
                        );
                    }
                    Err(err) => {
                        MessageBoxW(
                            hwnd,
                            to_wide(&err).as_ptr(),
                            to_wide("Erro ao verificar atualizações").as_ptr(),
                            MB_ICONINFORMATION,
                        );
                    }
                }
            }
            ID_ABOUT => {
                show_about(hwnd);
            }
            ID_QUIT => {
                PostQuitMessage(0);
            }
            _ => {}
        }
    }

    unsafe fn show_about(hwnd: HWND) {
        let body = format!(
            "Clima Tray v{}\n\n\
             Widget minimalista de previsão do tempo para Windows 10/11.\n\n\
             Créditos:\n\
             • Dados: Open-Meteo (CC BY 4.0)\n\
             • Localização IP: ipwho.is\n\
             • Ícones: Microsoft Fluent UI Emoji (MIT)\n\
             • Fonte: Inter (SIL OFL)\n\n\
             Repositório: {REPO_URL}\n\n\
             Deseja abrir o repositório no GitHub?",
            env!("CARGO_PKG_VERSION")
        );
        let res = MessageBoxW(
            hwnd,
            to_wide(&body).as_ptr(),
            to_wide("Sobre — Clima Tray").as_ptr(),
            MB_YESNO | MB_ICONINFORMATION,
        );
        if res == IDYES {
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", REPO_URL])
                .spawn();
        }
    }

    unsafe fn is_fullscreen_active(taskbar: HWND) -> bool {
        let fg = GetForegroundWindow();
        if fg.is_null() || fg == taskbar || IsWindowVisible(fg) == 0 {
            return false;
        }
        // Ignora área de trabalho (`Progman`/`WorkerW`).
        let mut class_buf = [0u16; 64];
        let len = GetClassNameW(fg, class_buf.as_mut_ptr(), class_buf.len() as i32);
        if len > 0 {
            let cls = String::from_utf16_lossy(&class_buf[..len as usize]);
            if matches!(cls.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
                return false;
            }
        }
        let mut fg_rect: RECT = zeroed();
        if GetWindowRect(fg, &mut fg_rect) == 0 {
            return false;
        }
        let mon = MonitorFromWindow(taskbar, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..zeroed()
        };
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            return false;
        }
        fg_rect.left <= mi.rcMonitor.left
            && fg_rect.top <= mi.rcMonitor.top
            && fg_rect.right >= mi.rcMonitor.right
            && fg_rect.bottom >= mi.rcMonitor.bottom
    }

    unsafe fn is_window_above(self_hwnd: HWND, target: HWND) -> bool {
        let mut cur = GetWindow(self_hwnd, GW_HWNDPREV);
        while !cur.is_null() {
            if cur == target {
                return true;
            }
            cur = GetWindow(cur, GW_HWNDPREV);
        }
        false
    }

    unsafe fn adjust_offset_x(delta: i32) {
        let maybe_cfg = STATE.with(|cell| {
            let mut b = cell.borrow_mut();
            let s = b.as_mut()?;
            s.config.offset_x = (s.config.offset_x + delta).clamp(0, 1200);
            Some(s.config.clone())
        });
        if let Some(cfg) = maybe_cfg {
            let _ = cfg.save(&default_config_path());
            update_position_and_paint(true);
        }
    }

    unsafe fn set_offset_x(value: i32) {
        let maybe_cfg = STATE.with(|cell| {
            let mut b = cell.borrow_mut();
            let s = b.as_mut()?;
            s.config.offset_x = value.clamp(0, 1200);
            Some(s.config.clone())
        });
        if let Some(cfg) = maybe_cfg {
            let _ = cfg.save(&default_config_path());
            update_position_and_paint(true);
        }
    }

    struct OverlapSearch {
        self_hwnd: HWND,
        tb_rect: RECT,
        notify_left: i32,
        gap: i32,
        width: i32,
        candidate_x: i32,
    }

    /// Evita ficar em cima de outros widgets de terceiros (ex.: monitores de bateria/rede)
    /// ancorados na mesma faixa vertical à esquerda da bandeja no Windows 10/11.
    unsafe extern "system" fn enum_overlap_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam as *mut OverlapSearch);
        if hwnd == ctx.self_hwnd || IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        let mut r: RECT = zeroed();
        if GetWindowRect(hwnd, &mut r) == 0 {
            return 1;
        }
        let win_w = r.right - r.left;
        let win_h = r.bottom - r.top;
        let tb_h = ctx.tb_rect.bottom - ctx.tb_rect.top;
        let tb_w = ctx.tb_rect.right - ctx.tb_rect.left;

        // Ignora a própria barra de tarefas, contêineres padrão do Windows, bridges XAML e janelas normais.
        if win_w <= 0 || win_h <= 0 || win_w > tb_w / 2 || win_h > tb_h + 12 {
            return 1;
        }
        let mut class_buf = [0u16; 64];
        let class_len = GetClassNameW(hwnd, class_buf.as_mut_ptr(), class_buf.len() as i32);
        if class_len > 0 {
            let cls = String::from_utf16_lossy(&class_buf[..class_len as usize]);
            if matches!(
                cls.as_str(),
                "Shell_TrayWnd"
                    | "TrayNotifyWnd"
                    | "ReBarWindow32"
                    | "MSTaskSwWClass"
                    | "MSTaskListWClass"
                    | "TrayShowDesktopButtonWClass"
                    | "TrayClockWClass"
                    | "TrayInputIndicatorWClass"
                    | "SysPager"
                    | "ToolbarWindow32"
                    | "Windows.UI.Composition.DesktopWindowContentBridge"
                    | "Windows.UI.Input.InputSite.WindowClass"
            ) {
                return 1;
            }
        }
        let overlaps_y = r.top < ctx.tb_rect.bottom && r.bottom > ctx.tb_rect.top;
        if !overlaps_y || r.left >= ctx.notify_left {
            return 1;
        }

        let cand_right = ctx.candidate_x + ctx.width;
        let overlaps_x = r.left < cand_right && r.right > ctx.candidate_x;
        if overlaps_x {
            ctx.candidate_x = (r.left - ctx.width - ctx.gap).max(ctx.tb_rect.left + 8);
        }
        1
    }

    unsafe fn update_position_and_paint(force_paint: bool) {
        let taskbar = FindWindowW(to_wide("Shell_TrayWnd").as_ptr(), null());
        if taskbar.is_null() || IsWindow(taskbar) == 0 {
            return;
        }
        let tray_notify = FindWindowExW(taskbar, null_mut(), to_wide("TrayNotifyWnd").as_ptr(), null());
        if tray_notify.is_null() {
            return;
        }

        let hwnd = STATE.with(|cell| cell.borrow().as_ref().map(|s| s.hwnd).unwrap_or(null_mut()));
        if hwnd.is_null() {
            return;
        }

        let menu_open = STATE.with(|cell| {
            cell.borrow().as_ref().map(|s| s.menu_open).unwrap_or(false)
        });
        if menu_open {
            return;
        }

        // Oculta automaticamente quando há vídeo/jogo em tela cheia no monitor da barra.
        if IsWindowVisible(taskbar) == 0 || is_fullscreen_active(taskbar) {
            ShowWindow(hwnd, SW_HIDE);
            return;
        }

        let mut tb_rect: RECT = zeroed();
        let mut notify_rect: RECT = zeroed();
        if GetWindowRect(taskbar, &mut tb_rect) == 0 || GetWindowRect(tray_notify, &mut notify_rect) == 0 {
            return;
        }

        let dpi = GetDpiForWindow(taskbar).max(96) as f32;
        let dpi_scale = dpi / 96.0;
        let height = (tb_rect.bottom - tb_rect.top).max(28);
        STATE.with(|cell| {
            if let Some(s) = cell.borrow_mut().as_mut() {
                s.dpi_scale = dpi_scale;
            }
        });

        let (temp, wmo, is_day, unit_sym, theme, hovering, new_theme) = STATE.with(|cell| {
            let b = cell.borrow();
            let s = b.as_ref().expect("state ativo");
            let detected = resolve_theme(s.config.theme);
            (
                s.loaded.snapshot.current.temperature_2m,
                s.loaded.snapshot.current.weather_code,
                s.loaded.snapshot.current.is_day == 1,
                s.loaded.snapshot.units.symbol(),
                s.theme,
                s.hovering,
                detected,
            )
        });

        let theme_changed = new_theme != theme;
        if theme_changed {
            STATE.with(|cell| {
                if let Some(s) = cell.borrow_mut().as_mut() {
                    s.theme = new_theme;
                }
            });
        }
        let active_theme = new_theme;
        let label = format!("{}°{}", temp.round() as i32, unit_sym.trim_start_matches('°'));

        let font_px = 18.0 * dpi_scale;
        let pad_x = (10.0 * dpi_scale).round() as i32;
        let icon_size = (22.0 * dpi_scale).round() as i32;
        let gap = (7.0 * dpi_scale).round() as i32;

        let text_w = RgbaImage::measure_text_px(&label, font_px).ceil() as i32;
        let width = pad_x + icon_size + gap + text_w + pad_x;
        let widget_gap = (2.0 * dpi_scale).round() as i32;
        let user_offset = STATE.with(|cell| {
            cell.borrow()
                .as_ref()
                .map(|s| (s.config.offset_x as f32 * dpi_scale).round() as i32)
                .unwrap_or(0)
        });

        // Encosta à esquerda da área de notificação (seta `^`), aplica offset_x configurado
        // e desvia automaticamente de outros pequenos widgets sobrepostos (Windows 10/11).
        let base_x = notify_rect.left - width - widget_gap - user_offset;
        let mut search = OverlapSearch {
            self_hwnd: hwnd,
            tb_rect,
            notify_left: notify_rect.left,
            gap: widget_gap,
            width,
            candidate_x: base_x.max(tb_rect.left + 8),
        };
        EnumWindows(Some(enum_overlap_proc), &mut search as *mut OverlapSearch as LPARAM);
        EnumChildWindows(taskbar, Some(enum_overlap_proc), &mut search as *mut OverlapSearch as LPARAM);
        let x = search.candidate_x;
        let y = tb_rect.top;

        let rect_changed = STATE.with(|cell| {
            let b = cell.borrow();
            let prev = b.as_ref().map(|s| s.last_rect).unwrap_or(zeroed());
            prev.left != x || prev.top != y || prev.right != x + width || prev.bottom != y + height
        });

        let is_vis = IsWindowVisible(hwnd) != 0;
        if !force_paint && !rect_changed && !theme_changed && is_vis {
            // Reafirma TOPMOST apenas se `Shell_TrayWnd` tiver subido acima do widget
            // e o menu/popup não estiverem abertos.
            if !popup::is_open() && is_window_above(hwnd, taskbar) {
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
                );
            }
            return;
        }

        paint_layered(
            hwnd,
            x,
            y,
            width,
            height,
            &label,
            font_px,
            pad_x,
            icon_size,
            gap,
            wmo,
            is_day,
            active_theme,
            hovering,
        );

        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);

        STATE.with(|cell| {
            if let Some(s) = cell.borrow_mut().as_mut() {
                s.last_rect = RECT {
                    left: x,
                    top: y,
                    right: x + width,
                    bottom: y + height,
                };
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn paint_layered(
        hwnd: HWND,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        label: &str,
        font_px: f32,
        pad_x: i32,
        icon_size: i32,
        gap: i32,
        wmo: u8,
        is_day: bool,
        theme: ResolvedTheme,
        hovering: bool,
    ) {
        let screen_dc = CreateCompatibleDC(null_mut());
        let (dib, bits) = create_dib(screen_dc, width, height);
        if dib.is_null() || bits.is_null() {
            DeleteDC(screen_dc);
            return;
        }
        let old_bmp = SelectObject(screen_dc, dib);

        let mut img = RgbaImage::new(width as u32, height as u32);

        // Fundo sutil (alpha = 1 em idle para receber cliques; realce suave no hover).
        let bg_color = match (theme, hovering) {
            (ResolvedTheme::Dark, true) => Color::rgba(255, 255, 255, 28),
            (ResolvedTheme::Light, true) => Color::rgba(0, 0, 0, 20),
            (_, false) => Color::rgba(0, 0, 0, 1),
        };
        img.fill_rect(0, 0, width, height, bg_color);

        // 1. Ícone oficial Microsoft Fluent UI Emoji 3D.
        let icon_cx = (pad_x as f32) + (icon_size as f32) * 0.5;
        let icon_cy = (height as f32) * 0.5;
        img.draw_weather_icon(wmo, is_day, icon_cx, icon_cy, (icon_size as f32) * 0.48, theme);

        // 2. Temperatura em fonte Inter Medium (`ab_glyph`, sem franja RGB).
        let fg = match theme {
            ResolvedTheme::Dark => Color::rgba(255, 255, 255, 255),
            ResolvedTheme::Light => Color::rgba(24, 24, 28, 255),
        };
        let text_x = (pad_x + icon_size + gap) as f32;
        img.draw_text_px(label, text_x, (height as f32) * 0.5, font_px, fg);

        // Converte RGBA -> BGRA pré-multiplicado exigido por UpdateLayeredWindow.
        let out_slice = std::slice::from_raw_parts_mut(bits, (width * height * 4) as usize);
        for (dst, src) in out_slice.chunks_exact_mut(4).zip(img.pixels.chunks_exact(4)) {
            let a = f32::from(src[3]) / 255.0;
            dst[0] = (f32::from(src[2]) * a).round() as u8;
            dst[1] = (f32::from(src[1]) * a).round() as u8;
            dst[2] = (f32::from(src[0]) * a).round() as u8;
            dst[3] = src[3];
        }

        let pt_dst = POINT { x, y };
        let size = SIZE { cx: width, cy: height };
        let pt_src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };

        UpdateLayeredWindow(
            hwnd,
            null_mut(),
            &pt_dst,
            &size,
            screen_dc,
            &pt_src,
            0,
            &blend,
            ULW_ALPHA,
        );

        SelectObject(screen_dc, old_bmp);
        DeleteObject(dib);
        DeleteDC(screen_dc);
    }

    unsafe fn create_dib(hdc: HDC, width: i32, height: i32) -> (HBITMAP, *mut u8) {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [zeroed()],
        };
        let mut bits: *mut std::ffi::c_void = null_mut();
        let hbm = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        (hbm, bits.cast::<u8>())
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
}

#[cfg(windows)]
pub use win::run_widget;

#[cfg(not(windows))]
pub fn run_widget(
    _config: crate::core::config::Config,
    _cache_path: std::path::PathBuf,
) -> Result<(), String> {
    Err("Widget de barra de tarefas Win32 disponível apenas no Windows.".to_string())
}
