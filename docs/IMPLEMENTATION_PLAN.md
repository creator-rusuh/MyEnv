# Implementation Plan & Roadmap — MyEnv (v1.0 Clean Scope)

**Versi Dokumen:** 1.6 (Phase 4 Implementation Sync)  
**Tanggal:** 13 Desember 2026  
**Status:** Rencana eksekusi bertahap (Phase 0 -> Phase 9) — **Phase 1 Design & Spec Freeze `PASS (GO)`**, **Phase 2 `DONE`**, **Phase 3 `DONE`**, **Phase 4 `DONE`** di branch `phase-4`; Phase 5 belum dimulai  
**Dokumen Pendamping (SSOT):** [PRD.md](PRD.md) v1.4 · [ARCHITECTURE.md](ARCHITECTURE.md) v1.5 · [SERVICE_MANIFEST.md](SERVICE_MANIFEST.md) v1.3 · [USER_FLOW.md](USER_FLOW.md) v1.3 · [DESAIN.md](DESAIN.md) v1.5 · [design/tokens.css](../design/tokens.css) · [figcraft.connect.json](../figcraft.connect.json) (`69/69`) · [design/MyEnv-UI.figcraft](../design/MyEnv-UI.figcraft) (`42` layar)

---

## 1. Struktur target repository (`d:\Projects\MyEnv`)

