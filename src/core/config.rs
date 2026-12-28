use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use super::renderer::IconLayout;

pub const MIN_INTERVAL_MINUTES: u32 = 15;
pub const MAX_INTERVAL_MINUTES: u32 = 30;
pub const DEFAULT_INTERVAL_MINUTES: u32 = 20;

const DEFAULT_CONFIG_TOML: &str = r#"# Configuração do clima-tray
# mode = "auto_ip" (usa ipwho.is com cache de 24h) ou "manual"
mode = "auto_ip"

# Opcional: usado apenas quando mode = "manual"
# latitude = -23.5505
# longitude = -46.6333
# city = "São Paulo"

# Intervalo de atualização em minutos (limitado entre 15 e 30)
interval_minutes = 20

# Unidades: "celsius" ou "fahrenheit"
units = "celsius"

# Tema do ícone na bandeja: "auto", "dark" ou "light"
theme = "auto"

# Layout do ícone: "side_by_side" (ícone + temp) ou "stacked" (empilhado)
icon_layout = "side_by_side"

# Ajuste horizontal em pixels na barra de tarefas (positivo = mais à esquerda)
# Útil no Windows 11 ou quando há outros widgets próximos à bandeja
offset_x = 0

# Verificar atualizações automaticamente via GitHub Releases
auto_update = true
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LocationMode {
    #[default]
    AutoIp,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Units {
    #[default]
    Celsius,
    Fahrenheit,
}

impl Units {
    pub fn symbol(self) -> &'static str {
        match self {
            Units::Celsius => "°C",
            Units::Fahrenheit => "°F",
        }
    }

    pub fn open_meteo_param(self) -> &'static str {
        match self {
            Units::Celsius => "celsius",
            Units::Fahrenheit => "fahrenheit",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    Auto,
    Dark,
    Light,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub mode: LocationMode,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub city: Option<String>,
    pub interval_minutes: u32,
    pub units: Units,
    pub theme: ThemeMode,
    pub icon_layout: IconLayout,
    pub offset_x: i32,
    #[serde(default = "default_true")]
    pub auto_update: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            mode: LocationMode::AutoIp,
            latitude: None,
            longitude: None,
            city: None,
            interval_minutes: DEFAULT_INTERVAL_MINUTES,
            units: Units::Celsius,
            theme: ThemeMode::Auto,
            icon_layout: IconLayout::SideBySide,
            offset_x: 0,
            auto_update: true,
        }
    }
}

impl Config {
    /// Retorna o intervalo efetivo em minutos, restrito ao intervalo 15..=30.
    pub fn effective_interval_minutes(&self) -> u32 {
        self.interval_minutes
            .clamp(MIN_INTERVAL_MINUTES, MAX_INTERVAL_MINUTES)
    }

    /// Retorna o intervalo efetivo em segundos.
    pub fn effective_interval_secs(&self) -> u64 {
        u64::from(self.effective_interval_minutes()) * 60
    }

    /// Faz o parse de um conteúdo TOML para `Config`.
    pub fn parse_toml(content: &str) -> Result<Self, String> {
        toml::from_str(content).map_err(|e| format!("Erro ao interpretar config.toml: {e}"))
    }

    /// Carrega `config.toml`; se não existir, cria com valores padrão comentados.
    pub fn load_or_create(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|e| {
                    format!(
                        "Não foi possível criar diretório {}: {e}",
                        parent.display()
                    )
                })?;
            }
            fs::write(path, DEFAULT_CONFIG_TOML).map_err(|e| {
                format!(
                    "Não foi possível criar config padrão {}: {e}",
                    path.display()
                )
            })?;
            return Ok(Self::default());
        }

        let content = fs::read_to_string(path)
            .map_err(|e| format!("Não foi possível ler {}: {e}", path.display()))?;
        Self::parse_toml(&content)
    }

    /// Salva a configuração atual em `config.toml`.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                format!(
                    "Não foi possível criar diretório {}: {e}",
                    parent.display()
                )
            })?;
        }
        let body = toml::to_string_pretty(self)
            .map_err(|e| format!("Falha ao serializar config.toml: {e}"))?;
        fs::write(path, body)
            .map_err(|e| format!("Falha ao gravar {}: {e}", path.display()))
    }
}

/// Pasta padrão de dados/configuração por SO (`%APPDATA%\clima-tray` / `~/.config/clima-tray`).
pub fn app_config_dir() -> PathBuf {
    if let Some(proj) = ProjectDirs::from("", "", "clima-tray") {
        proj.config_dir().to_path_buf()
    } else {
        PathBuf::from(".")
    }
}

pub fn default_config_path() -> PathBuf {
    app_config_dir().join("config.toml")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_default_config_template() {
        let cfg = Config::parse_toml(DEFAULT_CONFIG_TOML).unwrap();
        assert_eq!(cfg.mode, LocationMode::AutoIp);
        assert_eq!(cfg.interval_minutes, 20);
        assert_eq!(cfg.units, Units::Celsius);
        assert_eq!(cfg.theme, ThemeMode::Auto);
    }

    #[test]
    fn parse_manual_config_and_clamp_interval() {
        let raw = r#"
mode = "manual"
latitude = -23.55
longitude = -46.63
city = "São Paulo"
interval_minutes = 5
units = "fahrenheit"
"#;
        let cfg = Config::parse_toml(raw).unwrap();
        assert_eq!(cfg.mode, LocationMode::Manual);
        assert_eq!(cfg.city.as_deref(), Some("São Paulo"));
        assert_eq!(cfg.effective_interval_minutes(), MIN_INTERVAL_MINUTES);
        assert_eq!(cfg.units, Units::Fahrenheit);
    }
}
