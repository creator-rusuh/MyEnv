# Architecture & Security Hardening Specification — MyEnv

**Versi Dokumen:** 1.5 (Phase 1 Architecture, Security & Design Freeze Sync)  
**Tanggal:** 9 Desember 2026  
**Stack Inti:** Tauri v2 (Rust — **Single Multi-Call Binary `myenv.exe`**) + React 19 + TypeScript + Vite + Tailwind CSS v4 (`@theme inline`) + CodeMirror 6 + `xterm.js` + Zustand + SQLite (WAL + FTS5)  
**Dokumen Pendamping (SSOT):** [PRD.md](PRD.md) v1.4 · [SERVICE_MANIFEST.md](SERVICE_MANIFEST.md) v1.3 · [USER_FLOW.md](USER_FLOW.md) v1.3 · [DESAIN.md](DESAIN.md) v1.5 · [design/tokens.css](../design/tokens.css) · [figcraft.connect.json](../figcraft.connect.json) (`69/69`) · [design/MyEnv-UI.figcraft](../design/MyEnv-UI.figcraft) (`42` layar)

---

## 1. Topologi sistem tingkat tinggi & Keputusan NFR Mengikat

MyEnv mengadopsi arsitektur **3-layer non-ambient-admin** yang menggabungkan efisiensi memori shell Tauri v2, kontrol proses native berbasis Rust (Tokio + Windows Job Objects), dan pemisahan hak akses (*privilege separation*) lewat mode helper pada **satu multi-call binary Rust terkompilasi** (`myenv.exe`).

```mermaid
flowchart TD
    subgraph L1["Layer 1 — Frontend WebView2 (React 19 + TypeScript + Tailwind v4)"]
        UI["Main Window (42-Screen v1.0 UI + CodeMirror 6 + xterm.js + Zustand)"]
        TRAY_NATIVE["Classic Native OS Tray Menu (Default — 0 MB Extra WebView2)"]
        TRAY_OPT["Opt-In Modern Tray Popover (On-Demand 320x480)"]
        MAILPIT_IF["Mailpit Sandboxed Iframe (127.0.0.1:8025 — No __TAURI__)"]
    end

    subgraph L2["Layer 2 — Single Multi-Call Rust Binary: myenv.exe (Non-Admin User Process)"]
        IPC["IPC Command Router & Tauri v2 Channel Batching (32-50ms + Ring Buffer)"]
        SUP["ProcessSupervisor (Windows Job Objects + CPU/RAM Sampler)"]
        PORT["GlobalPortRegistry (allocated_ports + PID 4 HTTP.sys Guard)"]
        REG["ServiceRegistry (33 Built-in Modules + 9 Bundled Tools + Non-Shell Custom Modules)"]
        GRP["StartupGroupRunner & Unprivileged CronEngine (CREATE_NO_WINDOW)"]
        SITE["SiteOrchestrator, VhostGenerator, CST ConfigPatcher & SslManager (rcgen)"]
        DL["DownloadManager (Streaming SHA-256 + Atomic Swap)"]
        PTY["PtyManager (portable-pty ConPTY)"]
        MCP["McpServer (axum Streamable HTTP :7685 + myenv.exe --mcp-stdio + 30s Fail-Closed)"]
        DMP["DumpsCollector (TCP VarDumper :9912 + HTTP Telemetry :9913)"]
        AIM["AiMemoryEngine (SQLite FTS5 List + Revisions + Diff) & ShellHookManager"]
        SHR["ShareManager (cloudflared + APP_DEBUG Guard), Importer & 10-Tool Lean Toolbox"]
    end

    subgraph L3["Layer 3 — Privileged Windows Helper: myenv.exe --helper (Elevated Only)"]
        HLP["myenv.exe --helper (--daemon Per-SID Task atau --oneshot UAC)"]
        SYS["Windows Hosts, Multi-Runtime Local CA, NIC DNS :53, System PATH, Verified PID Kill"]
    end

    subgraph L4["Layer 4 — Persistence & Filesystem"]
        DB["SQLite myenv.db + WAL + FTS5"]
        JSON["settings.json, myenv.json, .myenv, Manifests"]
        FS["Binaries, 6 Portable DB DataDirs, Backups, Certs, VHosts, Logs, GGUF Models"]
    end

    UI <-->|"Tauri invoke() & Channel"| IPC
    TRAY_NATIVE <-->|"Native Win32 Tray Events"| IPC
    TRAY_OPT -.->|"On-Demand Mount/Unmount"| IPC
    UI -.->|"sandbox iframe (isolated)"| MAILPIT_IF
    IPC --> SUP
    IPC --> PORT
    IPC --> REG
    IPC --> GRP
    IPC --> SITE
    IPC --> DL
    IPC --> PTY
    IPC --> MCP
    IPC --> DMP
    IPC --> AIM
    IPC --> SHR
    REG --> SUP
    REG --> PORT
    SITE -->|"FIFO Lease + HMAC-SHA256 Named Pipe"| HLP
    SUP -->|"Verified Kill / Port Owner (PID 4 Blocked)"| HLP
    HLP --> SYS
    L2 <--> DB
    L2 <--> JSON
    L2 <--> FS
```

### Prinsip desain & Keputusan NFR Mengikat (Wajib Terjaga di v1.0)
1. **Single Multi-Call Rust Binary (`myenv.exe`):** Satu executable Rust melayani 3 mode melalui dispatch `std::env::args()` di awal `main()` *sebelum* inisialisasi Tauri/WebView2:
   * `myenv.exe` — GUI Tauri v2 + Service Supervisor + Embedded HTTP/FTP/DNS/MCP HTTP.
   * `myenv.exe --helper [--daemon | --oneshot]` — Windows Helper berprivilese minimal.
   * `myenv.exe --mcp-stdio` — Bridge MCP *stdio* untuk klien CLI AI tanpa Streamable HTTP.  
   Menghilangkan duplikasi runtime `std`/`tokio`/`reqwest`/`ring` dan menghemat **`4–7 MB`** pada NSIS installer (target **`< 25 MB`**, proyeksi `< 20 MB`).
2. **Classic Native OS Tray Menu sebagai Default:** Tidak memelihara WebView2 kedua di latar belakang (menghemat **`45–75 MB` idle RAM** agar target **`< 120 MB` idle RAM** terjamin). *Modern Tray Popover (`320×480`)* bersifat opt-in dan dibuat/dihancurkan *on-demand*.
3. **CodeMirror 6 (`@codemirror/*`) + Lossless CST Span-Patcher:** Menggantikan Monaco Editor (`2,2–3,8 MB` gzipped, `60–130 MB` RAM) dengan CodeMirror 6 (`~200 KB` gzipped, `~15–30 MB` RAM) untuk Dual-Mode `php.ini`, VHost templates, dan Code Playground sambil menjaga komentar/format asli file konfigurasi.
4. **Zustand State Persistence (Nol `keep-mounted` DOM):** State 10 utilitas pada Lean Developer Toolbox Drawer (`06`) disimpan di store Zustand ringan; DOM drawer di-unmount saat ditutup (menghemat **`120–300 MB` RAM**).
5. **High-Throughput Stream Virtualization:** Seluruh stream log (`14`), live dumps (`15`), dan terminal PTY (`05`) menggunakan **Rust Ring Buffer + Tauri v2 `Channel` batching (`32–50ms`) + `@tanstack/react-virtual`** agar beban CPU tetap `< 1%` pada flood `50k` baris/detik.
6. **Orphan-Free & Zero Ambient Admin:** Setiap child process service, dev server, maupun Cron job diikat ke **Windows Job Object** (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) di bawah token user biasa (`CreateProcessW` non-shell `argv[]` + `CREATE_NO_WINDOW`).

---

## 2. Struktur Cargo workspace & layout direktori data

### 2.1 Cargo workspace (`d:\Projects\MyEnv`)

