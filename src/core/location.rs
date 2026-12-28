use serde::{Deserialize, Serialize};

use super::cache::{CacheData, CachedLocation};
use super::config::{Config, LocationMode};

pub const IPWHO_URL: &str = "https://ipwho.is/";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocationSource {
    AutoIp,
    Manual,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Location {
    pub city: String,
    pub region_code: Option<String>,
    pub latitude: f64,
    pub longitude: f64,
    pub source: LocationSource,
}

impl Location {
    /// Nome conciso para exibição (ex.: "Belo Horizonte, MG" ou "São Paulo").
    pub fn display_name(&self) -> String {
        match self.region_code.as_deref() {
            Some(region) if !region.trim().is_empty() => format!("{}, {}", self.city, region),
            _ => self.city.clone(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct IpWhoResponse {
    success: bool,
    message: Option<String>,
    city: Option<String>,
    region_code: Option<String>,
    latitude: Option<f64>,
    longitude: Option<f64>,
}

/// Consulta a localização aproximada via `ipwho.is` (HTTPS, sem API key).
pub fn fetch_ip_location(agent: &ureq::Agent) -> Result<Location, String> {
    let body = agent
        .get(IPWHO_URL)
        .call()
        .map_err(|e| format!("Falha ao consultar ipwho.is: {e}"))?
        .into_string()
        .map_err(|e| format!("Falha ao ler resposta de ipwho.is: {e}"))?;

    parse_ipwho_response(&body)
}

fn parse_ipwho_response(body: &str) -> Result<Location, String> {
    let resp: IpWhoResponse = serde_json::from_str(body)
        .map_err(|e| format!("JSON inválido de ipwho.is: {e}"))?;

    if !resp.success {
        let msg = resp.message.unwrap_or_else(|| "resposta sem sucesso".to_string());
        return Err(format!("ipwho.is retornou erro: {msg}"));
    }

    let latitude = resp
        .latitude
        .ok_or_else(|| "ipwho.is não retornou latitude".to_string())?;
    let longitude = resp
        .longitude
        .ok_or_else(|| "ipwho.is não retornou longitude".to_string())?;
    let city = resp
        .city
        .filter(|c| !c.trim().is_empty())
        .unwrap_or_else(|| "Local atual".to_string());

    Ok(Location {
        city,
        region_code: resp.region_code.filter(|r| !r.trim().is_empty()),
        latitude,
        longitude,
        source: LocationSource::AutoIp,
    })
}

/// Resolve a localização considerando override manual, cache de 24h e fallback offline.
/// Retorna `(Location, from_cache, age_secs)`.
pub fn resolve_location<F>(
    config: &Config,
    cache: &mut CacheData,
    now_unix: u64,
    simulate_offline: bool,
    cache_dirty: &mut bool,
    fetcher: F,
) -> Result<(Location, bool, Option<u64>), String>
where
    F: FnOnce() -> Result<Location, String>,
{
    if config.mode == LocationMode::Manual {
        let latitude = config
            .latitude
            .ok_or_else(|| "mode = \"manual\" exige `latitude` no config.toml".to_string())?;
        let longitude = config
            .longitude
            .ok_or_else(|| "mode = \"manual\" exige `longitude` no config.toml".to_string())?;
        let city = config
            .city
            .clone()
            .filter(|c| !c.trim().is_empty())
            .unwrap_or_else(|| format!("{latitude:.2}, {longitude:.2}"));

        return Ok((
            Location {
                city,
                region_code: None,
                latitude,
                longitude,
                source: LocationSource::Manual,
            },
            false,
            None,
        ));
    }

    if cache.is_location_fresh(now_unix) {
        let cached = cache.location.as_ref().expect("location cache verificado");
        let age = now_unix.saturating_sub(cached.fetched_at_unix);
        return Ok((cached.location.clone(), true, Some(age)));
    }

    if simulate_offline {
        if let Some(cached) = cache.location.as_ref() {
            let age = now_unix.saturating_sub(cached.fetched_at_unix);
            return Ok((cached.location.clone(), true, Some(age)));
        }
        return Err("Sem cache de localização disponível no modo offline.".to_string());
    }

    match fetcher() {
        Ok(loc) => {
            cache.location = Some(CachedLocation {
                location: loc.clone(),
                fetched_at_unix: now_unix,
            });
            *cache_dirty = true;
            Ok((loc, false, Some(0)))
        }
        Err(err) => {
            if let Some(cached) = cache.location.as_ref() {
                let age = now_unix.saturating_sub(cached.fetched_at_unix);
                Ok((cached.location.clone(), true, Some(age)))
            } else {
                Err(format!(
                    "Falha ao detectar localização por IP e sem cache local: {err}"
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_valid_ipwho_json() {
        let json = r#"{
            "success": true,
            "city": "Belo Horizonte",
            "region_code": "MG",
            "latitude": -19.9208347,
            "longitude": -43.9377809
        }"#;
        let loc = parse_ipwho_response(json).unwrap();
        assert_eq!(loc.display_name(), "Belo Horizonte, MG");
        assert_eq!(loc.source, LocationSource::AutoIp);
    }

    #[test]
    fn resolve_location_uses_cache_when_fresh() {
        let cfg = Config::default();
        let cached = Location {
            city: "Curitiba".to_string(),
            region_code: Some("PR".to_string()),
            latitude: -25.43,
            longitude: -49.27,
            source: LocationSource::AutoIp,
        };
        let mut cache = CacheData {
            location: Some(CachedLocation {
                location: cached.clone(),
                fetched_at_unix: 10_000,
            }),
            weather: None,
        };
        let mut dirty = false;
        let (loc, from_cache, age) = resolve_location(&cfg, &mut cache, 10_120, false, &mut dirty, || {
            panic!("não deveria chamar API com cache fresco")
        })
        .unwrap();

        assert_eq!(loc, cached);
        assert!(from_cache);
        assert_eq!(age, Some(120));
        assert!(!dirty);
    }

    #[test]
    fn resolve_location_manual_overrides_cache() {
        let cfg = Config {
            mode: LocationMode::Manual,
            latitude: Some(-23.55),
            longitude: Some(-46.63),
            city: Some("São Paulo".to_string()),
            ..Config::default()
        };
        let mut cache = CacheData::default();
        let mut dirty = false;
        let (loc, from_cache, _) = resolve_location(&cfg, &mut cache, 100, false, &mut dirty, || {
            panic!("não deveria chamar API no modo manual")
        })
        .unwrap();

        assert_eq!(loc.city, "São Paulo");
        assert_eq!(loc.source, LocationSource::Manual);
        assert!(!from_cache);
    }
}
