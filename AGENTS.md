# AGENTS.md — Clima Tray

## Contexto do Projeto
Widget minimalista de previsão do tempo na bandeja do sistema (Windows 10 Pro 22H2 → futuro Bazzite KDE via `ksni`). Escrito em Rust, com meta de **< 20 MB de RAM em idle**, ~0% CPU, sem WebView2/Chromium e sem runtime Tokio. A especificação completa está em `docs/SPEC.md`, o guia de ambiente em `docs/SETUP.md` e o roteiro de execução em `docs/HANDOFF.md`.

## Convenções
- **Idioma:** PT-BR para documentação, comentários e mensagens de commit.
- **Arquitetura:** núcleo `src/core/` agnóstico de SO; camada fina de SO em `src/platform/`; popup criado apenas ao clicar e destruído ao perder foco/`Esc` em `src/popup/`.
- **Restrições críticas:** manter HTTP síncrono (`ureq` + `rustls`), respeitar limite de 128 `WCHAR`s no tooltip Win32 (`szTip`), validar aspecto visual do ícone (`ícone + temp`) em 100%/125%/150%, exibir atribuição **Open-Meteo (CC BY 4.0)** no popup e usar apenas `HKCU\...\Run` para autostart.
- **Git:** branch principal `main`; commits objetivos no padrão Conventional Commits (`feat:`, `fix:`, `chore:`, `docs:`).

## Skills Locais (`.agents/skills/`)
- `grilling`: refinar decisões de design antes de implementar.
- `tdd`: desenvolver features e correções guiadas por testes.
- `diagnosing-bugs`: diagnosticar bugs difíceis e regressões.
- `code-review`: revisar mudanças por padrões e aderência à spec.
- `implement-spec`: executar a implementação guiada por `docs/SPEC.md`.
- `to-tickets`: quebrar o roadmap em tarefas menores quando útil.

## Comandos Úteis
- `rustc --version; cargo --version` — verificar toolchain Rust (instalação em `docs/SETUP.md`).
- `cargo run -- --dump` — validar core CLI (Etapa 1).
- `cargo build --release` — gerar binário otimizado (`opt-level = "z"`, `lto = true`, `strip = true`).
