//! Gerenciamento de inicialização automática apenas no escopo do usuário (sem privilégios de admin).

#[cfg(windows)]
mod win {
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
    };

    const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const VALUE_NAME: &str = "ClimaTray";

    /// Retorna `true` se o valor `ClimaTray` existir em `HKCU\...\Run`.
    pub fn is_enabled() -> bool {
        unsafe {
            let mut hkey: HKEY = null_mut();
            let subkey = to_wide(RUN_SUBKEY);
            if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
                return false;
            }
            let name = to_wide(VALUE_NAME);
            let mut value_type: u32 = 0;
            let mut data_len: u32 = 0;
            let status = RegQueryValueExW(
                hkey,
                name.as_ptr(),
                null(),
                &mut value_type,
                null_mut(),
                &mut data_len,
            );
            RegCloseKey(hkey);
            status == 0 && value_type == REG_SZ && data_len > 0
        }
    }

    /// Ativa ou remove o autostart em `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
    pub fn set_enabled(enabled: bool) -> Result<(), String> {
        unsafe {
            let mut hkey: HKEY = null_mut();
            let subkey = to_wide(RUN_SUBKEY);
            let status = RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            );
            if status != 0 {
                return Err(format!("Falha ao abrir chave Run do usuário (erro {status})."));
            }

            let name = to_wide(VALUE_NAME);
            let result = if enabled {
                let exe_path = std::env::current_exe()
                    .map_err(|e| format!("Falha ao obter caminho do executável: {e}"))?;
                let quoted = format!("\"{}\"", exe_path.display());
                let wide = to_wide(&quoted);
                let bytes_len = (wide.len() * 2) as u32;
                let st = RegSetValueExW(
                    hkey,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    wide.as_ptr().cast::<u8>(),
                    bytes_len,
                );
                if st == 0 {
                    Ok(())
                } else {
                    Err(format!("Falha ao gravar autostart no Registro (erro {st})."))
                }
            } else {
                let st = RegDeleteValueW(hkey, name.as_ptr());
                // ERROR_FILE_NOT_FOUND (2) significa que já está desativado.
                if st == 0 || st == 2 {
                    Ok(())
                } else {
                    Err(format!("Falha ao remover autostart do Registro (erro {st})."))
                }
            };

            RegCloseKey(hkey);
            result
        }
    }

    pub fn toggle() -> Result<bool, String> {
        let next = !is_enabled();
        set_enabled(next)?;
        Ok(next)
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
}

#[cfg(windows)]
pub use win::{is_enabled, toggle};

#[cfg(not(windows))]
pub fn is_enabled() -> bool {
    false
}

#[cfg(not(windows))]
pub fn toggle() -> Result<bool, String> {
    Err("Autostart (.desktop) será habilitado na Etapa 5 (Linux/KDE).".to_string())
}
