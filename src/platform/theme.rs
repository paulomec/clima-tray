use crate::core::config::ThemeMode;
use crate::core::renderer::ResolvedTheme;

/// Resolve o tema efetivo do ícone na bandeja conforme `config.toml` e SO.
pub fn resolve_theme(mode: ThemeMode) -> ResolvedTheme {
    match mode {
        ThemeMode::Dark => ResolvedTheme::Dark,
        ThemeMode::Light => ResolvedTheme::Light,
        ThemeMode::Auto => detect_system_theme(),
    }
}

#[cfg(windows)]
fn detect_system_theme() -> ResolvedTheme {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
        REG_DWORD,
    };

    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        let subkey: Vec<u16> =
            "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
                .encode_utf16()
                .collect();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return ResolvedTheme::Dark;
        }

        let value_name: Vec<u16> = "SystemUsesLightTheme\0".encode_utf16().collect();
        let mut data: u32 = 0;
        let mut data_len: u32 = std::mem::size_of::<u32>() as u32;
        let mut value_type: u32 = 0;

        let status = RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            std::ptr::null(),
            &mut value_type,
            (&mut data as *mut u32).cast::<u8>(),
            &mut data_len,
        );
        RegCloseKey(hkey);

        if status == 0 && value_type == REG_DWORD && data == 1 {
            ResolvedTheme::Light
        } else {
            ResolvedTheme::Dark
        }
    }
}

#[cfg(not(windows))]
fn detect_system_theme() -> ResolvedTheme {
    ResolvedTheme::Dark
}