| Crate | Lokasi | Tanggung jawab utama |
| :--- | :--- | :--- |
| `myenv-core` | `crates/myenv-core/` | Konfigurasi (`settings.json` v1.5), Portable Mode detector, Cloud-Sync DataDir guard, SQLite + WAL + FTS5 migrations, model domain, `MyEnvError`, `OsPlatform` trait (`WindowsPlatform`, stub `MacOsPlatform`/`LinuxPlatform`), FIFO elevation lease, klien RPC helper, `SslManager` (`rcgen` + Multi-Runtime CA Matrix), `ShellHookManager`, `AiMemoryEngine`, `ConfigPatcher` (lossless CST). |
| `myenv-services` | `crates/myenv-services/` | Trait `ServiceDriver`, **`GlobalPortRegistry`** (`allocated_ports`), manifest loader (`service-manifest.json`), `ProcessSupervisor` (Job Objects + sampler RAM/CPU), `DownloadManager` (SHA-256 + atomic staging), `VhostGenerator`, `ShareProvider` (`cloudflared`), `ImporterDriver`, dan seluruh **33 driver modul built-in + 9 bundled tools + Non-Shell Custom User Modules**. |
| `myenv-helper` *(lib crate)* | `crates/myenv-helper/` | Modul library Named Pipe server (`--daemon`) & one-shot UAC (`--oneshot` via `ShellExecuteExW`), validasi HMAC-SHA256, DPAPI, Allowed-Roots ACL, `PID 4 HTTP.sys` block, dan start-time PID check — **dikompilasi ke dalam `myenv.exe`** (dipanggil via `myenv.exe --helper`). |
| `myenv-mcp-stdio` *(lib crate)* | `crates/myenv-mcp-stdio/` | Modul library bridge JSON-RPC `stdin/stdout` <-> Streamable HTTP `127.0.0.1:7685` dengan Bearer token — **dikompilasi ke dalam `myenv.exe`** (dipanggil via `myenv.exe --mcp-stdio`). |
| `myenv-app` *(binary)* | `src-tauri/` | **Single Multi-Call Binary `myenv.exe`**: dispatcher awal `--helper` / `--mcp-stdio` sebelum Tauri boot; registry state, `#[tauri::command]` handlers, Tauri v2 `Channel` streamers, `PtyManager` (`portable-pty` ConPTY), `McpServer` (`axum`), `DumpsCollector` (`:9912`/`:9913`), **Unprivileged `CronEngine`**, Native Tray + Opt-In Popover controller, `LeanToolboxEngine`, dan signature-checked auto-updater. |

### 2.2 Resolusi direktori data, Portable Mode & Anti Cloud-Sync Guard

Saat aplikasi memulai, `myenv-core` mendeteksi `DataDir` dengan urutan prioritas berikut:
1. Jika folder `<exe_dir>\MyEnv-Data` ada (atau flag `--portable` diberikan), MyEnv berjalan dalam **Portable Windows Mode** (`<exe_dir>\MyEnv-Data`).
2. Jika tidak, periksa `%LOCALAPPDATA%\MyEnv\bootstrap.json` untuk path `DataDir` kustom pilihan user.
3. Default standar Windows: **`%LOCALAPPDATA%\MyEnv`** untuk data/binary dan **`%USERPROFILE%\Sites`** untuk root proyek default.
4. **Anti Cloud-Sync Corruption Guard:** `myenv-core` mendeteksi apakah `DataDir` atau direktori data database berada di bawah `%OneDrive%`, `OneDrive*`, `Dropbox`, `Google Drive`, atau `iCloudDrive`, lalu memblokir default & menampilkan peringatan keras (`ERR_CLOUD_SYNC_DATADIR`) karena sinkronisasi cloud dapat merusak file InnoDB/WAL.

```text
%LOCALAPPDATA%\MyEnv\                 (atau <exe_dir>\MyEnv-Data\ pada Portable Mode)
├── myenv.db                          # SQLite database (WAL mode + FTS5)
├── settings.json                     # Konfigurasi global aplikasi (v1.5)
├── helper-secret.dpapi               # Shared secret 32-byte terenkripsi Windows DPAPI
├── .myenv-allowlist.json             # Daftar direktori proyek yang diizinkan auto-switch CLI
├── manifests/                        # service-manifest.json & override versi custom
├── env/                              # Directory junctions untuk Windows PATH terkelola
├── services/                         # Binary portable per service & versi (33 modul)
│   ├── nginx/1.27.4/
│   ├── php/8.4.5/ & php/8.3.17/
│   ├── mysql/8.4.3/ & mariadb/11.4.4/
│   └── ...
├── tools/                            # 9 bundled tools: dbgate, phpmyadmin, adminer, pgadmin-ui, mongo-ui, tableplus, git-gh, cloudflared, mkcert
├── data/                             # Direktori data PERSISTEN (6 DB portable + MinIO; tidak pernah ditimpa saat update)
│   ├── mysql/8.4/
│   ├── mariadb/11.4/
│   ├── postgres/17/
│   ├── sqlite/
│   ├── mongodb/8.0/
│   ├── qdrant/
│   └── minio/
├── backups/                          # Arsip snapshot database terkompresi (.sql.gz / .dump / .archive) — utuh lintas delete & Tier 1-2 reset
├── certs/
│   ├── ca/                           # MyEnv-Root-CA.crt & MyEnv-Root-CA.key
│   └── sites/                        # Sertifikat leaf SAN per <site.id>/
├── vhosts/                           # File vhost per engine (<server>/<site_id>.conf)
│   ├── nginx/
│   ├── apache/
│   └── caddy/
├── templates/                        # Editable VHost templates & myenv_dump_prepend.php
├── logs/                             # Log aplikasi, service, cron, dan dev server
├── models/
│   └── gguf/                         # Model llama.cpp terverifikasi SHA-256
└── lang/                             # Drop-in locale JSON files (id.json, en.json, ...)
```

### 2.3 Aturan safe path quoting & non-shell process execution

Karena `%LOCALAPPDATA%` dan `%USERPROFILE%` di Windows sering mengandung spasi (mis. `C:\Users\Budi Santoso\Sites`), semua generator konfigurasi dan process launcher wajib menerapkan:
* **Nginx / Apache / Caddy:** Path `root`, `DocumentRoot`, `access_log`, `error_log`, `ssl_certificate`, `ssl_certificate_key` selalu memakai forward slash `/` dan dibungkus kutip ganda `"..."`.
* **PHP (`php.ini`), MySQL/MariaDB (`my.ini`), PostgreSQL:** Memakai `/` atau backslash ter-escape aman dalam kutip ganda; mutasi `php.ini` wajib memakai **lossless CST span-patcher** agar komentar dan direktif kustom pengguna tidak pernah rusak.
* **Non-Shell Process Spawning (Mutlak):** Seluruh eksekusi proses (33 service, Custom User Modules `43`, Cron Jobs `17`, Code Playground `06`, Importer, Snapshot) wajib memanggil `std::process::Command::new(executable).args(args_vec)` langsung ke Win32 `CreateProcessW` dengan `CREATE_NO_WINDOW` — **dilarang keras** merangkai string ke `cmd.exe /c` atau `powershell -Command` untuk input pengguna (`ERR_SHELL_INVOCATION_FORBIDDEN`).

---

## 3. Arsitektur keamanan & privilege Windows (`myenv.exe --helper`)

MyEnv menyediakan dua metode elevasi yang **dipilih secara eksplisit oleh pengguna** di Onboarding (`20`) atau Settings (`19`) tanpa *silent fallback*:

1. **Mode `On-Demand UAC`:** Aplikasi memanggil `myenv.exe --helper --oneshot --request-file <temp_dpapi_file>` lewat Win32 `ShellExecuteExW` verb `runas`. User melihat prompt UAC hanya saat mengubah `hosts`, memasang Local CA, menyinkronkan System PATH, atau mengatur NIC DNS `:53`.
2. **Mode `Persistent Per-SID Helper Daemon`:** Setelah satu kali persetujuan UAC saat setup, setup menyalin `myenv.exe` terverifikasi ke direktori terlindungi `%ProgramData%\MyEnv\Helper\users\<sha256(SID)>\myenv.exe` dengan ACL ketat (hanya `Administrators` dan `SYSTEM` `FullControl`; user target hanya `Read & Execute`; *inheritance* dimatikan; seluruh segmen path diverifikasi bebas *reparse point*/symlink), lalu mendaftarkan Task Scheduler `\MyEnv\Helper\<instance_id>` yang menjalankan `myenv.exe --helper --daemon` sebagai `NT AUTHORITY\SYSTEM` saat logon user target.

