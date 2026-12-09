# Red-Team Cross-Discipline Audit — Product/PRD, Frontend/Tauri v2 & QA/Destructive Safety (64 Layar)

**Panel Lintas Disiplin COLABS:**
* **Bagian A — Product, PRD, User Flow & Prototype Wiring:** **Ethan** (Senior Product & Business Analyst) — Verdict: **`HIGH RISK — SEVERE SCOPE CREEP & BROKEN WIRING`**
* **Bagian B — Frontend, Tauri v2 Desktop Engineering & Handoff:** **Noah** (Senior Frontend Engineer) — Skor **`3.3 / 10.0`** · Verdict: **`NO-GO / MAJOR RE-SCOPING REQUIRED`**
* **Bagian C — QA, Destructive Safety, 7-State, WCAG 2.2 AA & `break-ui`:** **Daniel** (Senior QA Engineer) — Skor **`3.1 / 10.0`** · Verdict: **`BLOCKED`**

**Target Audit:** [MyEnv-UI.figcraft](../../design/MyEnv-UI.figcraft) (`01 Tokens & Components` + 64 layar `02 Desktop UI`, 100% read-only via `figcraft_figcraft-live`) · [PRD.md](../PRD.md) v1.3 · [USER_FLOW.md](../USER_FLOW.md) v1.2 · [DESAIN.md](../DESAIN.md) v1.4 · [SERVICE_MANIFEST.md](../SERVICE_MANIFEST.md) v1.2 · [design.md](../../design.md) · [design/README.md](../../design/README.md)  
**Tanggal:** 8 Desember 2026

> [!CAUTION]
> **Konvergensi Panel Lintas Disiplin (3-dari-3 Sepakat `NO-GO / BLOCKED`):**  
> Secara independen, **Ethan**, **Noah**, dan **Daniel** semuanya tiba pada kesimpulan keras yang identik: **64 layar saat ini menggabungkan 6 produk terpisah ke dalam rilis v1.0**, melanggar 3 dari 4 NFR inti (`< 25 MB` installer, `< 120 MB` idle RAM, `< 1.5s` cold start), meninggalkan fitur inti Windows v1.0 tanpa desain, mematahkan 12 layar prototype + 22 konflik `onClick`, serta mengandung jalur langsung menuju **outage server produksi, salah target `DROP` via tabrakan `:13306`, SSH UFW lockout, eskalasi privilese MCP, dan kegagalan WCAG 2.2 AA**.

---

# Bagian A — Red-Team Audit Produk, PRD, User Flow & Prototype Wiring (Ethan)

> **Brutal Verdict (Ethan):** **`HIGH RISK — SEVERE SCOPE CREEP & BROKEN PROTOTYPE WIRING`**  
> MyEnv memulai visi sebagai pengganti **Laragon / XAMPP / Laravel Herd** yang ringan (`< 25 MB` installer, `< 120 MB` idle RAM, `< 1.5s` cold start). Namun gelombang **Wave 6, Wave 8, dan Wave 9** mengubah v1.0 menjadi **6 produk terpisah** yang dijejalkan ke dalam **64 layar dan 15 destinasi sidebar**: (1) Local Dev Environment, (2) Enterprise 9-Engine Multi-Node DB Cluster Orchestrator, (3) Vendor-Neutral Cloud VPS SSH/SFTP/Deploy/UFW/Certbot Control Panel, (4) 32-Tool Offline Utility Suite + Rust AVIF/WebP Image Studio, (5) Podman/Docker Container Manager, dan (6) Local AI / MCP / 3D Knowledge Graph / Proxy Platform.  
> Tragisnya, sementara tim membakar 18 layar untuk fitur v2.0, **fitur inti Windows v1.0 di PRD sendiri tidak memiliki desain UI sama sekali** (`.myenv` CLI hook manager, PHP `.dll` Extension Catalog, 12 dari 13 tab Site Detail, real Laragon conflict importer, Defender/Firewall friction, Auto-Updater, Backup/Restore/Uninstall). Lebih parah lagi, inspeksi langsung JSON FigCraft membuktikan **12 dari 64 layar (18,75%) tidak bisa dijangkau sama sekali**, **22 node memiliki handler `onClick` ganda yang saling bertabrakan** (termasuk 4 layar `Servers` yang jika diklik Dark Mode malah melempar user ke `55 MySQL Clusters Dark`), dan **12 link sidebar utama mati total**.

## A.1 Audit Scope Bloat & Feature Creep ("Six Products in a Trench Coat")

