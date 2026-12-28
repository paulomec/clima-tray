# Roadmap de Melhorias Futuras — Clima Tray

Backlog de ideias e evoluções planejadas para versões futuras, mantendo sempre as premissas do projeto:
- **< 20 MB de RAM em idle** e **~0% CPU**.
- **Zero WebView2 / Chromium** e **sem runtime Tokio**.
- **Arquitetura portável** (`src/core/` agnóstico de SO; futuro Bazzite KDE via `ksni`).

---

## 🎨 Visual e Experiência (UX)

- [ ] **Botões rápidos no cabeçalho do popup** (`Atualizar` e `Configurações` / engrenagem), evitando precisar abrir o menu do botão direito.
- [ ] **Tema escuro/claro na janela de Configurações** acompanhando `SystemUsesLightTheme` (hoje usa visual Win32 claro padrão).
- [ ] **Indicador discreto de atualização disponível** (pequeno ponto colorido no canto do widget quando houver nova release no GitHub).
- [ ] **Controle de tamanho do ícone e fonte** na janela de Configurações (melhor ajuste entre 1080p, 1440p e 4K).
- [ ] **Micro-interações leves** (fade ou destaque suave no popup, sem comprometer abertura < 150 ms).

## 🌦️ Funcionalidades de Clima

- [ ] **Busca de cidade por nome (Open-Meteo Geocoding API):** digitar *"Curitiba"* nas Configurações e preencher latitude/longitude automaticamente, sem precisar procurar coordenadas.
- [ ] **Múltiplas cidades favoritas:** alternar rapidamente no popup ou no menu (mantendo apenas 1 exibida na barra).
- [ ] **Mais dados opcionais no popup:** índice UV, nascer/pôr do sol, pressão atmosférica e volume de precipitação (`mm`).
- [ ] **Detalhamento por dia:** clicar em um dos 5 dias para exibir a previsão hora a hora daquela data.
- [ ] **Alertas discretos (opcional, desligado por padrão):** aviso leve quando houver previsão de chuva forte ou trovoada nas próximas horas.

## 🪟 Compatibilidade Windows 10 / 11

- [ ] **Ajuste fino automático no Windows 11:** aprimorar a detecção de área livre ao lado da bandeja para reduzir necessidade de `offset_x` manual.
- [ ] **Arrastar com `Ctrl + botão esquerdo`:** reposicionar o widget diretamente na barra de tarefas e salvar `offset_x` automaticamente.
- [ ] **Suporte a múltiplos monitores:** escolher em qual monitor/barra de tarefas exibir o widget.

## 🔧 Qualidade, Segurança e Distribuição

- [ ] **Verificação SHA-256 no auto-updater:** validar checksum do instalador baixado antes de executar `/VERYSILENT`.
- [ ] **GitHub Actions (CI/CD):** rodar `cargo test`, compilar `release`, gerar `clima-tray-setup-vX.Y.Z.exe` e publicar a *Release* automaticamente ao enviar uma tag `v*`.
- [ ] **Cobertura de testes ampliada:** testes para `config.toml` corrompido, fallback offline prolongado e parsing de múltiplos fusos horários.
- [ ] **Assinatura de código / nota de SmartScreen:** facilitar a primeira instalação para quem baixa o `.exe` diretamente.

## 🐧 Linux / Bazzite KDE (Etapa 5)

- [ ] Validar compilação condicional com `tray-icon` feature **`ksni`** (StatusNotifierItem via D-Bus, sem GTK).
- [ ] Implementar autostart via `~/.config/autostart/clima-tray.desktop`.
- [ ] Adaptar popup leve para Wayland / KDE Plasma.
- [ ] Avaliar empacotamento em AppImage, Flatpak ou tarball + `.desktop`.
