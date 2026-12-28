use std::fs::File;
use std::io;
use std::path::PathBuf;

use serde::Deserialize;

pub const LATEST_RELEASE_API_URL: &str =
    "https://api.github.com/repos/paulomec/clima-tray/releases/latest";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag: String,
    pub version: String,
    pub asset_name: String,
    pub download_url: String,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

/// Verifica se `latest` é uma versão semver estritamente maior que `current`.
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    let parse = |v: &str| -> (u32, u32, u32) {
        let trimmed = v.trim().trim_start_matches('v').trim_start_matches('V');
        let mut parts = trimmed.split('.');
        let major = parts
            .next()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);
        let minor = parts
            .next()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);
        let patch = parts
            .next()
            .and_then(|s| s.split('-').next())
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);
        (major, minor, patch)
    };
    parse(latest) > parse(current)
}

/// Consulta a última release pública no GitHub e retorna `Some(ReleaseInfo)` se houver update.
pub fn check_latest_release(
    agent: &ureq::Agent,
    current_version: &str,
) -> Result<Option<ReleaseInfo>, String> {
    let body = agent
        .get(LATEST_RELEASE_API_URL)
        .set("Accept", "application/vnd.github+json")
        .set("User-Agent", &format!("clima-tray/{current_version}"))
        .call()
        .map_err(|e| format!("Falha ao consultar GitHub Releases: {e}"))?
        .into_string()
        .map_err(|e| format!("Falha ao ler resposta do GitHub: {e}"))?;

    parse_release_response(&body, current_version)
}

fn parse_release_response(body: &str, current_version: &str) -> Result<Option<ReleaseInfo>, String> {
    let rel: GithubRelease = serde_json::from_str(body)
        .map_err(|e| format!("JSON inválido do GitHub Releases: {e}"))?;

    let latest_version = rel
        .tag_name
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .to_string();

    if !is_newer_version(current_version, &latest_version) {
        return Ok(None);
    }

    let asset = rel
        .assets
        .into_iter()
        .find(|a| a.name.starts_with("clima-tray-setup-") && a.name.ends_with(".exe"))
        .ok_or_else(|| {
            format!(
                "Release {} encontrada, mas sem instalador .exe anexado.",
                rel.tag_name
            )
        })?;

    Ok(Some(ReleaseInfo {
        tag: rel.tag_name,
        version: latest_version,
        asset_name: asset.name,
        download_url: asset.browser_download_url,
    }))
}

/// Baixa o instalador da nova versão para `%TEMP%` e executa atualização silenciosa
/// com reinício automático do `clima-tray.exe`.
#[cfg(windows)]
pub fn download_and_launch_update(
    agent: &ureq::Agent,
    release: &ReleaseInfo,
) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let temp_path: PathBuf = std::env::temp_dir().join(&release.asset_name);
    let resp = agent
        .get(&release.download_url)
        .set("User-Agent", "clima-tray-updater")
        .call()
        .map_err(|e| format!("Falha ao baixar {}: {e}", release.asset_name))?;

    let mut file = File::create(&temp_path)
        .map_err(|e| format!("Falha ao criar arquivo temporário: {e}"))?;
    let mut reader = resp.into_reader();
    io::copy(&mut reader, &mut file)
        .map_err(|e| format!("Falha ao gravar instalador: {e}"))?;
    drop(file);

    let exe_path = std::env::current_exe()
        .map_err(|e| format!("Falha ao obter caminho atual do executável: {e}"))?;

    // Executa o instalador silencioso em um shell oculto e relança o app assim que terminar.
    let ps_cmd = format!(
        "Start-Process -FilePath '{}' -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/CLOSEAPPLICATIONS','/FORCECLOSEAPPLICATIONS' -Wait; Start-Process -FilePath '{}'",
        temp_path.display().to_string().replace('\'', "''"),
        exe_path.display().to_string().replace('\'', "''"),
    );

    Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps_cmd])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Falha ao iniciar atualização automática: {e}"))?;

    Ok(())
}

#[cfg(not(windows))]
pub fn download_and_launch_update(
    _agent: &ureq::Agent,
    _release: &ReleaseInfo,
) -> Result<(), String> {
    Err("Atualização automática via instalador disponível apenas no Windows.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_versions_correctly() {
        assert!(is_newer_version("0.1.3", "v0.1.4"));
        assert!(is_newer_version("0.1.9", "0.2.0"));
        assert!(is_newer_version("0.9.0", "1.0.0"));
        assert!(!is_newer_version("0.1.3", "v0.1.3"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
    }

    #[test]
    fn parses_github_release_asset() {
        let json = r#"{
            "tag_name": "v0.1.4",
            "assets": [
                {
                    "name": "clima-tray-setup-v0.1.4.exe",
                    "browser_download_url": "https://github.com/paulomec/clima-tray/releases/download/v0.1.4/clima-tray-setup-v0.1.4.exe"
                }
            ]
        }"#;
        let info = parse_release_response(json, "0.1.3").unwrap().unwrap();
        assert_eq!(info.version, "0.1.4");
        assert_eq!(info.asset_name, "clima-tray-setup-v0.1.4.exe");

        let none = parse_release_response(json, "0.1.4").unwrap();
        assert!(none.is_none());
    }
}