### 3.1 Mekanisme otentikasi & pertahanan Named Pipe

```mermaid
sequenceDiagram
    participant App as myenv.exe GUI (Non-Admin User SID)
    participant Lease as FIFO Elevation Lease Queue
    participant DPAPI as Windows DPAPI Secret
    participant Pipe as Named Pipe ("MyEnv.Helper.id")
    participant Helper as myenv.exe --helper (SYSTEM / Elevated)

    App->>Lease: Acquire elevation lease
    Lease-->>App: Grant sequential turn
    App->>DPAPI: Decrypt 32-byte shared secret
    App->>App: Build RPC payload + UTC timestamp + 128-bit nonce
    App->>App: Sign canonical payload with HMAC-SHA256
    App->>Pipe: Connect & send signed RpcRequest
    Helper->>Helper: Verify client peer SID & executable path
    Helper->>Helper: Check timestamp window (<= 5 min) & nonce cache
    Helper->>Helper: Verify HMAC-SHA256 & Allowed-Roots ACL
    Helper->>Helper: Reject PID 4 (HTTP.sys) on kill requests
    alt Invalid Auth / Replay / Out-of-Root / PID 4
        Helper-->>Pipe: Reject (ERR_UNAUTHORIZED / ERR_ACL_DENIED / ERR_PID4_SYSTEM_PROTECTED)
    else Valid Request
        Helper->>Helper: Execute scoped OS action (hosts / CA / DNS / verified kill)
        Helper-->>Pipe: Return RpcResponse
    end
    Pipe-->>App: Result & release lease
```

### 3.2 Lapisan pengaman wajib pada `myenv.exe --helper`
* **Cryptographic Auth:** Shared secret 32-byte disimpan terenkripsi Windows DPAPI (`CryptProtectData`).
* **Anti-Replay:** Timestamp UTC (toleransi maks 5 menit) + nonce acak 128-bit dalam *in-memory sliding cache*.
* **Allowed-Roots ACL:** Helper **tidak memiliki** primitive baca/tulis file sembarang maupun eksekusi command arbitrer (*Zero LPE*). Mutasi hanya diizinkan pada: `C:\Windows\System32\drivers\etc\hosts` (khusus blok `# BEGIN MYENV MANAGED` ... `# END MYENV MANAGED`), Windows Trusted Root Certificate Store, entri PATH terkelola di Registry, konfigurasi NIC DNS `:53` (dengan rollback otomatis), serta manajemen Windows Service terverifikasi.
* **PID 4 (`HTTP.sys`) Absolute Guard & PID Start-Time Verification:** `kill_process_verified` **memblokir mutlak** `pid <= 4` (`ERR_PID4_SYSTEM_PROTECTED`) dan wajib mencocokkan `(pid, GetProcessTimes start_time_ns, exe_name)` sebelum `TerminateProcess`.
* **FIFO Elevation Lease Queue:** Mengantrekan seluruh operasi elevasi secara sekuensial agar tidak pernah muncul dialog UAC tumpang-tindih.

### 3.3 Daftar RPC Commands `myenv.exe --helper`

