#[cfg(windows)]
mod inner {
    use std::cell::RefCell;
    use std::mem::{size_of, zeroed};
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA,
        AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP,
        HDC,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, LoadCursorW, RegisterClassW,
        SetForegroundWindow, SetWindowPos, ShowWindow, UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW,
        HWND_TOPMOST, IDC_ARROW, SWP_SHOWWINDOW, SW_SHOW, ULW_ALPHA, WA_INACTIVE, WM_ACTIVATE,
        WM_DESTROY, WM_KEYDOWN, WNDCLASSW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        WS_POPUP,
    };

    use crate::core::renderer::{Color, ResolvedTheme, RgbaImage};
    use crate::core::weather::wmo_description;
    use crate::core::LoadedWeather;

    const POPUP_CLASS: &str = "ClimaTrayPopupWindow";

    thread_local! {
        static CLASS_REGISTERED: RefCell<bool> = const { RefCell::new(false) };
        static POPUP_HWND: RefCell<HWND> = const { RefCell::new(null_mut()) };
    }

    pub fn is_open() -> bool {
        POPUP_HWND.with(|c| !c.borrow().is_null())
    }

    pub fn close() {
        let hwnd = POPUP_HWND.with(|c| {
            let h = *c.borrow();
            *c.borrow_mut() = null_mut();
            h
        });
        if !hwnd.is_null() {
            unsafe {
                DestroyWindow(hwnd);
            }
        }
    }

    /// Cria e exibe o popup compacto on-demand ancorado acima de `anchor_rect`.
    pub fn show(
        loaded: &LoadedWeather,
        theme: ResolvedTheme,
        anchor_rect: RECT,
        dpi_scale: f32,
        screen_right: i32,
    ) {
        // Fecha instância anterior, se existir, garantindo janela única.
        close();

        let img = render_popup(loaded, theme, dpi_scale);
        let width = img.width as i32;
        let height = img.height as i32;
        let margin = (8.0 * dpi_scale).round() as i32;

        // Alinha a borda direita do popup com a direita do widget, sem sair da tela.
        let mut x = anchor_rect.right - width;
        if x + width + margin > screen_right {
            x = screen_right - width - margin;
        }
        if x < margin {
            x = margin;
        }
        let y = (anchor_rect.top - height - margin).max(margin);

        unsafe {
            let hinstance = GetModuleHandleW(null());
            let class_name = to_wide(POPUP_CLASS);

            CLASS_REGISTERED.with(|reg| {
                if !*reg.borrow() {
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
                    *reg.borrow_mut() = true;
                }
            });

            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                class_name.as_ptr(),
                to_wide("Clima Tray").as_ptr(),
                WS_POPUP,
                x,
                y,
                width,
                height,
                null_mut(),
                null_mut(),
                hinstance,
                null(),
            );
            if hwnd.is_null() {
                return;
            }

            POPUP_HWND.with(|c| {
                *c.borrow_mut() = hwnd;
            });

            paint_layered(hwnd, x, y, &img);
            SetWindowPos(hwnd, HWND_TOPMOST, x, y, width, height, SWP_SHOWWINDOW);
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
            WM_ACTIVATE => {
                if (wparam & 0xFFFF) == WA_INACTIVE as usize {
                    close();
                    return 0;
                }
                0
            }
            WM_KEYDOWN => {
                if wparam == VK_ESCAPE as usize {
                    close();
                    return 0;
                }
                0
            }
            WM_DESTROY => {
                POPUP_HWND.with(|c| {
                    if *c.borrow() == hwnd {
                        *c.borrow_mut() = null_mut();
                    }
                });
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    /// Renderiza o card moderno do popup (Inter Medium + ícones Fluent 3D).
    fn render_popup(loaded: &LoadedWeather, theme: ResolvedTheme, dpi_scale: f32) -> RgbaImage {
        let s = |v: f32| v * dpi_scale;
        let w = s(340.0).round() as u32;
        let h = s(432.0).round() as u32;
        let mut img = RgbaImage::new(w, h);

        let (bg, border, text_primary, text_muted, divider, pill_bg, accent) = match theme {
            ResolvedTheme::Dark => (
                Color::rgba(24, 27, 34, 246),
                Color::rgba(255, 255, 255, 34),
                Color::rgba(246, 248, 252, 255),
                Color::rgba(156, 166, 184, 255),
                Color::rgba(255, 255, 255, 24),
                Color::rgba(255, 255, 255, 16),
                Color::rgba(96, 180, 255, 255),
            ),
            ResolvedTheme::Light => (
                Color::rgba(248, 249, 252, 248),
                Color::rgba(0, 0, 0, 30),
                Color::rgba(24, 26, 32, 255),
                Color::rgba(98, 106, 122, 255),
                Color::rgba(0, 0, 0, 22),
                Color::rgba(0, 0, 0, 12),
                Color::rgba(24, 118, 210, 255),
            ),
        };

        // Card principal com cantos arredondados e borda sutil.
        img.fill_rounded_rect(s(1.0), s(1.0), w as f32 - s(2.0), h as f32 - s(2.0), s(14.0), bg);
        img.stroke_rounded_rect(s(1.0), s(1.0), w as f32 - s(2.0), h as f32 - s(2.0), s(14.0), border);

        let pad = s(18.0);
        let content_w = w as f32 - pad * 2.0;
        let snap = &loaded.snapshot;
        let unit = snap.units.symbol();

        // --- Cabeçalho: Cidade + status/idade ---
        let city = loaded.location.display_name();
        img.draw_text_px(&city, pad, s(26.0), s(15.5), text_primary);

        let age_label = if loaded.offline_fallback {
            format!("offline ({})", format_age_short(loaded.weather_age_secs))
        } else if loaded.weather_age_secs < 60 {
            "agora".to_string()
        } else {
            format_age_short(loaded.weather_age_secs)
        };
        let age_w = RgbaImage::measure_text_px(&age_label, s(11.5));
        img.draw_text_px(&age_label, w as f32 - pad - age_w, s(26.0), s(11.5), text_muted);

        // --- Hero: ícone grande + temperatura + resumo ---
        img.draw_weather_icon(
            snap.current.weather_code,
            snap.current.is_day == 1,
            pad + s(26.0),
            s(74.0),
            s(24.0),
            theme,
        );

        let temp_str = format!("{}°", snap.current.temperature_2m.round() as i32);
        img.draw_text_px(&temp_str, pad + s(64.0), s(72.0), s(40.0), text_primary);
        let temp_w = RgbaImage::measure_text_px(&temp_str, s(40.0));
        img.draw_text_px(
            unit.trim_start_matches('°'),
            pad + s(64.0) + temp_w + s(1.0),
            s(60.0),
            s(16.0),
            text_muted,
        );

        let cond = wmo_description(snap.current.weather_code);
        let cond_w = RgbaImage::measure_text_px(cond, s(14.0));
        img.draw_text_px(cond, w as f32 - pad - cond_w, s(62.0), s(14.0), text_primary);

        let sub = format!("Sens. {}°", snap.current.apparent_temperature.round() as i32);
        let sub_w = RgbaImage::measure_text_px(&sub, s(12.0));
        img.draw_text_px(&sub, w as f32 - pad - sub_w, s(82.0), s(12.0), text_muted);

        // --- Pills compactos: Mín/Máx, Umidade, Vento ---
        let pill_y = s(108.0);
        let pill_h = s(28.0);
        let pill_gap = s(8.0);
        let pill_w = (content_w - pill_gap * 2.0) / 3.0;

        let mm_text = snap
            .today_min_max()
            .map(|(min, max)| format!("{}° / {}°", min.round() as i32, max.round() as i32))
            .unwrap_or_else(|| "—".to_string());
        let hum_text = snap
            .current
            .relative_humidity_2m
            .map(|h| format!("Umid. {:.0}%", h))
            .unwrap_or_else(|| "Umid. —".to_string());
        let wind_text = snap
            .current
            .wind_speed_10m
            .map(|v| format!("{:.0} km/h", v))
            .unwrap_or_else(|| "— km/h".to_string());

        for (i, label) in [mm_text, hum_text, wind_text].iter().enumerate() {
            let px = pad + (i as f32) * (pill_w + pill_gap);
            img.fill_rounded_rect(px, pill_y, pill_w, pill_h, s(7.0), pill_bg);
            let tw = RgbaImage::measure_text_px(label, s(11.5));
            img.draw_text_px(
                label,
                px + (pill_w - tw) * 0.5,
                pill_y + pill_h * 0.5,
                s(11.5),
                text_primary,
            );
        }

        // Divisor 1
        img.fill_rect(pad.round() as i32, s(149.0).round() as i32, content_w.round() as i32, 1, divider);

        // --- Próximas horas (6 colunas) ---
        img.draw_text_px("Próximas horas", pad, s(166.0), s(12.0), text_muted);
        let col_count = snap.hourly.len().min(6);
        if col_count > 0 {
            let col_w = content_w / 6.0;
            for (i, h_item) in snap.hourly.iter().take(6).enumerate() {
                let cx = pad + col_w * (i as f32 + 0.5);
                let hour = h_item.time.get(11..16).unwrap_or(&h_item.time);
                let hw = RgbaImage::measure_text_px(hour, s(11.0));
                img.draw_text_px(hour, cx - hw * 0.5, s(188.0), s(11.0), text_muted);

                img.draw_weather_icon(h_item.weather_code, true, cx, s(212.0), s(11.0), theme);

                let t = format!("{}°", h_item.temperature_2m.round() as i32);
                let tw = RgbaImage::measure_text_px(&t, s(12.5));
                img.draw_text_px(&t, cx - tw * 0.5, s(234.0), s(12.5), text_primary);

                if let Some(p) = h_item.precipitation_probability.filter(|&p| p > 0) {
                    let ps = format!("{p}%");
                    let pw = RgbaImage::measure_text_px(&ps, s(10.0));
                    img.draw_text_px(&ps, cx - pw * 0.5, s(248.0), s(10.0), accent);
                }
            }
        }

        // Divisor 2
        img.fill_rect(pad.round() as i32, s(262.0).round() as i32, content_w.round() as i32, 1, divider);

        // --- Próximos 5 dias ---
        let mut row_y = s(282.0);
        for (i, d) in snap.daily.iter().take(5).enumerate() {
            let day_label = match i {
                0 => "Hoje".to_string(),
                1 => "Amanhã".to_string(),
                _ => format_short_date(&d.date),
            };
            img.draw_text_px(&day_label, pad, row_y, s(12.0), text_primary);

            img.draw_weather_icon(d.weather_code, true, pad + s(72.0), row_y, s(9.5), theme);

            let dcond = wmo_description(d.weather_code);
            img.draw_text_px(dcond, pad + s(96.0), row_y, s(11.5), text_muted);

            let range = format!(
                "{}°  —  {}°",
                d.temperature_2m_min.round() as i32,
                d.temperature_2m_max.round() as i32
            );
            let rw = RgbaImage::measure_text_px(&range, s(12.0));
            img.draw_text_px(&range, w as f32 - pad - rw, row_y, s(12.0), text_primary);

            row_y += s(25.0);
        }

        // Divisor 3 + crédito obrigatório Open-Meteo (CC BY 4.0)
        img.fill_rect(pad.round() as i32, s(402.0).round() as i32, content_w.round() as i32, 1, divider);
        img.draw_text_px(
            "Dados: Open-Meteo (CC BY 4.0) • ipwho.is",
            pad,
            s(417.0),
            s(10.5),
            text_muted,
        );

        img
    }

    fn format_short_date(iso: &str) -> String {
        if iso.len() >= 10 {
            let day = &iso[8..10];
            let month = &iso[5..7];
            format!("{day}/{month}")
        } else {
            iso.to_string()
        }
    }

    fn format_age_short(secs: u64) -> String {
        if secs < 60 {
            format!("{secs}s")
        } else if secs < 3600 {
            format!("{}m", secs / 60)
        } else {
            format!("{}h", secs / 3600)
        }
    }

    unsafe fn paint_layered(hwnd: HWND, x: i32, y: i32, img: &RgbaImage) {
        let width = img.width as i32;
        let height = img.height as i32;
        let screen_dc = CreateCompatibleDC(null_mut());
        let (dib, bits) = create_dib(screen_dc, width, height);
        if dib.is_null() || bits.is_null() {
            DeleteDC(screen_dc);
            return;
        }
        let old_bmp = SelectObject(screen_dc, dib);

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
                biHeight: -height,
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
pub use inner::{close, is_open, show};
