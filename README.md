<p align="center">
  <img src="assets/banner.jpg" alt="Clima Tray — Widget minimalista de previsão do tempo na bandeja do sistema" width="100%" />
</p>

<h1 align="center">🌤️ Clima Tray</h1>

<p align="center">
  <strong>Widget minimalista de previsão do tempo na bandeja do sistema (System Tray)</strong><br/>
  Feito em <strong>Rust</strong> para Windows 10 Pro 22H2 — com portabilidade planejada para Linux (Bazzite KDE / Wayland).
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-2021-DEA584?style=for-the-badge&logo=rust&logoColor=white" alt="Rust 2021" />
  <img src="https://img.shields.io/badge/Windows_10-22H2-0078D4?style=for-the-badge&logo=windows&logoColor=white" alt="Windows 10 22H2" />
  <img src="https://img.shields.io/badge/Linux-Bazzite_KDE_(planejado)-1D99F3?style=for-the-badge&logo=linux&logoColor=white" alt="Linux Bazzite KDE planejado" />
  <img src="https://img.shields.io/badge/RAM_Idle-%3C_20_MB-3FB950?style=for-the-badge" alt="RAM Idle menor que 20 MB" />
  <img src="https://img.shields.io/badge/WebView2-Zero-6E7681?style=for-the-badge" alt="Zero WebView2" />
  <img src="https://img.shields.io/badge/Dados-Open--Meteo_(CC_BY_4.0)-A371F7?style=for-the-badge" alt="Open-Meteo CC BY 4.0" />
  <img src="https://img.shields.io/badge/Status-Etapa_1_Conclu%C3%ADda-2EA043?style=for-the-badge" alt="Etapa 1 Concluída" />
</p>

<p align="center">
  <a href="#-objetivo">Objetivo</a> •
  <a href="#-comparativo-de-recursos">Recursos</a> •
  <a href="#-arquitetura">Arquitetura</a> •
  <a href="#-stack-tecnológica">Stack</a> •
  <a href="#-como-executar">Como Executar</a> •
  <a href="#-roadmap">Roadmap</a> •
  <a href="#-créditos">Créditos</a>
</p>

---

## 🎯 Objetivo

Substituir o recurso nativo *"Notícias e interesses"* do Windows 10 (que consome **~690 MB de RAM** mesmo oculto com `SearchApp` + `7× msedgewebview2.exe`) por um utilitário próprio, limpo e sem anúncios:

| Recurso | Descrição |
| :--- | :--- |
| 🌡️ **Ícone dinâmico na bandeja** | Condição climática + temperatura atual renderizadas em memória RGBA, com contraste automático para barra clara/escura. |
| 💬 **Tooltip conciso (≤ 128 chars)** | Cidade, condição, mínima/máxima do dia e sensação térmica respeitando o limite Win32 de `szTip` (128 `WCHAR`s). |
| 🪟 **Popup sob demanda** | Criado **apenas ao clicar** e completamente destruído ao perder foco ou pressionar `Esc` (0 MB extras em idle). |
| 📍 **Localização sem API key** | Autodetecção por IP via `ipwho.is` (cacheada por **24 h**) com override manual opcional em `config.toml`. |
| 💾 **Cache local resiliente** | `cache.json` gravado de forma atômica (`.tmp` + rename) para abrir rápido e funcionar em modo offline. |
| 🚀 **Instalação e remoção limpas** | Sem `Program Files`, sem serviços do Windows e autostart apenas via `HKCU\...\Run`. |

---

## 📊 Comparativo de Recursos

<p align="center">
  <img src="assets/ram-comparison.svg" alt="Comparativo de consumo de RAM em idle: Notícias e interesses (~690 MB) vs clima-tray (meta < 20 MB)" width="100%" />
</p>

<p align="center">
  <img src="assets/api-budget.svg" alt="Orçamento diário de APIs gratuitas: ipwho.is 0,10% e Open-Meteo 0,72%" width="100%" />
</p>

---

## 🏗️ Arquitetura

O projeto separa um núcleo (`src/core/`) **100% agnóstico de sistema operacional** da camada fina de SO (`src/platform/`) e do popup sob demanda (`src/popup/`):

