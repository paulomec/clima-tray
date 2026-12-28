#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod core;
mod platform;
mod popup;

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use core::cache::default_cache_path;
use core::config::{default_config_path, Config};
use core::renderer::{render_tray_icon, IconLayout, ResolvedTheme};
use core::weather::{format_tooltip, wmo_description};
use core::{load_weather, LoadOptions, LoadedWeather};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let dump = args.iter().any(|a| a == "--dump");
    let preview = args.iter().any(|a| a == "--preview");
    let json_output = args.iter().any(|a| a == "--json");
    let force_refresh = args
        .iter()
        .any(|a| a == "--force-refresh" || a == "--refresh");
    let simulate_offline = args.iter().any(|a| a == "--offline");
    let layout_override = parse_layout_arg(&args);

    if preview {
        return generate_previews();
    }

    let config_path = default_config_path();
    let cache_path = default_cache_path();

    let config = match Config::load_or_create(&config_path) {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("erro ao carregar config ({}): {err}", config_path.display());
            return ExitCode::FAILURE;
        }
    };

    if dump {
        let options = LoadOptions {
            force_refresh,
            simulate_offline,
        };

        let loaded = match load_weather(&config, &cache_path, options) {
            Ok(data) => data,
            Err(err) => {
                eprintln!("erro: {err}");
                return ExitCode::FAILURE;
            }
        };

        if json_output {
            match serde_json::to_string_pretty(&loaded.snapshot) {
                Ok(s) => println!("{s}"),
                Err(err) => {
                    eprintln!("erro ao serializar JSON: {err}");
                    return ExitCode::FAILURE;
                }
            }
        } else {
            print_summary(&loaded, &config_path, &cache_path);
        }

        return ExitCode::SUCCESS;
    }

    let initial_layout = layout_override.unwrap_or(config.icon_layout);
    let tray_only = args.iter().any(|a| a == "--tray-only");

    let run_result = if cfg!(windows) && !tray_only {
        platform::taskbar_widget::run_widget(config, cache_path)
    } else {
        platform::tray::run_tray(config, cache_path, initial_layout)
    };

    if let Err(err) = run_result {
        eprintln!("erro ao executar clima-tray: {err}");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

fn parse_layout_arg(args: &[String]) -> Option<IconLayout> {
    let pos = args.iter().position(|a| a == "--layout")?;
    let val = args.get(pos + 1)?;
    match val.as_str() {
        "side_by_side" | "side-by-side" => Some(IconLayout::SideBySide),
        "stacked" => Some(IconLayout::Stacked),
        _ => None,
    }
}

fn generate_previews() -> ExitCode {
    let out_dir = PathBuf::from("target").join("preview");
    let cases = [
        ("side_clear_dark.bmp", 32.0, 0, true, ResolvedTheme::Dark, IconLayout::SideBySide),
        ("side_rain_dark.bmp", 19.0, 61, true, ResolvedTheme::Dark, IconLayout::SideBySide),
        ("side_partly_light.bmp", 24.0, 2, true, ResolvedTheme::Light, IconLayout::SideBySide),
        ("stacked_clear_dark.bmp", 32.0, 0, true, ResolvedTheme::Dark, IconLayout::Stacked),
        ("stacked_rain_dark.bmp", 19.0, 61, true, ResolvedTheme::Dark, IconLayout::Stacked),
        ("stacked_night_dark.bmp", 14.0, 0, false, ResolvedTheme::Dark, IconLayout::Stacked),
    ];

    for (name, temp, wmo, is_day, theme, layout) in cases {
        let img = render_tray_icon(temp, wmo, is_day, theme, layout);
        let path = out_dir.join(name);
        if let Err(err) = img.save_bmp(&path) {
            eprintln!("erro ao gerar preview {name}: {err}");
            return ExitCode::FAILURE;
        }
        println!("preview salvo: {}", path.display());
    }

    ExitCode::SUCCESS
}

fn print_summary(
    loaded: &LoadedWeather,
    config_path: &std::path::Path,
    cache_path: &std::path::Path,
) {
    let snap = &loaded.snapshot;
    let unit = snap.units.symbol();
    let loc_origin = if loaded.location_from_cache {
        format!(
            "cache ({})",
            format_age(loaded.location_age_secs.unwrap_or(0))
        )
    } else {
        match loaded.location.source {
            core::location::LocationSource::AutoIp => "ipwho.is (online)".to_string(),
            core::location::LocationSource::Manual => "config manual".to_string(),
        }
    };
    let weather_origin = if loaded.offline_fallback {
        format!(
            "cache offline ({})",
            format_age(loaded.weather_age_secs)
        )
    } else if loaded.weather_from_cache {
        format!("cache ({})", format_age(loaded.weather_age_secs))
    } else {
        "Open-Meteo (online)".to_string()
    };

    println!(
        "Local:      {} ({:.4}, {:.4}) [{}]",
        loaded.location.display_name(),
        loaded.location.latitude,
        loaded.location.longitude,
        loc_origin
    );
    println!("Config:     {}", config_path.display());
    println!("Cache:      {} [{}]", cache_path.display(), weather_origin);

    if let Some(err) = &loaded.last_error {
        println!("Aviso:      usando último cache válido ({err})");
    }

    let cond = wmo_description(snap.current.weather_code);
    let min_max = snap
        .today_min_max()
        .map(|(min, max)| format!("{min:.1}{unit} / {max:.1}{unit}"))
        .unwrap_or_else(|| "—".to_string());

    println!();
    println!(
        "Atual:      {:.1}{unit} (Sens. {:.1}{unit}) — {cond} (WMO {}) [{}]",
        snap.current.temperature_2m,
        snap.current.apparent_temperature,
        snap.current.weather_code,
        if snap.current.is_day == 1 {
            "dia"
        } else {
            "noite"
        }
    );
    println!("Mín / Máx:  {min_max}");
    if let Some(hum) = snap.current.relative_humidity_2m {
        println!("Umidade:    {hum:.0}%");
    }
    if let Some(wind) = snap.current.wind_speed_10m {
        println!("Vento:      {wind:.1} km/h");
    }

    let tooltip = format_tooltip(&loaded.location.display_name(), snap, loaded.offline_fallback);
    println!(
        "Tooltip:    \"{tooltip}\" ({} UTF-16 chars)",
        tooltip.encode_utf16().count()
    );

    if !snap.hourly.is_empty() {
        println!();
        println!("Próximas horas:");
        for h in snap.hourly.iter().take(6) {
            let hour = h.time.get(11..16).unwrap_or(&h.time);
            let precip = h
                .precipitation_probability
                .map(|p| format!("{p:>3}%"))
                .unwrap_or_else(|| "  -%".to_string());
            println!(
                "  {hour}  {:>5.1}{unit}  chuva {precip}  {}",
                h.temperature_2m,
                wmo_description(h.weather_code)
            );
        }
    }

    if !snap.daily.is_empty() {
        println!();
        println!("Próximos {} dias:", snap.daily.len());
        for d in &snap.daily {
            println!(
                "  {}  {:>4.0}° – {:>4.0}°  {}",
                d.date,
                d.temperature_2m_min,
                d.temperature_2m_max,
                wmo_description(d.weather_code)
            );
        }
    }

    println!();
    println!("Dados: Open-Meteo (CC BY 4.0) | Localização IP: ipwho.is");
}

fn format_age(secs: u64) -> String {
    if secs < 60 {
        format!("{secs}s atrás")
    } else if secs < 3600 {
        format!("{}min atrás", secs / 60)
    } else {
        format!("{}h atrás", secs / 3600)
    }
}