```text
d:\Projects\MyEnv\
├── docs/                                # Dokumentasi perencanaan & QA sign-off (Phase 1 Freeze PASS)
│   ├── PRD.md                           # v1.4 (42 layar, 10 destinasi, 33 modul + 9 tools + 10 Toolbox)
│   ├── ARCHITECTURE.md                  # v1.5 (Single multi-call binary, DDL non-shell, §9 Security Matrix)
│   ├── DESAIN.md                        # v1.5 (Architectural Light + Neutral Graphite Dark, WCAG 2.2 AA)
│   ├── USER_FLOW.md                     # v1.3 (4 Flows, 3-Step Onboarding, 7-State Matrix)
│   ├── SERVICE_MANIFEST.md              # v1.3 (33 built-in modules, Global Port Registry §3.3)
│   ├── IMPLEMENTATION_PLAN.md           # v1.5 (dokumen ini)
│   └── design-review/                   # Laporan Red-Team + 07-recovery-qa-signoff.md (PASS)
├── design/
│   ├── MyEnv-UI.figcraft                # Master desain aktif v1.0 (42 layar, 50 variabel, 100/100 AA)
│   ├── MyEnv-UI-archive-64screens.figcraft  # Arsip lossless eksplorasi v2.0 (64 layar)
│   ├── tokens.css                       # SSOT Tailwind CSS v4 (@theme inline + Light/Dark + RTL BiDi)
│   └── README.md
├── design.md                            # v1.5 (English design system contract)
├── figcraft.connect.json                # 69/69 Page 1 master components mapped to React 19 paths
├── Cargo.toml                           # Rust workspace root
├── package.json                         # React 19 + Vite + Tailwind CSS v4 + CodeMirror 6 + Zustand
├── vite.config.ts                       # @tailwindcss/vite (Tailwind CSS v4 — nol tailwind.config.ts v3)
├── tsconfig.json
├── crates/
│   ├── myenv-core/                      # Config v1.5, SQLite+WAL+FTS5, OsPlatform, SslManager, CST ConfigPatcher, AiMemory
│   ├── myenv-services/                  # ServiceDriver, GlobalPortRegistry, DownloadManager, ProcessSupervisor, 33 drivers, Importer, Cloudflared
│   ├── myenv-helper/                    # Library crate: Named Pipe daemon + UAC one-shot + HMAC/DPAPI + PID 4 guard (linked into myenv.exe)
│   └── myenv-mcp-stdio/                 # Library crate: MCP stdio <-> Streamable HTTP :7685 bridge (linked into myenv.exe)
├── src-tauri/
│   ├── Cargo.toml                       # Mengkompilasi 1 Single Multi-Call Binary: myenv.exe (--helper, --mcp-stdio)
│   ├── tauri.conf.json                  # Win32 frameless custom titlebar + strict capabilities (no __TAURI__ on :8025)
│   ├── capabilities/                    # Tauri v2 capability & permission scopes
│   ├── icons/
│   └── src/
│       ├── main.rs                      # Multi-call dispatcher (--helper / --mcp-stdio) sebelum Tauri boot
│       ├── lib.rs
│       ├── commands/                    # Handler #[tauri::command] & Tauri v2 Channel (32-50ms) per domain
│       ├── port_registry.rs             # GlobalPortRegistry + PID 4 HTTP.sys diagnosis
│       ├── mcp_server.rs                # axum Streamable HTTP (:7685) + 30s fail-closed approval & audit
│       ├── dumps_collector.rs           # TCP VarDumper (:9912) + HTTP Telemetry (:9913) + SQL N+1 detector
│       ├── cron_engine.rs               # Unprivileged CREATE_NO_WINDOW scheduler + cron_runs
│       ├── pty_manager.rs               # portable-pty ConPTY manager
│       ├── toolbox_engine.rs            # Backend ringan untuk 10-Tool Lean Offline Developer Toolbox
│       └── tray.rs                      # Classic Native OS Tray (default) + On-Demand 320x480 Popover controller
├── src/                                 # React 19 + TypeScript + Tailwind v4 + CodeMirror 6 + xterm.js + Zustand
│   ├── main.tsx
│   ├── App.tsx
│   ├── tray-main.tsx                    # Entrypoint on-demand khusus Opt-In Modern Tray Popover (320x480)
│   ├── styles/
│   │   └── index.css                    # Mengimpor ../../design/tokens.css (Tailwind v4 SSOT)
│   ├── lib/                             # IPC client, Channel stream hooks, i18n JSON loader, shortcuts, formatters
│   ├── stores/                          # Zustand stores (app, sites, services, debug, network, mcp, toolbox)
│   ├── components/
│   │   ├── chrome/                      # Titlebar (46x40 WM_NCHITTEST), PageHeader, Sidebar (10 dest), StackHealthPill
│   │   └── ui/                          # 69/69 Code Connect primitives (Switch, Button, Badge, Tabs, CodeWellDark, ModalBase, TypedConfirmModal, VendorTile, Toast 8s)
│   └── features/                        # 10 destinasi sidebar + overlays/onboarding:
│       ├── dashboard/                   # 01, 02, 03, 04, 46
│       ├── startup-groups/              # 08
│       ├── sites/                       # 09, 10, 10B, 41, 47
│       ├── services/                    # 11, 22, 22B, 43, 44
│       ├── databases/                   # 12, 42A, 42B
│       ├── network/                     # 33, 34, 35
│       ├── environment/                 # 13
│       ├── debug/                       # 14 (Logs), 15 (Dumps & SQL N+1), 16 (Mailpit Sandboxed Iframe :8025)
│       ├── cron/                        # 17
│       ├── ai-mcp/                      # 18, 24, 25, 26, 36
│       ├── settings/                    # 19, 19B (Updates, Defender & 3-Tier Reset)
│       ├── onboarding/                  # 20, 40, 21 (3-Step Non-Blocking)
│       ├── terminal-drawer/             # 05 (ConPTY, Vim-safe no Esc)
│       ├── toolbox-drawer/              # 06 (10 Lean Tools + Zustand persist, unmount on close)
│       └── command-palette/             # 07 (Ctrl+K, Tab focus-only SC 2.4.3)
├── resources/
│   ├── manifests/
│   │   └── service-manifest.json        # 33 built-in modules + 9 bundled tools
│   └── templates/
│       ├── vhost/                       # nginx.conf.tmpl, apache.conf.tmpl, caddyfile.tmpl
│       ├── php/                         # php.ini.tmpl, myenv_dump_prepend.php
│       └── shell/                       # myenv-hook.ps1, myenv-hook.sh
├── public/
│   ├── fonts/                           # Subsetted Geist-Variable.woff2 & JetBrainsMono-Variable.woff2
│   └── locales/
│       ├── en.json
│       └── id.json
└── tests/
    ├── e2e/                             # Playwright / Tauri WebDriver, @axe-core/playwright & FigCraft compare_design
    └── fixtures/                        # Sample Laragon/XAMPP setups, mock manifests, sample dumps
```

---

## 2. Roadmap implementasi bertahap (Phase 0 -> Phase 9)

```mermaid
flowchart LR
    P0["Phase 0: Bootstrap, Single Binary & Tokens v4"] --> P1["Phase 1: Helper, Port Registry, Supervisor & CA"]
    P1 --> P2["Phase 2: Service Engine, Core Stack & CodeMirror 6 / PTY"]
    P2 --> P3["Phase 3: Sites, Startup Groups, .myenv & 6 Portable DBs"]
    P3 --> P4["Phase 4: 33 Services, Non-Shell Custom Modules & Network Hub"]
    P4 --> P5["Phase 5: Unified Debug Hub, Unprivileged Cron & 3-Step Onboarding"]
    P5 --> P6["Phase 6: Hardened MCP (30s), AI Memory FTS5 & Local AI"]
    P6 --> P7["Phase 7: 10-Tool Lean Toolbox, Settings/Reset & UX/WCAG Polish"]
    P7 --> P8["Phase 8: Packaging (<25MB), Security Audit & Windows E2E"]
    P8 --> P9["Phase 9 (v2.0): Open Plugin Market & macOS/Linux"]
```

