# MyEnv FigCraft Design Source (v1.0 Clean Architecture)

- **Active v1.0 Master File:** `MyEnv-UI.figcraft` (**42 focused v1.0 screens across 6 clean rows** + full Page 1 Design System)
- **Archived v2.0 Exploration Backup (Lossless 64-Screen Snapshot):** `MyEnv-UI-archive-64screens.figcraft`
- **CSS & Tailwind v4 Token SSOT:** `tokens.css`
- **FigCraft Code Connect Mapping:** `../figcraft.connect.json` (`69/69` Page 1 masters mapped to React 19 + TypeScript + Tailwind v4 paths)
- **Design System Spec (English):** `../design.md` (v1.5)
- **Detailed Design Spec (Bahasa Indonesia):** `../docs/DESAIN.md` (v1.5)
- **Product Requirements & Service Catalog:** `../docs/PRD.md` (v1.4) · `../docs/SERVICE_MANIFEST.md` (v1.3)
- **UX Architecture & Multi-Path User Flows:** `../docs/USER_FLOW.md` (v1.3)
- **Red-Team Audit & Recovery Sign-Off Reports:** `../docs/design-review/README.md` · `../docs/design-review/07-recovery-qa-signoff.md`

---

## 1. Page `01 Tokens & Components`

- **`MyEnv Tokens` (`VariableCollectionId:1`):** **50 semantic variables** across **Architectural Light** (`Light`) and **Neutral Graphite Dark** (`Dark`) modes — including calibrated WCAG 2.2 AA CTA & muted text contrast (`#0369A1` `5.93:1` Light CTA, `#475569` Light muted, `#7A8CA3` / `#6B778C` SC 1.4.11 `>= 3.0:1` `border/strong`), `surface/codeWell` (`#14171C` / `#0B0E13`), explicit disabled surface/control tokens (`surface/disabled`, `control/disabledBg`, `control/disabledText`), `control/knobOn`, `control/knobOff`, `control/trackOff`, and 14 `vendor/*` Light/Dark glass-tint pairs.
- **Typography:** 6 text styles using self-hosted subsetted `.woff2` `Geist` + tabular `JetBrains Mono` (minimum `12px` for code/logs/meta).
- **App Shell Masters:**
  - `App/Titlebar` (`Theme=Light/Dark`, `Width=Desktop/Narrow`): `40px` `z-50` Win32 drag-region chrome with `16×16` `Logo/StackedTerminalNode`, `PanelLeft` toggle, accurate Moon/Sun theme toggle, and flush-right `46×40px` Win11 caption controls (`WM_NCHITTEST`).
  - `App/PageHeader` (`Sidebar=Expanded/Collapsed/Narrow`): `44px` compact header with sibling `Btn GroupLink`, standalone `Master Power Switch`, `Stop All`, `Re-apply`, `Reload`, `Terminal` (`Ctrl+J`), and `Toolbox` (`Ctrl+Shift+T`).
  - `Nav/Sidebar` (`State=Expanded` `220px` & `State=IconRail` `64px`): **10 v1.0 destinations** inside a `<= 580px` scrollable center container (`150% DPI` safe at `1280×672`) plus pinned `Widget/StackHealthPill` and `Settings`.
- **Core UI Primitives & Component State Matrix:** `Control/Switch` (`On/Off/Disabled`), `Button/Primary/*` (with unclipped focus ring), `Button/Outline`, `Button/Destructive`, `Badge/*`, `Chip/Mono`, `Input/*`, `Toast/Success`, `Toast/Undo` (`8s` + pause-on-hover/focus per WCAG SC 2.2.1), `Toast/Error`, `Nav/Tabs` (bottom `2px` underline), `Surface/CodeWellDark`, `Banner/Alert` (`Info/Warning/Error`), `Overlay/ModalBase` (scrim `top: 40px`), and `Overlay/ProdTypedConfirm`.
- **Complete 7-State Reference Matrix:** First-Run, Empty, Filtered-Empty, Loading Skeletons (3-col Site Grid + Table), Partial/Degraded Helper Recovery, Error, and Offline, plus full Toast timing spec.
- **`VendorTile Master Library` (38 Pure-SVG Masters):** Zero `#D9D9D9` placeholders, fully vectorized `VendorTile/PHP` and geometric `VendorTile/Antigravity`, verified Dark contrast `>= 3.0:1`.

