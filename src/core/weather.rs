use serde::{Deserialize, Serialize};

use super::config::Units;
use super::location::Location;

pub const OPEN_METEO_URL: &str = "https://api.open-meteo.com/v1/forecast";
pub const MAX_TOOLTIP_UTF16_LEN: usize = 128;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurrentWeather {
    pub time: String,
    pub temperature_2m: f64,
    pub apparent_temperature: f64,
    pub weather_code: u8,
    pub relative_humidity_2m: Option<f64>,
    pub wind_speed_10m: Option<f64>,
    pub is_day: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HourlyForecast {
    pub time: String,
    pub temperature_2m: f64,
    pub precipitation_probability: Option<u8>,
    pub weather_code: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyForecast {
    pub date: String,
    pub weather_code: u8,
    pub temperature_2m_max: f64,
    pub temperature_2m_min: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeatherSnapshot {
    pub timezone: String,
    pub units: Units,
    pub current: CurrentWeather,
    pub hourly: Vec<HourlyForecast>,
    pub daily: Vec<DailyForecast>,
}

impl WeatherSnapshot {
    /// Retorna `(min, max)` do dia atual, se disponível.
    pub fn today_min_max(&self) -> Option<(f64, f64)> {
        self.daily
            .first()
            .map(|d| (d.temperature_2m_min, d.temperature_2m_max))
    }
}

#[derive(Debug, Deserialize)]
struct OpenMeteoResponse {
    timezone: Option<String>,
    current: OpenMeteoCurrent,
    hourly: Option<OpenMeteoHourly>,
    daily: Option<OpenMeteoDaily>,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoCurrent {
    time: String,
    temperature_2m: f64,
    apparent_temperature: f64,
    weather_code: u8,
    relative_humidity_2m: Option<f64>,
    wind_speed_10m: Option<f64>,
    is_day: u8,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoHourly {
    time: Vec<String>,
    temperature_2m: Vec<f64>,
    precipitation_probability: Option<Vec<Option<u8>>>,
    weather_code: Vec<u8>,
}

#[derive(Debug, Deserialize)]
struct OpenMeteoDaily {
    time: Vec<String>,
    weather_code: Vec<u8>,
    temperature_2m_max: Vec<f64>,
    temperature_2m_min: Vec<f64>,
}

/// Busca previsão atual, horária e de 5 dias em uma única chamada Open-Meteo.
pub fn fetch_weather(
    agent: &ureq::Agent,
    location: &Location,
    units: Units,
) -> Result<WeatherSnapshot, String> {
    let url = format!(
        "{OPEN_METEO_URL}?latitude={lat}&longitude={lon}\
         &current=temperature_2m,apparent_temperature,weather_code,relative_humidity_2m,wind_speed_10m,is_day\
         &hourly=temperature_2m,precipitation_probability,weather_code\
         &daily=weather_code,temperature_2m_max,temperature_2m_min\
         &temperature_unit={unit}&timezone=auto&forecast_days=5",
        lat = location.latitude,
        lon = location.longitude,
        unit = units.open_meteo_param(),
    );

    let body = agent
        .get(&url)
        .call()
        .map_err(|e| format!("Falha ao consultar Open-Meteo: {e}"))?
        .into_string()
        .map_err(|e| format!("Falha ao ler resposta da Open-Meteo: {e}"))?;

    parse_open_meteo_response(&body, units)
}

fn parse_open_meteo_response(body: &str, units: Units) -> Result<WeatherSnapshot, String> {
    let resp: OpenMeteoResponse = serde_json::from_str(body)
        .map_err(|e| format!("JSON inválido da Open-Meteo: {e}"))?;

    let current = CurrentWeather {
        time: resp.current.time,
        temperature_2m: resp.current.temperature_2m,
        apparent_temperature: resp.current.apparent_temperature,
        weather_code: resp.current.weather_code,
        relative_humidity_2m: resp.current.relative_humidity_2m,
        wind_speed_10m: resp.current.wind_speed_10m,
        is_day: resp.current.is_day,
    };

    // Mantém apenas as próximas 24h a partir da hora atual (formato ISO YYYY-MM-DDTHH:MM).
    let current_hour_prefix = current.time.get(..13).unwrap_or(&current.time);
    let mut hourly = Vec::new();
    if let Some(h) = resp.hourly {
        let len = h
            .time
            .len()
            .min(h.temperature_2m.len())
            .min(h.weather_code.len());
        let start_idx = h
            .time
            .iter()
            .position(|t| t.as_str() >= current_hour_prefix)
            .unwrap_or(0);
        for i in start_idx..len {
            if hourly.len() >= 24 {
                break;
            }
            let precip = h
                .precipitation_probability
                .as_ref()
                .and_then(|v| v.get(i))
                .copied()
                .flatten();
            hourly.push(HourlyForecast {
                time: h.time[i].clone(),
                temperature_2m: h.temperature_2m[i],
                precipitation_probability: precip,
                weather_code: h.weather_code[i],
            });
        }
    }

    let mut daily = Vec::new();
    if let Some(d) = resp.daily {
        let len = d
            .time
            .len()
            .min(d.weather_code.len())
            .min(d.temperature_2m_max.len())
            .min(d.temperature_2m_min.len());
        for i in 0..len {
            daily.push(DailyForecast {
                date: d.time[i].clone(),
                weather_code: d.weather_code[i],
                temperature_2m_max: d.temperature_2m_max[i],
                temperature_2m_min: d.temperature_2m_min[i],
            });
        }
    }

    Ok(WeatherSnapshot {
        timezone: resp.timezone.unwrap_or_else(|| "auto".to_string()),
        units,
        current,
        hourly,
        daily,
    })
}

/// Descrição curta em PT-BR para códigos WMO da Open-Meteo.
pub fn wmo_description(code: u8) -> &'static str {
    match code {
        0 => "Céu limpo",
        1 => "Pred. limpo",
        2 => "Parc. nublado",
        3 => "Nublado",
        45 | 48 => "Nevoeiro",
        51 | 53 | 55 => "Garoa",
        56 | 57 => "Garoa gelada",
        61 | 63 | 65 => "Chuva",
        66 | 67 => "Chuva gelada",
        71 | 73 | 75 | 77 => "Neve",
        80 | 81 | 82 => "Pancadas",
        85 | 86 => "Panc. neve",
        95 => "Trovoada",
        96 | 99 => "Trovoada/granizo",
        _ => "Variável",
    }
}

/// Formata tooltip conciso respeitando o limite de 128 `WCHAR`s do Win32 (`szTip`).
pub fn format_tooltip(city: &str, snapshot: &WeatherSnapshot, offline: bool) -> String {
    let cond = wmo_description(snapshot.current.weather_code);
    let feels = snapshot.current.apparent_temperature.round() as i32;
    let range = snapshot
        .today_min_max()
        .map(|(min, max)| format!("{}°–{}°", min.round() as i32, max.round() as i32))
        .unwrap_or_else(|| format!("{}°", snapshot.current.temperature_2m.round() as i32));
    let suffix = if offline { " (offline)" } else { "" };

    let full = format!("{city} • {cond} • {range} • Sens. {feels}°{suffix}");
    truncate_utf16(&full, MAX_TOOLTIP_UTF16_LEN)
}

fn truncate_utf16(text: &str, max_units: usize) -> String {
    if text.encode_utf16().count() <= max_units {
        return text.to_string();
    }
    let limit = max_units.saturating_sub(1);
    let mut out = String::new();
    let mut count = 0;
    for ch in text.chars() {
        let len = ch.len_utf16();
        if count + len > limit {
            break;
        }
        out.push(ch);
        count += len;
    }
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_open_meteo_sample() {
        let json = r#"{
            "timezone": "America/Sao_Paulo",
            "current": {
                "time": "2026-12-28T11:45",
                "temperature_2m": 30.5,
                "apparent_temperature": 36.4,
                "weather_code": 1,
                "relative_humidity_2m": 62.0,
                "wind_speed_10m": 11.2,
                "is_day": 1
            },
            "hourly": {
                "time": ["2026-12-28T10:00", "2026-12-28T11:00", "2026-12-28T12:00"],
                "temperature_2m": [28.0, 30.0, 31.2],
                "precipitation_probability": [10, 20, 40],
                "weather_code": [1, 1, 2]
            },
            "daily": {
                "time": ["2026-12-28", "2026-12-29"],
                "weather_code": [1, 80],
                "temperature_2m_max": [32.1, 29.4],
                "temperature_2m_min": [19.5, 18.8]
            }
        }"#;

        let snap = parse_open_meteo_response(json, Units::Celsius).unwrap();
        assert_eq!(snap.current.temperature_2m, 30.5);
        assert_eq!(snap.hourly.len(), 2);
        assert_eq!(snap.hourly[0].time, "2026-12-28T11:00");
        assert_eq!(snap.daily.len(), 2);

        let tip = format_tooltip("Belo Horizonte", &snap, false);
        assert!(tip.encode_utf16().count() <= MAX_TOOLTIP_UTF16_LEN);
        assert!(tip.contains("Pred. limpo"));
    }

    #[test]
    fn tooltip_truncates_at_128_utf16_units() {
        let snap = WeatherSnapshot {
            timezone: "America/Sao_Paulo".to_string(),
            units: Units::Celsius,
            current: CurrentWeather {
                time: "2026-12-28T12:00".to_string(),
                temperature_2m: 25.0,
                apparent_temperature: 26.0,
                weather_code: 0,
                relative_humidity_2m: None,
                wind_speed_10m: None,
                is_day: 1,
            },
            hourly: vec![],
            daily: vec![DailyForecast {
                date: "2026-12-28".to_string(),
                weather_code: 0,
                temperature_2m_max: 28.0,
                temperature_2m_min: 18.0,
            }],
        };

        let long_city = "CidadeComNomeExtremamenteLongo".repeat(5);
        let tip = format_tooltip(&long_city, &snap, true);
        assert!(tip.encode_utf16().count() <= MAX_TOOLTIP_UTF16_LEN);
        assert!(tip.ends_with('…'));
    }
}