### Status implementasi (per 14 Desember 2026)

| Phase | Status | Bukti di repository |
| --- | --- | --- |
| Phase 0 — Bootstrap, single multi-call binary, Tailwind v4 | `DONE` | `Cargo.toml` (workspace), `src-tauri/src/main.rs`, `src/`, `design/tokens.css` |
| Phase 1 — Privileged helper, port registry, supervisor, multi-runtime CA | `DONE` | `crates/myenv-helper/src/`, `crates/myenv-services/src/{port_registry,supervisor}.rs`, `crates/myenv-core/src/ssl.rs` |
| Phase 2 — Service engine, core stack, PTY, CodeMirror 6 | `DONE` | `crates/myenv-services/src/{service_manager,driver,manifest}.rs`, `src-tauri/src/pty_manager.rs` |
| Phase 3 — Sites, startup groups, `.myenv`, 6 portable DB | `DONE` | commit `93d3545`, `crates/myenv-services/src/{site_orchestrator,startup_groups,database_manager}.rs` |
| Phase 4 — Custom modules non-shell, network tunnel, embedded DNS/FTP/HTTP, proxy secrets, QR | `DONE` | commit `5da6640`, `crates/myenv-services/src/{custom_modules,tunnel_manager,embedded_*}.rs`, `crates/myenv-core/src/{proxy_secrets,qr}.rs` |
| Phase 5 — Unified Debug Hub, cron unprivileged, onboarding 3 langkah | `NEXT` | belum dimulai |

Verification gate otomatis untuk Phase 0–4 ada di `.github/workflows/ci.yml` (tsc, vitest, `cargo fmt --check`, `cargo test --workspace`) dan dijalankan pada `windows-latest`.

Catatan verifikasi lokal (14 Desember 2026, tanpa remote): `tsc --noEmit` lulus, `eslint src` 0 error / 0 warning, `prettier --check .` bersih, `cargo fmt --all -- --check` lulus. `cargo test --workspace` 188 lulus / 18 gagal, semuanya Win32 error 5 (akses ditolak) di sandbox pengembangan: 14 test gagal di `SetNamedSecurityInfoW` (perubahan DACL ditolak), 2 test named pipe helper gagal saat klien membuka pipe ber-DACL owner-only (`crates/myenv-helper/src/pipe.rs`), dan 2 test gagal di assertion turunan `cert_issued` karena penerbitan sertifikat ikut ditolak. Belum ada bukti kegagalan ini berasal dari kode, tetapi ke-18 test tersebut belum pernah lulus di luar sandbox; jalankan ulang di sesi Windows normal atau CI. `vitest`/`vite build` belum bisa dijalankan lokal karena sandbox menutup pipe stdin ke proses anak sehingga service esbuild langsung berhenti.

### Phase 0 — Project bootstrap, Single Multi-Call Binary & Tailwind v4 foundation
* **Tujuan:** Menyiapkan workspace Rust/Tauri v2 dengan **1 Single Multi-Call Binary (`myenv.exe`)**, frontend React 19 + Tailwind CSS v4 (`design/tokens.css`), font `.woff2` *self-hosted*, migrasi SQLite v1.5, dan komponen App Chrome sesuai `figcraft.connect.json`.
* **Dependensi:** Phase 1 Design & Spec Freeze (`PASS`).
* **Work Breakdown Structure (WBS):**
  1. Inisialisasi workspace Cargo (`myenv-core`, `myenv-services`, `myenv-helper` lib, `myenv-mcp-stdio` lib, `src-tauri` bin `myenv.exe` dengan arg dispatcher `--helper` & `--mcp-stdio` di baris pertama `main.rs`).
  2. Inisialisasi frontend Vite + React 19 + TypeScript + Tailwind CSS v4 (`@tailwindcss/vite`, impor `design/tokens.css`), bundel font `.woff2` (`Geist` + `JetBrains Mono`), dan Zustand store.
  3. Implementasikan detector **Portable Windows Mode** (`<exe_dir>\MyEnv-Data`), **Anti Cloud-Sync DataDir Guard** (`OneDrive`/`Dropbox`/`Google Drive`), dan loader `settings.json` v1.5 (default `theme: "light"`, `tray.style: "classic"`).
  4. Bangun runner migrasi SQLite (`WAL` + `FTS5`) dengan seluruh DDL v1.5 (`allocated_ports`, non-shell `custom_modules`/`cron_jobs`, `db_snapshots` 6 engine, `mcp_tool_policies.is_destructive`).
  5. Bangun App Chrome (`Titlebar` `46×40px` `WM_NCHITTEST`, `PageHeader`, `Sidebar` 10 destinasi `<= 580px` aman `150% DPI`, `StackHealthPill`, `Toast/Undo` `8s` + pause-on-hover/focus) dan i18n drop-in (`en.json` & `id.json`).
