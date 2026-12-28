# SETUP: Weather Tray (`weather-tray`)

## 1. Pré-requisitos

- **Sistema operacional:** Windows 10 Pro 22H2 (Build 19045, 64 bits).
- **Gerenciador de pacotes:** `winget` *(já verificado disponível localmente: `v1.30.320`)*.
- **Toolchain Rust + MSVC Build Tools:** *Atualmente `rustc` e `cargo` **não** estão instalados no PATH global deste PC (verificado em 2026-12-28).* Será necessário instalar:
  - **Rust (`rustup`):** toolchain `stable-x86_64-pc-windows-msvc`.
  - **Microsoft C++ Build Tools:** componente *Desktop development with C++* (MSVC + Windows 10/11 SDK) exigido pelo target MSVC no Windows.
- **Git:** já disponível no ambiente.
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

### 2.2. Estrutura de Pastas Sugerida (no repositório do projeto)

Criada posteriormente via `/bot-criador-de-projetos` em `d:\PAULO\Projetos\weather-tray\`:

```text
weather-tray/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── AGENTS.md
├── .gitignore
├── assets/
│   └── font.ttf            # fonte compacta bold (ex.: Inter / JetBrains Mono subset)
├── docs/
│   ├── SPEC.md
│   ├── SETUP.md
│   └── HANDOFF.md
└── src/
    ├── main.rs             # entrypoint + loop de eventos tray
    ├── core/
    │   ├── mod.rs
    │   ├── config.rs       # config.toml (auto_ip/manual, intervalo, unidades, tema)
    │   ├── location.rs     # ipwho.is + cache 24h
    │   ├── weather.rs      # Open-Meteo (ureq + rustls)
    │   ├── cache.rs        # cache.json local
    │   └── renderer.rs     # composição RGBA (ícone + temp lado a lado)
    ├── platform/
    │   ├── mod.rs
    │   ├── tray.rs         # tray-icon (Win32 / ksni Linux)
    │   ├── theme.rs        # detecção barra clara/escura
    │   └── autostart.rs    # HKCU\...\Run (Win) / .desktop (Linux)
    └── popup/
        ├── mod.rs
        └── win32.rs        # popup compacto on-demand (criado ao clicar, destruído ao fechar)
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
