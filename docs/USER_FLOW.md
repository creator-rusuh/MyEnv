# UX Architecture & Multi-Path User Flows — MyEnv

**Versi Dokumen:** 1.3  
**Tanggal:** 9 Desember 2026  
**Produk:** MyEnv (Native Windows 10/11 x64 Local Full-Stack & AI Development Environment)  
**Dokumen Pendamping:** [PRD.md](file:///d:/Projects/MyEnv/docs/PRD.md) v1.4 | [ARCHITECTURE.md](file:///d:/Projects/MyEnv/docs/ARCHITECTURE.md) v1.5 | [SERVICE_MANIFEST.md](file:///d:/Projects/MyEnv/docs/SERVICE_MANIFEST.md) v1.3 | [DESAIN.md](file:///d:/Projects/MyEnv/docs/DESAIN.md) v1.5 | [design.md](file:///d:/Projects/MyEnv/design.md) v1.5  
**Sumber Desain Master:** [design/MyEnv-UI.figcraft](file:///d:/Projects/MyEnv/design/MyEnv-UI.figcraft) (**`42` layar fokus v1.0** pasca-Scope Rescue, **10 destinasi sidebar + Pinned Stack Health Pill & Settings**, nol bloat v2.0; arsip penuh eksplorasi 64 layar tersimpan di `design/MyEnv-UI-archive-64screens.figcraft`)

---

## 1. Information Architecture, Navigasi 10 Destinasi & Sitemap

MyEnv menerapkan hierarki navigasi desktop yang datar dan rendah beban kognitif (`<= 3` level dari akar sidebar: `Module -> List/Tab -> Detail/Modal`). Seluruh **10 destinasi sidebar utama** dapat diatur visibilitasnya melalui `19 Settings -> Editor & Sidebar Modules`.

| Permukaan UI | Kedalaman Maks | Wayfinding Utama | Perilaku Win32 Chrome, 150% DPI (`1280×672`) & Narrow (`960×900`) |
| :--- | :---: | :--- | :--- |
| **Custom Win32 Titlebar (`40px`, `z-50`)** | Global Chrome | Logo MyEnv + `PanelLeft` toggle + Theme Toggle (`Sun`/`Moon` akurat) + Caption Buttons `46×40px` flush kanan (`WM_NCHITTEST`) | Selalu terlihat di atas seluruh Modal Scrim & Slide-Over Drawer (**wajib mulai `top: 40px`**). Wajib hadir di seluruh layar Onboarding (`20`, `40`, `21`). |
| **App Shell Sidebar (`220px` / `64px`)** | 2 level (`Group -> Module`) | `2px` start-edge cyan bar + elevated row fill (`10` destinasi tengah dalam kontainer `flex-1 overflow-y-auto min-h-0` + Pinned Footer `Stack Health Pill` & `Settings`) | Bebas overflow vertikal di `1920×1080 @ 150% DPI` (`1280×672` CSS px). Auto-collapse ke `64px` Icon Rail pada `< 1080px` (`46`, `47`) dengan tooltip lengkap. |
| **Sticky Page Header (`44px`)** | 3 level (`Module / Entity`) | Breadcrumb interaktif (`<- Sites / shop.test`, `<- Services / PHP`) + Master Stack Toggle (label status & kontrol switch terpisah — nol nested interactive control) + global `Stop all` | `< 1024px`: menyembunyikan chip `kbd`, meringkas `Reload` menjadi icon-only `28×28`, mempertahankan pill status ringkas. |
| **Workspace Drill-Downs** | 3 level (`Sites -> shop.test -> Workers`) | Inner sub-navigation rail (`200px`) + panel `At a glance` (`10`, `10B`, `22`, `22B`, `19`, `19B`) | `< 1080px`: layout 3-pane melipat ke 2-pane + strip horizontal 4-chip `At a glance` (`47`); Dashboard inspector menjadi slide-over saat baris diklik (`46`). |
| **Global Drawers & Palette (`top: 40px`)** | Overlay (non-navigasi) | `Ctrl+K` Command Palette (`07`), `` Ctrl+` `` ConPTY Terminal (`05`), `Ctrl+Shift+T` Lean 10-Tool Toolbox Drawer (`06`, pencarian `/`, state Zustand) | Scrim mulai di `top: 40px`; focus-trapped; dismiss mengembalikan fokus ke pemicu asal (kecuali `Esc` di Terminal `05` yang diteruskan ke PTY). |
| **Windows System Tray (`23` / `31`)** | 1 level | **Default:** Classic Native OS Context Menu (0 MB overhead WebView2 kedua -> RAM idle `< 120 MB`). **Opt-in:** Modern Tray Popover (`320×480` on-demand) | Popover on-demand dibuat saat klik & di-destroy saat tutup; jarak tombol `Stop all` vs `Quit` **`>= 12px`** (anti fat-finger). |

### 1.1 Canonical v1.0 Sitemap (~38–40 Layar Fokus v1.0)

```mermaid
flowchart LR
    TRAY["System Tray: Classic Native Default / Optional Popover (23, 31)"] --> DASH["01-04, 46 Dashboard & PID 4 Conflict"]
    ONB["3-Step Non-Blocking Onboarding (20 -> 40 -> 21)"] --> DASH

    subgraph SHELL["MyEnv Persistent Desktop App Shell (10 Sidebar Modules + Pinned Footer)"]
        direction TB
        subgraph G1["Top Primary (3)"]
            DASH
            SG["08 Startup Groups"]
            SITES["09 Sites Grid & List"] --> SDET["10, 10B, 47 Site Detail (Overview, Workers/Reverb, Git, Env, VHost)"]
            SITES --> M41["41 Modal: New Project & Site Creator"]
        end
        subgraph G2["Stack & Network (4)"]
            SVC["11 Services Catalog (33 Modules)"] --> PHPCFG["22, 44 PHP Dual-Mode Config (CodeMirror 6 + CST)"]
            SVC --> PHPEXT["22B PHP Multi-Version & .dll TS/NTS Extensions"]
            SVC --> M43["43 Modal: Add Custom User Module (Non-Shell Argv)"]
            DB["12 Databases (6 Portable Native Engines)"] --> M42A["42A Modal: Snapshots & Confirmed Restore"]
            DB --> M42B["42B Modal: Destructive Delete (Typed-Confirm)"]
            NET["33 Network: cloudflared Tunnels & Exposure Guard"] <--> NET2["34 Visual Hosts & Local DNS :53"] <--> NET3["35 Auth Proxy & Multi-Runtime Local CA"]
            ENV["13 Environment: .myenv Allowlist, PS/Git Bash Hooks, PATH & Importer"]
        end
        subgraph G3["Observability & AI (3)"]
            DBG["Unified Debug Hub (3 Tabs): 14 Logs | 15 Dumps & N+1 | 16 Mailpit Iframe :8025"]
            CRON["17 Unprivileged Cron (CREATE_NO_WINDOW) & Shortcuts"]
            AI1["18 AI & MCP Policies & Audit"] <--> AI2["24 FTS5 AI Memory List & Diff"]
            AI1 <--> AI3["36 AI Coding CLIs (Diff/Backup Inject) & Skills"]
            AI1 <--> AI4["25 Local AI (Ollama, llama.cpp + VRAM Monitor & n8n)"]
            AI1 --> M26["26 Modal: Hardened MCP 30s Approval + OS Toast"]
        end
        subgraph G4["Pinned Footer (Always Visible at 150% DPI)"]
            HELPER["Stack Health & Helper Pill"] --> SET1["19 Unified Settings (General, CodeMirror 6, Sidebar, Ports)"]
            SET1 <--> SET2["19B Updates (NSIS/Portable), Defender/Firewall & 3-Tier Reset"]
        end
    end

    SHELL -.->|"Ctrl+` / Ctrl+Shift+T / Ctrl+K"| OVERLAYS["Global Overlays (top: 40px): 05 Terminal · 06 Lean 10-Tool Toolbox · 07 Palette"]
    SHELL -.->|"Design Spec (Page 01)"| STATES["Page 01 Tokens & Components: Canonical 7-State Matrix"]
```

### 1.2 Batas Scope v1.0 vs Arsip v1.5 / v2.0

Seluruh layar eksplorasi v1.5 / v2.0 yang dipangkas pada **v1.0 Scope Rescue** (`design/MyEnv-UI-archive-64screens.figcraft`) tidak lagi masuk sitemap aktif v1.0:
* **v2.0 Official Plugin:** Remote Servers BYO Linux SSH/SFTP/Deploy/`systemd`/Certbot/`UFW` (`56`–`61`).
* **v2.0 Plugin:** Multi-Node DB Clustering & Exotic/Non-Portable DBs (`50`–`55`: MySQL Paxos GR/GTID, MariaDB GTID, PG WAL Streaming, MongoDB 3-Node PSA, SQL Server, ClickHouse, Neo4j).
* **v2.0 Plugin:** 32-Tool Developer Toolbox Studio, Offline Rust WebP/AVIF/MozJPEG Image Studio, & Custom Webview Tools (`62`–`64`).
* **v1.5 / v2.0:** Containers Podman/Docker (`32`, `48`), `frpc` TCP Tunnels, `CLIProxyAPI`, & AI Memory 3D Knowledge Graph (`24`).
* **Design Debt Removed:** 8 duplikat manual Graphite Dark (`27`, `28`, `29`, `30`, `48`, `49`, `55`, `61`) diverifikasi via FigCraft Variable Modes (pertahankan `03 Dashboard Dark` & `31 Tray Dark` sebagai referensi QA).

---

## 2. Multi-Path Core User Flows (v1.0)

Setiap alur inti MyEnv secara eksplisit mendefinisikan kelima cabang perilaku wajib:
1. **Happy Path** (penyelesaian nominal)
2. **Validation / Syntax Error Path** (mempertahankan input user disertai diagnostik inline)
3. **Permission / UAC / Approval Path** (batas privilese atau konfirmasi keamanan eksplisit)
4. **Offline / Timeout / Pipe Recovery Path** (degradasi non-blocking + retry deterministik)
5. **Cancel / Undo / Rollback Path** (pembatalan aman tanpa efek samping destruktif)

---

### Flow 1: Streamlined 3-Step Non-Blocking Onboarding & Real Laragon/XAMPP/Herd Conflict Import (`20 -> 40 -> 21 -> 01`)

```mermaid
flowchart TD
    Start(["First Launch of myenv.exe (Win32 Controls Active)"]) --> S1["20 Step 1: Stack Preset, Real Conflict Preview & Collapsible Directories"]
    S1 --> CloudCheck{"User Picks OneDrive/Dropbox for DataDir?"}
    CloudCheck -- "Yes (Corruption Risk)" --> CloudWarn["Inline Red Warning: Never Store Active DB Data in Cloud-Sync Folder"] --> S1
    CloudCheck -- "Safe Local or Auto-Detected Portable (MyEnv-Data)" --> ImportCheck{"Laragon / XAMPP / WampServer / Herd Detected?"}

    ImportCheck -- "Yes: Preview Conflicts (AC-ONB-03)" --> ConflictPrev["Show Selective Import Table: Domain, Port & PHP Version Conflicts (Non-Destructive)"] --> S2
    ImportCheck -- "Fresh Stack Preset" --> S2

    S2["40 Step 2: Non-Blocking Stack Install (MB/s, ETA, Cancel/Retry, Proxy) & JIT Helper/CA Primer"] --> NetCheck{"Download & 100% SHA-256 Verification"}
    NetCheck -- "Offline / Blocked Corporate Net" --> ProxyOpt["Pause Queue + Inline Configure Proxy / Retry / Offline Cache"] --> S2
    NetCheck -- "SHA-256 Hash Mismatch (Security Halt)" --> HashHalt["Abort Extraction + Clean Staging + Log Digest Mismatch + Retry"] --> S2
    NetCheck -- "User Clicks Cancel" --> CancelDL["Abort Active Stream Cleanly (Keep Step 1 State)"] --> S1
    NetCheck -- "All Verified (Continue Unlocked)" --> JitPriv{"JIT Helper Daemon & Multi-Runtime Local CA"}

    JitPriv -- "Approve Persistent Helper (UAC)" --> HelperOK["Install myenv.exe --helper Service + HMAC Pipe + Trust CA"] --> RouteS3
    JitPriv -- "Decline UAC / Choose On-Demand UAC" --> UacFallback["Safe Fallback: On-Demand UAC Mode (Non-Blocking Notice)"] --> RouteS3

    RouteS3{"Imported Existing Sites in Step 1?"}
    RouteS3 -- "Yes (Fast Path)" --> S3Import["21 Step 3: Direct-to-Dashboard CTA (or Optional New Site)"]
    RouteS3 -- "No (Fresh Install)" --> S3Fresh["21 Step 3: Editable Inline First Site '[ hello ] .test'"]

    S3Import -- "Open Dashboard" --> Done(["01 Dashboard Ready with Imported Sites"])
    S3Fresh -- "Create Site" --> DoneNew(["01 Dashboard Ready + https://site.test Live"])
    S2 & S3Fresh & S3Import -.->|"Skip for now (Any Step)"| DoneEmpty(["01 Dashboard (First-Run Guided Card)"])
    S2 & S3Fresh & S3Import -.->|"Click Back"| PrevStep["Preserve Entered State & Return to Previous Step"]
```

---

### Flow 2: Create Site -> `PID 4 HTTP.sys` Guard -> Operational Tabs (`10B`) -> Guarded `cloudflared` Share (`09 -> 41 -> 04 -> 10/10B -> 33`)

```mermaid
flowchart TD
    Start(["User clicks + New project on 09 Sites"]) --> Modal41["41 Modal: New Project & Site Creator (Interactive DB Engine + Folder Path)"]
    Modal41 --> Cancel41{"Click Cancel / x / Esc / Scrim?"}
    Cancel41 -- "Yes" --> Back09(["Return to 09 Sites (Zero Disk Changes)"])
    Cancel41 -- "No: Submit" --> Validate41{"Domain, Folder & Selected DB Valid?"}

    Validate41 -- "Invalid / Duplicate / Non-Empty Folder" --> ValErr41["Inline Red Error (Preserve All Inputs)"] --> Modal41
    Validate41 -- "Valid" --> Scaffold["Scaffold Project + myenv.json + VHost + Register GlobalPortRegistry"]
    Scaffold --> PrivCheck{"Helper Daemon Reachable?"}

    PrivCheck -- "Pipe Timeout" --> Degraded["Degraded Banner: Restart Helper OR Fallback On-Demand UAC"]
    Degraded -- "Fallback UAC Approved" --> HostsCA
    Degraded -- "Cancelled" --> PartialSite["Site Created (HTTP Pending Hosts/CA)"] --> SiteDetail
    PrivCheck -- "Healthy" --> HostsCA["Atomic MyEnv Managed Hosts Block + rcgen SAN Leaf Cert"]

    HostsCA --> PortCheck{"Port 80/443 Available?"}
    PortCheck -- "Blocked by PID 4 (HTTP.sys / IIS W3SVC)" --> Pid4Modal["04 Port Diagnosis Modal: Block Kill PID 4 -> Offer Stop IIS Service OR Auto-Shift :8080/:8443"]
    PortCheck -- "Blocked by User Process (e.g. XAMPP httpd)" --> UserPidModal["04 Port Diagnosis Modal: Start-Time Verified Stop PID OR Auto-Shift :8080"]
    Pid4Modal & UserPidModal -- "Resolved" --> Reload
    PortCheck -- "Clear" --> Reload["Run nginx -t / httpd -t & Graceful Reload + Success Toast"] --> SiteDetail["10 / 10B Site Detail (Overview, Workers/Reverb, Git, .env, VHost)"]

    SiteDetail --> Share{"Click Share online (cloudflared)?"}
    Share -- "Check .env" --> DebugGuard{"APP_DEBUG=true Detected?"}
    DebugGuard -- "Yes" --> ExposureWarn["Public Exposure Guard Banner (Recommend Disable Debug + Set Auto-Expire Timer)"] --> TunStart
    DebugGuard -- "No" --> TunStart["Launch cloudflared Quick/Named Tunnel"]

    TunStart --> TunNet{"Cloudflare Edge Reachable?"}
    TunNet -- "Offline / Timeout" --> TunErr["Actionable Error Toast + Retry (Local HTTPS Untouched)"] --> SiteDetail
    TunNet -- "Connected" --> TunLive(["33 Network Tunnels: Public URL + White-Quiet-Zone QR + Stop All Kill-Switch"])
```

---

### Flow 3: PHP Dual-Mode Config (`CodeMirror 6` + CST) & `.dll` TS/NTS Extension Catalog (`11 -> 22 / 22B -> 44`)

```mermaid
flowchart TD
    Start(["Open Services -> PHP (11 -> 22 / 22B)"]) --> Branch{"Workspace Tab"}

    Branch -- "22B Multi-Version & .dll Extensions" --> ExtPick["Select Extension (Filtered by PHP Ver + TS/NTS + VS16/VS17 + x64)"]
    ExtPick --> ExtVerify{"Download & SHA-256 + TS/NTS Match?"}
    ExtVerify -- "Hash / ABI Mismatch" --> ExtAbort["Security Halt: Reject .dll + Clean Staging + Inline Error"] --> ExtPick
    ExtVerify -- "Verified" --> ExtPatch["Lossless CST Patch extension= in php.ini + Reload FastCGI Pool (:95xx)"] --> ExtDone(["Toast: Extension Enabled Safely"])

    Branch -- "22 Dual-Mode Config (CodeMirror 6 + Visual Form)" --> Edit["Edit Visual Form OR Raw CodeMirror 6 Well (Lossless CST 2-Way Sync)"]
    Edit --> Save{"Press Ctrl+S or Click Save"}

    Save --> Parse{"Pre-Write Syntax Validator (php -n / CST Linter)"}
    Parse -- "Syntax Error (e.g. memory_limit = 512MB)" --> Err44["44 Syntax Error State: Visual Form Locked (Raw Only), Red Highlight, Save & Auto-Restart Disabled"]
    Err44 --> FixOrRev{"User Choice"}
    FixOrRev -- "Fix Inline in CodeMirror 6" --> Parse
    FixOrRev -- "Click Revert last valid" --> RevConfirm{"Confirm Discard Draft (Show Diff)?"}
    RevConfirm -- "Cancel" --> Err44
    RevConfirm -- "Confirm" --> RestoreBak["Restore Atomic .bak -> Return to 22 (Syntax OK)"]

    Parse -- "Syntax OK" --> AtomicWrite["Write Temp -> Backup .bak -> Atomic Rename"]
    AtomicWrite --> RestartCheck{"Auto-restart on save Enabled?"}
    RestartCheck -- "No" --> SavedOnly(["Toast: Config saved (Restart pending)"])
    RestartCheck -- "Yes" --> RestartProc["Graceful FastCGI Pool Restart (Job Object Tracked)"]

    RestartProc --> Health{"Pool Healthy within 5s?"}
    Health -- "Crash / Timeout" --> AutoRollback["Auto-Rollback Previous .bak + Error Toast (Open log >)"]
    Health -- "Healthy" --> Done(["Toast: PHP 8.4.5 restarted cleanly"])
```

---

### Flow 4: Databases (6 Portable Engines), Confirmed Snapshot Restore (`42A`) & Typed-Confirm Delete (`42B`) (`12 -> 42A / 42B`)

```mermaid
flowchart TD
    Start(["12 Databases (MySQL :3306, MariaDB :3307, PG :5432, SQLite, MongoDB :27017+rs0, Qdrant)"]) --> Action{"User Action"}

    Action -- "Enable Parallel MariaDB :3307 or Mongo 1-Node rs0" --> PortReg{"GlobalPortRegistry & DataDir Guard"}
    PortReg -- "DataDir Has Existing Files" --> SkipInit["Preserve Existing DataDir (Block Re-Init) -> Start Safely"] --> LiveDB(["Engine Running & Ready for DbGate / Adminer"])
    PortReg -- "Clean DataDir & Port Free" --> InitSafe["Initialize Isolated DataDir & Named Pipe -> Start"] --> LiveDB

    Action -- "Snapshots (42A)" --> Modal42A["42A Modal: Snapshots (Separate Single Modal)"]
    Modal42A --> SnapAct{"Snapshot Operation"}
    SnapAct -- "0 Snapshots" --> EmptySnap["Calm Empty Guidance + Primary '+ Create snapshot' CTA"] --> Modal42A
    SnapAct -- "+ Create snapshot" --> DumpRun["Stream mysqldump/pg_dump/WAL -> gzip to DataDir/backups"]
    DumpRun --> DiskCheck{"Disk Write OK?"}
    DiskCheck -- "Disk Full / Lock Timeout" --> DumpErr["Inline Error + Preserve Existing Snapshots + Retry"] --> Modal42A
    DiskCheck -- "OK" --> SnapOK(["Snapshot Recorded in SQLite Metadata"])

    SnapAct -- "Click Restore" --> ConfirmRestore{"Mandatory Restore Confirm Modal (Default Checked: Auto Pre-Restore Safety Snapshot)"}
    ConfirmRestore -- "Cancel / Esc" --> Modal42A
    ConfirmRestore -- "Confirm" --> PreBackup["Create Pre-Restore Safety Snapshot -> Import Archive"] --> RestoreOK(["Toast: Restored Cleanly · Safety Backup Preserved"])

    Action -- "Delete Database (42B)" --> Modal42B["42B Modal: Delete Database (Separate Typed-Confirm Modal)"]
    Modal42B --> TypedCheck{"Typed Name == Exact Database Name?"}
    TypedCheck -- "Mismatch / Partial" --> DisabledDel["Delete Button Remains Disabled"] --> Modal42B
    TypedCheck -- "Cancel / Esc / Scrim" --> CancelDel(["Return to 12 Databases (Untouched)"])
    TypedCheck -- "Exact Match + Confirm" --> DropDB["DROP DATABASE (All Historical Snapshots on Disk Preserved)"] --> DoneDel(["Toast: Database Deleted · Backups Preserved"])
```

---

### Flow 5: Hardened MCP `30s` Fail-Closed Approval, OS Toast & Safe CLI Config Injection (`18 / 36 -> 26`)

```mermaid
flowchart TD
    Start(["AI Client invokes MCP Tool (HTTP :7685 or myenv.exe --mcp-stdio)"]) --> Auth{"Valid Bearer Token / Authorized stdio?"}
    Auth -- "Invalid / Missing" --> Deny401(["HTTP 401 Unauthorized + Security Audit Log"])
    Auth -- "Authorized" --> Policy{"Check Tool Policy on 18 AI & MCP Hub"}

    Policy -- "Disabled" --> DenyPol(["MCP Error: Tool Disabled by Local User Policy"])
    Policy -- "Auto allow (Read-Only / Low Risk)" --> ExecSafe["Execute Sandboxed Tool -> Return JSON + Audit Log"]
    Policy -- "Confirm prompt (Mutating / Destructive)" --> WinState{"Is MyEnv Minimized to Tray?"}

    WinState -- "Yes (Minimized)" --> OsToast["Send Native Windows OS Toast (Review / Deny) + Queue '1 of N'"] --> Modal26
    WinState -- "No (Visible)" --> Modal26["26 Global MCP Approval Modal (30s Countdown · Masked JSON · Allowed-Roots Check)"]

    Modal26 --> RiskTier{"Tool Risk Tier"}
    RiskTier -- "Mutating Standard" --> CtaStd["Primary CTA: 'Allow once' | Secondary: 'Allow & remember' | 'Deny'"]
    RiskTier -- "Destructive (e.g. delete_site / drop_db)" --> CtaDest["Default Focus: 'Deny' | Primary Safe: 'Allow once' | 'Allow & remember' HARD-BLOCKED"]

    CtaStd & CtaDest --> Decision{"User Decision within Exact 30s"}
    Decision -- "Timeout (0s Reached)" --> AutoDeny["Fail-Closed Auto-Deny + Log Timeout"] --> ReturnDeny(["MCP Error: User Approval Timed Out"])
    Decision -- "Deny / Esc" --> UserDeny["Reject Call + Log Denied"] --> ReturnDeny
    Decision -- "Allow once" --> ExecTool["Execute via Job Object / Helper Pipe"]
    Decision -- "Allow & remember (Non-Destructive Only)" --> SavePol["Update Policy -> Auto allow"] --> ExecTool

    ExecTool --> ExecRes{"Execution Result"}
    ExecRes -- "Error / Helper Offline" --> ErrAud["Return Structured Error JSON + Audit Entry"]
    ExecRes -- "Success" --> OkAud(["Return Tool Output + Record Duration & Audit Log"])
```

*(Alur Safe CLI Injection pada `36 AI Coding CLIs`: klik `Inject MCP` -> tampilkan **Batch Diff Preview** -> parse **JSONC** tanpa merusak komentar -> tulis backup `.myenv.bak` -> terapkan token; tersedia tombol **`Revoke & Rotate Token Across All CLIs`** kapan saja.)*

---

### Flow 6: `.myenv` CLI Isolation (`13`), Unprivileged Cron (`17`) & 3-Tier Safe Reset / Updates (`19B`)

```mermaid
flowchart TD
    Start(["Windows Operations Entry"]) --> OpBranch{"Target Module"}

    OpBranch -- "13 Environment (.myenv & PATH)" --> EnvAct{"Action"}
    EnvAct -- "Enable .myenv Shell Hooks" --> AllowCheck["Add Project Root to Explicit .myenv Allowlist"]
    AllowCheck --> PsPolicy{"PowerShell ExecutionPolicy == Restricted?"}
    PsPolicy -- "Yes" --> PreviewPs["Preview Safe Command: Set-ExecutionPolicy RemoteSigned -Scope CurrentUser"]
    PreviewPs -- "Approved" --> InstallHooks["Install PS 5.1/7+ Prompt & Git Bash PROMPT_COMMAND (Auto-Restore PATH on cd Out)"]
    PreviewPs -- "Declined" --> BashOnly["Install Git Bash Hook Only (PS Untouched)"]
    PsPolicy -- "Already Permissive" --> InstallHooks
    EnvAct -- "Edit Windows PATH" --> PathEdit["Atomic User/System PATH Update + Undo Toast (8s, Pause-on-Hover/Focus, Ctrl+Z)"]

    OpBranch -- "17 Cron & Command Shortcuts" --> CronRun["Schedule Triggered -> Spawn Strictly Unprivileged User-Space (CREATE_NO_WINDOW + Job Object)"]
    CronRun --> CronLog["Never Elevated via Helper Daemon -> Record Exit Code & Output in cron_runs"]

    OpBranch -- "19B Updates, Defender & 3-Tier Reset" --> OpsAct{"Lifecycle Action"}
    OpsAct -- "Auto-Update (NSIS / Portable)" --> UpdCheck["Verify Signature & SHA-256 -> Graceful Stop Stack & Helper -> Apply Update / Rollback on Failure"]
    OpsAct -- "Windows Defender Guidance" --> DefGuide["Show Transparent PowerShell Exclusion Command for DataDir & ProjectsRoot (No Silent Modification)"]
    OpsAct -- "3-Tier Reset Danger Zone" --> Tier{"Select Reset Tier"}
    Tier -- "Tier 1: UI & Prefs Only" --> T1Done(["Reset Theme/Lang/Sidebar (Services, Sites & DBs Untouched)"])
    Tier -- "Tier 2: Reinstall Helper & Local CA" --> T2Done(["Repair Helper Service, Hosts Block & Multi-Runtime CA"])
    Tier -- "Tier 3: Factory Reset & Clean Uninstall Prep" --> T3Confirm{"Typed-Confirm Required (DataDir/Backups Protected by Default)"}
    T3Confirm -- "Cancel / Mismatch" --> Back19B(["Return to 19B Untouched"])
    T3Confirm -- "Confirmed" --> T3Exec(["Revoke Local CA + Restore NIC DNS + Remove Helper Service + Keep DataDir & Backups Unless Explicitly Checked"])
```

---

## 3. Canonical 7-State Screen Matrix (Single Source of Truth)

Satu definisi kanonik **7-State Screen Matrix** berlaku seragam di seluruh PRD, User Flow, Design System, dan QA Gate (menggantikan 3 definisi lama yang saling bertentangan). Spesifikasi visual 7-State ditempatkan di **Page `01 Tokens & Components`** (dipindahkan dari kanvas `02 Desktop UI` layar `45`), dan **State #7 (`Offline / Stale Cache`) WAJIB diimplementasikan pada seluruh modul**.

| Modul / Layar v1.0 | 1. First-Run / Zero-Data | 2. Empty (Cleared) | 3. Filtered-Empty | 4. Loading / Zero-CLS Skeleton | 5. Partial / Degraded | 6. Error / Recovery | 7. Offline / Stale Cache |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Dashboard (`01`–`04`, `46`)** | Kartu panduan setup ("Instal stack inti atau buat site `.test` pertama") + 1 CTA primer | Ringkasan tenang *"All services stopped"* + Master Stack Toggle | N/A (ringkasan global) | Outline Topology Card + 6 skeleton baris tabel tinggi eksak `48px` | Banner **Helper Daemon unreachable** atau **Port conflict (`04` termasuk guard `PID 4 HTTP.sys`)** sementara service sehat tetap aktif | Inline banner `ERR_SERVICE_START` (PID/exit code) + `Open log >` + `Retry` | Badge *Offline catalog (cached)*; seluruh service & site lokal berjalan 100% offline |
| **Startup Groups (`08`)** | Menawarkan preset `Laravel Core` 1-klik | *"No startup groups yet"* + `+ New group` | N/A | Skeleton kartu grup 2-kolom + urutan bar | Strip peringatan tabrakan port `GlobalPortRegistry`; `Continue on failure` menandai start parsial | Baris langkah gagal disorot merah + `Retry step` & `Open log` | 100% offline-safe (orkestrasi lokal murni) |
| **Sites (`09`, `10`, `10B`, `41`, `47`)** | Value statement + `+ New project` & `Park folder` | *"No sites configured"* pasca hapus semua site | Banner *Filtered-Empty* menampilkan pill filter aktif + `Clear all filters` | Grid 3×2 / List skeleton tinggi eksak saat memindai folder park & `myenv.json` | Site aktif via HTTP sementara TLS/Hosts menunggu pemulihan Helper (`SSL pending`) | `ERR_VHOST_SYNTAX` / scaffold gagal dengan input modal `41` tetap utuh | Site `.test` berjalan 100% offline; tombol `Share online` menampilkan status offline |
| **Services & PHP (`11`, `22`, `22B`, `43`, `44`)** | Rekomendasi starter stack + tombol `Install` | Empty state Custom User Modules (`+ Add custom module` `43`) | *"No services match filter"* + `Reset filters` | Skeleton grid katalog + tabel versi & ekstensi `.dll` | Engine non-Windows (mis. `FrankenPHP`) dirender `disabled` kontras WCAG-compliant + label `Linux/macOS/WSL only` | **`44` Syntax Error:** Visual Form terkunci (`Raw only`), sorot baris `CodeMirror 6`, `Save` mati, `Revert last valid` terkonfirmasi; hash mismatch `.dll` dibatalkan bersih | Menampilkan manifest versi lokal tersimpan dengan stempel waktu *Offline cache*; unduhan baru non-aktif dengan tombol `Retry` |
| **Databases — 6 Portable Engines (`12`, `42A`, `42B`)** | Engine rail 6 engine portable dengan CTA `+ Install engine` | `0 snapshots` pada `42A` -> panduan tenang tanpa menyentuh `DataDir` | Chip `Clear filter` pada daftar tabel/DB panjang | Skeleton rail engine + hero + baris database `44px` | 1 engine stopped sementara engine paralel lain (mis. MySQL `:3306` & MariaDB `:3307`) tetap berjalan | Disk penuh / lock timeout dump -> alert inline + `Retry` (snapshot lama & `DataDir` tetap utuh) | 100% offline-capable untuk operasi DB, snapshot, dan DbGate/Adminer lokal; unduhan engine baru menampilkan status offline |
| **Network Hub (`33`–`35`)** | Hero tenang `+ Start Quick Cloudflare Tunnel` | `Custom User Entries` kosong sementara `MyEnv Managed Block` tetap utuh | `Clear query` pada live DNS log `:53` | Skeleton baris tunnel, tabel hosts, dan matriks Local CA | 1 runtime belum percaya Local CA (mis. Firefox/Node amber di Matriks CA `35`) atau banner `APP_DEBUG=true` aktif pada tunnel `33` | Tunnel disconnect / error auth proxy -> Hybrid Dark Stream Well + `Reconnect` / `Stop all tunnels` | Tunnels non-aktif dengan penjelasan offline; Visual Hosts, DNS `:53`, dan Multi-Runtime Local CA berfungsi 100% offline |
| **Environment (`13`)** | Panduan aktivasi hook `.myenv` PowerShell/Git Bash & allowlist | Allowlist `.myenv` kosong -> `+ Trust project directory` | `Clear search` pada daftar entri Windows PATH | Skeleton status hook shell + daftar entri PATH | PowerShell `ExecutionPolicy` masih `Restricted` (Git Bash aktif) dengan pratinjau perbaikan aman | Penulisan `$PROFILE` terkunci / akses System PATH butuh UAC -> inline recovery + retry | 100% offline-capable (Composer/PIE menampilkan status cache offline bila jaringan putus) |
| **Unified Debug Hub (`14`–`16`)** | Menunggu request / dump / SMTP pertama + 1-klik copy snippet config | Pasca `Clear all`: stempel waktu kosong + indikator `Listening on :1025 / :9912` | `0 events match "N+1"` + `Clear filters` | Skeleton console gelap (`14`), card dump (`15`), dan container iframe (`16`) | Service Mailpit mati -> toolbar tipis `16` menampilkan overlay `Start Mailpit` tanpa kehilangan konteks tab | Log terkunci izin OS -> `Retry read` + `Open in Explorer`; `EXPLAIN` non-aktif jika DB mati | 100% observabilitas lokal offline (termasuk sandboxed `<iframe> :8025` Mailpit) |
| **Cron (`17`)** | Preset 1-klik `Laravel Scheduler` / `Node` + `+ New job` | Daftar cron kosong atau `cron_runs` riwayat bersih | `Clear filter` pada jadwal/shortcuts | Skeleton tabel jadwal & output log well | 1 job dinonaktifkan sementara job lain aktif | Job keluar dengan non-zero exit code -> badge merah + detail stderr di `cron_runs` + `Run now` | 100% offline-capable (eksekusi lokal unprivileged `CREATE_NO_WINDOW`) |
| **AI & MCP Hub (`18`, `24`–`26`, `36`)** | Toggle `MyEnv MCP Server` + kartu `Inject MCP` ber-diff | AI Memory (`24`) kosong -> `+ Add memory`; `0` model lokal (`25`) | FTS5 search no-hit -> `Clear query` | Skeleton tabel policy, daftar FTS5, kartu CLI, dan meter GPU VRAM | 1 CLI tidak terdeteksi (`Ready`) atau GPU tanpa CUDA (fallback bersih ke `CPU`) | MCP `30s` timeout / GGUF SHA-256 mismatch / VRAM tak cukup -> abort aman + retry + audit link | MCP lokal, FTS5 Memory, Ollama, GGUF lokal, dan `n8n` berjalan 100% offline; browser Hugging Face menampilkan badge offline |
| **Lean 10-Tool Toolbox (`06`)** | Daftar 10 utilitas ringan dengan `Code Playground` siap pakai | Input utilitas dibersihkan -> placeholder contoh ringan | Pencarian `/` tanpa hasil -> `Clear search` | Skeleton ringan panel editor `CodeMirror 6` | Runtime bahasa pilihan belum terinstal -> tautan cepat instal di `11 Services` | JSON/YAML/Regex invalid -> highlight baris error inline menjaga input user di Zustand | **100% offline-capable** (seluruh 10 alat berjalan murni lokal tanpa akses jaringan) |
| **Settings & Lifecycle (`19`, `19B`)** | Default preset terisi otomatis | N/A (seluruh pengaturan memiliki nilai default aman) | Pencarian setting no-match -> `Reset search` | Skeleton form pengaturan & pemeriksaan status update | Mode Portable terdeteksi / Windows Defender belum dikecualikan -> banner panduan non-intrusif | Pemeriksaan update gagal / checksum gagal -> error inline + `Retry` (binary lama utuh) | Menampilkan versi terpasang & timestamp cek update terakhir (*Offline — unable to check updates*) |

---

## 4. Kebijakan Keamanan Destruktif, Undo (WCAG 2.2.1) & Matriks Precedence Keyboard

### 4.1 Kebijakan Feedback Reversibel & Destruktif

| Tingkat Risiko | Pola Interaksi Wajib | Contoh Penerapan v1.0 |
| :--- | :--- | :--- |
| **Rendah / Menengah (Reversibel)** | Eksekusi langsung tanpa modal cerewet, dipasangkan dengan **WCAG SC 2.2.1 Actionable Undo Toast: `Undo (8s, pause-on-hover/focus, Ctrl+Z)`**. Timer **WAJIB berhenti otomatis** saat pointer hover atau fokus keyboard berada di toast. | Hapus entri stale Windows PATH (`13`), nonaktifkan baris Hosts custom (`34`), hapus item non-aktif di Startup Group (`08`). |
| **Menengah–Tinggi (Overwrite / Mutasi Config)** | **Dialog Konfirmasi Eksplisit** disertai pratinjau dampak dan jaring pengaman otomatis (*backup* / *diff*). | `42A` Restore Snapshot (wajib confirm + checkbox default *Auto pre-restore safety snapshot*), `36` MCP CLI Inject (Batch Diff Preview + `.myenv.bak`), `44` Revert draft config, `14` Clear all logs. |
| **Tinggi (Irreversibel / Penghapusan Permanen)** | **Typed-Confirm Modal** menuntut pengetikan persis nama sumber daya target, menjelaskan konsekuensi, dan menegaskan data/backup yang tetap dilindungi. | `42B` Delete database (ketik nama DB; snapshot di `<DataDir>\backups\` tetap utuh), `19B` Tier 3 Factory Reset (ketik konfirmasi; `<DataDir>\data\` & backups dijaga default). |
| **Otomasi Sensitif Keamanan (AI/MCP)** | **Fail-Closed `30s` Real-Time Approval Modal (`26`)** + **Native Windows OS Toast** saat minimized. Primer = `Allow once`; Destructive default fokus = `Deny` & **memblokir keras `Allow & remember`**. | Seluruh pemanggilan tool MCP kategori *Mutating* & *Destructive* (`create_site`, `delete_site`, `stop_service`, `drop_database`). |

### 4.2 Keyboard Shortcut Precedence Matrix (Zero Keyboard Traps)

Untuk memastikan tidak ada shortcut global yang membajak terminal PTY, editor kode, atau navigasi aksesibilitas WCAG SC 2.4.3:

| Shortcut | Scope / Prioritas | Perilaku Kanonik v1.0 | Pencegahan Bentrok |
| :--- | :--- | :--- | :--- |
| **`Ctrl+K`** | Global App Shell | Membuka/menutup **`07` Command Palette**. | **Dilarang** dipakai untuk kotak pencarian Toolbox Drawer `06` (Toolbox memakai `/`). Jika fokus berada di `05 Terminal PTY`, `Ctrl+K` diteruskan ke PTY (*kill-to-end-of-line*). |
| **`/`** | Lokal Konteks (Non-Input) | Memfokuskan kotak pencarian pada `06 Toolbox Drawer`, `09 Sites`, `11 Services`, atau `14 Logs`. | Hanya aktif jika fokus tidak berada di input teks, `CodeMirror 6`, atau `05 Terminal PTY`. |
| **`` Ctrl+` ``** | Global App Shell | Membuka/menutup **`05` Embedded PTY Terminal Drawer**. | Satu-satunya toggle utama Terminal agar `Esc` tetap aman untuk Vim/Neovim. |
| **`Ctrl+Shift+T`** | Global App Shell | Membuka/menutup **`06` Lean 10-Tool Toolbox Drawer**. | Konsisten di seluruh layar (`top: 40px`). |
| **`Ctrl+B`** | App Shell (Non-Terminal) | Toggle `Nav/Sidebar` Expanded <-> `64px` Icon Rail. | **Dinonaktifkan saat fokus di `05 Terminal PTY`** agar tidak membajak prefix `tmux` / readline backward-char. |
| **`Ctrl+S`** | Editor (`CodeMirror 6` / Form) | Menyimpan konfigurasi (`22`/`10B`/`34`) dan memicu validasi sintaks. | **Dinonaktifkan saat fokus di `05 Terminal PTY`** untuk mencegah sinyal `XOFF` freeze. |
| **`Esc`** | Overlay / Modal / Palette | Menutup Modal (`26`, `41`, `42A`, `42B`, `43`), `07` Palette, atau `06` Toolbox Drawer dan mengembalikan fokus ke pemicu asal. | **WAJIB diteruskan ke PTY saat fokus berada di `05 Terminal Drawer`** (tidak pernah menutup terminal ketika user menekan `Esc` di Vim/Neovim!). |
| **`Tab` / `Shift+Tab`** | Seluruh UI (WCAG SC 2.4.3) | Urutan fokus keyboard standar + focus trap di dalam modal/drawer aktif. | **Tidak pernah dibajak** menjadi menu *Actions* di `07 Command Palette` (aksi sekunder memakai `Alt+Enter` atau tombol panah kanan). |
| **`Ctrl+Z`** | Global saat Undo Toast Aktif | Memicu aksi **`Undo`** pada Actionable Undo Toast `8s` yang sedang tampil (ketika fokus tidak di dalam editor teks/terminal). | Menjamin kepatuhan WCAG 2.2 SC 2.2.1 tanpa ketergantungan pointer mouse. |
