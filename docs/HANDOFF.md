# HANDOFF: Weather Tray (`weather-tray`)

> **Status atual:** MVP Windows 10/11 **concluído e publicado (`v0.1.10`)**. Este documento é mantido como registro histórico da partida inicial — consulte [README.md](../README.md) e [docs/ROADMAP.md](ROADMAP.md) para o estado atual e próximos passos.
> Documento autocontido para iniciar a implementação em **Antigravity**, **OpenCode** ou execução manual.
> Para criar o repositório inicial em `d:\PAULO\Projetos\`, acione `/bot-criador-de-projetos` apontando para este arquivo, o `SPEC.md` e o `SETUP.md`.

## Contexto Rápido
Widget minimalista de previsão do tempo para a área de notificação (System Tray) do **Windows 10 Pro 22H2** (Build 19045), substituindo o *"Notícias e interesses"* nativo (~690 MB com `msedgewebview2.exe`). O alvo é **< 20 MB de RAM em idle**, ~0% CPU, zero WebView2/Chromium, fácil inicialização com Windows e desinstalação simples, já arquitetado para portabilidade futura ao **Linux (Bazzite KDE / Wayland)**.

## Decisões já Fechadas
- **Integração:** System Tray nativo (`tray-icon`: `Shell_NotifyIconW` no Win10; feature `ksni` sobre D-Bus **sem GTK** no Linux/KDE).
- **Stack:** **Rust** (`ureq` + `rustls` síncrono sem Tokio, `serde`/`serde_json`, `toml`, `directories`, renderização RGBA em memória com `tiny-skia` ou `image` + `ab_glyph`).
- **API de clima:** **Open-Meteo** (sem API key, polling a cada **20 min**, cache local em `cache.json`, crédito CC BY 4.0 visível no popup).
- **Localização:** **Autodetecção por IP** via **`ipwho.is`** (HTTPS, sem API key, cacheada com **TTL de 24 h**) com override manual opcional em `config.toml`.
- **Ícone na bandeja:** **Ícone da condição + temperatura atual lado a lado**, com contraste automático para barra escura/clara do Windows.
- **Popup:** **On-demand** — criado **somente ao clicar** e destruído ao perder foco/`Esc`, exibindo previsão das próximas horas e próximos 5 dias.
- **Autostart / Desinstalação:** toggle via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\WeatherTray` (Windows); sem serviços nem instalador pesado.

## Limites da v1 e Armadilhas a Evitar
- **Fora da v1:** notícias/feeds, anúncios, radar animado, múltiplas cidades, Windows Location Services e instalador MSI.
- **Toolchain ausente hoje:** `rustc`/`cargo` ainda não estão instalados no PATH global do PC (`winget` v1.30.320 disponível) — rodar o `SETUP.md` primeiro.
- **Armadilha visual (CRÍTICA):** `Shell_NotifyIconW` no Windows 10 pode **espremer** um bitmap retangular (`ícone + temp`) para um quadrado (`16×16`/`24×24`). Validar legibilidade real na Etapa 2 em escala 100%/125%/150% antes de fechar o layout do ícone.
- **Tooltip de 128 chars:** `NOTIFYICONDATAW.szTip` trunca em 128 `WCHAR`s; formatar conciso (`Cidade • Cond. • Mín–Máx • Sens.`).
- **Sem Tokio / sem WebView2:** manter HTTP síncrono em thread worker dedicada para preservar RAM < 20 MB e binário ~3–8 MB.
- **Evitar vazamento no popup:** após abrir e fechar o popup várias vezes, confirmar no Gerenciador de Tarefas que a RAM volta para < 20 MB.
- **Cuidar de `explorer.exe` restart:** testar `TaskbarCreated` encerrando/reiniciando o Explorer.

## Estrutura de Arquivos Sugerida
```text
weather-tray/
├── Cargo.toml
├── README.md
├── AGENTS.md
├── .gitignore
├── assets/font.ttf
├── docs/
│   ├── SPEC.md
│   ├── SETUP.md
│   └── HANDOFF.md
└── src/
    ├── main.rs
    ├── core/       # config.rs, location.rs, weather.rs, cache.rs, renderer.rs
    ├── platform/   # tray.rs, theme.rs, autostart.rs
    └── popup/      # mod.rs, win32.rs (on-demand)
```

## Ordem Recomendada de Implementação (com Testes por Etapa)
1. **Ambiente (`SETUP.md`):** instalar MSVC Build Tools + Rustup, validar `rustc --version` e testar `ipwho.is` + `api.open-meteo.com`.
2. **Etapa 1 — Core CLI:** `config.rs`, `location.rs`, `weather.rs`, `cache.rs`. Aceite: `cargo run -- --dump` exibe clima real e reuso de cache funciona offline.
3. **Etapa 2 — Tray + Ícone dinâmico + Tooltip:** `tray-icon` + `theme.rs` + `renderer.rs`. Aceite: ícone legível na bandeja, sobrevive a restart do `explorer.exe`, tooltip ≤ 128 chars, RAM idle **< 20 MB**.
4. **Etapa 3 — Worker 20 min + Popup On-Demand:** polling + menu de contexto + popup ao clicar (próximas horas, 5 dias e crédito Open-Meteo). Aceite: abre < 150 ms, fecha ao perder foco/`Esc`, RAM volta a **< 20 MB** após fechar e zero `msedgewebview2.exe`.
5. **Etapa 4 — Autostart + Release:** toggle `HKCU\...\Run`, opção abrir `config.toml`, `cargo build --release` (~3–8 MB, sem janela console) e teste de desinstalação limpa.
6. **Etapa 5 — Linux / Bazzite KDE (futura):** validar compilação com feature `ksni`.

## Prompt Inicial (Antigravity / OpenCode)
```text
Leia AGENTS.md, docs/SPEC.md, docs/SETUP.md e docs/HANDOFF.md.
Execute primeiro o sanity check do docs/SETUP.md (se Rust/MSVC não estiverem instalados, me avise os comandos exatos antes de instalar). Em seguida, implemente a Etapa 1 (core CLI com config, ipwho.is com cache 24h, Open-Meteo e cache.json) e valide com `cargo run -- --dump` antes de avançar para o tray.
```
