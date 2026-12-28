# SPEC: Weather Tray (`weather-tray`)

- **Data:** 2026-12-28
- **Categoria:** Software (Desktop System Tray Utility — Windows 10 → Bazzite KDE)
- **Hardware / SO Alvo:** PC Principal — Windows 10 Pro 22H2 (Build 19045, 64 bits), Ryzen 9 5900XT, 32 GB DDR4-3600 *(portabilidade planejada para Linux / Bazzite KDE Wayland)*
- **Base Técnica:** [widget-tempo-barra-tarefas-windows10-portabilidade-kde.md](../../pesquisas/widget-tempo-barra-tarefas-windows10-portabilidade-kde.md)
- **Status:** Concluído no Windows 10/11 (**`v0.1.10`**) — Etapa 5 (Linux / Bazzite KDE) pendente

> **Nota de evolução (implementação real):**
> - No Windows, em vez de comprimir ícone + temperatura em um único slot quadrado de `Shell_NotifyIconW`, foi adotado um **widget `WS_CHILD` real dentro de `Shell_TrayWnd`** (criado em 2 passos: `WS_POPUP` → `SetParent` → `GWL_STYLE = WS_CHILD | WS_CLIPSIBLINGS`), eliminando flicker, mantendo menus sempre por cima e ocultando automaticamente em tela cheia.
> - Tipografia e ícones finais: **Microsoft Fluent UI Emoji 3D (MIT)** + **Inter Medium (SIL OFL)** via `png` + `ab_glyph`.
> - Recursos adicionados além do rascunho inicial: **janela nativa de Configurações** (on-demand), **ajuste `offset_x` + `EnumChildWindows`** para Windows 11, **instalador/desinstalador Inno Setup 6** (sem UAC), **instância única** (`Local\ClimaTraySingleInstance`), **Sobre** com versão/link GitHub e **auto-updater via redirect `302`** de `/releases/latest`.
> - Próximas ideias ficam registradas em [docs/ROADMAP.md](ROADMAP.md).

---

## 1. Objetivo e Escopo

