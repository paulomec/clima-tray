use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::config::app_config_dir;
use super::location::Location;
use super::weather::WeatherSnapshot;

/// TTL do cache de geolocalização por IP (24 horas).
pub const LOCATION_TTL_SECS: u64 = 24 * 60 * 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedLocation {
    pub location: Location,
    pub fetched_at_unix: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedWeather {
    pub snapshot: WeatherSnapshot,
    pub latitude: f64,
    pub longitude: f64,
    pub fetched_at_unix: u64,
}

impl CachedWeather {
    /// Verifica se o cache pertence aproximadamente à mesma coordenada (~1 km).
    pub fn matches_location(&self, location: &Location) -> bool {
        (self.latitude - location.latitude).abs() < 0.01
            && (self.longitude - location.longitude).abs() < 0.01
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CacheData {
    pub location: Option<CachedLocation>,
    pub weather: Option<CachedWeather>,
}

impl CacheData {
    pub fn is_location_fresh(&self, now_unix: u64) -> bool {
        self.location
            .as_ref()
            .map(|c| now_unix.saturating_sub(c.fetched_at_unix) < LOCATION_TTL_SECS)
            .unwrap_or(false)
    }

    pub fn is_weather_fresh(&self, now_unix: u64, ttl_secs: u64) -> bool {
        self.weather
            .as_ref()
            .map(|c| now_unix.saturating_sub(c.fetched_at_unix) < ttl_secs)
            .unwrap_or(false)
    }
}

pub fn default_cache_path() -> PathBuf {
    app_config_dir().join("cache.json")
}

/// Carrega `cache.json`; se ausente ou corrompido, retorna cache vazio.
pub fn load(path: &Path) -> CacheData {
    let Ok(content) = fs::read_to_string(path) else {
        return CacheData::default();
    };
    serde_json::from_str(&content).unwrap_or_default()
}

/// Grava `cache.json` de forma segura (arquivo temporário + rename).
pub fn save(path: &Path, data: &CacheData) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            format!(
                "Não foi possível criar diretório de cache {}: {e}",
                parent.display()
            )
        })?;
    }

    let json = serde_json::to_string_pretty(data)
        .map_err(|e| format!("Falha ao serializar cache.json: {e}"))?;

    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, json)
        .map_err(|e| format!("Falha ao escrever {}: {e}", tmp_path.display()))?;
    fs::rename(&tmp_path, path)
        .map_err(|e| format!("Falha ao atualizar {}: {e}", path.display()))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::location::LocationSource;

    #[test]
    fn location_ttl_respects_24h() {
        let loc = Location {
            city: "Belo Horizonte".to_string(),
            region_code: Some("MG".to_string()),
            latitude: -19.92,
            longitude: -43.93,
            source: LocationSource::AutoIp,
        };
        let cache = CacheData {
            location: Some(CachedLocation {
                location: loc,
                fetched_at_unix: 1_000,
            }),
            weather: None,
        };

        assert!(cache.is_location_fresh(1_000 + LOCATION_TTL_SECS - 1));
        assert!(!cache.is_location_fresh(1_000 + LOCATION_TTL_SECS));
    }
}
