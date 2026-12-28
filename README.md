# Clima Tray

Utilitário minimalista de previsão do tempo na bandeja do sistema (System Tray) para Windows 10 Pro 22H2, com arquitetura portável planejada para Linux (Bazzite KDE / Wayland).

## Objetivo
- Substituir o *"Notícias e interesses"* nativo do Windows 10 sem anúncios, feed ou `msedgewebview2.exe`.
- Manter consumo em idle abaixo de 20 MB de RAM e ~0% de CPU, com popup criado sob demanda e destruído ao fechar.
- Exibir ícone dinâmico da condição climática + temperatura atual na bandeja, tooltip conciso (≤ 128 chars) e previsão de horas/5 dias via Open-Meteo (CC BY 4.0) com localização automática via `ipwho.is` (cache de 24 h) e override manual opcional.

## Stack / Arquétipo
- **Tipo:** Genérico adaptado para Rust (Desktop System Tray Utility)
- **Tecnologias previstas:** Rust (`edition = "2021"`), `tray-icon` (Win32 `Shell_NotifyIconW`; futuro `ksni` sem GTK no Linux), `ureq` + `rustls` (síncrono, sem Tokio), `serde`/`serde_json`, `toml`, `directories`, renderização RGBA (`tiny-skia` ou `image` + `ab_glyph`), popup Win32 GDI on-demand.

## Estrutura Inicial
```text
clima-tray/
├── .agents/
│   └── skills/
├── .gitignore
├── AGENTS.md
├── Cargo.toml
├── README.md
├── assets/
│   └── .gitkeep            # fonte compacta bold (ex.: font.ttf)
├── docs/
│   ├── SPEC.md             # especificação técnica importada do pré-projeto
│   ├── SETUP.md            # pré-requisitos, toolchain e sanity check
│   └── HANDOFF.md          # decisões fechadas, armadilhas e ordem de execução
└── src/
    ├── main.rs
    ├── core/.gitkeep       # config, location, weather, cache, renderer
    ├── platform/.gitkeep   # tray, theme, autostart
    └── popup/.gitkeep      # mod.rs, win32.rs (on-demand)
```

## Como Começar
Consulte [docs/SETUP.md](docs/SETUP.md) para instalar os pré-requisitos no Windows 10 (`Visual Studio 2022 Build Tools` com C++ e `Rustup` `stable-msvc`) e executar o *sanity check* de toolchain + APIs (`ipwho.is` e Open-Meteo).

Comandos previstos após o setup:
```powershell
cargo run -- --dump     # Etapa 1: valida core CLI (IP + clima + cache)
cargo build --release   # Etapa 4: binário enxuto (~3–8 MB)
```

## Próximos Passos
- [ ] Instalar MSVC Build Tools e Rustup e validar o *sanity check* de [docs/SETUP.md](docs/SETUP.md).
- [ ] Etapa 1: implementar core CLI (`config`, `location`, `weather`, `cache`) e validar com `cargo run -- --dump`.
- [ ] Etapa 2: subir `tray-icon` + tema claro/escuro + `renderer` (validar legibilidade lado a lado em 100%/125%/150% e restart do `explorer.exe`).
- [ ] Etapa 3: polling de 20 min + menu de contexto + popup on-demand (crédito CC BY 4.0 Open-Meteo).
- [ ] Etapa 4: toggle de autostart (`HKCU\...\Run`), `config.toml`, build release e teste de desinstalação limpa.
- [ ] Etapa 5 (futura): validar compilação Linux/Bazzite KDE com feature `ksni`.