* **Definition of Done (DoD):** `cargo test --workspace` & `npm run build` hijau; `myenv.exe` membuka Architectural Light shell `< 1.5s`, idle RAM `< 80 MB` (masih jauh di bawah `< 120 MB`), toggle Light <-> Neutral Graphite Dark & ID/EN berfungsi.

---

### Phase 1 — Privilege helper (`myenv.exe --helper`), Global Port Registry, Supervisor & Multi-Runtime CA
* **Tujuan:** Menyelesaikan pondasi keamanan Windows (`ARCHITECTURE.md §9`), kontrol proses bebas-orphan, `GlobalPortRegistry` + `PID 4 HTTP.sys` Guard, Multi-Runtime Local CA, dan SHA-256 `DownloadManager`.
* **Dependensi:** Phase 0.
* **WBS:**
  1. **`ProcessSupervisor` & `GlobalPortRegistry`:** Win32 Job Objects (`KILL_ON_JOB_CLOSE`), sampler RAM/CPU, tabel `allocated_ports`, dan `GetExtendedTcpTable` dengan deteksi khusus **`PID 4 (HTTP.sys)`** (`W3SVC`/IIS/SSRS/WinRM).
  2. **`myenv.exe --helper` (`crates/myenv-helper`):** Named Pipe server (`--daemon`) & one-shot UAC (`--oneshot`), DPAPI 32-byte secret, HMAC-SHA256, 5-min timestamp + 128-bit nonce replay cache, peer SID + `%ProgramData%\MyEnv\Helper\users\<sha256(SID)>\` ACL bebas *reparse point*, Allowed-Roots ACL, **blokir mutlak `pid <= 4`**, `GetProcessTimes` start-time check, dan FIFO Elevation Lease Queue.
  3. **Hosts, NIC DNS & `SslManager` (`rcgen`):** Mutator `# BEGIN MYENV MANAGED` atomik; *serialized* `sslQueue` untuk `MyEnv-Root-CA.crt`, sertifikat leaf SAN `.test`, serta **Multi-Runtime Local CA Trust Matrix (`35`)** (Windows Root, Firefox Enterprise Roots, `NODE_EXTRA_CA_CERTS`, `php.ini`, Git, Python).
  4. **`DownloadManager`:** Streaming download async dengan progress/pause/cancel, verifikasi **SHA-256 wajib**, proxy HTTP/SOCKS5 & fallback offline `.zip`, ekstraksi staging + *atomic swap*.
* **Definition of Done (DoD):** Seluruh helper security contract tests lulus 100% (tolak HMAC palsu, nonce berulang, path di luar allowlist, `pid <= 4`, dan PID ter-recycle); `rcgen` Local CA dipercaya lintas Edge/Chrome/Firefox/Node/PHP.

---

### Phase 2 — Service engine, core web/DB stack, CodeMirror 6 + CST & Embedded PTY
* **Tujuan:** Menjalankan stack inti web & database portable, editor `php.ini` Dual-Mode berbasis **CodeMirror 6 + lossless CST span-patcher**, PHP `.dll` Extension Catalog (`22B`), dan Embedded PTY Terminal (`05`).
* **Dependensi:** Phase 1.
* **WBS:**
  1. Implementasikan trait `ServiceDriver`, manifest loader (`service-manifest.json`), dan Port-Conflict Diagnosis Banner (`04`).
  2. Implementasikan driver inti: **Nginx**, **Apache**, **Caddy**, **PHP** (multi-versi NTS/TS + FastCGI worker pool band **`9500–9599`** + Xdebug on-demand band **`9600–9699`** + Composer + PIE + **`.dll` TS/NTS Extension Catalog `22B`**), **Node.js**, **Bun**, **Deno**, **MySQL (`:3306`)**, **MariaDB (`:3307` paralel)**, **PostgreSQL (`:5432`)**, **Redis**, dan **Mailpit (`:1025`/`:8025`)**.
  3. Bangun halaman **Services (`11`)** & **Service Detail (`22`, `22B`, `44`)** dengan **CodeMirror 6 + lossless CST span-patcher** (validasi sintaks pra-save + 1-klik `Revert last valid` di `44`).
  4. Bangun **Embedded PTY Terminal Drawer (`05`)** (`xterm.js` + `portable-pty` ConPTY, `Tauri v2 Channel`, toggle `Ctrl+J` / `Ctrl+\``, **bebas jebakan `Escape`** agar aman untuk Vim/Neovim).
