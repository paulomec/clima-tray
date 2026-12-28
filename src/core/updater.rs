use std::fs::File;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

pub const LATEST_RELEASE_PAGE_URL: &str =
    "https://github.com/paulomec/clima-tray/releases/latest";
const REPO_DOWNLOAD_BASE: &str =
    "https://github.com/paulomec/clima-tray/releases/download";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag: String,
    pub version: String,
    pub asset_name: String,
    pub download_url: String,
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

/// Consulta a última release pública via redirect de `/releases/latest` (sem o limite de
/// 60 req/h / erro 403 da API REST do GitHub).
pub fn check_latest_release(
    _agent: &ureq::Agent,
    current_version: &str,
) -> Result<Option<ReleaseInfo>, String> {
    let no_redirect = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(Duration::from_secs(7))
        .timeout_read(Duration::from_secs(7))
        .user_agent(&format!("clima-tray/{current_version}"))
        .build();

    let resp = no_redirect
        .get(LATEST_RELEASE_PAGE_URL)
        .call()
        .map_err(|e| format!("Falha ao verificar atualização no GitHub: {e}"))?;

    let location = resp
        .header("location")
        .ok_or_else(|| "GitHub não retornou redirecionamento para a última release.".to_string())?;

    parse_release_from_url(location, current_version)
}

fn parse_release_from_url(location: &str, current_version: &str) -> Result<Option<ReleaseInfo>, String> {
    let tag = location
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .ok_or_else(|| format!("URL de release inesperada: {location}"))?
        .to_string();

    let latest_version = tag
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .to_string();

    if !is_newer_version(current_version, &latest_version) {
        return Ok(None);
    }

    let asset_name = format!("clima-tray-setup-v{latest_version}.exe");
    let download_url = format!("{REPO_DOWNLOAD_BASE}/{tag}/{asset_name}");

    Ok(Some(ReleaseInfo {
        tag,
        version: latest_version,
        asset_name,
        download_url,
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
    fn parses_release_redirect_url() {
        let url = "https://github.com/paulomec/clima-tray/releases/tag/v0.1.8";
        let info = parse_release_from_url(url, "0.1.7").unwrap().unwrap();
        assert_eq!(info.version, "0.1.8");
        assert_eq!(info.asset_name, "clima-tray-setup-v0.1.8.exe");
        assert_eq!(
            info.download_url,
            "https://github.com/paulomec/clima-tray/releases/download/v0.1.8/clima-tray-setup-v0.1.8.exe"
        );

        let none = parse_release_from_url(url, "0.1.8").unwrap();
        assert!(none.is_none());
    }
}