1. **Bukti Langsung Scope Creep di Dokumen Sendiri (*Smoking Gun*):** [SERVICE_MANIFEST.md §5](../SERVICE_MANIFEST.md#L237) bagian `Blueprint ekstensi v2.0` **secara eksplisit masih menulis** bahwa `ClickHouse, Neo4j, SQL Server, MySQL/MariaDB Cluster, Podman, dan frpc/frps` dijadwalkan untuk **v2.0 Open Plugin Market**. Inkonsistensi jumlah modul juga tersisa di [PRD.md](../PRD.md#L136) (`~32 modul + 8 tools`) vs [PRD.md](../PRD.md#L341) (`~36 modul + 9 tools`), serta [SERVICE_MANIFEST.md](../SERVICE_MANIFEST.md#L85) (`32` vs `36`).
2. **Konflik Keras terhadap NFR (`< 25 MB` & `< 120 MB`):** Membundel Monaco + xterm + 3D graph + AVIF/WebP/MozJPEG codecs + `russh` + `hickory-dns` + `libunftp` + `axum` + `rusqlite` dalam satu v1.0 langsung mengancam batas binary & RAM.
3. **Risiko Liabilitas Produksi di v1.0 (`56`–`61` Remote Servers):** Satu bug pada parser `ufw`, SFTP, atau hook migrasi dapat melumpuhkan server produksi nyata milik pengguna.
4. **Over-Engineering Database Lokal (`50`–`55`):** Membangun orkestrator native Windows untuk MySQL Group Replication 9-node Paxos, 15-replica GTID, PG WAL Streaming, MongoDB RS, ClickHouse (yang tidak punya binary Windows resmi!), dan Neo4j JVM adalah jebakan maintenance tak berujung.
5. **DevToys / Squoosh Clone (`62`–`64`):** Tidak menjawab masalah inti migrasi dari Laragon/XAMPP/Herd.

### Daftar Eksekusi `CUT / MERGE / DEFER-TO-V2` (Reduksi `64 -> ~26–28` Layar Inti v1.0)

| Keputusan | Screen # & Frame ID | Nama Layar | Alasan Brutal Red-Team |
| :--- | :--- | :--- | :--- |
| **DEFER-V2** | `56` (`25088`), `57` (`25547`), `58` (`25884`), `59` (`26221`), `60` (`26558`), `61` (`27147`) | **Entire Wave 9 Remote Servers Suite (6 layar)** | Produk terpisah (Termius + Cyberduck + Forge). Risiko melumpuhkan server produksi terlalu tinggi untuk v1.0. |
| **DEFER-V2** | `50` (`22408`), `51` (`22748`), `52` (`23088`), `53` (`24298`), `54` (`23428`), `55` (`24008`) | **Entire Wave 8 Multi-Node DB Clustering & Exotic DBs (6 layar)** | `SERVICE_MANIFEST.md §5` sendiri menaruhnya di v2.0. Pertahankan hanya **MariaDB paralel (`:3307`) & SQLite** di dalam `12 Databases`. |
| **DEFER-V2** | `32` (`16138`), `48` (`19488`) | **Containers — Podman & Docker (2 layar)** | Kontradiksi langsung dengan visi *"native tanpa Docker/WSL wajib"*. Tunda ke v1.5/v2.0. |
| **DEFER-V2 / CUT** | `62` (`27447`), `63` (`28089`), `64` (`28731`) | **Developer Toolbox 32-Tool Suite & Image Studio (3 layar)** | Feature bloat non-core yang mengancam `< 25 MB`. Sisakan 6–10 utilitas teks/dev ringan di drawer kompak. |
| **DEFER-V2** | `24` *(2D/3D Graph)* & `25` *(`CLIProxyAPI`)* | **AI Memory 3D Graph & CLIProxyAPI Router** | Fokuskan `24` ke FTS5 List + Markdown Editor; tunda `CLIProxyAPI` ke v1.5. |
| **CUT (Design Debt)** | `27`, `28`, `29`, `30`, `48`, `49`, `55`, `61` *(8 dari 10 duplikat Dark manual)* | **Duplikat Manual Graphite Dark Mode** | FigCraft sudah punya Variable Mode Light/Dark. Pertahankan maksimal `03 Dashboard Dark` & `31 Tray Dark` sebagai parity QA; sisanya pakai variable-mode switch. |
| **MERGE** | `20`, `38`, `39`, `40`, `21` | **5-Step Onboarding -> 2–3 Step Non-Blocking Setup** | Pangkas friksi, hapus paradoks Portable Mode (`39`), dan gunakan *Just-in-Time* UAC/Helper priming. |
| **MERGE** | `14`, `15`, `16` | **Logs + Dumps + Mailpit -> 1 Modul `Debug` (3 Tab)** | Memangkas 2 destinasi sidebar sekaligus menyatukan sesi debugging. |
| **MERGE** | `13` + `06` + `19`/`37` | **Tools vs Toolbox & Settings `19`/`37`** | Akhiri dual-entry Toolbox, hapus duplikat `HTTPS/CA` & `Local DNS/Hosts` dari Settings, satukan `Appearance`. |
| **SPLIT / MOVE** | `42` (`20776`), `60` (`26558`), `45` (`21572`) | **Franken-Modals & Spec Poster** | Pecah `42` menjadi `42a` + `42b`; pindahkan `45 UI States` ke Page `01 Tokens & Components`. |

## A.2 PRD ↔ FigCraft Gap Matrix (10 Persyaratan Inti v1.0 yang Hilang)

| # | Requirement PRD & AC Ref | Status di FigCraft (64 Layar) | Risiko v1.0 |
| :---: | :--- | :--- | :--- |
| 1 | **`.myenv` CLI Auto-Switch Manager (`PowerShell` ExecutionPolicy & `Git Bash` allowlist)** (`AC-CLI-01`) | **HILANG TOTAL (0 layar)** | **Blocker** — fitur pembeda utama FlyEnv tanpa UI sama sekali. |
| 2 | **Guided Importer Laragon/XAMPP/Herd (Conflict Preview & Selective Import)** (`AC-ONB-03`) | **MINIM** (1 kotak 2 baris di `38`, 0 layar di `13`) | **Tinggi** — migrasi penuh konflik domain/port/PHP tidak tertangani. |
| 3 | **Site Detail 12/13 Tabs (Workers/Queue/Reverb, Git, `.env`/`myenv.json`, VHost, Scripts)** (`AC-SITE-03`) | **12/13 TAB KOSONG** (`10`/`47` hanya `Overview`) | **Tinggi** — alur harian Laravel/Full-stack belum didesain. |
| 4 | **Service Detail: PHP `.dll` Extension Catalog (TS/NTS) & Multi-Version Manager** (`AC-SVC-01`) | **4/5 TAB KOSONG** (`22`/`44` hanya `Config`) | **Tinggi** — pain point nomor 1 PHP Windows belum terdesain. |
| 5 | **Windows Defender / SmartScreen / Firewall Exclusions** | **HILANG DI PRD & FIGCRAFT (0 layar)** | **Tinggi** — Defender memperlambat `composer`/`npm` 5–10× di Windows. |
| 6 | **Auto-Updater & Portable vs NSIS Update Path** (PRD §4.10) | **HILANG (0 layar)** — tab `Updates` di `19` mati | **Menengah** — kontrak graceful stop & binary verification absen. |
| 7 | **Config Backup/Restore & Clean Uninstall (Local CA & Helper Cleanup)** (PRD §4.9–4.10) | **HILANG (0 layar)** — tab `Reset` di `19` mati | **Menengah–Tinggi** — risiko meninggalkan Root CA & Windows Service yatim. |
| 8 | **Port-Conflict Diagnosis Modal (Verified PID / `PID 4 HTTP.sys`)** (PRD §4.5) | **TIDAK LENGKAP** (`04` hanya banner 3 tombol mati) | **Menengah** — berisiko salah kill proses sistem. |
| 9 | **Cron Job Editor, Run History (`cron_runs`) & Command Shortcuts** (`AC-DBG-03`) | **3/4 TAB KOSONG + 0 MODAL** | **Menengah** — tidak bisa melihat log error cron. |
| 10 | **Local AI: `n8n` Management & GPU VRAM Monitor** (PRD §2, §4.8) | **HILANG** di `25 Local AI` | **Menengah** — pengguna LLM lokal menebak-nebak hingga crash OOM. |

## A.3 Audit Forensik Prototype Wiring Aktual (`flows` & `interactions` FigCraft JSON)

Berbeda dari klaim [design/README.md §4](../../design/README.md#L33-L42) (*"fully wired"*), inspeksi JSON `MyEnv-UI.figcraft` membuktikan:

| Metrik Prototipe | Hasil Aktual Terverifikasi | Status |
| :--- | :--- | :---: |
| **Total Flow Entry Points (`flows`)** | **1** (`start: 258` saja — 0 entry point untuk Onboarding, Tray, Narrow, atau States) | **KRITIS** |
| **Layar Unreachable dari `258`** | **12 dari 64 layar (18,75%):** `04`, `20`, `38`, `39`, `40`, `21`, `23`, `31`, `44`, `45`, `46`, `47` | **FAIL** |
| **Layar Total Dead-End (0 in, 0 out)** | **1 layar:** `45` (`21572`) | **FAIL** |
| **Node dengan `onClick` Ganda / Konflik Destinasi** | **22 node** (**15 konflik destinasi ganda** + **7 duplikat identik**) | **KRITIS** |
| **Link Sidebar Utama Mati karena Duplikasi Wave** | **12 layar rusak:** `Nav/Cron` mati di 6 layar Wave 6 (`32–35, 48–49`); `Nav/Databases` mati di 6 layar Wave 9 (`56–61`) | **KRITIS** |
| **Sidebar / Rail Rusak Parah (11/14 link mati)** | **5 layar:** `02` (`636`), `03` (`1018`), `04` (`2362`), `46` (`21926`), `47` (`22057`) | **KRITIS** |
| **Modal Tanpa Escape (`Esc`) Dismiss** | **5 dari 6 modal:** `41`, `42`, `43`, `53`, `60` (hanya `26` punya `Esc`) | **FAIL** |
| **Overlay Hardcoded Return ke `01 Dashboard` (`258`)** | **6 dari 6 overlay global:** `05`, `06`, `07`, `62`, `63`, `64` | **FAIL** |
| **Kontrol Global & Inti 100% Mati** | `Stack Health Pill` (`0/64`), `` Ctrl+` `` (`0/64`), `07` hasil pencarian (`0/5`), `62` gallery cards (`11/12`), `19`/`37` Settings tabs (`9/11`), `10` Site Detail (`12/13`), `22` Service Detail (`5/5`), `55` DB Dark rail/tabs (`100%`) | **FAIL** |

**Cacat Wiring Paling Fatal (Exact Node ID):**
* **Seluruh 5 Layar Onboarding** memiliki 8 node `onClick` bentrok/duplikat (`13785`, `20098`, `20097`, `20174`, `20173`, `20250`, `20249`, `13788`).
* **4 Layar Wave 9 Servers (`56, 58, 59, 60`)** punya `Titlebar/ThemeToggle` (`25111`, `25907`, `26244`, `26581`) dengan 2 `onClick` bentrok ke `1018` DAN **`24008` (`55 MySQL Clusters Dark`)**!
* **7 Layar Wave 6 & 8 (`32, 48, 33, 49, 50, 55, 53`)** juga memiliki `ThemeToggle` bentrok ganda.
* **Konsolidasi IA Sidebar Usulan (`15 -> 8` Destinasi):** `Dashboard`, `Sites`, `Startup Groups`, `Services`, `Databases`, `Network`, `Debug` (`Logs | Dumps | Mailpit`), `AI & MCP` + pinned footer `Stack Health` & `Settings` (`Cron` di bawah Automation/Settings; `Toolbox` murni drawer `Ctrl+Shift+T`).

---

# Bagian B — Red-Team Audit Frontend, Tauri v2 Desktop Engineering & Handoff (Noah)

> **Verdict Gate (Noah):** **`NO-GO / MAJOR ARCHITECTURAL RE-SCOPING REQUIRED`** — **Skor Komposit: `3.3 / 10.0`**  
> * Design-to-Code Handoff & Token Parity: **`2.5 / 10`** · NFR Budget (`<25MB`/`<120MB`/`<1.5s`): **`3.0 / 10`** · Windows Chrome, DPI & Responsive: **`3.0 / 10`** · Heavy State, Virtualization & Security: **`3.5 / 10`** · Cross-Platform Portability: **`4.5 / 10`**

## B.1 Runtuhnya Handoff Design-to-Code
1. **Absen Total Code Connect (`0 / 65` mapped):** `figcraft.connect.json` tidak ada; `59/65` master tidak punya `componentPropertyDefinitions`; hanya 3 `COMPONENT_SET` (`24`, `104`, `215`); pada `23 Tray` (`12784`), `components: {}` (0% reuse).
2. **`0%` Reuse `Component State Matrix` (`19088`) & 15 Primitif Inti Hilang:** Tidak ada master `Modal`, `Drawer`, `DataTable`, `Tabs`, `Select`, `SplitPane` (0 drag-resize handle di 64 layar!), `Tooltip`, `InlineAlert`, `EmptyState`, `Skeleton`, `HybridDarkCodeWell`, `Card`, `Checkbox/Radio/Slider`, `Breadcrumb`, maupun `ContextMenu`.
3. **Konflik Tailwind v4 (`@theme`) & Hybrid Dark Code Well:** 0 `codeSyntax` web di FigCraft, drift Obsidian (`#070A0C`) vs Neutral Graphite (`#111317`), 0 variabel spacing/radius/elevation, dan 12 Hybrid Dark Code Wells akan rusak bila Tailwind memakai `dark:` berbasis `html.dark` saja (wajib `@custom-variant dark (&:where(.dark, .dark *, [data-well-theme="dark"], [data-well-theme="dark"] *));`).
4. **Bom Waktu Missing Local Fonts (`5,991` Layer):** `Geist` (`4,246`) & `JetBrains Mono` (`1,745`) tidak terpasang lokal sehingga seluruh kalkulasi lebar teks akan bergeser `±6–12%` saat self-host `.woff2` (`~280–550 KB`) diaktifkan.

## B.2 Audit Realistis Budget NFR (Installer `< 25 MB` · Idle RAM `< 120 MB` · Cold Start `< 1.5s`)

| Subsistem / Layar Desain | Biaya NSIS (Compressed) | Biaya RAM Idle / Aktif (WebView2 + Rust) | Vonis NFR |
| :--- | :---: | :--- | :---: |
| **Tauri v2 + Rust Core** + React/Tailwind/Fonts | `~8.4 – 12.7 MB` | **Idle: `~80 – 115 MB`** *(headroom sisa tipis!)* | Baseline ketat |
| **Second WebView2 Window: System Tray (`23`/`31`)** | `+0.1 MB` | **IDLE KILLER: `+45 – 75 MB` persisten** jika pre-warmed (Total Idle **`125–190 MB`** -> **BREACH `< 120 MB`**!); jika destroy/recreate: **lag `400–900ms` + white flash**! | **CATASTROPHIC FAIL** |
| **Monaco Editor + Workers (`22`, `44`, `57`, `06`)** | `+2.2 – 3.8 MB` | Aktif: `+60 – 130 MB` (eager load = `+600–1200ms` cold start) | **HIGH RISK** |
| **AI Memory `3D` Graph (`24`)** (`three.js`) | `+1.2 – 2.5 MB` | Aktif: `+80 – 180 MB` WebGL GPU/RAM | **KILL CANDIDATE** |
| **Offline Rust Image Studio (`63`)** (`ravif`/`libwebp`/`mozjpeg`/`resvg`) | **`+4.5 – 8.5 MB`** *(+12–22 MB raw!)* | Aktif: `+80 – 220 MB` bitmap decode + CI toolchain bloat | **CATASTROPHIC FAIL** |
| **`keep-mounted` 90% Toolbox Drawer (`06`, `62`–`64`)** | `+0.8 – 1.5 MB` | **Permanen: `+120 – 320 MB`** karena `AC-TOOL-01` melarang unmount! | **HIGH RISK** |
| **3 Sidecar Rust Terpisah** (`myenv.exe`, `myenv-helper.exe`, `myenv-mcp-stdio.exe`) | **`+4.0 – 7.0 MB`** *(duplikasi `std`/`tokio`)* | — | Wajib multi-call binary! |
| **TOTAL REALISTIS 64 LAYAR SAAT INI** | **`~22.0 – 36.5 MB` (BREACH!)** | **Idle `125–190 MB` (BREACH!) · Aktif `380–750+ MB`** | **GAGAL 3 DARI 4 NFR!** |

## B.3 Bencana Native Chrome Tauri v2, Windows DPI Scaling & Responsive Fraud

1. **Custom Titlebar & Overlay Lockout (`32`, `12382`, `14273`, `20741`, `28590`):**
   * Tombol caption `24×24px` dengan `paddingRight: 16px` melanggar Fitts's Law & mematikan Windows 11 Snap Layouts (`WM_NCHITTEST` butuh `46×40px` flush kanan `paddingRight: 0`).
   * **Onboarding (`20`, `38`–`40`, `21`) punya 0 tombol Minimize/Maximize/Close** — user terjebak frameless window kecuali `Alt+F4`!
   * **Seluruh Modal Scrim & 90% Toolbox Drawer mulai dari `y=0, h=900`**, mengubur `App/Titlebar` (`y=0..40`) sehingga jendela tidak bisa digeser atau ditutup!
2. **Matematika Windows 150% DPI (`1920×1080 @ 150%` = `1280×672` CSS px, DEFAULT Laptop 14" Windows 11!):**
   * `Nav/Sidebar` Expanded membutuhkan **`833px`** tinggi dan `IconRail` membutuhkan **`753px`** -> **OVERFLOW VERTIKAL `-161px` / `-81px`** dengan `clip: true` (Cron, AI & MCP, Stack Health, dan Settings terpotong habis!).
   * `10 Site Detail` 4-kolom hanya menyisakan center **`504px`** (`Site Inner Nav` terpotong `-179px`).
   * `57 Servers` 4-pane kolaps menjadi terminal **`440px` (~57 kol, gagal standar 80-kol POSIX!) × `159px` (~6 baris!)**.
   * `62`–`64` Toolbox Drawer Header (`1,124px` min width) **overflow `-260px`** pada `960px` split-screen!
3. **Responsive Fraud (`46` & `47`):** Keduanya wireframe lepas berisi tombol ASCII `"v1.0.0 · EN · - □ ×"` — meninggalkan **62 dari 64 layar tanpa spesifikasi responsive** di `960px–1280px`.

## B.4 Jebakan Arsitektur Komponen Berat, Estimasi & Top 10 Kill-List FE/Tauri

* **Dual-Mode `php.ini` (`22`/`44`):** Wajib **lossless CST span-patcher** + kunci Visual Form saat syntax error agar komentar tidak hancur.
* **Synced SFTP `cd` (`57`):** Sangat rapuh di BYO Linux SSH (non-OSC 7 / custom prompt / `tmux`); **jangan pernah menyuntikkan teks `[SFTP Sync]` palsu ke buffer PTY** — jadikan opt-in OSC 7 pasif + tombol manual `Sync CWD`.
* **Masking `.env` Produksi di Monaco (`57`):** Berisiko menimpa `DB_PASSWORD` produksi dengan literal `••••••••••••` saat `Ctrl+S` — ganti dengan **Structured Key-Value Masked Editor**!
* **Custom Webview Tool (`62`):** Menabrak `X-Frame-Options` (`<iframe>`) atau *HWND Airspace Problem* + `+45–80 MB` RAM + risiko RCE IPC (Tauri `ChildWebview`) — **tunda ke v2.0**!
* **Virtualisasi & RTL:** Wajib Rust Ring Buffer + Tauri v2 `Channel` batching (`32–50ms`) + `@tanstack/react-virtual`; RTL patah pada panah ASCII `<-`/`>` dan teks teknis tanpa `<bdi dir="ltr">`.
* **Estimasi Realistis 64 Layar Penuh:** **`40.5 – 55.5 minggu` (~10–14 bulan untuk 2 senior engineer!)**

**Top 10 FE/Tauri Kill-List & Architecture Fixes (Noah):**
1. **DEFER ke v1.5–v2.0:** Wave 9 Remote Servers (`56`–`61`), Image Studio (`63`), & Custom Webviews (`62`) -> hemat **`-11 s.d. -15 minggu`** & **`-5–8.5 MB`** binary.
2. **KILL PERMANEN:** Mode `3D Graph` (`24`) (`-1.5–2.5 MB` JS, `-80–180 MB` RAM) & pangkas Toolbox v1.0 ke 10–12 tool inti.
3. **RE-ARCHITECT NFR RAM:** Default **Classic Native OS Tray Menu** (`-45–75 MB` idle RAM) + **1 multi-call Rust binary** (`-4–7 MB` NSIS).
4. **GANTI MONACO -> CodeMirror 6 (`@codemirror/*`):** `~200 KB` gzipped & `~15–30 MB` RAM (vs `3.5–7.5 MB` & `60–130 MB` Monaco).
5. **FIX TAURI CHROME P0:** Tombol caption `46×40px` flush kanan + Win32 `WM_NCHITTEST`, pasang Window Controls di Onboarding, dan turunkan semua Modal Scrim & Drawer ke `top: 40px` (`Titlebar` selalu `z-50`).
6. **FIX DPI & LAYOUT P0:** `Nav/Sidebar` tengah `flex-1 overflow-y-auto min-h-0`, maks 3 pane di `<= 1366px`, `react-resizable-panels`, naikkan `11px` mono -> `12px`, ubah Toolbox search `Ctrl+K` -> `/`.
7. **GANTI `keep-mounted` DOM -> Zustand/Jotai State Store** (`-120–300 MB` RAM).
8. **WAJIBKAN Ring Buffer + Tauri `Channel` Batching + `@tanstack/react-virtual`** pada semua stream.
9. **GANTI `.env` Monaco Masking -> Structured Key-Value Editor** & SFTP opt-in OSC 7.
10. **BEKUKAN PAGE 2** sampai P0 Design System + Tailwind v4 `@theme` + `figcraft.connect.json` + `[data-well-theme="dark"]` selesai.

---

# Bagian C — Red-Team QA, Destructive Safety, 7-State Matrix, WCAG 2.2 AA & Boundary Stress-Test (Daniel)

> **Verdict Gate (Daniel):** **`BLOCKED`** — **Skor Komposit QA & Destructive Safety: `3.1 / 10.0`**  
> * Destructive Safety & Footguns: **`2.5 / 10`** · 7-State & Unhappy-Path: **`3.0 / 10`** · WCAG 2.2 AA & Keyboard: **`3.0 / 10`** · `break-ui` Scale & i18n/RTL: **`3.5 / 10`** · Spec Parity & Testability: **`3.5 / 10`**

## C.1 Matriks 14 Destructive Safety & Security Footguns Terverifikasi

| ID | Layar & Node ID | Cacat Desain & *Blast Radius* Nyata | Sev | Guard Wajib |
| :-: | :--- | :--- | :-: | :--- |
| **S1** | **`26` MCP Approval** (`14329`, `14284`, `14298`) | `Allow & remember` dijadikan Primary Blue CTA (approval fatigue -> permanent downgrade); countdown **`48s`** kontradiksi spek **`30s`**; nol OS Toast saat minimized & nol queue `1 of N`. | **P0** | Default ke `Allow once` (`Deny` untuk Destructive); blokir *remember* pada Destructive; selaraskan `30s` + OS Toast + Allowed-Roots red highlight. |
| **S2** | **`50`/`53` vs `56` vs `33`** (`23800`/`24616` vs `25505` vs `18163`) | **TRIPLE PORT COLLISION `:13306`:** Lokal `mysql-source`, `frpc` staging, DAN **Production `shop_prod` SSH Tunnel** semua bind `:13306` -> risiko fatal `DROP`/`TRUNCATE` salah lingkungan! | **P0** | Dedicated Port Bands di Rust: Local (`13300+`), Staging (`23300+`), **Prod (`33300+`, default Read-Only + crimson banner)** + hard block overlap. |
| **S3** | **`59` UFW Firewall** (`27075`–`27088`) | Hardcode **`22/tcp`** pada Anti-Lockout Guard -> **VPS lockout permanen** bila `sshd` di port kustom `:2222`; `Remove` 1-klik tanpa confirm; nol *dead-man's switch*. | **P0** | Deteksi dinamis `$SSH_CONNECTION` + `sshd -T`, **60s Dead-Man's Switch Rollback**, & Typed-Confirm Prod. |
| **S4** | **`57`/`60` SSH & `.env`** (`26942`, `26963`, `26937`, `27098`) | Masking `.env` di Monaco berisiko menimpa password Prod dengan `••••••••••••`; default SSH **`root@prod-sg-01`**; SFTP drop menimpa tanpa confirm. | **P0** | Non-mutating Structured `.env` Editor + `.env.bak` + Diff Confirm; non-root `deploy` default; SFTP conflict dialog. |
| **S5** | **`58`/`60` Deploy & Rollback** (`26970`, `27005`, `27016`, `27021`) | **`Rollback (1-click)`** pada Production pasca `migrate --force` (schema-code drift!); identitas bocor `stage-shop-01` (`58`) vs `prod-sg-01` (`60`). | **P0** | Typed-Confirm Prod + deteksi diff migrasi DB; peringatan merah saat `Abort` di Step 4 `migrate`; sinkronisasi badge env. |
| **S6** | **`59` `systemd` & Certbot** (`27035`, `27042`, `27054`, `27068`) | `nginx`/`php8.4-fpm`/`horizon` Restart 1-klik tanpa guard di Prod; **0 modal Production Typed-Confirm di 64 layar**; `stage.myenv.dev` salah alamat di `prod-sg-01`; `Renew` tanpa `--dry-run`. | **P0** | Master `Modal/ProdTypedConfirm` untuk semua aksi Prod; `certbot --dry-run` + `nginx -t`; pisahkan 3 tab `59`. |
| **S7** | **`42` DB Snapshots & Delete** (`21088`–`21114`) | **`Restore` 1-klik tanpa konfirmasi** (melanggar `USER_FLOW.md` Flow 4); Franken-Modal ganda; nol guard Read-Only Replica & `0 snapshots`. | **P0** | Pecah `42a`/`42b`; Restore Confirm + checkbox *auto pre-restore snapshot*; warning `0 snapshots`. |
| **S8** | **`50`–`53` DB Clusters** (`23779`, `23794`, `23826`, `24589`) | `Failover test` / `Switch Primary` / `Promote` 1-klik tanpa *fencing* & lag check (risiko split-brain!); `53` klaim DPAPI password tapi **0 input password**. | **P1** | Failover Confirm + GTID/LSN lag check + Primary fencing; tambah field password di `53`. |
| **S9** | **`33` Network Tunnels** (`18133`, `18163`) | Eksposur MySQL `:3306` via `frpc` ke internet publik & `trycloudflare.com` tanpa warning `APP_DEBUG=true` / Basic Auth / expiry timer. | **P0** | High-Risk Public DB Warning + `stcp`/IP allowlist; warning `APP_DEBUG=true` + Auto-Expire + `Stop all`. |
| **S10** | **`43` Custom User Module** (`21563`) | String gabungan `exe + args` rentan shell injection & tanpa deklarasi port / SHA-256 pinning. | **P1** | Pisah `Executable` (file picker -> `Command::new` tanpa shell) + `Args[]` + `WorkingDir` + `Port`. |
| **S11** | **`36` AI Coding CLIs** (`18384`) | `Inject MCP to all` menimpa 6 config IDE pihak ketiga dengan Bearer token plaintext tanpa diff/backup. | **P1** | Batch Diff Preview + `.myenv.bak` + JSONC parser + `Revoke & Rotate Across All`. |
| **S12** | **`23`/`31` System Tray** (`13952`/`13954`) | `Stop all` (`57×24px`) & `Quit` (`40×24px`) hanya berjarak **`4.0px`** -> fat-finger total kill tanpa confirm. | **P1** | Gap `>= 12px` (atau pindah `Quit`), tinggi `>= 28–32px`, dan confirm bila proses kritis aktif. |
| **S13** | **`44`, `04`, `14`** (`21840`, `4312`, `10131`) | `44` `Revert` 1-klik hapus draft; `04` `Stop PID` gagal pada **`PID 4` (`HTTP.sys`)**; `14` `Clear all logs` 1-klik tanpa confirm. | **P1** | Confirm/Undo pada `Revert` & `Clear all`; deteksi khusus `PID 4`/`HTTP.sys` di `04`. |
| **S14** | **`19` Settings `Reset`** (`12293`) | **0% didesain** — risiko factory reset menghapus DB/backups/SSH Vault secara permanen. | **P1** | Rancang 3-tier Reset (UI Only / Reinstall Helper+CA / Factory Typed-Confirm menjaga DataDir & Vault). |

## C.2 Audit 7-State Screen Matrix & Skenario *Unhappy Path*
* **Kontradiksi 3 Definisi "7-State":** `design.md §9.1`, `USER_FLOW.md §3`/`DESAIN.md §5`, dan FigCraft `45` (`21572`, yang hanya berisi 3 state + 1 panel Toast) saling bertentangan.
* **Cakupan Realitas (`15 destinasi × 7 state = 105 sel`):** **Kurang dari 10%** memiliki representasi visual di FigCraft, dan **State #7 (`Offline / Stale Cache`) = `0%` (0 dari 64 layar)!**
* **8 Unhappy Path Kritis Absen:** `PID 4 HTTP.sys` (`04`), flood `50k` log/detik (`14`), `10k` dump loop (`15`), download GGUF `4.68 GB` Pause/Cancel/Range-Resume/SHA-256 fail (`25`), Onboarding Step 4 SHA-256 halt + Proxy + `Continue` aktif di `74%` (`40`), SSH disconnect mid-edit `.env` (`57`), mid-deploy Step 4 failure (`58`/`60`), dan batch gambar korup + mismatch `4 images` vs 3 baris (`63`).

## C.3 WCAG 2.2 AA, Keyboard Traps & `break-ui` Stress-Test
1. **WCAG 2.2 AA Failures Terverifikasi:**
   * Klaim `100.0/100` Dark palsu (`90.0/100`, 2 HIGH `1.06:1` pada `19089`/`19150` + `2,939` frame *unmeasured*); `DESAIN.md §2.3` salah hitung (`4.09:1` FAIL diklaim `4.6:1`).
   * Kegagalan SC 1.4.11 (`>= 3.0:1`): `Toggle/Off` (`1.10:1`), `border/strong` (`1.23:1`/`1.35:1`), 8 Dark `VendorTile` (`2.19–2.94:1`), **`49` Dark QR Code terbalik (`#ECEFF4` on `#1E232C`, gagal scan!)**.
   * *Illegal Nested Interactive Control* (`104`/`18633`), target size `< 28px`, dan pelanggaran Level A **`WCAG SC 2.2.1 Timing Adjustable`** pada `Undo (5s)` (`21584`) tanpa *pause-on-hover/focus*.
2. **Matriks Tabrakan Keyboard Shortcut:**
   * **`Ctrl+K`:** Bentrok internal (`07` Palette vs `62`–`64` Toolbox Search `28608`) + readline/Monaco.
   * **`Ctrl+B`:** Bentrok fatal dengan **prefix `tmux`** di SSH terminal `57`!
   * **`Ctrl+S`:** Mengirim **XOFF freeze** jika fokus masih di terminal SSH split `57`!
   * **`Esc`:** Menutup Terminal Drawer `05` saat user menekan `Esc` di Vim/Neovim!
   * **`Tab`:** Dibajak jadi `"Actions"` di `07 Command Palette` (`4558` -> melanggar WCAG SC 2.4.3).
3. **`break-ui` Worst-Case Failures:** Path Windows berspasi/OneDrive mematahkan chip & `43` CLI args; `Tray Body` `346px` overflow pada 30+ service; `150` sites tanpa virtualisasi melanggar CPU `< 1%`; panah ASCII hardcoded (`<-`, `── GTID ──>`) + tanpa `<bdi dir="ltr">` mematahkan `dir="rtl"`; dan terjemahan Bahasa Indonesia (`+30%` panjang teks) memotong tombol *fixed-width* (`57px`, `40px`, `100px`).

## C.4 Pre-Implementation QA Sign-Off Gate (10 Non-Negotiable Blockers)
Implementasi Fase 2 **diblokir (`BLOCKED`)** hingga **QA-01 s.d. QA-10** tuntas: (`QA-01`) balik hierarki & kontrak `26` MCP; (`QA-02`) pisahkan port band `:13306` Lokal vs Prod; (`QA-03`) rancang `Modal/ProdTypedConfirm` & hapus 1-klik Prod di `58`/`59`; (`QA-04`) UFW deteksi port dinamis + 60s dead-man's rollback + non-root default; (`QA-05`) `.env` non-mutating masking + SFTP conflict dialog; (`QA-06`) pecah `42` + Restore confirm + `0-snapshot` + cluster fencing; (`QA-07`) guard Tunnel `:3306`, CLI Inject diff/bak, `43` no-shell args, & `19` Reset 3-tier; (`QA-08`) WCAG `100/100` Light+Dark dengan `0` unmeasured + SC 1.4.11 + SC 2.2.1 + QR `49`; (`QA-09`) Keyboard Precedence Matrix + focus trap; (`QA-10`) rekonsiliasi 7-State + `Offline` + `break-ui` + Tray gap `>= 12px` + instal font lokal.