* **Definition of Done (DoD):** User mengunduh Nginx + PHP 8.4 + MySQL 8.4 + MariaDB 11.4 + Mailpit (lolos SHA-256), menjalankan MySQL `:3306` & MariaDB `:3307` bersamaan, mengedit `php.ini` via form visual maupun CodeMirror 6 tanpa merusak komentar, dan menjalankan `php -v` di Terminal `05`.

---

### Phase 3 — Sites, Startup Groups, Classic Native Tray, `.myenv` Environment & 6 Portable DBs
* **Tujuan:** Menyelesaikan workflow harian developer (`01`, `02`, `08`, `09`, `10`, `10B`, `41`, `12`, `42A`, `42B`, `13`, `23`/`31`).
* **Dependensi:** Phase 2.
* **WBS:**
  1. **SiteOrchestrator & VHost Generator:** CRUD site (`09`, `41`), Folder Park, Safe Path Quoting, `myenv.json`/`myenv.local.json`, dan Site Detail (`10` Overview/Runtime & `10B` Workers/Queue/Reverb/Git/`.env`).
  2. **Startup Groups (`08`) & Hybrid Tray:** Builder grup berurutan + deteksi konflik port + **Classic Native OS Tray Menu (default)** + Opt-In on-demand **Modern Tray Popover (`320×480`, `23`/`31`)** dengan celah `>= 16px` antara `Stop all` & `Quit`.
  3. **Environment (`13`) — `.myenv` CLI Auto-Switch & Windows PATH:** Allowlist `.myenv-allowlist.json`, hook PowerShell 5.1/7+ & Git Bash (`PROMPT_COMMAND` + auto-restore `PATH`), dan Visual PATH Editor.
  4. **6 Portable Native Databases (`12`, `42A`, `42B`):** MySQL, MariaDB, PostgreSQL, SQLite/LibSQL, MongoDB (+ toggle 1-node `rs0`), Qdrant; Hybrid Launcher (DbGate/Adminer/phpMyAdmin/Qdrant/External); **`42A` Snapshots dengan Auto Pre-Restore Safety Snapshot**; **`42B` Typed-Confirm Delete Modal** yang menjaga arsip `backups/` utuh.
  5. **Dashboard (`01`, `02`, `03`, `04`, `46`, `47`):** Interactive Stack Topology Card + Master-Detail Services Inspector + Narrow `960px` responsive layout.
* **Definition of Done (DoD):** Startup Group menyalakan stack dalam 1 klik dari Native Tray; `https://shop.test` aktif; `42A` membuat `auto-pre-restore.sql.gz` sebelum restore; `42B` memblokir hapus sebelum nama DB diketik persis; `cd` di PS7 & Git Bash mengganti `php -v` & `node -v`.

---

### Phase 4 — Extended 33 Services, Non-Shell Custom Modules & Network Hub (`33`–`35`)
* **Tujuan:** Melengkapi seluruh **33 modul built-in + 9 bundled tools**, Non-Shell Custom User Modules (`43`), dan **Network Hub (`33`, `34`, `35`)**.
* **Dependensi:** Phase 3.
* **WBS:**
  1. Driver runtime & backend lanjutan: **Go, Python, Java (Temurin JDK + Maven + Gradle), Rust, .NET SDK, Flutter SDK, Erlang + RabbitMQ, Memcached, Elasticsearch, Meilisearch, MinIO, Static HTTP Server (`axum`), Embedded FTP Server (`:2121`), Optional Port-53 Wildcard DNS (`hickory-dns`), dan entri manifest FrankenPHP (`Linux/macOS/WSL-only`)**.
  2. **Non-Shell Custom User Modules (`43`):** Persisten di `custom_modules` (`executable + args_json`, unprivileged under User SID, declared port, healthcheck URL, SHA-256 opsional — nol `cmd /c`).
  3. **Network Hub (`33`, `34`, `35`):**
     * `33` Cloudflared Quick (`2h` auto-expire + quit cleanup) & Named Tunnels + banner `APP_DEBUG=true` + kill-switch `Stop all tunnels` + **print-safe QR `.myenv-qr-frame`**.
     * `34` Visual Windows Hosts (`# BEGIN MYENV MANAGED` + custom entries) & Local DNS `:53` dengan NIC health & auto-restore.
     * `35` HTTP/SOCKS5 Proxy + DPAPI Auth + Multi-Runtime Local CA Matrix & 1-klik `Renew all`.
* **Definition of Done (DoD):** Seluruh 33 modul & 9 tools tampil sesuai `SERVICE_MANIFEST.md` v1.3; `33` mendeteksi `APP_DEBUG=true` & membersihkan `cloudflared` saat quit; `43` lulus uji anti-shell-injection.