| RPC Command | Fungsi | Validasi khusus |
| :--- | :--- | :--- |
| `ping` | Mengecek status hidup daemon, versi binary/protokol, dan kecocokan secret. | HMAC + peer SID. |
| `write_hosts_block` | Memperbarui blok `# BEGIN MYENV MANAGED` di file `hosts` secara atomik dengan backup temporer. | Validasi IP loopback + hostname `.test`/custom valid; baris lain tidak disentuh. |
| `install_root_ca` / `remove_root_ca` / `check_root_ca` | Memasang, mencabut (Tier 3 Reset `19B`), atau memeriksa `MyEnv-Root-CA.crt` di `Cert:\LocalMachine\Root` (atau `CurrentUser\Root`). | Validasi X.509 & thumbprint SHA-256. |
| `configure_nic_dns` / `restore_nic_dns` | Mengaktifkan/memulihkan pengaturan DNS `127.0.0.1` pada adapter jaringan Windows saat Local DNS `:53` (`34`) aktif/mati. | Menyimpan snapshot DNS adapter asal sebelum mutasi untuk auto-restore saat quit/crash/reset. |
| `sync_path_env` | Mengelola junction folder `<DataDir>\env\` & menyinkronkan Registry PATH + broadcast `WM_SETTINGCHANGE`. | Hanya memodifikasi entri milik MyEnv. |
| `install_shell_hooks` | Mengubah `ExecutionPolicy` PowerShell ke `RemoteSigned` atas izin eksplisit user. | Konfirmasi eksplisit user; tidak mengeksekusi script sembarang. |
| `list_port_owners` / `get_http_sys_owners` | Mengembalikan `(port, protocol, pid, process_name, start_time, exe_path)` via `GetExtendedTcpTable`, serta identifikasi layanan `W3SVC`/SSRS/WinRM bila pemiliknya `PID 4`. | Read-only. |
| `kill_process_verified` | Menghentikan proses user pengganggu port atau service macet. | **Tolak mutlak `pid <= 4`**; wajib cocok `pid`, `start_time_ns`, `exe_name`. |
| `stop_windows_service_verified` | Menghentikan layanan IIS (`W3SVC`) / `MsDepSvc` atas pilihan eksplisit user di `04` Port Conflict Diagnosis. | Allowlist nama layanan HTTP.sys yang diketahui saja. |
| `flush_dns` | Menjalankan `DnsFlushResolverCache`. | Tanpa argumen bebas. |
| `set_autostart` / `uninstall_helper` | Mengatur auto-start logon atau mencabut Per-SID Task Scheduler saat Tier 2/3 Reset (`19B`). | Verifikasi path menuju binary `myenv.exe` resmi. |

---

## 4. Core traits & abstraksi Rust

### 4.1 `OsPlatform` (Kesiapan lintas OS v2.0)
```rust
#[async_trait]
pub trait OsPlatform: Send + Sync {
    fn os_name(&self) -> &'static str;
    fn default_data_dir(&self) -> PathBuf;
    fn default_projects_dir(&self) -> PathBuf;
    fn hosts_file_path(&self) -> PathBuf;
    fn is_cloud_sync_path(&self, path: &Path) -> Option<String>; // OneDrive, Dropbox, Google Drive
    async fn inspect_ports(&self) -> Result<Vec<PortOwner>, MyEnvError>;
    async fn get_process_metrics(&self, pid: u32) -> Result<ProcessMetrics, MyEnvError>;
    async fn detect_gpu_backends(&self) -> Vec<GpuBackend>; // CPU, CUDA, Vulkan, Metal + VRAM/temp
}
```

### 4.2 `ServiceDriver` & `GlobalPortRegistry` (33 Modul Built-in + Custom Modules)
```rust
#[async_trait]
pub trait ServiceDriver: Send + Sync {
    fn id(&self) -> &str;
    fn category(&self) -> ServiceCategory;
    fn platform_support(&self, os: &str) -> PlatformSupport; // Supported | UnsupportedReason(String)
    async fn discover_installed(&self, data_dir: &Path) -> Result<Vec<InstalledVersion>, MyEnvError>;
    async fn fetch_online_versions(&self) -> Result<Vec<AvailableVersion>, MyEnvError>;
    async fn install_version(&self, req: InstallRequest, progress: ProgressTx) -> Result<InstalledVersion, MyEnvError>;
    async fn generate_config(&self, ctx: &ServiceConfigContext) -> Result<(), MyEnvError>;
    async fn start(&self, version: &InstalledVersion, ctx: &StartContext) -> Result<RunningHandle, MyEnvError>;
    async fn stop(&self, handle: &RunningHandle, graceful_timeout: Duration) -> Result<(), MyEnvError>;
    async fn health_check(&self, handle: &RunningHandle) -> HealthState;
    async fn diagnose_and_heal(&self, ctx: &DiagnoseContext) -> Result<DiagnoseReport, MyEnvError>;
    fn config_schema(&self) -> Vec<VisualConfigField>;
    fn log_paths(&self, version: &InstalledVersion, data_dir: &Path) -> Vec<LogFileRef>;
}
```
* **`GlobalPortRegistry`:** Mengelola reservasi port terpusat di memori + tabel SQLite `allocated_ports` sesuai `SERVICE_MANIFEST.md §3.3` (PHP FastCGI `9500–9599`, PHP Xdebug `9600–9699`, MySQL `:3306`, MariaDB `:3307` paralel, Live Dumps `:9912`/`:9913`, MCP `:7685`, Mailpit `:1025`/`:8025`, serta reservasi band v2.0 `13300+`/`23300+`/`33300+`).
* **`ConfigPatcher` (Lossless CST Span-Patcher):** Mem-parse `php.ini` / `.env` / `my.ini` menjadi token span dengan offset byte presisi sehingga edit dari Visual Form (`22`) hanya memodifikasi span nilai terkait tanpa merusak komentar, seksi, maupun formatting user, serta memvalidasi sintaks sebelum save (`44` rollback otomatis bila gagal).

### 4.3 `ShareProvider` & `ImporterDriver`
* **`ShareProvider`:** Abstraksi `start_tunnel(local_url, config) -> TunnelSession`, `stop_tunnel(session_id)`, `stop_all_tunnels()` dengan implementasi v1.0: `CloudflaredQuickProvider` (auto-expire `2h`, auto-cleanup saat quit, deteksi `APP_DEBUG=true`) dan `CloudflaredNamedProvider` (Zero Trust token). *(`frpc` ditunda ke v1.5/v2.0).*
* **`ImporterDriver`:** `detect()`, `scan()` (*read-only conflict preview* port/site/DB di `20`), dan `execute()` (*non-destructive*, nol file sumber ditimpa) untuk `LaragonImporter`, `XamppImporter`, `WampImporter`, dan `HerdImporter`.

---

## 5. Skema database SQLite (`myenv.db` + WAL + FTS5)

SQLite diaktifkan dengan mode `WAL` (`PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;`).

```mermaid
erDiagram
    sites ||--o{ site_processes : "owns"
    sites ||--o{ dump_events : "captures"
    sites ||--o{ cron_jobs : "schedules"
    sites ||--o{ db_snapshots : "backs_up"
    startup_groups ||--o{ startup_group_items : "contains"
    cron_jobs ||--o{ cron_runs : "records"
    ai_memories ||--o{ ai_memory_revisions : "tracks"
    ai_memories ||--o{ ai_memory_links : "links_from"
    ai_memories ||--o{ ai_memory_links : "links_to"

    allocated_ports {
        integer port PK
        text owner_kind
        text owner_id
        text protocol
        text band_tag
        text updated_at
    }

    sites {
        text id PK
        text domain UK
        text root_path
        text doc_root
        text framework
        text site_type
        text php_version
        text node_version
        integer http_port
        integer https_port
        integer ssl_enabled
        integer enabled
        integer is_favorite
        text parked_from_dir
    }

    custom_modules {
        text id PK
        text label
        text category
        text run_mode
        text executable
        text args_json
        text working_dir
        integer declared_port
        text healthcheck_url
        text sha256_expected
    }

    cron_jobs {
        text id PK
        text site_id FK
        text name
        text executable
        text args_json
        text working_dir
        text schedule_expr
        integer enabled
        text last_status
    }

    db_snapshots {
        text id PK
        text site_id FK
        text engine
        text database_name
        text label
        text file_path
        integer is_pre_restore_safety
        integer size_bytes
    }

    ai_memories {
        text id PK
        text scope
        text project_path
        text category
        text title
        text content
        integer is_pinned
        integer revision
    }
```

### DDL SQLite lengkap (v1.5 — Non-Shell & Global Port Registry)

```sql
-- 0. Global Port Registry (Structural Anti-Collision)
CREATE TABLE IF NOT EXISTS allocated_ports (
    port INTEGER PRIMARY KEY,
    protocol TEXT NOT NULL DEFAULT 'tcp',  -- tcp | udp
    owner_kind TEXT NOT NULL,              -- builtin_service | php_fpm_pool | php_xdebug_pool | site_dev | custom_module | internal_daemon
    owner_id TEXT NOT NULL,                -- e.g. 'mysql', 'php:8.4.5', 'site:shop.test', 'mcp_server'
    band_tag TEXT NOT NULL DEFAULT 'core', -- core | php_fpm | php_xdebug | reserved_v2
    is_locked INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_allocated_ports_owner ON allocated_ports(owner_kind, owner_id);

-- 1. Sites & per-site background processes
CREATE TABLE IF NOT EXISTS sites (
    id TEXT PRIMARY KEY,
    domain TEXT NOT NULL UNIQUE,
    root_path TEXT NOT NULL,
    doc_root TEXT NOT NULL,
    framework TEXT NOT NULL DEFAULT 'php',
    site_type TEXT NOT NULL DEFAULT 'php', -- php | node | static | proxy | parked
    php_version TEXT,                      -- NULL = global default PHP
    node_version TEXT,
    dev_executable TEXT,                   -- Non-shell executable (e.g. npm/php/bun)
    dev_args_json TEXT NOT NULL DEFAULT '[]',
    dev_port INTEGER,
    proxy_target TEXT,
    http_port INTEGER NOT NULL DEFAULT 80,
    https_port INTEGER NOT NULL DEFAULT 443,
    ssl_enabled INTEGER NOT NULL DEFAULT 1,
    auto_prepend_dumps INTEGER NOT NULL DEFAULT 0,
    enabled INTEGER NOT NULL DEFAULT 1,
    is_favorite INTEGER NOT NULL DEFAULT 0,
    parked_from_dir TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS site_processes (
    id TEXT PRIMARY KEY,
    site_id TEXT NOT NULL REFERENCES sites(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,                    -- dev_server | queue_worker | reverb | custom_script
    name TEXT NOT NULL,
    executable TEXT NOT NULL,              -- Non-shell CreateProcessW executable
    args_json TEXT NOT NULL DEFAULT '[]',  -- Explicit JSON argv array (zero cmd /c)
    auto_start INTEGER NOT NULL DEFAULT 0,
    restart_policy TEXT NOT NULL DEFAULT 'never',
    pid INTEGER,
    status TEXT NOT NULL DEFAULT 'stopped',
    last_started_at TEXT
);

-- 2. Startup Groups
CREATE TABLE IF NOT EXISTS startup_groups (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT DEFAULT '',
    color TEXT NOT NULL DEFAULT '#0284C7',
    is_default INTEGER NOT NULL DEFAULT 0,
    failure_policy TEXT NOT NULL DEFAULT 'stop', -- stop | continue
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS startup_group_items (
    id TEXT PRIMARY KEY,
    group_id TEXT NOT NULL REFERENCES startup_groups(id) ON DELETE CASCADE,
    item_type TEXT NOT NULL,               -- service_version | site_project
    target_id TEXT NOT NULL,               -- service_id (e.g. 'nginx') or site_id
    version_tag TEXT,                      -- e.g. '8.4.5' for service_version
    sort_order INTEGER NOT NULL DEFAULT 0
);

-- 3. Installed services & Non-Shell Custom User Modules (43)
CREATE TABLE IF NOT EXISTS installed_services (
    id TEXT PRIMARY KEY,
    service_id TEXT NOT NULL,
    version TEXT NOT NULL,
    install_path TEXT NOT NULL,
    bin_path TEXT NOT NULL,
    port INTEGER,
    cli_alias TEXT,
    in_path INTEGER NOT NULL DEFAULT 0,
    is_default INTEGER NOT NULL DEFAULT 0,
    note TEXT DEFAULT '',
    sha256 TEXT,
    installed_at TEXT NOT NULL,
    UNIQUE(service_id, version, install_path)
);

CREATE TABLE IF NOT EXISTS custom_modules (
    id TEXT PRIMARY KEY,
    label TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT 'other',
    run_mode TEXT NOT NULL DEFAULT 'daemon', -- daemon | oneshot
    is_tray INTEGER NOT NULL DEFAULT 1,
    executable TEXT NOT NULL,                -- Explicit binary path (never shell string)
    args_json TEXT NOT NULL DEFAULT '[]',    -- Explicit non-shell argv[] array
    working_dir TEXT,
    declared_port INTEGER,
    healthcheck_url TEXT,
    sha256_expected TEXT,
    pid_file_path TEXT,
    config_paths_json TEXT NOT NULL DEFAULT '[]',
    log_paths_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL
);

-- 4. Database Snapshots (6 Portable Native Engines + Restore Safety Guard 42A/42B)
CREATE TABLE IF NOT EXISTS db_snapshots (
    id TEXT PRIMARY KEY,
    site_id TEXT REFERENCES sites(id) ON DELETE SET NULL,
    engine TEXT NOT NULL,                    -- mysql | mariadb | postgresql | sqlite | mongodb | qdrant
    database_name TEXT NOT NULL,
    label TEXT NOT NULL,
    file_path TEXT NOT NULL,
    is_pre_restore_safety INTEGER NOT NULL DEFAULT 0,
    size_bytes INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

-- 5. Unprivileged Cron & Scheduled Tasks (17 — CREATE_NO_WINDOW under User SID)
CREATE TABLE IF NOT EXISTS cron_jobs (
    id TEXT PRIMARY KEY,
    site_id TEXT REFERENCES sites(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    executable TEXT NOT NULL,                -- Non-shell executable launched under User SID
    args_json TEXT NOT NULL DEFAULT '[]',    -- Explicit argv[] array (zero cmd /c, zero helper)
    working_dir TEXT NOT NULL,
    schedule_expr TEXT NOT NULL,             -- e.g. '* * * * *'
    template_kind TEXT,                      -- laravel | node | nestjs | custom
    enabled INTEGER NOT NULL DEFAULT 1,
    last_run_at TEXT,
    last_status TEXT,                        -- ok | failed | running
    next_run_at TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS cron_runs (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES cron_jobs(id) ON DELETE CASCADE,
    started_at TEXT NOT NULL,
    finished_at TEXT,
    exit_code INTEGER,
    duration_ms INTEGER,
    output_tail TEXT
);

-- 6. Live Dumps & SQL N+1 Inspector (15)
CREATE TABLE IF NOT EXISTS dump_events (
    id TEXT PRIMARY KEY,
    site_id TEXT REFERENCES sites(id) ON DELETE SET NULL,
    source_host TEXT,
    git_branch TEXT,
    event_type TEXT NOT NULL,                -- dump | sql | mail | view | event | job | http
    summary TEXT NOT NULL,
    file_path TEXT,
    line_number INTEGER,
    query_fingerprint TEXT,                  -- Normalized SQL untuk deteksi N+1
    request_trace_id TEXT,
    is_n_plus_one INTEGER NOT NULL DEFAULT 0,
    is_slow_query INTEGER NOT NULL DEFAULT 0,
    duration_ms REAL,
    payload_json TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_dump_events_site_branch ON dump_events(site_id, git_branch, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_dump_events_type ON dump_events(event_type, created_at DESC);

-- 7. Hardened MCP Governance & Audit Log (18, 26, 36)
CREATE TABLE IF NOT EXISTS mcp_tool_policies (
    tool_name TEXT PRIMARY KEY,
    is_destructive INTEGER NOT NULL DEFAULT 0, -- 1 = blocks 'always_allow' in 26 Modal
    enabled INTEGER NOT NULL DEFAULT 1,
    approval_mode TEXT NOT NULL DEFAULT 'confirm', -- auto | confirm | disabled
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS mcp_audit_logs (
    id TEXT PRIMARY KEY,
    client_name TEXT,
    tool_name TEXT NOT NULL,
    arguments_redacted_json TEXT NOT NULL,
    approval_outcome TEXT NOT NULL,          -- auto | allow_once | always_allow | denied | timeout_denied | disabled
    status TEXT NOT NULL,                    -- ok | error
    duration_ms INTEGER NOT NULL DEFAULT 0,
    error_message TEXT,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_mcp_audit_created ON mcp_audit_logs(created_at DESC);

-- 8. Built-in AI Memory (FTS5 List, Revisions, Diff & Linked Memories — 24)
CREATE TABLE IF NOT EXISTS ai_memories (
    id TEXT PRIMARY KEY,
    scope TEXT NOT NULL DEFAULT 'project',   -- global | project
    project_path TEXT,                       -- NULL jika global
    category TEXT NOT NULL,                  -- preference | fact | decision | procedure | status | observation | note
    title TEXT NOT NULL,
    content TEXT NOT NULL,
    tags_json TEXT NOT NULL DEFAULT '[]',
    source_agent TEXT,
    is_pinned INTEGER NOT NULL DEFAULT 0,
    revision INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE VIRTUAL TABLE IF NOT EXISTS ai_memories_fts USING fts5(
    title,
    content,
    tags_json,
    category,
    content='ai_memories',
    content_rowid='rowid',
    tokenize='porter unicode61'
);

CREATE TRIGGER IF NOT EXISTS ai_memories_ai AFTER INSERT ON ai_memories BEGIN
    INSERT INTO ai_memories_fts(rowid, title, content, tags_json, category)
    VALUES (new.rowid, new.title, new.content, new.tags_json, new.category);
END;

CREATE TRIGGER IF NOT EXISTS ai_memories_ad AFTER DELETE ON ai_memories BEGIN
    INSERT INTO ai_memories_fts(ai_memories_fts, rowid, title, content, tags_json, category)
    VALUES ('delete', old.rowid, old.title, old.content, old.tags_json, old.category);
END;

CREATE TRIGGER IF NOT EXISTS ai_memories_au AFTER UPDATE ON ai_memories BEGIN
    INSERT INTO ai_memories_fts(ai_memories_fts, rowid, title, content, tags_json, category)
    VALUES ('delete', old.rowid, old.title, old.content, old.tags_json, old.category);
    INSERT INTO ai_memories_fts(rowid, title, content, tags_json, category)
    VALUES (new.rowid, new.title, new.content, new.tags_json, new.category);
END;

CREATE TABLE IF NOT EXISTS ai_memory_revisions (
    id TEXT PRIMARY KEY,
    memory_id TEXT NOT NULL REFERENCES ai_memories(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL,
    title TEXT NOT NULL,
    content TEXT NOT NULL,
    edited_by TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS ai_memory_links (
    id TEXT PRIMARY KEY,
    source_memory_id TEXT NOT NULL REFERENCES ai_memories(id) ON DELETE CASCADE,
    target_memory_id TEXT NOT NULL REFERENCES ai_memories(id) ON DELETE CASCADE,
    relation_type TEXT NOT NULL DEFAULT 'related', -- related | supersedes | depends_on
    UNIQUE(source_memory_id, target_memory_id, relation_type)
);
```

---

## 6. Skema file konfigurasi JSON (v1.5)

### 6.1 `settings.json` (`<DataDir>\settings.json`)
```json
{
  "schemaVersion": 2,
  "language": "en",
  "theme": "light",
  "accentColor": "cyan",
  "dataDir": "%LOCALAPPDATA%\\MyEnv",
  "projectsDir": "%USERPROFILE%\\Sites",
  "parkedDirs": [],
  "privilege": {
    "mode": "helper_daemon",
    "helperInstalled": true
  },
  "web": {
    "defaultServer": "nginx",
    "tld": "test",
    "dnsMode": "hosts",
    "embeddedDnsPort": 53,
    "autoShiftBusyPorts": true
  },
  "tray": {
    "style": "classic",
    "modernPopoverSize": [320, 480],
    "closeToTray": true,
    "launchAtLogin": false
  },
  "editor": {
    "engine": "codemirror6",
    "fontSize": 13,
    "tabSize": 2,
    "wordWrap": true
  },
  "mcp": {
    "enabled": false,
    "port": 7685,
    "allowRemote": false,
    "maskSecrets": true,
    "approvalTimeoutSec": 30,
    "destructiveAlwaysAllowForbidden": true,
    "allowedOrigins": ["http://localhost", "http://127.0.0.1"]
  },
  "dumps": {
    "tcpPort": 9912,
    "httpPort": 9913,
    "slowQueryThresholdMs": 100,
    "nPlusOneThreshold": 5,
    "maxRetentionEvents": 5000
  },
  "network": {
    "httpProxyUrl": "",
    "socks5ProxyUrl": "",
    "proxyAuthEnabled": false,
    "tunnelQuickExpiryMinutes": 120,
    "tunnelCleanupOnQuit": true
  },
  "sidebar": {
    "collapsed": false,
    "hiddenModules": []
  },
  "toast": {
    "undoDurationMs": 8000,
    "pauseOnHoverOrFocus": true
  },
  "onboardingCompleted": false
}
```

### 6.2 `myenv.json` & `myenv.local.json` (Di root proyek, opsional)
File `myenv.json` dirancang aman di-commit ke Git tim; `myenv.local.json` (`.gitignore`) menimpa field lokal.
```json
{
  "schemaVersion": 1,
  "php": {
    "version": "8.4",
    "extensions": ["pdo_mysql", "redis", "intl", "gd", "mbstring"],
    "ini": {
      "memory_limit": "512M",
      "upload_max_filesize": "64M",
      "max_execution_time": "120"
    }
  },
  "node": {
    "version": "22",
    "packageManager": "pnpm"
  },
  "services": ["nginx", "mysql", "redis", "mailpit"],
  "scripts": {
    "dev": "composer run dev"
  }
}
```

### 6.3 `.myenv` & CLI Auto-Switch Hooks (PowerShell 5.1, PS7+, Git Bash)
Di root proyek:
```json
{
  "allow": true,
  "env": {
    "php": "8.4.5",
    "node": "22.14.0",
    "composer": "2.8"
  },
  "vars": {
    "APP_ENV": "local"
  }
}
```
* **Keamanan Allowlist:** Hook terminal hanya membaca `.myenv` jika path proyek terdaftar di `<DataDir>\.myenv-allowlist.json` (`13 Environment`).
* **PowerShell 5.1 & PowerShell 7+:** Blok bertanda `# BEGIN MYENV CLI HOOK` pada `$PROFILE` yang membungkus `Prompt` dan memperbarui `$env:PATH` lewat junction `<DataDir>\env\` tanpa spawn proses berat.
* **Windows Git Bash (`~/.bashrc` / `~/.bash_profile`):** Fungsi `myenv_autoload` pada `PROMPT_COMMAND` dengan `cygpath -u`, menyimpan `_MYENV_ORIG_PATH` sebelum masuk proyek dan memulihkan `PATH` otomatis saat `cd` keluar.

---

## 7. Kontrak Tauri v2 IPC (`commands` & `Channel` streams)

### 7.1 Envelope error terstruktur (`MyEnvError`)
Seluruh command Tauri mengembalikan `Result<T, MyEnvError>`:
```typescript
export interface MyEnvError {
  code:
    | 'ERR_HELPER_REQUIRED'
    | 'ERR_UAC_CANCELLED'
    | 'ERR_PORT_IN_USE'
    | 'ERR_PID4_SYSTEM_PROTECTED'
    | 'ERR_CHECKSUM_MISMATCH'
    | 'ERR_DOWNLOAD_FAILED'
    | 'ERR_PROCESS_START_FAILED'
    | 'ERR_VHOST_INVALID'
    | 'ERR_CONFIG_SYNTAX_INVALID'
    | 'ERR_PATH_OUTSIDE_ALLOWLIST'
    | 'ERR_CLOUD_SYNC_DATADIR'
    | 'ERR_SHELL_INVOCATION_FORBIDDEN'
    | 'ERR_DB_SNAPSHOT_FAILED'
    | 'ERR_MCP_DENIED'
    | 'ERR_MCP_TIMEOUT_DENIED'
    | 'ERR_INTERNAL';
  message: string;
  remediation_hint?: string;
  details?: Record<string, unknown>;
}
```

### 7.2 Daftar IPC command groups (Selaras 10 Destinasi Sidebar + Settings/Updates)

| Group | Contoh Tauri Commands | Tanggung jawab |
| :--- | :--- | :--- |
| `dashboard:*` | `dashboard:get_topology`, `dashboard:reapply_all`, `dashboard:reload_all`, `dashboard:stop_all`, `dashboard:get_port_registry` | Topologi stack, kontrol global, dan status `GlobalPortRegistry`. |
| `sites:*` | `sites:list`, `sites:create`, `sites:update`, `sites:delete`, `sites:park_dir`, `sites:unpark_dir`, `sites:sync_myenv_json`, `sites:get_scripts`, `sites:control_process`, `sites:get_vhost`, `sites:save_vhost_template` | CRUD site (`09`, `41`), Site Detail (`10`, `10B`), workers/queue/Reverb, Folder Park, dan VHost templates. |
| `services:*` | `services:list_catalog`, `services:list_installed`, `services:fetch_online_versions`, `services:install_version`, `services:uninstall_version`, `services:start`, `services:stop`, `services:restart`, `services:diagnose_heal`, `services:read_config`, `services:validate_and_save_config`, `services:revert_last_valid_config`, `services:list_php_extensions`, `services:toggle_php_extension`, `services:upsert_custom_module` | 33 modul built-in (`11`), Dual-Mode CodeMirror 6 + CST (`22`, `44`), PHP `.dll` TS/NTS (`22B`), dan Non-Shell Custom User Modules (`43`). |
| `startup_groups:*` | `startup_groups:list`, `startup_groups:save`, `startup_groups:delete`, `startup_groups:validate_conflicts`, `startup_groups:start`, `startup_groups:stop`, `startup_groups:set_default` | Orkestrasi grup multi-service + deteksi konflik port (`08`). |
| `databases:*` | `databases:list`, `databases:create`, `databases:drop_typed_confirm`, `databases:list_users`, `databases:list_snapshots`, `databases:create_snapshot`, `databases:restore_snapshot_safe`, `databases:toggle_mongo_rs0`, `databases:open_admin_ui` | 6 portable DB (`12`), Snapshots + Auto Pre-Restore Guard (`42A`), Typed-Confirm Delete (`42B`), Hybrid Launcher DbGate/Adminer/phpMyAdmin/Qdrant/External. |
| `network:*` | `network:start_cloudflare_tunnel`, `network:stop_tunnel`, `network:stop_all_tunnels`, `network:list_hosts`, `network:save_hosts_entries`, `network:toggle_local_dns`, `network:get_proxy_config`, `network:save_proxy_config`, `network:get_ca_trust_matrix`, `network:reissue_site_certs` | Cloudflared Tunnels + `APP_DEBUG` warning (`33`), Visual Hosts & Local DNS `:53` (`34`), HTTP/SOCKS5 Proxy + DPAPI Auth & Multi-Runtime CA Matrix (`35`). |
| `environment:*` | `environment:list_allowlist`, `environment:trust_project_dir`, `environment:install_shell_hook`, `environment:list_path_entries`, `environment:reorder_path` | `.myenv` CLI auto-switch & Windows PATH visual editor (`13`). |
| `debug:*` | `debug:logs_subscribe` (`Channel`), `debug:logs_clear`, `debug:dumps_subscribe` (`Channel`), `debug:dumps_clear`, `debug:dumps_run_explain`, `debug:mailpit_status`, `debug:mailpit_toggle` | Unified Debug Hub (`14` Live Logs, `15` Dumps & SQL N+1, `16` Mailpit Sandboxed Iframe Host `:8025`). |
| `cron:*` | `cron:list_jobs`, `cron:upsert_job`, `cron:toggle_job`, `cron:run_now`, `cron:list_runs`, `cron:list_system_tasks` | Unprivileged `CREATE_NO_WINDOW` scheduler (`17`) & read-only Windows Task Scheduler viewer. |
| `mcp:*` | `mcp:get_status`, `mcp:toggle_server`, `mcp:rotate_token`, `mcp:list_tools`, `mcp:update_tool_policy`, `mcp:resolve_approval`, `mcp:extend_approval_30s`, `mcp:list_audit_logs`, `mcp:revoke_client` | Hardened MCP Server (`18`), `30s` Fail-Closed Approval Modal (`26`), dan MCP Activity & Revoke (`36`). |
| `ai_memory:*` | `ai_memory:search_fts`, `ai_memory:upsert`, `ai_memory:delete`, `ai_memory:get_revisions`, `ai_memory:diff_revisions`, `ai_memory:list_links`, `ai_memory:export_backup`, `ai_memory:import_backup`, `ai_memory:reassociate_path` | Built-in AI Memory FTS5 List, Revisions, Diff, Linked Memories & Backup (`24`). *(Nol 3D/2D graph di v1.0).* |
| `ai_clients:*` | `ai_clients:detect_all`, `ai_clients:preview_mcp_diff`, `ai_clients:connect_client_with_bak`, `ai_clients:disconnect_client`, `ai_clients:launch_in_terminal` | Deteksi & injeksi MCP ber-diff + `.bak` ke 12 klien AI coding (`36`). |
| `llama:*` & `ollama:*` & `n8n:*` | `llama:detect_gpu_vram`, `llama:list_releases`, `llama:search_hf_gguf`, `llama:download_gguf_resumable`, `llama:pause_cancel_download`, `llama:start_server`, `ollama:list_models`, `ollama:unload_model`, `ollama:pull_model`, `n8n:toggle_service` | Local AI Hub (`25`): GPU VRAM strip, Ollama, `llama.cpp` GGUF SHA-256 + Pause/Cancel, dan `n8n` native. |
| `toolbox:*` & `pty:*` | `toolbox:run_playground`, `toolbox:convert_format`, `toolbox:crypto_hash_uuid`, `toolbox:regex_test_guarded`, `toolbox:env_diff`, `toolbox:list_port_owners`, `toolbox:kill_port_verified`, `toolbox:chmod_cron_eval`, `toolbox:generate_qr_svg`, `pty:spawn`, `pty:write`, `pty:resize`, `pty:kill` | 10-Tool Lean Offline Developer Toolbox (`06`) & Embedded ConPTY Terminal (`05`). |
| `git:*` & `importer:*` | `git:status`, `git:commit`, `git:switch_branch`, `git:pull_push`, `importer:detect`, `importer:scan_conflicts`, `importer:execute` | Per-site Git panel (`10B`) dan non-destructive Importer Laragon/XAMPP/WAMP/Herd (`20`). |
| `settings:*` & `updates:*` & `reset:*` & `helper:*` | `settings:get`, `settings:update`, `settings:list_locales`, `settings:set_tray_mode`, `updates:check`, `updates:apply_graceful`, `updates:get_defender_ps_command`, `reset:tier1_ui`, `reset:tier2_repair_helper_ca`, `reset:tier3_factory_typed_confirm`, `helper:get_status`, `helper:install_daemon`, `helper:uninstall_daemon` | Settings (`19`), Updates + Defender Guidance + 3-Tier Reset (`19B`), dan kontrol helper. |

### 7.3 High-Throughput Streaming: Tauri v2 `Channel` vs Event Bus
* **High-Throughput (`Tauri v2 Channel`, batched `32–50ms` + Rust Ring Buffer `max 10,000` baris):**
  * `debug:logs_subscribe(channel)` — Batch baris log untuk `@tanstack/react-virtual` (`14`).
  * `debug:dumps_subscribe(channel)` — Batch event dump/SQL/HTTP untuk `15`.
  * `pty:spawn(channel)` — Stream chunk UTF-8 `portable-pty` ke `xterm.js` (`05`).
  * `network:tunnel_stream_subscribe(channel)` — Live log `cloudflared` (`33`).
* **Low-Frequency Control Events (`app.emit()`):**
  * `service:status`, `service:download_progress`, `site:metrics` (2s interval), `mcp:approval_request` (triggers `26` Modal + Windows Toast if minimized to Tray), `cron:run_update`.

---

## 8. Desain subsistem kunci

### 8.1 Hardened MCP Server (`127.0.0.1:7685` + `myenv.exe --mcp-stdio`)
Server MCP berjalan di atas `axum` (`/mcp` Streamable HTTP) dengan Bearer token (disimpan DPAPI, mendukung rotasi), CORS allowlist ketat, secret masking otomatis, dan `myenv.exe --mcp-stdio` untuk klien stdio.
* **Alur Approval Real-Time Fail-Closed (`26`):**
  1. Klien AI memanggil `tools/call` bertipe `mutating`/`destructive`.
  2. Jika policy `disabled` -> tolak; jika `auto` -> eksekusi; jika `confirm` -> kirim `mcp:approval_request` ke UI (`26`) + Windows Toast jika aplikasi berada di Tray.
  3. Modal `26` menghitung mundur **`30 detik` fail-closed** (tombol `+30s` opsional, dukungan antrean `Request 1 of N`), menampilkan **Blast-Radius Checklist**, JSON argumen valid dengan *secret masking*, dan **Primary CTA = `Allow once`** (bukan `Always allow`).
  4. Untuk tool bertanda `is_destructive = 1` (mis. `delete_site`, `drop_database`), opsi `Always allow (session)` **dinonaktifkan permanen**.
  5. Jika `30 detik` habis tanpa respons, server otomatis menolak (`timeout_denied` di `mcp_audit_logs`).

### 8.2 Unified Debug Hub (`14`, `15`, `16`)
1. **Tab 1 — Live Logs (`14`):** Rust Ring Buffer + `Channel` `32–50ms` + `@tanstack/react-virtual`, font monospace `>= 12px`, `44px` line-number gutter, `Pause`, Regex/Case toggle, dan clear ber-konfirmasi.
2. **Tab 2 — Live Dumps & SQL N+1 Inspector (`15`):** TCP VarDumper `:9912` + HTTP Telemetry Collector **`:9913`** (`auto_prepend_file` non-blocking timeout `50ms`), deteksi N+1 (`>= 5` fingerprint sama per `request_trace_id`) & Slow Query (`>= 100ms`), filter site ketat tanpa kebocoran antar-site, dan aksi `Run EXPLAIN` hanya aktif bila koneksi DB terkait berjalan.
3. **Tab 3 — Mailpit Honest Sandboxed `<iframe>` Host (`16`):** Memuat web UI asli Mailpit (`http://127.0.0.1:8025`) dengan `<iframe sandbox="allow-scripts allow-same-origin allow-forms allow-downloads">` yang **terisolasi 100% dari bridge IPC `__TAURI__`**, dibungkus toolbar tipis MyEnv (status `:1025`, Start/Stop, Copy SMTP config, Open in browser, empty/stopped overlay).

### 8.3 Global Port Registry & Multi-Stage Clean Shutdown
```mermaid
stateDiagram-v2
    [*] --> Running
    Running --> DrainStartupGroups : Quit Requested / Stop All
    DrainStartupGroups --> StopCompanions : Groups Drained
    StopCompanions --> GracefulServiceStop : Tunnels, MCP, Dumps, PTY Stopped
    GracefulServiceStop --> WaitOrJobTerminate : Ctrl-Break / Quit Command
    WaitOrJobTerminate --> RestoreNicDnsAndHosts : All PIDs Exited or Job Close
    RestoreNicDnsAndHosts --> FlushSqliteWal : Restore DNS :53 NIC & Optional Hosts Unmount
    FlushSqliteWal --> [*] : Clean Exit (0 Orphans)
```

### 8.4 Frontend Architecture & Design-to-Code Parity Contract
* **Token SSOT:** [design/tokens.css](../design/tokens.css) (Tailwind CSS v4 `@theme inline`, `@custom-variant dark` mendukung `.dark` & `[data-well-theme="dark"]`, self-hosted subsetted `.woff2` `Geist` & `JetBrains Mono`, `.myenv-qr-frame` terkunci `#0F1729` di atas `#FFFFFF` + `12px` quiet zone, `<bdi dir="ltr">` untuk BiDi/RTL).
* **Code Connect:** [figcraft.connect.json](../figcraft.connect.json) memetakan **`69/69`** komponen Page 1 FigCraft ke path `src/components/...`.
* **Win32 Chrome & Geometry:** `App/Titlebar` (`40px`, `z-50`, `data-tauri-drag-region`, flush-right `46×40px` `WM_NCHITTEST`), seluruh Modal Scrim & Slide-Over Drawer mulai **`top: 40px`**, `Nav/Sidebar` center list menggunakan `flex-1 overflow-y-auto min-h-0` (`<= 580px` aman pada `1280×672` 150% DPI), dan Undo Toast memenuhi WCAG SC 2.2.1 (`>= 8000ms` + pause-on-hover/focus + `Ctrl+Z`).

---

## 9. Security Hardening Contract & Pre-Code Verification Matrix (Cakupan DevOps & Security — Victor)

Bagian ini mengunci seluruh kontrol keamanan Windows, supply-chain, dan runtime sebagai **gerbang wajib sebelum rilis produksi maupun selama Fase 2 implementasi**:

| Domain Ancaman | Risiko Kritis | Kontrol Hardening Wajib v1.0 | Automated Verification Gate (Wajib Lulus di CI / Pra-Rilis) |
| :--- | :--- | :--- | :--- |
| **1. Local Privilege Escalation (LPE) via Helper** | Eksekusi command arbitrer atau penimpaan file sistem oleh proses non-admin melalui Named Pipe. | `myenv.exe --helper` hanya menerima allowlist RPC terbatas (`§3.3`), wajib HMAC-SHA256 + DPAPI secret + peer SID + 5-min timestamp + 128-bit nonce replay cache + `%ProgramData%\MyEnv\Helper\users\<sha256(SID)>\` ACL tanpa *inheritance* & bebas *reparse point*. | Unit/contract test `myenv-helper`: menolak HMAC invalid, menolak nonce berulang, menolak path traversal/symlink di luar Allowed-Roots, dan memverifikasi SID pemanggil. |
| **2. LPE via Cron & Custom Modules** | User cron job (`17`) atau Custom User Module (`43`) dieksekusi lewat `SYSTEM` atau `cmd.exe /c` shell injection. | Seluruh Cron Jobs & Custom Modules **selalu dieksekusi dari GUI user (`myenv.exe`)** memakai `CreateProcessW` non-shell `executable + args[]` + `CREATE_NO_WINDOW` di bawah Job Object — **nol** rute ke `--helper` dan **nol** `cmd /c`. | Static grep CI melarang `cmd /c` & `Command::new("cmd")` pada `cron_engine` / `custom_modules`; test integrasi menolak payload metacharacter shell (`&`, `|`, `&&`). |
| **3. System Crash via `PID 4 (HTTP.sys)` Kill** | Mematikan PID 4 atau PID ter-recycle merusak sesi Windows atau aplikasi lain. | `kill_process_verified` memblokir mutlak `pid <= 4` (`ERR_PID4_SYSTEM_PROTECTED`) dan memverifikasi `(pid, GetProcessTimes start_time_ns, exe_name)` sebelum `TerminateProcess`. | Contract test: `pid = 4` selalu mengembalikan `ERR_PID4_SYSTEM_PROTECTED`; `start_time` mismatch membatalkan terminasi. |
| **4. Malicious Binary / Supply-Chain Tampering** | Unduhan binary portable (PHP, MySQL, GGUF, update aplikasi) termodifikasi *in-transit* atau parsial. | `DownloadManager` memverifikasi **SHA-256 wajib** pada seluruh manifest binary & GGUF sebelum ekstraksi staging + *atomic swap*; Auto-Updater Tauri memverifikasi tanda tangan kriptografis + graceful stop sebelum replace. | Integration test dengan hash korup harus membatalkan ekstraksi dan menjaga instalasi lama 100% utuh. |
| **5. AI Agent Over-Privileged Mutation (MCP)** | Klien AI memanggil `delete_site`/`drop_database` tanpa pengawasan atau membocorkan password `.env`/DB. | MCP bind eksklusif `127.0.0.1:7685`, Bearer token DPAPI + rotasi, CORS allowlist ketat, `30s` fail-closed timeout (`26`), `Allow once` Primary CTA, `Always allow` diblokir pada tool destruktif, dan *secret masking* aktif default pada payload & `mcp_audit_logs`. | Integration test MCP: request tanpa Bearer ditolak `401`; origin asing ditolak; timeout `30s` mencatat `timeout_denied`; `Always allow` pada `delete_site` ditolak server. |
| **6. WebView / Iframe IPC Escape (Mailpit `16`)** | Konten HTML/JS email asing di Mailpit memanggil `window.__TAURI__` untuk mengeksekusi command OS. | Mailpit dimuat via `<iframe src="http://127.0.0.1:8025" sandbox="allow-scripts allow-same-origin allow-forms allow-downloads">` pada origin terpisah; Tauri capabilities melarang akses IPC dari origin `:8025`. | Playwright / WebView security test: evaluasi `window.__TAURI__` dari dalam konteks iframe `:8025` wajib `undefined`. |
| **7. Public Tunnel Accidental Exposure (`33`)** | Developer lupa menutup Quick Tunnel atau mengekspos app Laravel `APP_DEBUG=true` ke internet publik. | Deteksi `.env` `APP_DEBUG=true` memunculkan banner peringatan + CTA `Require Basic Auth`; Quick Tunnel auto-expire `2h` dan **auto-cleanup saat quit**; tersedia tombol kill-switch `Stop all tunnels`. | Integration test shutdown: 0 proses `cloudflared.exe` tersisa setelah quit; test detektor `.env` `APP_DEBUG=true`. |
| **8. Data Loss pada Database & Reset (`42A`/`42B`/`19B`)** | Upgrade engine menimpa `DataDir`, restore 1-klik menimpa DB live, atau Factory Reset menghapus folder `Sites/`/`backups/`. | Guard `ibdata1`/`PG_VERSION`/`WiredTiger` memblokir re-init; `42A` menyalakan *Auto pre-restore safety snapshot* default; `42B` & `19B Tier 3` mewajibkan Typed-Confirm (`shop_local` / `RESET MYENV`) dengan checkbox preservasi `Sites/` & `backups/` aktif default; Cloud-Sync DataDir diblokir sebagai default. | Unit & E2E test: restore membuat file `auto-pre-restore.sql.gz` dulu; tombol Delete/Factory Reset tetap `disabled` hingga string cocok persis. |
| **9. Windows Defender, Firewall & Authenticode** | False positive antivirus atau I/O `composer`/`npm` lambat 5–10×; modifikasi Defender diam-diam dianggap malware. | MyEnv **TIDAK PERNAH** mengubah eksklusi Windows Defender secara diam-diam; `19B` menampilkan perintah PowerShell transparan `Add-MpPreference` untuk disalin user. Binary `myenv.exe` & NSIS installer ditandatangani **Authenticode Code Signing** pada pipeline GitHub Actions release. | Release checklist CI: `signtool verify /pa` lulus pada `myenv.exe` & `MyEnv-Setup-*.exe`; nol pemanggilan `Add-MpPreference` otomatis di kode Rust. |
