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
  <img src="https://img.shields.io/badge/RAM_Idle-11.65_MB-3FB950?style=for-the-badge" alt="RAM Idle 11.65 MB" />
  <img src="https://img.shields.io/badge/Bin%C3%A1rio-2.01_MB-1F6FEB?style=for-the-badge" alt="Binário 2.01 MB" />
  <img src="https://img.shields.io/badge/WebView2-Zero-6E7681?style=for-the-badge" alt="Zero WebView2" />
  <img src="https://img.shields.io/badge/Dados-Open--Meteo_(CC_BY_4.0)-A371F7?style=for-the-badge" alt="Open-Meteo CC BY 4.0" />
  <img src="https://img.shields.io/badge/Status-MVP_Windows_Pronto-2EA043?style=for-the-badge" alt="MVP Windows Pronto" />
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
| 🌡️ **Widget na barra de tarefas** | Ícone **Microsoft Fluent UI Emoji 3D** + temperatura em **`Inter Medium`** encostados à esquerda da seta `^` via Win32 GDI (`UpdateLayeredWindow`), com contraste automático claro/escuro e suporte a DPI 100%/125%/150%. |
| 💬 **Tooltip conciso (≤ 128 chars)** | Cidade, condição, mínima/máxima do dia e sensação térmica respeitando o limite Win32 de `szTip` (128 `WCHAR`s). |
| 🪟 **Popup sob demanda** | Criado **apenas ao clicar** e completamente destruído ao perder foco ou pressionar `Esc` (0 MB extras em idle). |
| 📍 **Localização sem API key** | Autodetecção por IP via `ipwho.is` (cacheada por **24 h**) com override manual opcional em `config.toml`. |
| 💾 **Cache local resiliente** | `cache.json` gravado de forma atômica (`.tmp` + rename) para abrir rápido e funcionar em modo offline. |
| 🚀 **Instalação e remoção limpas** | Sem `Program Files`, sem serviços do Windows e autostart apenas via `HKCU\...\Run`. |

---

## 📸 Preview Real (Windows 10)

<p align="center">
  <img src="assets/screenshot-popup.png" alt="Clima Tray rodando na barra de tarefas do Windows 10 com popup sob demanda aberto" width="520" />
</p>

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
│   ├── app.ico             # Ícone multi-resolução (16–256 px) do app e instalador
│   ├── banner.jpg          # Banner do repositório
│   ├── screenshot-popup.png # Screenshot real no Windows 10 (widget + popup)
│   ├── ram-comparison.svg  # Gráfico de consumo de RAM em idle
│   ├── api-budget.svg      # Gráfico de uso das APIs gratuitas
│   ├── Inter-Medium.ttf    # Fonte geométrica embutida (67 KB, SIL OFL)
│   └── icons/              # 9 ícones Microsoft Fluent UI Emoji 3D (64×64 PNG, MIT)
├── installer/
│   ├── clima-tray.iss      # Script Inno Setup 6 (PT-BR, sem UAC, desinstalador nativo)
│   └── build-installer.ps1 # Gera release + instalador em dist/
├── docs/
│   ├── SPEC.md             # Especificação técnica completa
│   ├── SETUP.md            # Pré-requisitos, toolchain e sanity check
│   └── HANDOFF.md          # Decisões fechadas e guia de execução
├── src/
│   ├── main.rs             # Entrypoint + CLI (--dump, --preview, --tray-only, --offline)
│   ├── core/
│   │   ├── mod.rs          # Orquestração load_weather() e cliente HTTP síncrono
│   │   ├── config.rs       # config.toml (auto_ip/manual, intervalo 15–30 min, unidades, tema, layout)
│   │   ├── location.rs     # ipwho.is + cache 24h + override manual
│   │   ├── weather.rs      # Open-Meteo + mapeamento WMO + format_tooltip (≤128 UTF-16)
│   │   ├── cache.rs        # cache.json com gravação atômica (.tmp + rename)
│   │   └── renderer.rs     # Decodificação Fluent 3D (`png`) + texto `Inter Medium` (`ab_glyph`)
│   ├── platform/
│   │   ├── mod.rs
│   │   ├── autostart.rs    # Toggle Iniciar com o Windows (HKCU\...\Run)
│   │   ├── taskbar_widget.rs # Widget Win32 GDI layered encostado à esquerda da bandeja
│   │   ├── theme.rs        # Leitura de SystemUsesLightTheme no Registro do Windows
│   │   └── tray.rs         # Backend tray-icon (fallback --tray-only / futuro Linux ksni)
│   └── popup/
│       ├── mod.rs
│       └── win32.rs        # Popup compacto on-demand (criado ao clicar, destruído ao perder foco/Esc)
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
| **System Tray / Widget** | Win32 GDI (`windows-sys`) + `tray-icon 0.29` | Widget encostado na taskbar no Windows; feature `ksni` (sem GTK) no Linux/KDE. |
| **Ícones & Tipografia** | `png 0.18` + `ab_glyph 0.2` | 9 ícones **Fluent UI Emoji 3D (MIT)** + fonte **`Inter Medium` (SIL OFL)** embutidos. |
| **Popup** | Win32 GDI on-demand *(Etapa 3)* | Criado ao clicar e destruído ao fechar, mantendo RAM < 20 MB. |