---

### Phase 5 — Unified Debug Hub (`14`–`16`), Unprivileged Cron (`17`) & 3-Step Onboarding (`20`, `40`, `21`)
* **Tujuan:** Menyelesaikan observabilitas lokal terpadu, Cron unprivileged bebas LPE, Importer non-destruktif, dan Onboarding 3 langkah non-blocking.
* **Dependensi:** Phase 4.
* **WBS:**
  1. **Unified Debug Hub (`14`, `15`, `16`):**
     * `14` Live Logs: Rust Ring Buffer + `Tauri v2 Channel` (`32–50ms`) + `@tanstack/react-virtual`, `Pause`, Regex/Case, gutter `44px`.
     * `15` Live Dumps & SQL N+1: TCP `:9912` + HTTP **`:9913`**, strict site filter (nol kebocoran antar-site), detektor N+1 & Slow Query, gated `Run EXPLAIN`.
     * `16` Mailpit Honest Sandboxed `<iframe> :8025` (nol `__TAURI__` access) + thin host toolbar.
  2. **Unprivileged Cron (`17`):** Scheduler internal di `myenv.exe` (`CreateProcessW` `executable + args_json` + `CREATE_NO_WINDOW`, nol rute ke `--helper`), tabel `cron_runs` + Hybrid Dark Last Run Inspector, dan tab read-only Windows Task Scheduler.
  3. **Importer & 3-Step Non-Blocking Onboarding (`20`, `40`, `21`):**
     * `20` Step 1: Stack Preset + Privilege Mode + Read-Only Laragon/XAMPP/WAMP/Herd Conflict Preview + Collapsible Directories & Portable Mode.
     * `40` Step 2: Non-blocking 6-item SHA-256 install (Nginx, PHP, MySQL, Redis, Mailpit, Local CA) + Pause/Retry + Corporate Proxy / Offline `.zip` + `Continue in background`.
     * `21` Step 3: Starter templates + editable project name & HTTPS `.test` domain + link existing folder.
* **Definition of Done (DoD):** Flood `50k` baris log/detik menjaga CPU `< 1%`; `window.__TAURI__` di iframe `16` bernilai `undefined`; Cron berjalan unprivileged tanpa menyentuh `--helper`; Onboarding 3 langkah selesai non-blocking & migrasi sampel Laragon nol overwrite.

---

### Phase 6 — Hardened AI & MCP Ecosystem (`18`, `24`, `25`, `26`, `36`)
* **Tujuan:** Menyelesaikan pusat orkestrasi AI coding agents & Local LLM dengan standar keamanan fail-closed.
* **Dependensi:** Phase 5.
* **WBS:**
  1. **Hardened MCP Server (`18`, `26`) & `myenv.exe --mcp-stdio`:** Endpoint `:7685`, Bearer token DPAPI + rotasi, CORS allowlist, `26+` tools, **`30s` Fail-Closed Approval Modal (`26`)** (`Allow once` Primary CTA, `+30s`, queue, `Always allow` diblokir pada destructive tools, secret masking, Windows Toast saat minimized).
  2. **Built-in AI Memory FTS5 (`24`):** FTS5 List default (Global/Project), Revisions (`Rev 1..N`), Diff viewer, Linked Memories, dan Export/Import Backup JSON *(nol 3D/2D graph di v1.0)*.
  3. **AI Coding CLIs & Skills (`36`):** Deteksi 12 klien, **Preview diff & `.bak` backup** sebelum injeksi MCP, Disconnect, Project scope dropdown, Hardlink/Auto-sync skills, dan MCP Activity + Revoke.
  4. **Local AI (`25`):** GPU VRAM & suhu strip, Ollama (`Loaded`/`Unload` vs `On disk`), `llama.cpp` (CPU/CUDA/Vulkan + HF GGUF resumable SHA-256 + `Fits in VRAM`), dan **`n8n`** native card.
* **Definition of Done (DoD):** Claude Code / Antigravity / Cursor terhubung lewat preview diff + `.bak`, memicu modal `26` (`30s` fail-closed), mencatat audit ter-masking, dan membaca/menyimpan memori FTS5 lintas sesi.

---