---

## 2. Page `02 Desktop UI` (42 Clean v1.0 Screens Across 6 Rows)

Pruned 26 deferred v2.0 (Containers/Podman, Database Clustering, BYO SSH Remote Servers, 32-Tool Studio) and redundant Dark duplicate screens (archived intact in `MyEnv-UI-archive-64screens.figcraft`), while adding 4 missing core v1.0 screens (`10B`, `22B`, `42B`, `19B`):

- **Row 1 — Core Dashboard, Overlays & Dark QA Reference (7 frames, `y: 0`):**
  `01 Dashboard - Sidebar Expanded (Light)` (`258`), `02 Dashboard - Sidebar Collapsed (Light)` (`636`), `03 Dashboard - Graphite Dark` (`1018` Dark QA Ref), `04 Dashboard - Port Conflict & PID Diagnosis (Light)` (`2362`), `05 Dashboard - Embedded Terminal Drawer (Light)` (`2846`, Vim-safe: no `Esc` trap), `06 Dashboard - Developer Toolbox Drawer (Light)` (`3330`, 10 lean offline utilities + Zustand persistence), `07 Dashboard - Command Palette (Light)` (`3814`, `Ctrl+K`, `Tab` focus-only per SC 2.4.3).
- **Row 2 — Startup Groups, Sites & Project Creator (5 frames, `y: 1020`):**
  `08 Startup Groups (Light)` (`4565`), `09 Sites (Light)` (`5049`), `10 Site Detail - Overview & Runtime (Light)` (`5533`), `10B Site Detail - Workers, Queue, Git & Env (Light)` (`31386` NEW), `41 Modal - New Project & Site Creator (Light)` (`20315`).
- **Row 3 — Services, Portable Native Databases & Core Modals (8 frames, `y: 2040`):**
  `11 Services (Light)` (`6697`, 33 built-in modules), `22 Service Detail - PHP Config Editor (Light)` (`12384`, CodeMirror 6 dual-mode), `22B Service Detail - PHP Versions & .dll Extensions (Light)` (`32147` NEW), `44 Service Detail - PHP Config Syntax Error & Rollback (Light)` (`21627`), `43 Modal - Add Custom User Module (Light)` (`21115`, non-shell `argv[]` unprivileged), `12 Databases (Light)` (`7181`, 6 portable native engines: MySQL `:3306`, MariaDB `:3307`, PostgreSQL `:5432`, SQLite/LibSQL, MongoDB `:27017` + 1-node `rs0`, Qdrant `:6333`), `42A Modal - Database Snapshots (Light)` (`20776`, Restore Safety Guard), `42B Modal - Destructive Delete Confirm (Light)` (`32871` NEW, Typed-Confirm split from `42`).
- **Row 4 — Environment, Unified Debug Hub, Network Hub & Unprivileged Cron (8 frames, `y: 3060`):**
  `13 Environment - .myenv CLI Auto-Switch & Windows PATH (Light)` (`7665`), `14 Debug - Logs (Light)` (`8641`), `15 Debug - Dumps & SQL N+1 Inspector (Light)` (`9125`), `16 Debug - Mailpit Embedded Host (Light)` (`9609`, Honest Sandboxed `<iframe> :8025`), `33 Network - Tunnels (Cloudflared) (Light)` (`16450`, public exposure warning + print-safe dark-on-white QR), `34 Network - Hosts & Local DNS (Light)` (`16762`), `35 Network - Proxy & Local CA (Light)` (`17074`, Multi-Runtime CA Matrix), `17 Cron & Scheduled Tasks (Light)` (`10516`, unprivileged `CREATE_NO_WINDOW`).