- **Problema que resolve:** Substituir o recurso nativo *"Notícias e interesses"* do Windows 10 (desativado via `gpedit`/`EnableFeeds=0` por consumir ~690 MB de RAM mesmo oculto com `SearchApp`/`ShellFeedsUI` + 7 processos `msedgewebview2.exe`) por um utilitário próprio, minimalista e sem anúncios/feed.
- **Dentro do MVP (v1):**
  - Ícone dinâmico na área de notificação (System Tray) com **ícone da condição climática + temperatura atual lado a lado** (renderizado em bitmap RGBA em memória com contraste automático para barra escura/clara).
  - **Tooltip conciso** ao passar o mouse (limite Win32 de **128 caracteres** em `szTip`): cidade/região, condição, mínima/máxima do dia e sensação térmica.
  - **Popup compacto sob demanda** (criado **apenas ao clicar** e destruído ao perder foco/fechar) exibindo: temperatura atual, sensação, umidade/vento básicos, previsão das próximas horas e próximos dias, além de crédito obrigatório **CC BY 4.0 (Open-Meteo)**.
  - **Menu de contexto** (clique direito): *Atualizar agora*, *Abrir previsão*, *Configurar / Abrir config.toml*, *Iniciar com o Windows* (toggle via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`) e *Sair*.
  - **Localização automática por IP** via **`ipwho.is`** (HTTPS, sem API key, cacheada por 24 h) com **override opcional manual** (`latitude`, `longitude`, `city`) no `config.toml` caso o IP aponte para provedor errado ou falhe.
  - **Previsão via Open-Meteo** (sem API key, polling a cada **20 min** configurável entre 15–30 min, **cache local em disco** para abrir instantaneamente e resistir a queda de rede).
  - **Meta de recursos:** RAM em idle **< 20 MB** (alvo ~8–18 MB), ~0% CPU em idle, **zero WebView2/Chromium**, inicialização leve e desinstalação trivial (basta remover entrada `Run` e pasta do binário/config).
  - **Arquitetura portável:** núcleo de clima/cache/config/renderização de ícone 100% agnóstico de SO; backend tray usando `tray-icon` (Windows `Shell_NotifyIconW`; Linux feature `ksni` sobre D-Bus sem GTK).
- **Fora da v1 (adiar):**
  - Notícias, anúncios, feed, radar de chuva animado ou gráficos complexos.
  - Múltiplas cidades simultâneas ou autodetecção via Windows Location Services (evita telemetria/permissão extra).
  - Instalador MSI/Inno Setup elaborado (v1 usa binário único + toggle de autostart no registro ou script simples).
  - Build/testes visuais finais no Bazzite KDE (v1 garante compilação e arquitetura compatíveis; ajuste fino de DPI/popup no KDE entra na fase Linux).
  - Notificações push de alerta severo.

---

## 2. Arquitetura e Fluxo

```mermaid
flowchart LR
    T["Tray (Shell_NotifyIconW / ksni)"] -->|"clique esquerdo"| P["Popup On-Demand (cria → exibe → destrói)"]
    T -->|"clique direito"| M["Menu Contexto (Atualizar / Config / Autostart / Sair)"]
    S["Worker Thread (Timer 20 min)"] -->|"1x/24h ou sem cache"| IP["ipwho.is (HTTPS)"]
    S -->|"lat/lon"| OM["Open-Meteo API (HTTPS JSON)"]
    IP --> C["Cache & Config (TOML / JSON em disco)"]
    OM --> C
    C --> R["Renderer RGBA (ícone + temp lado a lado)"]
    R -->|"atualiza ícone + tooltip (≤128 chars)"| T
    C --> P
```

### Blocos do Sistema
1. **`core` (agnóstico de SO):**
   - `config.rs`: leitura/gravação de `config.toml` (pasta padrão via `directories`: `%APPDATA%\weather-tray\` no Win10; `~/.config/weather-tray/` no Linux). Permite fixar `mode = "auto_ip" | "manual"`, `interval_minutes = 20`, `units = "celsius"`, `theme = "auto" | "dark" | "light"`.
   - `location.rs`: autodetecção via `https://ipwho.is/` (HTTPS, sem key, 1.000 req/dia), salva última posição válida no cache com TTL de **24 h** (não bate na API de IP a cada 20 min).
   - `weather.rs`: requisição síncrona (`ureq` + `rustls`, **sem Tokio**) à Open-Meteo em 1 único call:
     `current=temperature_2m,apparent_temperature,weather_code,relative_humidity_2m,wind_speed_10m,is_day` + `hourly=temperature_2m,precipitation_probability,weather_code` + `daily=weather_code,temperature_2m_max,temperature_2m_min` + `timezone=auto&forecast_days=5`.
   - `cache.rs`: persiste último JSON de clima + timestamp em disco (`cache.json`); em erro de rede, mantém último dado válido e sinaliza idade/offline no tooltip/popup.
   - `icons.rs` + `renderer.rs`: mapeia `weather_code` (WMO) para pictogramas minimalistas e renderiza **ícone + temperatura lado a lado** em buffer RGBA (suporte a escala 32×32 / 48×48 / 64×64 para legibilidade em HiDPI).
2. **`platform` (camada fina por SO):**
   - `tray.rs`: usa `tray-icon` (`Shell_NotifyIconW` no Windows; feature `ksni` no Linux/KDE sem GTK).
   - `theme.rs`: no Windows lê `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\SystemUsesLightTheme` para escolher texto branco (barra escura) ou escuro (barra clara).
   - `autostart.rs`: no Windows gerencia chave `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\WeatherTray`; no Linux (futuro) arquivo `~/.config/autostart/weather-tray.desktop`.
3. **`popup` (on-demand):**
   - Criado **somente quando o usuário clica** no ícone da bandeja e **completamente destruído** ao perder foco ou pressionar `Esc`. Isso garante que, em idle, **nenhuma janela, contexto gráfico ou thread de UI pesada** permaneça alocando RAM.

---

## 3. Stack Tecnológica

- **Recomendada:** **Rust (edition 2021/2024)**
  - **Tray:** `tray-icon` (Windows: `Shell_NotifyIconW`; Linux: `default-features = false, features = ["ksni"]`).
  - **HTTP / JSON / Config:** `ureq` (síncrono, leve, sem runtime `tokio`) + `serde` / `serde_json` + `toml` + `directories`.
  - **Renderização do ícone (ícone + temp lado a lado):** `tiny-skia` (ou `image` + desenho vetorial simples) + `ab_glyph` com fonte compacta embutida (`include_bytes!`).
  - **Popup on-demand:** No Windows 10, priorizar **Win32 GDI / `windows-rs`** (0 MB extras em idle, instantâneo) ou, se preferir UI única portável, janela leve com `winit` + `softbuffer` / `egui` **criada ao clicar e destruída ao fechar** (validar consumo de RAM pós-fechamento no MVP).
  - **Por quê:** Único caminho que combina **< 20 MB de RAM em idle**, binário **~3–8 MB** (com `opt-level = "z"`, `lto = true`, `strip = true`), zero WebView2 e portabilidade real para **Bazzite KDE (`ksni` / StatusNotifierItem sem GTK)**.
- **Alternativa viável (se o popup Win32/Rust atrasar):** **C# / .NET WinForms** (`NotifyIcon` + `System.Drawing` + `HttpClient`, ~6–12 MB idle), sacrificando portabilidade nativa para Linux.

---

## 4. Restrições Críticas de Design e Plataforma

- **Ícone + temperatura lado a lado em área pequena:** A área de notificação do Windows 10 costuma reservar um quadrado (ex.: `16×16` em 100%, `20×20` em 125%, `24×24` em 150%). Para **ícone + temperatura** ficarem legíveis lado a lado:
  - Testar canvas **mais largo** (ex.: `32×16` / `48×24`) vs **empilhado** (ícone pequeno no topo/canto + número maior) e verificar se o `Shell_NotifyIconW` no Win10 22H2 redimensiona/comprime o ícone para quadrado! *(Ponto obrigatório de validação na Etapa 2.)*
  - Garantir dígitos curtos (`24°`, sem decimal) e fonte *bold* sem serifa de alta legibilidade.
- **Limite de 128 caracteres no tooltip (`szTip`):** Truncar/abreviar dinamicamente cidade/condição para nunca estourar 128 `WCHAR`s (ex.: `São Paulo • Nublado • 18°–26° • Sens. 25°`).
- **Reinício do `explorer.exe`:** Garantir que `TaskbarCreated` seja tratado (já incluso no `tray-icon`, validar matando e reiniciando o `explorer.exe` nos testes).
- **Ícone oculto na seta `^`:** Na primeira execução, o Windows 10 coloca novos ícones no overflow; orientar fixação manual ao lado do relógio.
- **Política de rede / rate limit:**
  - `ipwho.is`: TTL de 24 h (máx. ~1 chamada/dia; cota gratuita: 1.000/dia).
  - `Open-Meteo`: polling de 20 min = ~72 chamadas/dia (< 0,8% da cota de 10.000/dia).
  - Timeout curto (5–8 s) + retry com backoff leve em falha.
- **Reversibilidade / desinstalação:** Nada instalado em `Program Files`, nenhum serviço do Windows e nenhum registro fora de `HKCU\...\Run`. Desinstalar = desligar *Iniciar com o Windows* no menu, sair e apagar binário + `%APPDATA%\weather-tray\`.

---

## 5. Roadmap em Etapas Verificáveis

1. **Etapa 1 — Core de clima, IP e cache (CLI):**
   - Implementar `config.rs`, `location.rs` (`ipwho.is` + cache 24 h + override manual), `weather.rs` (Open-Meteo) e `cache.rs`.
   - *Critério de aceite:* rodar `cargo run -- --dump` imprime JSON/resumo real da cidade detectada (atual, sensação, mín/máx, próximas horas e dias) e reexecução imediata usa cache sem travar em offline.
2. **Etapa 2 — Ícone na bandeja + renderização dinâmica (`ícone + temp`) + tooltip:**
   - Subir `tray-icon` (Win32) com menu básico (*Atualizar*, *Sair*), leitura do tema claro/escuro e `renderer.rs` com ícone + temperatura lado a lado.
   - *Critério de aceite:* ícone aparece na bandeja do Win10, sobrevive a reinício do `explorer.exe`, **visual é legível em 100%/125%/150%**, tooltip cabe em ≤ 128 chars e RAM em idle está **< 20 MB**. *(Se o aspecto quadrado do tray comprimir demais lado a lado, decidir entre layout compacto empilhado ou ajuste de proporção.)*
3. **Etapa 3 — Polling periódico + Popup On-Demand:**
   - Worker thread com polling de 20 min (refresh manual pelo menu) + popup compacto ao clique esquerdo exibindo próximas horas, próximos 5 dias e crédito Open-Meteo (CC BY 4.0).
   - *Critério de aceite:* popup abre < 150 ms, fecha ao perder foco/`Esc` e, **após fechar**, RAM volta para **< 20 MB** sem processos filhos (confirmar zero `msedgewebview2.exe`).
4. **Etapa 4 — Autostart, Config e Empacotamento Release:**
   - Toggle *Iniciar com o Windows* (`HKCU\...\Run`), botão *Abrir config.toml*, build `cargo build --release` otimizado para tamanho (`lto = true`, `strip = true`).
   - *Critério de aceite:* binário final ~3–8 MB, inicia com sessão do Windows em idle ~0% CPU e **< 20 MB RAM**, desinstalação testada e limpa.
5. **Etapa 5 — Preparação Linux / Bazzite KDE (futura):**
   - Validar compilação condicional (`#[cfg(target_os = "linux")]`) com `tray-icon` feature `ksni` (sem GTK).

---

## 6. Riscos e Pontos de Atenção

| Risco | Impacto | Mitigação |
| :--- | :--- | :--- |
| Windows 10 espremer bitmap retangular (`ícone + temp`) para quadrado (`16×16`/`24×24`) | Texto ilegível na bandeja | Validar cedo na Etapa 2; se ocorrer, testar composição diagonal/empilhada (mini-ícone no canto superior + número grande embaixo) ou opção `icon_only` / `temp_only`. |
| Popup gráfico (`egui`/`winit`) reter RAM ou drivers GPU após fechar | Ultrapassar meta de < 20 MB | Preferir popup Win32 GDI nativo no Windows **ou** criar/destruir processo/janela sob demanda e medir Working Set + Private Bytes antes/depois de abrir o popup. |
| `ipwho.is` retornar cidade vizinha ou sede do provedor (CGNAT) | Previsão imprecisa | Permitir override `mode = "manual"` (`latitude`, `longitude`, `city`) no `config.toml` e exibir cidade atual claramente no tooltip/popup. |
| Dependência de toolchain C++/MSVC no Windows para compilar Rust | Travar setup inicial | Instalar Rust via `rustup` + `Visual Studio Build Tools` (workload C++ desktop) documentado no `SETUP.md`. |
| Esquecer atribuição CC BY 4.0 da Open-Meteo | Violação dos termos gratuitos | Exibir link/texto curto `"Dados: Open-Meteo (CC BY 4.0)"` no rodapé do popup. |