### Phase 7 — 10-Tool Lean Toolbox (`06`), Command Palette (`07`), Settings/Reset (`19`, `19B`) & UX/WCAG Polish
* **Tujuan:** Menyelesaikan 10 utilitas offline ringan tanpa bloat RAM, Command Palette patuh SC 2.4.3, Updates/Defender/3-Tier Reset, serta paritas visual & aksesibilitas lintas 42 layar.
* **Dependensi:** Phase 6.
* **WBS:**
  1. **10-Tool Lean Offline Developer Toolbox (`06`):** Code Playground (`CodeMirror 6`), JSON/YAML/TOML, Base64/URL/JWT, Hash & UUID, Regex (anti-ReDoS), Timestamp/Timezone, `.env` Diff (masked default), Port/Process Killer (`PID 4` blocked), Chmod & Cron Helper (nol footgun `0755`), QR Local URL (`.myenv-qr-frame` white quiet zone). State di **Zustand** (DOM di-unmount saat tutup).
  2. **Command Palette (`07`, `Ctrl+K`):** Navigasi cepat layar/site/service/DB/aksi; **`Tab`/`Shift+Tab` strict focus navigation (SC 2.4.3)**, sub-aksi via `Alt+Enter`/`→`.
  3. **Settings (`19`) & Updates / Defender / 3-Tier Reset (`19B`):** General, Appearance, Paths, Helper, Global Ports/VHost, Sidebar 10-Destination Visibility Grid, Updates SHA-256 + graceful stop, 1-klik copy PowerShell Windows Defender exclusion, dan 3-Tier Reset (Tier 3 Typed-Confirm `RESET MYENV` + checkbox preservasi `Sites/` & `backups/` aktif default).
  4. **Visual Parity & WCAG 2.2 AA Sign-Off:** Jalankan `@axe-core/playwright` (Light & Dark, `1280×672` 150% DPI & `960×900`) serta FigCraft `compare_design` terhadap layar kunci `MyEnv-UI.figcraft`.
* **Definition of Done (DoD):** Semua 10 utilitas Toolbox bekerja 100% offline dengan unmount RAM bersih; `0` pelanggaran `@axe-core/playwright` Critical/Serious; `compare_design` nol diff struktural.

---

### Phase 8 — Packaging (`< 25 MB`), Authenticode Signing, Security Audit & Real-Windows E2E
* **Tujuan:** Merilis installer NSIS & arsip Portable Windows yang terverifikasi ukuran, memori, keamanan (`ARCHITECTURE.md §9`), dan stabilitas shutdown.
* **Dependensi:** Phase 7.
* **WBS:**
  1. **NSIS Installer (`MyEnv-Setup-<ver>.exe`, target `< 25 MB`)** & **Portable Mode (`MyEnv-Portable-<ver>.zip`)** — memverifikasi ukuran single multi-call binary `myenv.exe` (`strip = true`, `lto = "thin"`, `opt-level = "z"`/`"s"` sesuai benchmark).
  2. **GitHub Actions CI/CD, Authenticode Code Signing & Signature-Checked Auto-Updater.**
  3. **Full Security Verification (`ARCHITECTURE.md §9`):** Jalankan seluruh 9 gerbang tes otomatis keamanan (Helper ACL/HMAC/Nonce, Non-Shell Cron/Custom, `PID 4` block, SHA-256 tampering, MCP `30s` fail-closed & destructive block, Mailpit iframe `__TAURI__` isolation, Tunnel quit cleanup, DB Restore/Delete guards, Authenticode verify).
  4. **NFR Benchmark & Clean Shutdown Stress-Test:** Verifikasi cold start **`< 1.5s`**, idle RAM **`< 120 MB`** (Classic Native Tray default), flood `50k` log/detik CPU `< 1%`, dan `0` proses anak/NIC DNS tertinggal setelah Quit.
* **Definition of Done (DoD):** Lulus instalasi bersih pada VM Windows 10 & Windows 11 akun user biasa (dengan path folder berspasi) dan seluruh skenario E2E + NFR hijau.

---