```mermaid
flowchart LR
    T["🖥️ Tray\n(Shell_NotifyIconW / ksni)"] -->|"clique esquerdo"| P["🪟 Popup On-Demand\n(cria → exibe → destrói)"]
    T -->|"clique direito"| M["📋 Menu de Contexto\n(Atualizar / Config / Autostart / Sair)"]
    W["⏱️ Worker Thread\n(Timer 20 min)"] -->|"1×/24h ou sem cache"| IP["📍 ipwho.is\n(HTTPS)"]
    W -->|"lat / lon"| OM["☁️ Open-Meteo API\n(HTTPS JSON)"]
    IP --> C["💾 Cache & Config\n(config.toml / cache.json)"]
    OM --> C
    C --> R["🎨 Renderer RGBA\n(ícone + temperatura)"]
    R -->|"ícone + tooltip ≤128"| T
    C --> P

    classDef tray fill:#1f6feb,stroke:#58a6ff,color:#ffffff,stroke-width:1.5px;
    classDef net fill:#8957e5,stroke:#d2a8ff,color:#ffffff,stroke-width:1.5px;
    classDef store fill:#238636,stroke:#3fb950,color:#ffffff,stroke-width:1.5px;
    classDef ui fill:#d29922,stroke:#e3b341,color:#ffffff,stroke-width:1.5px;

    class T,M tray;
    class IP,OM net;
    class C store;
    class P,R ui;
    class W tray;
```

### Estrutura do Repositório

```text
clima-tray/
├── assets/
│   ├── banner.jpg          # Banner do repositório
│   ├── ram-comparison.svg  # Gráfico de consumo de RAM em idle
│   └── api-budget.svg      # Gráfico de uso das APIs gratuitas
├── docs/
│   ├── SPEC.md             # Especificação técnica completa
│   ├── SETUP.md            # Pré-requisitos, toolchain e sanity check
│   └── HANDOFF.md          # Decisões fechadas e guia de execução
├── src/
│   ├── main.rs             # Entrypoint + CLI (--dump, --json, --force-refresh, --offline)
│   ├── core/
│   │   ├── mod.rs          # Orquestração load_weather() e cliente HTTP síncrono
│   │   ├── config.rs       # config.toml (auto_ip/manual, intervalo 15–30 min, unidades, tema)
│   │   ├── location.rs     # ipwho.is + cache 24h + override manual
│   │   ├── weather.rs      # Open-Meteo + mapeamento WMO + format_tooltip (≤128 UTF-16)
│   │   └── cache.rs        # cache.json com gravação atômica (.tmp + rename)
│   ├── platform/           # (Etapa 2+) tray.rs, theme.rs, autostart.rs
│   └── popup/              # (Etapa 3+) popup compacto on-demand
├── AGENTS.md
└── Cargo.toml              # Release: opt-level="z", lto=true, strip=true
```

---

## 🧰 Stack Tecnológica