- **Row 5 — AI & MCP Hub + Unified Settings & 3-Tier Reset (7 frames, `y: 4080`):**
  `18 AI & MCP Hub (Light)` (`11000`), `24 AI Hub - AI Memory (FTS5 List & Diff) (Light)` (`12785`), `25 AI Hub - Local AI (Ollama, llama.cpp & n8n) (Light)` (`13094`), `26 MCP Real-Time Tool Approval Modal (Light)` (`13403`, `Allow once` Primary CTA + `30s` countdown + scrim `y: 40`), `36 AI Hub - Coding CLIs, Skills & MCP Activity (Light)` (`17386`), `19 Settings - General, Appearance & Workspace (Light)` (`11484`, merged `19`+`37`, Classic Native Tray default), `19B Settings - Updates, Defender & 3-Tier Reset (Light)` (`34177` NEW).
- **Row 6 — 3-Step Onboarding, Opt-In Tray `320×480` & Genuine Narrow `960×900` (7 frames, `y: 5100`):**
  `20 Onboarding - Step 1 Stack, Privilege & Import (Light)` (`12382`, Laragon conflict preview + collapsible directories + Win11 controls), `40 Onboarding - Step 2 Install Stack, SHA-256 & Local CA (Light)` (`20176`, non-blocking 6-item list + corporate proxy/offline `.zip`), `21 Onboarding - Step 3 First Site (Light)` (`12383`, editable project/domain), `23 Modern System Tray Popover (320x480)` (`12784`), `31 Modern System Tray Popover - Graphite Dark (320x480)` (`15756` Dark QA Ref), `46 Dashboard - Split-Screen Narrow (960x900)` (`21926`), `47 Site Detail - Split-Screen Narrow (960x900)` (`22057`).

---

## 3. Interactive Prototype & 4 Flow Entry Points

1. **`1. Core Desktop App (v1.0)`** (`258` `01 Dashboard`): All 10 Sidebar destinations + pinned `Stack Health Pill` (`04`) & `Settings` (`19`/`19B`), Theme toggle (`01 <-> 03`), Sidebar collapse (`01 <-> 02` / `Ctrl+B`), Global Drawers (`05` Terminal `Ctrl+J` Vim-safe without `Esc`; `06` Toolbox `Ctrl+Shift+T`), Command Palette (`07` `Ctrl+K` with all 5 result rows wired), all intra-module tabs (`10 <-> 10B`, `22 <-> 22B <-> 44`, `14 <-> 15 <-> 16`, `33 <-> 34 <-> 35`, `18 <-> 24 <-> 36 <-> 25`, `19 <-> 19B`), and all 6 modals (`07`, `26`, `41`, `42A`, `42B`, `43`) with clean `Escape` dismissal.
2. **`2. First-Run 3-Step Onboarding`** (`12382` `20` <-> `40` <-> `21` -> `01`, plus `Skip for now` escape hatches).
3. **`3. System Tray Popover (Opt-in Light/Dark)`** (`12784` `23` <-> `31` + `Open` -> `01`/`03` + `View all (6)` -> `11`).
4. **`4. Split-Screen Narrow Responsive (960px)`** (`21926` `46` <-> `47`, genuine `App/Titlebar` Narrow + `App/PageHeader` Narrow + `Nav/Sidebar` IconRail).

---

## 4. Pre-Code QA Sign-Off Status

- **Status:** **`PASS — READY FOR PHASE 2 IMPLEMENTATION (GO)`** (verified `2026-12-09` in [docs/design-review/07-recovery-qa-signoff.md](../docs/design-review/07-recovery-qa-signoff.md)).
- **Verified Metrics:** Page 1 `100.0/100` Light & Dark (`1,137` nodes, `0` findings); Page 2 `42/42` screens `100.0/100` across 15 per-frame batches (`8,595` nodes, `0` findings, `framesUnmeasured == 0`); 9 representative Light screens forced into Dark mode `100.0/100` (`1,727` nodes); `69/69` Code Connect components linked (`unmapped: 0`); `4` Flow Entry Points (`42/42` reachable, `0` stale links, `0` duplicate `onClick`).