### Phase 9 — Post-v1.0 / v1.5 & v2.0 Roadmap (Arsip di `MyEnv-UI-archive-64screens.figcraft`)
* **v1.5 / v2.0 Open Plugin Market (`.myenv-plugin`, gratis & SHA-256 verified):**
  * **Remote Servers BYO Linux SSH / SFTP / Dual-Mode Deploy / `systemd` / Certbot / `UFW`** (`56`–`61`, dedicated Prod port band `33300+` Read-Only, `$SSH_CONNECTION` + 60s dead-man's switch UFW).
  * **Multi-Node Database Clustering & Non-Portable/Exotic Engines** (`50`–`55`, band `13300+`): MySQL Group Replication/GTID, MariaDB GTID, PostgreSQL WAL Standby, MongoDB 3-Node PSA, SQL Server, ClickHouse (WSL2/Linux container), Neo4j, Kafka, OpenSearch, SamWaf, NTP Server.
  * **Developer Toolbox 32-Tool Studio, Offline Rust WebP/AVIF/MozJPEG Image Studio & Custom Webview Tools** (`62`–`64`).
  * **Containers (`Podman WSL2` & `Docker Compose`), `frpc` TCP Tunnels, & Cross-Platform (`MacOsPlatform` / `LinuxPlatform`).**

---

## 3. Strategi pengujian & verification gates

| Lapisan pengujian | Tooling & cakupan | Kriteria lolos (Gate) |
| :--- | :--- | :--- |
| **Rust Unit & Security Contract Tests** | `cargo test --workspace` | Parsing VHost/path spasi, lossless CST `php.ini`, `GlobalPortRegistry`, `rcgen` CA, N+1 fingerprint, serta seluruh 9 tes keamanan `ARCHITECTURE.md §9` lulus 100%. |
| **Frontend Static & Component Tests** | `tsc --noEmit`, `eslint`, `vitest` + Testing Library | Nol error TypeScript; 69 komponen Code Connect, Zustand persistence Toolbox, `Toast/Undo` `8s` SC 2.2.1, dan kunci i18n `en.json`/`id.json` teruji. |
| **E2E, Visual Parity & A11y QA** | Playwright / Tauri WebDriver + `@axe-core/playwright` + FigCraft `compare_design` | Alur 4 Prototype Flows diuji pada Light & Neutral Graphite Dark (`1440×900`, `1280×672` 150% DPI, `960×900`); **0 pelanggaran WCAG 2.2 AA** Critical/Serious; `window.__TAURI__ === undefined` pada iframe Mailpit `:8025`. |
| **Real-Windows Clean VM Benchmark & Smoke** | VM Windows 11 bersih (akun non-admin + path berspasi) | 1. NSIS `< 25 MB`, cold start `< 1.5s`, idle RAM `< 120 MB`.<br>2. Simulasi bentrok `:80` (`PID 4` IIS) & `:3306` -> uji `04` Diagnose & Self-Heal.<br>3. Jalankan Laravel (PHP 8.4 + MySQL `:3306` + MariaDB `:3307` + Redis + Mailpit + Dumps `:9912`/`:9913`) + Next.js serentak.<br>4. Uji `.myenv` di PS7 & Git Bash, `42A` Restore Guard & `42B` Typed-Confirm Delete, Cloudflared `APP_DEBUG` guard, dan MCP `30s` Approval Modal (`26`). |

---

## 4. Risk register & mitigasi teknis

| Risiko | Dampak | Kemungkinan | Strategi mitigasi terkunci (v1.5) |
| :--- | :---: | :---: | :--- |
| **Windows Defender / SmartScreen false positive & scan I/O `composer`/`npm`** | Tinggi | Tinggi | Authenticode Code Signing pada `myenv.exe` & NSIS; **dilarang** mengubah eksklusi Defender diam-diam; `19B` menyediakan perintah PowerShell `Add-MpPreference` transparan untuk user. |
| **Pembengkakan installer (`> 25 MB`) atau idle RAM (`> 120 MB`)** | Tinggi | Sedang | Dikunci struktural: 1 multi-call Rust binary (`myenv.exe`), Classic Native Tray default, CodeMirror 6 (bukan Monaco), Zustand unmount (bukan `keep-mounted`), dan 10-Tool Lean Toolbox. |
| **PHP FastCGI (`php-cgi.exe`) deadlock / hang di Windows** | Tinggi | Tinggi | Worker pool `4–8` `php-cgi.exe` di band port `9500–9599` + `PHP_FCGI_MAX_REQUESTS=0` + auto-respawn di `ProcessSupervisor`. |
| **Tabrakan port atau kill salah sasaran pada `PID 4 (HTTP.sys)`** | Kritis | Sedang | `GlobalPortRegistry` (`allocated_ports`), blokir mutlak `pid <= 4`, deteksi `W3SVC`/IIS, dan `GetProcessTimes` start-time verification sebelum terminasi proses user. |
| **Korupsi InnoDB/WAL akibat folder Cloud-Sync (OneDrive/Dropbox)** | Kritis | Sedang | Deteksi otomatis path cloud-sync di `20` & `19` + guard non-destructive `ibdata1`/`PG_VERSION`/`WiredTiger` + Auto Pre-Restore Safety Snapshot (`42A`). |
| **LPE atau shell injection lewat Cron (`17`) / Custom Module (`43`)** | Kritis | Rendah | Eksekusi 100% di bawah User SID via `CreateProcessW` non-shell `executable + args[]` + `CREATE_NO_WINDOW`; nol rute ke `--helper` dan nol `cmd /c`. |
| **Kegagalan sinkronisasi ulang NIC DNS `:53` / proses orphan saat crash** | Tinggi | Rendah | Windows Job Objects (`KILL_ON_JOB_CLOSE`), snapshot DNS adapter sebelum aktivasi `:53` dengan auto-restore saat startup/quit, serta WAL checkpoint SQLite. |