| Camada | Escolha | Motivo |
| :--- | :--- | :--- |
| **Linguagem** | ![Rust](https://img.shields.io/badge/Rust_1.101+-DEA584?style=flat-square&logo=rust&logoColor=white) | Zero GC, baixo consumo de RAM e binário compacto (~3–8 MB). |
| **HTTP / TLS** | `ureq 2.12` + `rustls` | Síncrono e leve, **sem runtime Tokio** e sem depender de OpenSSL. |
| **Serialização / Config** | `serde` • `serde_json` • `toml` • `directories` | Tipagem segura e pastas padrão por SO (`%APPDATA%` / `~/.config`). |
| **System Tray** | `tray-icon` *(Etapa 2)* | `Shell_NotifyIconW` no Windows; feature `ksni` (sem GTK) no Linux/KDE. |
| **Renderização do Ícone** | `tiny-skia` / `image` + `ab_glyph` *(Etapa 2)* | Ícone + temperatura em RGBA com fonte *bold* embutida. |
| **Popup** | Win32 GDI on-demand *(Etapa 3)* | Criado ao clicar e destruído ao fechar, mantendo RAM < 20 MB. |

---

## 🚀 Como Executar

### Pré-requisitos
Consulte [docs/SETUP.md](docs/SETUP.md) para detalhes de instalação no Windows 10 (`Visual Studio 2022 Build Tools` com C++ e `Rustup` `stable-msvc`).

### Comandos (Etapa 1 — CLI)

```powershell
# Rodar testes unitários (8 testes)
cargo test

# Buscar clima real (salva config.toml e cache.json)
cargo run -- --dump

# Saída estruturada em JSON
cargo run -- --dump --json

# Ignorar TTL do cache de previsão
cargo run -- --dump --force-refresh

# Simular modo offline (usa o último cache válido)
cargo run -- --dump --force-refresh --offline
```

### Exemplo de Saída Real (`cargo run -- --dump`)

```text
Local:      Belo Horizonte, MG (-19.9208, -43.9378) [ipwho.is (online)]
Config:     C:\Users\<usuario>\AppData\Roaming\clima-tray\config\config.toml
Cache:      C:\Users\<usuario>\AppData\Roaming\clima-tray\config\cache.json [Open-Meteo (online)]

Atual:      32.6°C (Sens. 35.6°C) — Céu limpo (WMO 0) [dia]
Mín / Máx:  22.5°C / 34.6°C
Umidade:    36%
Vento:      9.8 km/h
Tooltip:    "Belo Horizonte, MG • Céu limpo • 23°–35° • Sens. 36°" (52 UTF-16 chars)

Próximas horas:
  11:00   31.9°C  chuva   0%  Céu limpo
  12:00   32.8°C  chuva   0%  Céu limpo
  13:00   33.9°C  chuva   3%  Céu limpo
  14:00   34.5°C  chuva   6%  Pred. limpo

Próximos 5 dias:
  2026-12-28    22° –   35°  Pred. limpo
  2026-12-29    22° –   34°  Pred. limpo
  2026-12-30    21° –   33°  Céu limpo
  2026-12-31    21° –   34°  Pred. limpo
  2027-01-01    22° –   35°  Céu limpo

Dados: Open-Meteo (CC BY 4.0) | Localização IP: ipwho.is
```

### Configuração (`config.toml`)

Gerado automaticamente na primeira execução:

```toml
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
```

---

## 🗺️ Roadmap

```mermaid
flowchart LR
    E0["✅ Setup\nRust + APIs"] --> E1["✅ Etapa 1\nCore CLI + Cache"]
    E1 --> E2["⏳ Etapa 2\nTray + Ícone + Tooltip"]
    E2 --> E3["📋 Etapa 3\nPolling + Popup"]
    E3 --> E4["📋 Etapa 4\nAutostart + Release"]
    E4 --> E5["🐧 Etapa 5\nLinux / Bazzite KDE"]

    classDef done fill:#238636,stroke:#3fb950,color:#ffffff,stroke-width:2px;
    classDef next fill:#d29922,stroke:#e3b341,color:#ffffff,stroke-width:2px;
    classDef todo fill:#21262d,stroke:#6e7681,color:#c9d1d9,stroke-width:1.5px;

    class E0,E1 done;
    class E2 next;
    class E3,E4,E5 todo;
```

- [x] **Setup & Sanity Check:** MSVC Build Tools + Rustup (`1.101.0`) e APIs `ipwho.is` / Open-Meteo validadas ([docs/SETUP.md](docs/SETUP.md)).
- [x] **Etapa 1 — Core CLI:** `config.rs`, `location.rs`, `weather.rs`, `cache.rs`, 8 testes unitários e validação online/cache/offline.
- [ ] **Etapa 2 — Tray + Ícone Dinâmico + Tooltip:** `tray-icon`, tema claro/escuro, validação visual em 100%/125%/150% e restart do `explorer.exe`.
- [ ] **Etapa 3 — Polling & Popup On-Demand:** worker thread de 20 min, menu de contexto e popup compacto com crédito CC BY 4.0.
- [ ] **Etapa 4 — Autostart & Release:** toggle `HKCU\...\Run`, abrir `config.toml`, build release (`~3–8 MB`) e desinstalação limpa.
- [ ] **Etapa 5 — Linux / Bazzite KDE (futura):** compilação condicional com `tray-icon` feature `ksni` (sem GTK).

---

## 📄 Documentação

- [docs/SPEC.md](docs/SPEC.md) — Requisitos, restrições críticas e critérios de aceite.
- [docs/SETUP.md](docs/SETUP.md) — Guia de ambiente e sanity check.
- [docs/HANDOFF.md](docs/HANDOFF.md) — Decisões arquiteturais e ordem de execução.

---

## 🙏 Créditos

- **Dados meteorológicos:** [Open-Meteo](https://open-meteo.com/) — licença **CC BY 4.0**.
- **Geolocalização por IP:** [ipwho.is](https://ipwho.is/) — HTTPS sem chave de API.
