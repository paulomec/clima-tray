# SETUP: Weather Tray (`weather-tray`)

## 1. Pré-requisitos

- **Sistema operacional:** Windows 10 Pro 22H2 (Build 19045, 64 bits).
- **Gerenciador de pacotes:** `winget` *(já verificado disponível localmente: `v1.30.320`)*.
- **Toolchain Rust + MSVC Build Tools:** instalados e validados localmente:
  - **Rust (`rustup`):** `rustc 1.101.0` / `cargo 1.101.0` (`stable-x86_64-pc-windows-msvc`).
  - **Microsoft C++ Build Tools:** VS 2022 Build Tools (`VC\Tools\MSVC\14.41.34120`).
- **Inno Setup 6:** instalado para empacotamento (`installer/build-installer.ps1` → `dist/clima-tray-setup-vX.Y.Z.exe`).
- **Git & GitHub CLI (`gh`):** disponíveis e autenticados no ambiente.
- *(Opcional — para futura compilação no Bazzite KDE / Linux):* Rust toolchain Linux (`cargo` + `pkg-config` + `dbus` — **não** exige GTK3 usando a feature `ksni`).

---

## 2. Instalação e Configuração Inicial

### 2.1. Instalar Build Tools e Rust (Windows PowerShell)

```powershell
# 1. Instalar Microsoft C++ Build Tools (pode exigir elevação / UAC)
winget install --id Microsoft.VisualStudio.2022.BuildTools --override "--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"

# 2. Instalar Rustup (toolchain stable MSVC)
winget install --id Rustlang.Rustup
```

Após instalar, **feche e reabra o terminal** para carregar `%USERPROFILE%\.cargo\bin` no `PATH` e confirme:

```powershell
rustup default stable-msvc
rustc --version
cargo --version
```

### 2.2. Estrutura Atual do Repositório

```text
clima-tray/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── AGENTS.md
├── .gitignore
├── assets/
│   ├── app.ico             # Ícone multi-resolução (16–256 px)
│   ├── banner.jpg
│   ├── screenshot-popup.png
│   ├── ram-comparison.svg
│   ├── api-budget.svg
│   ├── Inter-Medium.ttf    # Fonte geométrica embutida (67 KB, SIL OFL)
│   └── icons/              # 9 ícones Microsoft Fluent UI Emoji 3D (64×64 PNG, MIT)
├── installer/
│   ├── clima-tray.iss      # Script Inno Setup 6 (PT-BR, sem UAC)
│   └── build-installer.ps1 # Build release + instalador em dist/
├── docs/
│   ├── SPEC.md
│   ├── SETUP.md
│   ├── HANDOFF.md
│   └── ROADMAP.md
└── src/
    ├── main.rs             # entrypoint + CLI (--dump, --preview, --tray-only, --offline)
    ├── core/
    │   ├── mod.rs
    │   ├── config.rs       # config.toml (auto_ip/manual, intervalo, unidades, tema, offset_x, auto_update)
    │   ├── location.rs     # ipwho.is + cache 24h
    │   ├── weather.rs      # Open-Meteo (ureq + rustls)
    │   ├── cache.rs        # cache.json local (gravação atômica)
    │   ├── renderer.rs     # Fluent 3D (`png`) + `Inter Medium` (`ab_glyph`) + rounded cards
    │   └── updater.rs      # Auto-updater via redirect 302 de /releases/latest
    ├── platform/
    │   ├── mod.rs
    │   ├── taskbar_widget.rs # Widget WS_CHILD real em Shell_TrayWnd (sem flicker)
    │   ├── theme.rs        # detecção barra clara/escura
    │   ├── autostart.rs    # HKCU\...\Run\ClimaTray
    │   └── tray.rs         # fallback tray-icon (--tray-only / futuro Linux ksni)
    └── popup/
        ├── mod.rs
        ├── win32.rs        # popup compacto on-demand
        └── settings_win32.rs # janela nativa de Configurações (on-demand)
```

### 2.3. Perfil de Release Enxuto (`Cargo.toml` — referência)

Ao criar o projeto, configure o perfil release para binário pequeno e inicialização rápida:

```toml
[profile.release]
opt-level = "z"
lto = true
codegen-units = 1
strip = true
panic = "abort"
```

*(Nota: em apps GUI/tray no Windows, adicionar `#![windows_subsystem = "windows"]` em `main.rs` apenas em builds release ou após os testes CLI para não abrir janela de console preta em segundo plano.)*

---

## 3. Teste Mínimo de Validação ("Sanity Check")

Antes de iniciar a implementação da Etapa 1, valide que a toolchain Rust e as duas APIs públicas respondem sem erros:

```powershell
# 1. Toolchain Rust ok
rustc --version; cargo --version

# 2. API de geolocalização por IP (ipwho.is — HTTPS, sem key)
Invoke-RestMethod "https://ipwho.is/" | Select-Object success, ip, city, region_code, latitude, longitude

# 3. API de previsão do tempo (Open-Meteo — HTTPS, sem key; ex.: SP)
Invoke-RestMethod "https://api.open-meteo.com/v1/forecast?latitude=-23.5505&longitude=-46.6333&current=temperature_2m,apparent_temperature,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=5" | ConvertTo-Json -Depth 3
```

**Critério de sucesso do Sanity Check:**
- `rustc` e `cargo` retornam versão `stable`.
- `ipwho.is` retorna `success: True` com `city`, `latitude` e `longitude`.
- `api.open-meteo.com` retorna JSON com blocos `current` e `daily`.
