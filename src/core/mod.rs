pub mod cache;
pub mod config;
pub mod location;
pub mod renderer;
pub mod updater;
pub mod weather;

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use cache::CacheData;
use config::Config;
use location::Location;
use weather::WeatherSnapshot;

/// Timeout HTTP curto (segundos) para não travar startup ou worker thread.
pub const HTTP_TIMEOUT_SECS: u64 = 7;

/// Retorna o timestamp atual em segundos desde Unix epoch.
pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Cria um cliente HTTP síncrono (`ureq` + `rustls`, sem runtime Tokio).
pub fn build_http_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(HTTP_TIMEOUT_SECS))
        .timeout_read(Duration::from_secs(HTTP_TIMEOUT_SECS))
        .timeout_write(Duration::from_secs(HTTP_TIMEOUT_SECS))
        .user_agent("clima-tray/0.1")
        .build()
}

/// Resultado consolidado de localização + previsão para uso em CLI, tray e popup.
#[derive(Debug, Clone)]
pub struct LoadedWeather {
    pub location: Location,
    pub location_from_cache: bool,
    pub location_age_secs: Option<u64>,
    pub snapshot: WeatherSnapshot,
    pub weather_from_cache: bool,
    pub weather_age_secs: u64,
    pub offline_fallback: bool,
    pub last_error: Option<String>,
}

/// Opções para carregamento de dados de clima.
#[derive(Debug, Clone, Copy, Default)]
pub struct LoadOptions {
    pub force_refresh: bool,
    pub simulate_offline: bool,
}

/// Carrega localização (auto IP com cache 24h ou manual) e previsão (Open-Meteo com cache local).
pub fn load_weather(
    config: &Config,
    cache_path: &Path,
    options: LoadOptions,
) -> Result<LoadedWeather, String> {
    let now = now_unix_secs();
    let mut cache = cache::load(cache_path);
    let mut cache_dirty = false;
    let mut offline_fallback = false;
    let mut last_error = None;

    let agent = build_http_agent();

    let (location, location_from_cache, location_age_secs) = location::resolve_location(
        config,
        &mut cache,
        now,
        options.simulate_offline,
        &mut cache_dirty,
        || location::fetch_ip_location(&agent),
    )?;

    let weather_ttl = config.effective_interval_secs();
    let can_use_cached_weather = !options.force_refresh
        && cache.is_weather_fresh(now, weather_ttl)
        && cache
            .weather
            .as_ref()
            .map(|w| w.matches_location(&location))
            .unwrap_or(false);

    let (snapshot, weather_from_cache, weather_age_secs) = if can_use_cached_weather {
        let cached = cache.weather.as_ref().expect("weather cache verificado");
        (
            cached.snapshot.clone(),
            true,
            now.saturating_sub(cached.fetched_at_unix),
        )
    } else if options.simulate_offline {
        if let Some(cached) = cache.weather.as_ref() {
            offline_fallback = true;
            last_error = Some("modo offline simulado".to_string());
            (
                cached.snapshot.clone(),
                true,
                now.saturating_sub(cached.fetched_at_unix),
            )
        } else {
            return Err("Sem cache de previsão disponível no modo offline.".to_string());
        }
    } else {
        match weather::fetch_weather(&agent, &location, config.units) {
            Ok(fresh) => {
                cache.weather = Some(cache::CachedWeather {
                    snapshot: fresh.clone(),
                    latitude: location.latitude,
                    longitude: location.longitude,
                    fetched_at_unix: now,
                });
                cache_dirty = true;
                (fresh, false, 0)
            }
            Err(err) => {
                if let Some(cached) = cache.weather.as_ref() {
                    offline_fallback = true;
                    last_error = Some(err);
                    (
                        cached.snapshot.clone(),
                        true,
                        now.saturating_sub(cached.fetched_at_unix),
                    )
                } else {
                    return Err(format!("Falha ao obter previsão e sem cache local: {err}"));
                }
            }
        }
    };

    if cache_dirty {
        save_cache_best_effort(cache_path, &cache);
    }

    Ok(LoadedWeather {
        location,
        location_from_cache,
        location_age_secs,
        snapshot,
        weather_from_cache,
        weather_age_secs,
        offline_fallback,
        last_error,
    })
}

fn save_cache_best_effort(path: &Path, cache: &CacheData) {
    if let Err(err) = cache::save(path, cache) {
        eprintln!("aviso: falha ao salvar cache em {}: {err}", path.display());
    }
}