---

## 🚀 Como Executar

### Pré-requisitos
Consulte [docs/SETUP.md](docs/SETUP.md) para detalhes de instalação no Windows 10 (`Visual Studio 2022 Build Tools` com C++ e `Rustup` `stable-msvc`).

### Medições Reais (Build Release — Etapa 4 / MVP v1)

| Métrica | Valor Medido | Meta da SPEC |
| :--- | :---: | :---: |
| **Binário (`clima-tray.exe`)** | **`2,01 MB`** | ~3–8 MB |
| **RAM em idle (Working Set)** | **`11,65 MB`** | < 20 MB |
| **RAM privada (Private Bytes)** | **`2,51 MB`** | — |
| **Processos filhos (`msedgewebview2`)** | **`0`** | `0` |
| **CPU em idle** | **`~0%`** | ~0% |

### Instalação (Windows 10 — sem privilégios de admin)

Baixe **`clima-tray-setup-v0.1.0.exe`** na aba [**Releases**](https://github.com/paulomec/clima-tray/releases/latest) e execute:
- Instala em `%LOCALAPPDATA%\Programs\clima-tray\` (sem prompt UAC).
- Cria atalho opcional no Menu Iniciar e opção **Iniciar com o Windows** (`HKCU\...\Run\ClimaTray`).
- **Desinstalação limpa:** vá em *Configurações → Aplicativos → Clima Tray → Desinstalar* (pergunta ao final se deseja remover também `%APPDATA%\clima-tray`).

Para gerar o instalador localmente (requer Inno Setup 6):
```powershell
powershell -ExecutionPolicy Bypass -File installer\build-installer.ps1
```

### Comandos (desenvolvimento)

```powershell
# Rodar widget na barra de tarefas (padrão no Windows)
.\target\release\clima-tray.exe

# Modo alternativo apenas na área de notificação (System Tray)
cargo run -- --tray-only

# Gerar previews BMP em target/preview/
cargo run -- --preview

# Rodar testes unitários (9 testes)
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
    E1 --> E2["✅ Etapa 2\nWidget + Ícones + Fonte"]
    E2 --> E3["✅ Etapa 3\nPolling + Popup"]
    E3 --> E4["✅ Etapa 4\nAutostart + Release"]
    E4 --> E5["🐧 Etapa 5\nLinux / Bazzite KDE (futura)"]

    classDef done fill:#238636,stroke:#3fb950,color:#ffffff,stroke-width:2px;
    classDef todo fill:#21262d,stroke:#6e7681,color:#c9d1d9,stroke-width:1.5px;

    class E0,E1,E2,E3,E4 done;
    class E5 todo;
```

- [x] **Setup & Sanity Check:** MSVC Build Tools + Rustup (`1.101.0`) e APIs `ipwho.is` / Open-Meteo validadas ([docs/SETUP.md](docs/SETUP.md)).
- [x] **Etapa 1 — Core CLI:** `config.rs`, `location.rs`, `weather.rs`, `cache.rs`, validação online/cache/offline.
- [x] **Etapa 2 — Widget na Barra de Tarefas + Ícones + Fonte:** widget Win32 GDI encostado à esquerda da bandeja (`HWND_TOPMOST`), ícones **Fluent UI Emoji 3D**, fonte **`Inter Medium` (`ab_glyph`)**, tema claro/escuro e `TaskbarCreated`.
- [x] **Etapa 3 — Polling & Popup On-Demand:** worker thread de 20 min, popup arredondado criado ao clicar e destruído ao perder foco/`Esc`, próximas 6 h, 5 dias, crédito CC BY 4.0 e **`11,65 MB` RAM / `0` processos filhos**.
- [x] **Etapa 4 — Autostart & Release:** toggle *Iniciar com o Windows* (`HKCU\...\Run\ClimaTray`), botão *Abrir config.toml*, build release sem janela de console (`2,01 MB`).
- [ ] **Etapa 5 — Linux / Bazzite KDE (futura):** compilação condicional com `tray-icon` feature `ksni` (sem GTK) quando houver ambiente Linux disponível.

---

## 🛠️ Lição Técnica — Widget `WS_CHILD` sem flicker no Windows

Para referência em futuros utilitários de barra de tarefas no Windows 10/11, a forma correta de embutir um widget visual ao lado da bandeja **sem flicker, sem `HWND_TOPMOST` e sem sobrepor menus/tela cheia** é:

1. **Criar em 2 passos** (o Windows bloqueia `CreateWindowExW(WS_CHILD)` direto com pai cross-process):
   - `CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, ..., WS_POPUP, ..., null_mut())`
   - `SetParent(hwnd, shell_tray_wnd)`
   - `SetWindowLongPtrW(hwnd, GWL_STYLE, WS_CHILD | WS_CLIPSIBLINGS)`
2. **Converter coordenadas de tela para cliente** da barra via `ScreenToClient(shell_tray_wnd, &pt)` antes de chamar `UpdateLayeredWindow` e `SetWindowPos(hwnd, HWND_TOP, ...)`.
3. **Evitar `GWLP_HWNDPARENT` e `HWND_TOPMOST`:** como o widget é filho real de `Shell_TrayWnd`, menus sempre aparecem por cima, o clique na barra não causa flicker e o comportamento da barra de tarefas permanece 100% nativo.
4. **Proteções complementares:** usar guarda `menu_open` durante `TrackPopupMenu`, `is_fullscreen_active()` (`GetForegroundWindow` + `GetMonitorInfoW`) e `EnumWindows` + `EnumChildWindows(Shell_TrayWnd)` com `offset_x` configurável para evitar colisão com outros widgets.
5. **Auto-updater sem HTTP 403:** consultar o redirecionamento `302` de `https://github.com/<owner>/<repo>/releases/latest` em vez da API REST (`api.github.com`, limitada a 60 req/h por IP).

