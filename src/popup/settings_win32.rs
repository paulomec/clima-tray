//! Janela nativa de Configurações (Win32) criada sob demanda e destruída ao fechar.
//! Mantém ~0 MB extras de RAM em idle e elimina a necessidade de editar `config.toml`.

#[cfg(windows)]
mod inner {
    use std::cell::RefCell;
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateFontW, DeleteObject, GetStockObject, DEFAULT_CHARSET, DEFAULT_QUALITY, FF_SWISS,
        FW_NORMAL, OUT_TT_PRECIS, WHITE_BRUSH,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateIconFromResourceEx, CreateWindowExW, DefWindowProcW, DestroyWindow,
        GetWindowTextLengthW, GetWindowTextW, LoadCursorW, MessageBoxW, PostMessageW,
        RegisterClassW, SendMessageW, SetForegroundWindow, SetWindowTextW, ShowWindow, BM_GETCHECK,
        BM_SETCHECK, BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON, BS_DEFPUSHBUTTON, BS_GROUPBOX,
        BS_PUSHBUTTON, CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CBS_DROPDOWNLIST, ES_AUTOHSCROLL,
        ICON_BIG, ICON_SMALL, IDC_ARROW, LR_DEFAULTCOLOR, MB_ICONWARNING, MB_OK, SW_SHOW, WM_CLOSE,
        WM_COMMAND, WM_DESTROY, WM_SETFONT, WM_SETICON, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD,
        WS_GROUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
    };

    const APP_ICON_PNG: &[u8] = include_bytes!("../../assets/icons/partly_cloudy_day.png");

    use crate::core::config::{default_config_path, Config, LocationMode, ThemeMode, Units};
    use crate::platform::autostart;

    const SETTINGS_CLASS: &str = "ClimaTraySettingsWindow";
    const BN_CLICKED: usize = 0;

    const ID_MODE_AUTO: usize = 201;
    const ID_MODE_MANUAL: usize = 202;
    const ID_EDIT_CITY: usize = 203;
    const ID_EDIT_LAT: usize = 204;
    const ID_EDIT_LON: usize = 205;
    const ID_COMBO_INTERVAL: usize = 206;
    const ID_COMBO_UNITS: usize = 207;
    const ID_COMBO_THEME: usize = 208;
    const ID_EDIT_OFFSET: usize = 209;
    const ID_CHECK_AUTOSTART: usize = 210;
    const ID_CHECK_AUTOUPDATE: usize = 213;
    const ID_BTN_SAVE: usize = 211;
    const ID_BTN_CANCEL: usize = 212;

    const INTERVAL_OPTIONS: [u32; 4] = [15, 20, 25, 30];

    struct SettingsControls {
        hwnd: HWND,
        parent_hwnd: HWND,
        notify_msg: u32,
        font: *mut std::ffi::c_void,
        radio_manual: HWND,
        edit_city: HWND,
        edit_lat: HWND,
        edit_lon: HWND,
        combo_interval: HWND,
        combo_units: HWND,
        combo_theme: HWND,
        edit_offset: HWND,
        check_autostart: HWND,
        check_autoupdate: HWND,
        base_config: Config,
    }

    thread_local! {
        static CLASS_REGISTERED: RefCell<bool> = const { RefCell::new(false) };
        static ACTIVE: RefCell<Option<SettingsControls>> = const { RefCell::new(None) };
    }

    /// Abre (ou traz para frente) a janela de Configurações ancorada acima de `anchor_rect`.
    pub fn open(parent_hwnd: HWND, config: &Config, notify_msg: u32, anchor_rect: RECT, screen_right: i32) {
        let existing = ACTIVE.with(|c| c.borrow().as_ref().map(|s| s.hwnd));
        if let Some(h) = existing {
            unsafe {
                ShowWindow(h, SW_SHOW);
                SetForegroundWindow(h);
            }
            return;
        }

        unsafe {
            let hinstance = GetModuleHandleW(null());
            let class_name = to_wide(SETTINGS_CLASS);
            let app_icon = create_embedded_icon(32);
            let app_icon_small = create_embedded_icon(16);

            CLASS_REGISTERED.with(|reg| {
                if !*reg.borrow() {
                    let wc = WNDCLASSW {
                        style: 0,
                        lpfnWndProc: Some(wnd_proc),
                        cbClsExtra: 0,
                        cbWndExtra: 0,
                        hInstance: hinstance,
                        hIcon: app_icon,
                        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                        hbrBackground: GetStockObject(WHITE_BRUSH as i32),
                        lpszMenuName: null(),
                        lpszClassName: class_name.as_ptr(),
                    };
                    RegisterClassW(&wc);
                    *reg.borrow_mut() = true;
                }
            });

            let win_w = 400;
            let win_h = 482;
            let margin = 8;
            let mut x = anchor_rect.right - win_w;
            if x + win_w + margin > screen_right {
                x = screen_right - win_w - margin;
            }
            if x < margin {
                x = margin;
            }
            let y = (anchor_rect.top - win_h - margin).max(margin);

            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                to_wide("Configurações — Clima Tray").as_ptr(),
                WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
                x,
                y,
                win_w,
                win_h,
                null_mut(),
                null_mut(),
                hinstance,
                null(),
            );
            if hwnd.is_null() {
                return;
            }

            if !app_icon.is_null() {
                SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, app_icon as LPARAM);
            }
            if !app_icon_small.is_null() {
                SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, app_icon_small as LPARAM);
            }

            let font = create_ui_font();

            // Grupo: Localização
            let _ = ctrl(hinstance, hwnd, font, "BUTTON", "Localização", WS_CHILD | WS_VISIBLE | BS_GROUPBOX as u32, 16, 12, 352, 152, 0);
            let radio_auto = ctrl(
                hinstance,
                hwnd,
                font,
                "BUTTON",
                "Automática (IP via ipwho.is)",
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_GROUP | BS_AUTORADIOBUTTON as u32,
                30,
                34,
                250,
                22,
                ID_MODE_AUTO,
            );
            let radio_manual = ctrl(
                hinstance,
                hwnd,
                font,
                "BUTTON",
                "Manual (cidade e coordenadas)",
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTORADIOBUTTON as u32,
                30,
                58,
                250,
                22,
                ID_MODE_MANUAL,
            );

            let _ = ctrl(hinstance, hwnd, font, "STATIC", "Cidade:", WS_CHILD | WS_VISIBLE, 30, 88, 70, 20, 0);
            let edit_city = ctrl(hinstance, hwnd, font, "EDIT", "", WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32, 108, 85, 242, 23, ID_EDIT_CITY);

            let _ = ctrl(hinstance, hwnd, font, "STATIC", "Latitude:", WS_CHILD | WS_VISIBLE, 30, 120, 70, 20, 0);
            let edit_lat = ctrl(hinstance, hwnd, font, "EDIT", "", WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32, 108, 117, 84, 23, ID_EDIT_LAT);

            let _ = ctrl(hinstance, hwnd, font, "STATIC", "Longitude:", WS_CHILD | WS_VISIBLE, 202, 120, 64, 20, 0);
            let edit_lon = ctrl(hinstance, hwnd, font, "EDIT", "", WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32, 266, 117, 84, 23, ID_EDIT_LON);

            // Grupo: Aparência e Atualização
            let _ = ctrl(hinstance, hwnd, font, "BUTTON", "Aparência e Atualização", WS_CHILD | WS_VISIBLE | BS_GROUPBOX as u32, 16, 174, 352, 146, 0);

            let _ = ctrl(hinstance, hwnd, font, "STATIC", "Intervalo de atualização:", WS_CHILD | WS_VISIBLE, 30, 200, 155, 20, 0);
            let combo_interval = ctrl(hinstance, hwnd, font, "COMBOBOX", "", WS_CHILD | WS_VISIBLE | WS_TABSTOP | CBS_DROPDOWNLIST as u32, 198, 196, 152, 120, ID_COMBO_INTERVAL);
            for label in ["15 minutos", "20 minutos", "25 minutos", "30 minutos"] {
                add_combo_item(combo_interval, label);
            }

            let _ = ctrl(hinstance, hwnd, font, "STATIC", "Unidades:", WS_CHILD | WS_VISIBLE, 30, 230, 155, 20, 0);
            let combo_units = ctrl(hinstance, hwnd, font, "COMBOBOX", "", WS_CHILD | WS_VISIBLE | WS_TABSTOP | CBS_DROPDOWNLIST as u32, 198, 226, 152, 90, ID_COMBO_UNITS);
            for label in ["Celsius (°C)", "Fahrenheit (°F)"] {
                add_combo_item(combo_units, label);
            }

            let _ = ctrl(hinstance, hwnd, font, "STATIC", "Tema:", WS_CHILD | WS_VISIBLE, 30, 260, 155, 20, 0);
            let combo_theme = ctrl(hinstance, hwnd, font, "COMBOBOX", "", WS_CHILD | WS_VISIBLE | WS_TABSTOP | CBS_DROPDOWNLIST as u32, 198, 256, 152, 100, ID_COMBO_THEME);
            for label in ["Automático (Sistema)", "Escuro", "Claro"] {
                add_combo_item(combo_theme, label);
            }

            let _ = ctrl(hinstance, hwnd, font, "STATIC", "Ajuste horizontal (px):", WS_CHILD | WS_VISIBLE, 30, 290, 155, 20, 0);
            let edit_offset = ctrl(hinstance, hwnd, font, "EDIT", "", WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32, 198, 287, 152, 23, ID_EDIT_OFFSET);

            // Autostart e atualização automática
            let check_autostart = ctrl(
                hinstance,
                hwnd,
                font,
                "BUTTON",
                "Iniciar com o Windows automaticamente",
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
                24,
                329,
                320,
                22,
                ID_CHECK_AUTOSTART,
            );
            let check_autoupdate = ctrl(
                hinstance,
                hwnd,
                font,
                "BUTTON",
                "Verificar atualizações automaticamente",
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX as u32,
                24,
                353,
                320,
                22,
                ID_CHECK_AUTOUPDATE,
            );

            // Botões Salvar / Cancelar
            let _ = ctrl(hinstance, hwnd, font, "BUTTON", "Salvar", WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_DEFPUSHBUTTON as u32, 190, 386, 84, 28, ID_BTN_SAVE);
            let _ = ctrl(hinstance, hwnd, font, "BUTTON", "Cancelar", WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32, 284, 386, 84, 28, ID_BTN_CANCEL);

            // Rodapé discreto com versão e link do repositório
            let version_label = format!("v{} • github.com/paulomec/clima-tray", env!("CARGO_PKG_VERSION"));
            let _ = ctrl(hinstance, hwnd, font, "STATIC", &version_label, WS_CHILD | WS_VISIBLE, 24, 422, 340, 18, 0);

            // Preenche valores atuais
            let is_manual = config.mode == LocationMode::Manual;
            SendMessageW(if is_manual { radio_manual } else { radio_auto }, BM_SETCHECK, 1, 0);
            if let Some(city) = &config.city {
                SetWindowTextW(edit_city, to_wide(city).as_ptr());
            }
            if let Some(lat) = config.latitude {
                SetWindowTextW(edit_lat, to_wide(&format!("{lat}")).as_ptr());
            }
            if let Some(lon) = config.longitude {
                SetWindowTextW(edit_lon, to_wide(&format!("{lon}")).as_ptr());
            }
            EnableWindow(edit_city, if is_manual { 1 } else { 0 });
            EnableWindow(edit_lat, if is_manual { 1 } else { 0 });
            EnableWindow(edit_lon, if is_manual { 1 } else { 0 });

            let eff_interval = config.effective_interval_minutes();
            let interval_idx = INTERVAL_OPTIONS
                .iter()
                .position(|&v| v >= eff_interval)
                .unwrap_or(1);
            SendMessageW(combo_interval, CB_SETCURSEL, interval_idx, 0);

            let units_idx = match config.units {
                Units::Celsius => 0,
                Units::Fahrenheit => 1,
            };
            SendMessageW(combo_units, CB_SETCURSEL, units_idx, 0);

            let theme_idx = match config.theme {
                ThemeMode::Auto => 0,
                ThemeMode::Dark => 1,
                ThemeMode::Light => 2,
            };
            SendMessageW(combo_theme, CB_SETCURSEL, theme_idx, 0);

            SetWindowTextW(edit_offset, to_wide(&config.offset_x.to_string()).as_ptr());
            SendMessageW(check_autostart, BM_SETCHECK, if autostart::is_enabled() { 1 } else { 0 }, 0);
            SendMessageW(check_autoupdate, BM_SETCHECK, if config.auto_update { 1 } else { 0 }, 0);

            ACTIVE.with(|c| {
                *c.borrow_mut() = Some(SettingsControls {
                    hwnd,
                    parent_hwnd,
                    notify_msg,
                    font,
                    radio_manual,
                    edit_city,
                    edit_lat,
                    edit_lon,
                    combo_interval,
                    combo_units,
                    combo_theme,
                    edit_offset,
                    check_autostart,
                    check_autoupdate,
                    base_config: config.clone(),
                });
            });

            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_COMMAND => {
                let id = wparam & 0xFFFF;
                let code = (wparam >> 16) & 0xFFFF;
                if code == BN_CLICKED {
                    match id {
                        ID_MODE_AUTO | ID_MODE_MANUAL => {
                            let is_manual = id == ID_MODE_MANUAL;
                            ACTIVE.with(|c| {
                                if let Some(s) = c.borrow().as_ref() {
                                    let flag = if is_manual { 1 } else { 0 };
                                    EnableWindow(s.edit_city, flag);
                                    EnableWindow(s.edit_lat, flag);
                                    EnableWindow(s.edit_lon, flag);
                                }
                            });
                        }
                        ID_BTN_SAVE => {
                            if save_settings(hwnd) {
                                DestroyWindow(hwnd);
                            }
                        }
                        ID_BTN_CANCEL => {
                            DestroyWindow(hwnd);
                        }
                        _ => {}
                    }
                }
                0
            }
            WM_CLOSE => {
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                ACTIVE.with(|c| {
                    if let Some(s) = c.borrow_mut().take() {
                        if !s.font.is_null() {
                            DeleteObject(s.font);
                        }
                    }
                });
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe fn save_settings(hwnd: HWND) -> bool {
        let maybe_res = ACTIVE.with(|c| {
            let b = c.borrow();
            let s = b.as_ref()?;
            let mut cfg = s.base_config.clone();

            let is_manual = SendMessageW(s.radio_manual, BM_GETCHECK, 0, 0) == 1;
            if is_manual {
                cfg.mode = LocationMode::Manual;
                let city = get_window_text(s.edit_city);
                let lat_str = get_window_text(s.edit_lat).replace(',', ".");
                let lon_str = get_window_text(s.edit_lon).replace(',', ".");

                let lat: f64 = match lat_str.trim().parse() {
                    Ok(v) if (-90.0..=90.0).contains(&v) => v,
                    _ => return Some(Err("Informe uma latitude válida entre -90 e 90.".to_string())),
                };
                let lon: f64 = match lon_str.trim().parse() {
                    Ok(v) if (-180.0..=180.0).contains(&v) => v,
                    _ => return Some(Err("Informe uma longitude válida entre -180 e 180.".to_string())),
                };
                cfg.city = if city.trim().is_empty() { None } else { Some(city.trim().to_string()) };
                cfg.latitude = Some(lat);
                cfg.longitude = Some(lon);
            } else {
                cfg.mode = LocationMode::AutoIp;
            }

            let int_idx = SendMessageW(s.combo_interval, CB_GETCURSEL, 0, 0) as usize;
            cfg.interval_minutes = INTERVAL_OPTIONS.get(int_idx).copied().unwrap_or(20);

            cfg.units = match SendMessageW(s.combo_units, CB_GETCURSEL, 0, 0) {
                1 => Units::Fahrenheit,
                _ => Units::Celsius,
            };

            cfg.theme = match SendMessageW(s.combo_theme, CB_GETCURSEL, 0, 0) {
                1 => ThemeMode::Dark,
                2 => ThemeMode::Light,
                _ => ThemeMode::Auto,
            };

            let offset_str = get_window_text(s.edit_offset);
            cfg.offset_x = offset_str.trim().parse::<i32>().unwrap_or(0).clamp(0, 1200);
            cfg.auto_update = SendMessageW(s.check_autoupdate, BM_GETCHECK, 0, 0) == 1;

            let want_autostart = SendMessageW(s.check_autostart, BM_GETCHECK, 0, 0) == 1;
            Some(Ok((cfg, want_autostart, s.parent_hwnd, s.notify_msg)))
        });

        let Some(res) = maybe_res else {
            return false;
        };

        let (cfg, want_autostart, parent_hwnd, notify_msg) = match res {
            Ok(data) => data,
            Err(msg) => {
                MessageBoxW(
                    hwnd,
                    to_wide(&msg).as_ptr(),
                    to_wide("Clima Tray").as_ptr(),
                    MB_OK | MB_ICONWARNING,
                );
                return false;
            }
        };

        if let Err(err) = cfg.save(&default_config_path()) {
            MessageBoxW(
                hwnd,
                to_wide(&err).as_ptr(),
                to_wide("Erro ao salvar").as_ptr(),
                MB_OK | MB_ICONWARNING,
            );
            return false;
        }

        if want_autostart != autostart::is_enabled() {
            let _ = autostart::toggle();
        }

        if !parent_hwnd.is_null() {
            PostMessageW(parent_hwnd, notify_msg, 0, 0);
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn ctrl(
        hinstance: HINSTANCE,
        parent: HWND,
        font: *mut std::ffi::c_void,
        class: &str,
        text: &str,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        id: usize,
    ) -> HWND {
        let hwnd = CreateWindowExW(
            0,
            to_wide(class).as_ptr(),
            to_wide(text).as_ptr(),
            style,
            x,
            y,
            w,
            h,
            parent,
            id as HWND,
            hinstance,
            null(),
        );
        if !hwnd.is_null() && !font.is_null() {
            SendMessageW(hwnd, WM_SETFONT, font as WPARAM, 1);
        }
        hwnd
    }

    unsafe fn add_combo_item(combo: HWND, text: &str) {
        SendMessageW(combo, CB_ADDSTRING, 0, to_wide(text).as_ptr() as LPARAM);
    }

    unsafe fn get_window_text(hwnd: HWND) -> String {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), len + 1);
        String::from_utf16_lossy(&buf[..copied.max(0) as usize])
    }

    unsafe fn create_ui_font() -> *mut std::ffi::c_void {
        let mut face = [0u16; 32];
        for (i, ch) in "Segoe UI".encode_utf16().enumerate().take(31) {
            face[i] = ch;
        }
        CreateFontW(
            -13,
            0,
            0,
            0,
            FW_NORMAL as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_TT_PRECIS as u32,
            0,
            DEFAULT_QUALITY as u32,
            FF_SWISS as u32,
            face.as_ptr(),
        )
    }

    unsafe fn create_embedded_icon(size: i32) -> *mut std::ffi::c_void {
        CreateIconFromResourceEx(
            APP_ICON_PNG.as_ptr(),
            APP_ICON_PNG.len() as u32,
            1,
            0x0003_0000,
            size,
            size,
            LR_DEFAULTCOLOR,
        )
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
}

#[cfg(windows)]
pub use inner::open;
