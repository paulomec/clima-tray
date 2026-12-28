use std::path::PathBuf;

use crate::core::config::Config;
use crate::core::renderer::IconLayout;

/// Executa o aplicativo na bandeja do sistema (System Tray).
#[cfg(windows)]
pub fn run_tray(
    config: Config,
    cache_path: PathBuf,
    initial_layout: IconLayout,
) -> Result<(), String> {
    use std::cell::RefCell;
    use std::rc::Rc;

    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::TrayIconBuilder;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, GetMessageW, PostQuitMessage, SetTimer, TranslateMessage, MSG, WM_TIMER,
    };

    use crate::core::weather::format_tooltip;
    use crate::core::{load_weather, LoadOptions};
    use crate::platform::theme::resolve_theme;

    const TIMER_POLL_EVENTS: usize = 1;
    const POLL_EVENTS_MS: u32 = 100;

    let initial_loaded = load_weather(
        &config,
        &cache_path,
        LoadOptions {
            force_refresh: false,
            simulate_offline: false,
        },
    )?;

    let theme = resolve_theme(config.theme);
    let mut current_layout = initial_layout;
    let initial_icon = build_icon(&initial_loaded, theme, current_layout)?;
    let initial_tooltip = format_tooltip(
        &initial_loaded.location.display_name(),
        &initial_loaded.snapshot,
        initial_loaded.offline_fallback,
    );

    let status_item = MenuItem::new(format_status_label(&initial_loaded), false, None);
    let refresh_item = MenuItem::new("Atualizar agora", true, None);
    let layout_item = MenuItem::new(format_layout_label(current_layout), true, None);
    let quit_item = MenuItem::new("Sair", true, None);

    let menu = Menu::new();
    menu.append(&status_item)
        .and_then(|_| menu.append(&PredefinedMenuItem::separator()))
        .and_then(|_| menu.append(&refresh_item))
        .and_then(|_| menu.append(&layout_item))
        .and_then(|_| menu.append(&PredefinedMenuItem::separator()))
        .and_then(|_| menu.append(&quit_item))
        .map_err(|e| format!("Falha ao montar menu da bandeja: {e}"))?;

    let tray_icon = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip(&initial_tooltip)
        .with_icon(initial_icon)
        .build()
        .map_err(|e| format!("Falha ao criar ícone na bandeja: {e}"))?;

    let last_loaded = Rc::new(RefCell::new(initial_loaded));
    let refresh_id = refresh_item.id().clone();
    let layout_id = layout_item.id().clone();
    let quit_id = quit_item.id().clone();

    let menu_rx = MenuEvent::receiver();

    unsafe {
        // Timer leve de 100 ms para despachar eventos de menu sem busy loop (~0% CPU).
        SetTimer(std::ptr::null_mut(), TIMER_POLL_EVENTS, POLL_EVENTS_MS, None);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message == WM_TIMER {
                while let Ok(event) = menu_rx.try_recv() {
                    if event.id == refresh_id {
                        if let Ok(fresh) = load_weather(
                            &config,
                            &cache_path,
                            LoadOptions {
                                force_refresh: true,
                                simulate_offline: false,
                            },
                        ) {
                            let active_theme = resolve_theme(config.theme);
                            if let Ok(icon) = build_icon(&fresh, active_theme, current_layout) {
                                let _ = tray_icon.set_icon(Some(icon));
                            }
                            let tip = format_tooltip(
                                &fresh.location.display_name(),
                                &fresh.snapshot,
                                fresh.offline_fallback,
                            );
                            let _ = tray_icon.set_tooltip(Some(&tip));
                            status_item.set_text(format_status_label(&fresh));
                            *last_loaded.borrow_mut() = fresh;
                        }
                    } else if event.id == layout_id {
                        current_layout = current_layout.toggle();
                        layout_item.set_text(format_layout_label(current_layout));
                        let active_theme = resolve_theme(config.theme);
                        let data = last_loaded.borrow();
                        if let Ok(icon) = build_icon(&data, active_theme, current_layout) {
                            let _ = tray_icon.set_icon(Some(icon));
                        }
                    } else if event.id == quit_id {
                        PostQuitMessage(0);
                    }
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    Ok(())
}

#[cfg(windows)]
fn build_icon(
    loaded: &crate::core::LoadedWeather,
    theme: crate::core::renderer::ResolvedTheme,
    layout: IconLayout,
) -> Result<tray_icon::Icon, String> {
    let img = crate::core::renderer::render_tray_icon(
        loaded.snapshot.current.temperature_2m,
        loaded.snapshot.current.weather_code,
        loaded.snapshot.current.is_day == 1,
        theme,
        layout,
    );
    tray_icon::Icon::from_rgba(img.pixels, img.width, img.height)
        .map_err(|e| format!("Falha ao converter imagem RGBA para ícone: {e}"))
}

#[cfg(windows)]
fn format_status_label(loaded: &crate::core::LoadedWeather) -> String {
    let temp = loaded.snapshot.current.temperature_2m.round() as i32;
    let unit = loaded.snapshot.units.symbol();
    let suffix = if loaded.offline_fallback {
        " (offline)"
    } else {
        ""
    };
    format!("{} • {temp}{unit}{suffix}", loaded.location.display_name())
}

#[cfg(windows)]
fn format_layout_label(current: IconLayout) -> String {
    let next = current.toggle();
    format!("Alternar layout ({})", next.label())
}

#[cfg(not(windows))]
pub fn run_tray(
    _config: Config,
    _cache_path: PathBuf,
    _initial_layout: IconLayout,
) -> Result<(), String> {
    Err("Backend de bandeja para este SO entra na Etapa 5 (Linux / ksni).".to_string())
}