---

## 🚀 Próximas Melhorias

Algumas ideias planejadas para versões futuras (lista completa em [docs/ROADMAP.md](docs/ROADMAP.md)):

- 🔎 **Busca de cidade por nome** via Open-Meteo Geocoding API (sem precisar procurar latitude/longitude).
- 🏙️ **Múltiplas cidades favoritas** com troca rápida no popup.
- 🖱️ **Arrastar com `Ctrl + clique`** para posicionar o widget diretamente na barra de tarefas (especialmente útil no Windows 11).
- 🔐 **Verificação SHA-256** no auto-updater antes de executar a atualização silenciosa.
- ⚙️ **GitHub Actions (CI/CD)** para testar, gerar o instalador e publicar Releases automaticamente por tag.
- 🐧 **Porte para Linux / Bazzite KDE** (Etapa 5) via `ksni` sobre D-Bus, sem GTK.

---

## 📄 Documentação

- [docs/SPEC.md](docs/SPEC.md) — Requisitos, restrições críticas e critérios de aceite.
- [docs/SETUP.md](docs/SETUP.md) — Guia de ambiente e sanity check.
- [docs/HANDOFF.md](docs/HANDOFF.md) — Decisões arquiteturais e ordem de execução.
- [docs/ROADMAP.md](docs/ROADMAP.md) — Backlog completo de melhorias futuras.

---

## 🙏 Créditos

- **Dados meteorológicos:** [Open-Meteo](https://open-meteo.com/) — licença **CC BY 4.0**.
- **Geolocalização por IP:** [ipwho.is](https://ipwho.is/) — HTTPS sem chave de API.
- **Ícones climáticos:** [Microsoft Fluent UI Emoji](https://github.com/microsoft/fluentui-emoji) — licença **MIT**.
- **Tipografia:** [Inter](https://github.com/rsms/inter) — licença **SIL OFL**.
