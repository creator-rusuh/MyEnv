# Service Manifest & Runtime Catalog — MyEnv

**Versi Dokumen:** 1.3  
**Tanggal:** 9 Desember 2026  
**Cakupan v1.0 (Scope Rescue — Single Source of Truth):** **33 modul built-in** (`ServiceDriver`, termasuk **6 engine database native portable**) + **9 bundled developer tools & database admin launchers** + **10 utilitas offline ringan Developer Toolbox** (Zustand-persisted) + **Custom User Modules** (non-shell argv).  
**Sinkronisasi:** 100% selaras dengan [PRD.md](file:///d:/Projects/MyEnv/docs/PRD.md) v1.4 dan [USER_FLOW.md](file:///d:/Projects/MyEnv/docs/USER_FLOW.md) v1.3. Fitur Wave 6/8/9 yang ditunda ke v1.5/v2.0 dicatat resmi di §5 dan diarsipkan di `design/MyEnv-UI-archive-64screens.figcraft`.

---

## 1. Skema `service-manifest.json`

Seluruh unduhan binary portable di MyEnv dikendalikan oleh berkas manifest terstruktur (`<DataDir>\manifests\service-manifest.json`). Setiap rilis wajib menyertakan `sha256` yang diverifikasi secara ketat sebelum proses ekstraksi maupun aktivasi atomik.

```json
{
  "$schema": "https://myenv.local/schemas/service-manifest-v1.json",
  "schemaVersion": 1,
  "generatedAt": "2026-12-09T00:00:00Z",
  "services": [
    {
      "id": "nginx",
      "name": "Nginx",
      "category": "web_server",
      "exclusiveSingleInstance": true,
      "platformSupport": {
        "windows-x64": { "status": "supported" },
        "macos-arm64": { "status": "planned_v2" },
        "linux-x64": { "status": "planned_v2" }
      },
      "defaultPorts": {
        "http": 80,
        "https": 443
      },
      "portRegistryGroup": "web_server_primary",
      "binRelPath": "nginx.exe",
      "shutdownSignal": {
        "kind": "command",
        "args": ["-s", "quit"],
        "gracefulTimeoutMs": 4000
      },
      "healthCheck": {
        "kind": "tcp_port",
        "portKey": "http",
        "intervalMs": 3000
      },
      "configTemplates": [
        {
          "name": "nginx.conf",
          "templateRef": "templates/nginx/nginx.conf.tmpl",
          "targetRelPath": "conf/nginx.conf"
        }
      ],
      "logPaths": [
        "logs/error.log",
        "logs/access.log"
      ],
      "versionSources": {
        "kind": "upstream_index",
        "indexUrl": "https://nginx.org/en/download.html",
        "allowCustomVersion": true,
        "downloadUrlTemplate": "https://nginx.org/download/nginx-{{version}}.zip"
      },
      "versions": [
        {
          "version": "1.26.2",
          "channel": "stable",
          "archiveType": "zip",
          "url": "https://nginx.org/download/nginx-1.26.2.zip",
          "sha256": "<verified_sha256_hex>",
          "stripTopDir": true
        }
      ],
      "windowsNotes": "Gunakan forward slash dan kutip ganda pada seluruh path konfigurasi."
    }
  ]
}
```

### Field wajib dalam manifest
* `archiveType`: `zip | 7z | tar.gz | exe` (di Windows diekstrak secara native via `zip`/`sevenz-rust` atau `flate2`+`tar` di dalam Rust tanpa bergantung pada aplikasi eksternal).
* `portRegistryGroup` & `defaultPorts`: Divalidasi terhadap **Dedicated Global Port Registry** (§3.3) untuk mencegah tabrakan port internal sebelum proses diluncurkan.
* `healthCheck`: Mendukung `tcp_port`, `http_get` (status 200/204), `process_alive`, atau `command_exit_zero`.
* `shutdownSignal`: Mendukung `command` (mis. `nginx -s quit`, `mysqladmin shutdown`, `pg_ctl stop`), `ctrl_break` (Win32 console event), atau `win_job_terminate`.
* `windowsNotes`: Catatan kompatibilitas atau sumber community build yang ditampilkan transparan di kartu katalog Services UI.

---

## 2. Katalog lengkap built-in v1.0 (33 modul + 9 bundled tools + 10 lean toolbox utilities)

> **Rekonsiliasi Jumlah Eksak v1.0:** `7` (Web servers & network) + `10` (Languages & runtimes) + `6` (Portable native databases) + `7` (Cache, queue, search, storage & mail) + `3` (Local AI & automation) = **`33` modul built-in** + **`9` bundled developer tools & DB admin launchers** + **`10` utilitas offline ringan Developer Toolbox**.

### 2.1 Web servers & network (7 modul)

| ID | Nama | Sumber upstream & arsitektur Windows | Port default | Catatan teknis Windows |
| :--- | :--- | :--- | :---: | :--- |
| `nginx` | **Nginx** | Resmi `nginx.org` Windows ZIP (`nginx.exe`). | `80`, `443` | Jalankan multi-vhost dari `<DataDir>\vhosts\nginx\*.conf`. Validasi `nginx -t` sebelum `nginx -s reload`. |
| `apache` | **Apache HTTP Server** | Apache Lounge / resmi Win64 VC17 ZIP (`httpd.exe`, `mod_fcgid`/`mod_proxy_fcgi`). | `80`, `443` | Konfigurasi `Define SRVROOT "..."` berpetik aman untuk spasi; validasi `httpd -t` sebelum reload. |
| `caddy` | **Caddy** | GitHub Releases `caddyserver/caddy` Windows amd64 ZIP (`caddy.exe`). | `80`, `443` | Gunakan Caddyfile lokal dengan sertifikat CA MyEnv (`tls <cert> <key>`). |
| `frankenphp` | **FrankenPHP** | Rilis `dunglas/frankenphp` | `80`, `443` | **Ditandai `Linux/macOS/WSL-only` di katalog Windows.** Belum memiliki binary native Windows stabil; kartu katalog dirender `disabled` (kontras WCAG-compliant) dengan alasan eksplisit dan tautan panduan v2.0/WSL. |
| `httpserver` | **Instant Static HTTP Server** | Built-in native Rust (`axum` + `tower-http`) di dalam `myenv.exe`. | `8080` (dinamis) | Tanpa unduhan eksternal; melayani direktori lokal apa pun dengan index, MIME types, dan live access log instan. |
| `ftp-srv` | **Embedded FTP Server** | Built-in Rust async FTP/FTPS server (`libunftp` atau modul worker ringan). | `2121` | Mengizinkan mount folder proyek sementara untuk pengujian upload/integrasi legacy. |
| `dns` | **Optional Port-53 Wildcard DNS** | Built-in Rust DNS server (`hickory-dns` UDP+TCP). | `53` | **Opsional** (default non-aktif; default `.test` memakai `hosts`). Jika diaktifkan, menjawab `*.test -> 127.0.0.1` dengan aturan presedensi jelas terhadap `hosts`, tombol **`Flush DNS`**, dan **NIC DNS Auto-Restore** saat stop/crash/uninstall. |

### 2.2 Languages & runtimes (10 modul)

| ID | Nama | Sumber upstream & varian Windows | Fitur & isolasi |
| :--- | :--- | :--- | :--- |
| `php` | **PHP (Multi-Version)** | Resmi `windows.php.net` ZIP (VS16/VS17 x64 **NTS** untuk FastCGI Nginx, **TS** untuk Apache module jika dipilih), **Composer** PHAR, & **PIE**. | • Per-site PHP version pinning + inline switcher (`22`/`22B`).<br>• **FastCGI Worker Pool** (`php-cgi.exe` di band port **`9500–9599`**) untuk mengatasi limitasi 1-request blocking di Windows.<br>• **Xdebug on-demand** (pool kedua di band port **`9600–9699`** khusus trigger `XDEBUG_TRIGGER=1`).<br>• **Windows PHP Extension `.dll` Catalog (`22B`):** filter ketat `PHP Ver + TS/NTS + VS16/VS17 + x64`, verifikasi SHA-256, dan lossless CST toggle di `php.ini`. |
| `node` | **Node.js** | Resmi `nodejs.org/dist/` Windows x64 ZIP (plus `npm`, `pnpm` via Corepack/standalone, `Yarn`). | Membaca `.nvmrc` / `.node-version`, `.myenv` auto-switch di terminal (`13`), injeksi `NODE_EXTRA_CA_CERTS` (Local CA Trust Matrix `35`), dan supervisi dev server Vite/Next/React/NestJS. |
| `bun` | **Bun** | GitHub Releases `oven-sh/bun` `bun-windows-x64.zip`. | Runtime JS/TS cepat + package manager `bun install` / `bun run`. |
| `deno` | **Deno** | GitHub Releases `denoland/deno` `deno-x86_64-pc-windows-msvc.zip`. | Runtime TS/JS aman dengan caching per versi. |
| `go` | **Go** | Resmi `go.dev/dl/` `go<ver>.windows-amd64.zip`. | Manajemen `GOROOT`/`GOPATH` terisolasi per versi via `.myenv`. |
| `python` | **Python** | Resmi `python.org` Windows embeddable/portable ZIP + bootstrap `pip` & `venv`. | Per-project virtualenv, `pip`, `REQUESTS_CA_BUNDLE` (Local CA Trust Matrix `35`), dan supervisi FastAPI/Django/Flask. |
| `java` | **Java (Temurin JDK + Maven + Gradle)** | Eclipse Adoptium API (`adoptium.net`) Windows x64 ZIP + Apache Maven ZIP + Gradle ZIP. | Mengatur `JAVA_HOME`, `MAVEN_HOME`, `GRADLE_HOME` secara dinamis per proyek lewat `.myenv`. |
| `rust` | **Rust Toolchain** | Resmi `static.rust-lang.org` (`rustup-init.exe` / portable `rustc` + `cargo`). | Pengelolaan toolchain `stable`/`nightly` lokal dan dukungan Code Playground. |
| `dotnet` | **.NET SDK** | Resmi Microsoft `.NET` Windows x64 ZIP (`dotnet-install` feed JSON). | Isolasi `DOTNET_ROOT` tanpa mencemari instalasi global jika tidak diaktifkan di PATH. |
| `flutter` | **Flutter SDK** | Resmi `storage.googleapis.com/flutter_infra_release` Windows ZIP. | Integrasi ke `.myenv` PATH switcher (`13`) dan pengecekan `flutter doctor` dari Embedded Terminal (`05`). |

### 2.3 Databases — Portable Native Single-Instance (6 modul)

> **Cakupan Database v1.0:** Seluruh 6 engine di bawah ini adalah binary **100% portable native Windows** (atau embedded Rust/SQLite) tanpa installer MSI sistem maupun overhead orkestrasi multi-node. Multi-Node DB Clustering (MySQL Paxos GR, GTID clusters, MariaDB GTID cluster, PG WAL Streaming, MongoDB 3-node PSA) serta engine non-portable/eksotis (**SQL Server**, **ClickHouse** [tidak memiliki binary server native Windows resmi!], **Neo4j**) **resmi ditunda ke v2.0 Open Plugin Market (§5)**.

| ID | Nama | Sumber upstream & arsitektur Windows | Port default | Mode v1.0 & catatan data-safety |
| :--- | :--- | :--- | :---: | :--- |
| `mysql` | **MySQL** | Resmi `dev.mysql.com` Windows x64 ZIP (`mysqld.exe`, `mysql.exe`, `mysqldump.exe`). | `3306` | Standalone multi-port/multi-version. Inisialisasi `mysqld --initialize-insecure` hanya jika `DataDir` kosong (guard `ibdata1`/`mysql/`); Named Pipe `\\.\pipe\myenv-mysql-*`. |
| `mariadb` | **MariaDB** | Resmi `archive.mariadb.org` / `downloads.mariadb.org` Windows x64 ZIP (`mariadbd.exe`, `mariadb-install-db.exe`). | `3307` *(paralel MySQL)* | **Mandiri & berjalan paralel berdampingan dengan MySQL `:3306`** (DataDir, port `:3307`, dan Named Pipe terisolasi). Kompatibel penuh dengan DbGate, phpMyAdmin & Adminer. |
| `postgresql` | **PostgreSQL** | Resmi EnterpriseDB Windows x64 ZIP binaries (`initdb.exe`, `pg_ctl.exe`, `pg_dump.exe`, `psql.exe`). | `5432` | Standalone multi-port/multi-version. Guard ketat berkas `PG_VERSION` sebelum `initdb`; backup terkompresi via `pg_dump`. |
| `sqlite` | **SQLite / LibSQL** | Built-in Rust `rusqlite` / `libsql` + CLI tools (`sqlite3.exe`). | File-based | Zero-daemon tracker untuk berkas `.sqlite`/`.db` proyek (termasuk `myenv_memory.db` FTS5) dengan WAL snapshot & DbGate browser. |
| `mongodb` | **MongoDB** | Resmi `fastdl.mongodb.org` Windows x64 ZIP (`mongod.exe`) + `mongosh` & `mongodump`. | `27017` | Standalone + **1-Node `rs0` Replica Set Toggle** (`--replSet rs0` + inisialisasi tunggal `rs.initiate()`) untuk mengaktifkan transaksi multi-dokumen & change streams lokal tanpa multi-node bloat. Guard `WiredTiger`. |
| `qdrant` | **Qdrant (Vector DB)** | GitHub Releases `qdrant/qdrant` `qdrant-x86_64-pc-windows-msvc.zip`. | `6333` (HTTP), `6334` (gRPC) | Vector database native Rust tanpa Docker + Native Web UI (`/dashboard`) untuk proyek RAG lokal bersama Ollama & `llama.cpp`. |

*Aturan Safety Database v1.0:* (a) `DataDir` terkunci setelah inisialisasi dan **dilarang ditempatkan di folder cloud-sync** (OneDrive/Dropbox) karena risiko korupsi InnoDB/WAL; (b) Restore snapshot (`42A`) **wajib konfirmasi + default *auto pre-restore safety snapshot***; (c) Penghapusan database (`42B`) mewajibkan **Typed-Confirm** nama DB dan **tetap menjaga arsip backup di `<DataDir>\backups\` utuh**.

### 2.4 Cache, queue, search, storage & mail (7 modul)

| ID | Nama | Sumber upstream & catatan Windows | Port default | Keterangan |
| :--- | :--- | :--- | :---: | :--- |
| `redis` | **Redis** | **Community Windows build** (GitHub `redis-windows/redis-windows` + catatan kompatibilitas Valkey/Memurai). | `6379` | Ditandai `Community Windows build` di UI; mendukung password lokal & persistensi `appendonly`. |
| `memcached` | **Memcached** | **Community Windows build** (`memcached.exe` Win64 portable terverifikasi SHA-256). | `11211` | Ditandai `Community Windows build` di UI; konfigurasi memory limit `-m` & port `-p` lewat Dual-Mode Config Editor (`CodeMirror 6`). |
| `rabbitmq` | **RabbitMQ** | GitHub Releases `rabbitmq/rabbitmq-server` Windows ZIP + **dependensi Erlang/OTP portable otomatis**. | `5672`, `15672` (UI) | Driver RabbitMQ otomatis mengecek/mengunduh runtime **Erlang** portable kompatibel dan menyuntikkan `ERLANG_HOME`, mengaktifkan plugin `rabbitmq_management`. |
| `elasticsearch` | **Elasticsearch** | Resmi `artifacts.elastic.co` Windows x64 ZIP (termasuk bundled JDK bawaan Elasticsearch). | `9200`, `9300` | Mode single-node lokal (`discovery.type=single-node`, `xpack.security.enabled=false` opsional dev) + preset heap JVM (`-Xms512m -Xmx512m`). Bebas konflik dengan PHP FastCGI (`9500+`). |
| `meilisearch` | **Meilisearch** | GitHub Releases `meilisearch/meilisearch` `meilisearch-windows-amd64.exe`. | `7700` | Single-binary search engine super cepat; menyetel master key dev otomatis bila diaktifkan. |
| `minio` | **MinIO** | Resmi `dl.min.io/server/minio/release/windows-amd64/minio.exe`. | `9000` (S3 API), `9001` (Console) | Penyimpanan S3-compatible lokal di `<DataDir>\data\minio`. **Bebas konflik port `:9000`** karena ClickHouse ditunda ke v2.0 dan PHP FastCGI menempati band `9500–9599`. |
| `mailpit` | **Mailpit** | GitHub Releases `axllent/mailpit` `mailpit-windows-amd64.zip`. | `1025` (SMTP), `8025` (Web UI) | Penangkap seluruh email lokal. Di UI MyEnv (`16`, Tab 3 modul `Debug`), **dikunci sebagai Honest Thin `<iframe> :8025` Host** dengan `sandbox` ketat terisolasi penuh dari `__TAURI__`. |

### 2.5 Local AI & automation (3 modul)

| ID | Nama | Sumber upstream & mekanisme Windows | Port default | Fitur khusus |
| :--- | :--- | :--- | :---: | :--- |
| `ollama` | **Ollama** | Resmi `github.com/ollama/ollama` Windows ZIP / headless `ollama.exe` (`ollama serve`). | `11434` | Model storage terkelola (`OLLAMA_MODELS`), pull/delete model, API checker, serta telemetri **GPU VRAM & suhu** real-time di `25 Local AI`. |
| `llama-cpp` | **`llama.cpp`** | Resmi GitHub Releases `ggml-org/llama.cpp` dengan filter OS/arsitektur & backend **CPU / CUDA / Vulkan**. | `8081` (dinamis) | Deteksi otomatis GPU NVIDIA (CUDA version pairing) / Vulkan GPU; **GPU VRAM & Temperature Monitor**; **Hugging Face GGUF browser & downloader** dengan **Pause / Cancel / HTTP Range-Resume / SHA-256** sebelum aktivasi atomik di `<DataDir>\models\gguf\`; jalankan `llama-server.exe` via typed argv array. |
| `n8n` | **n8n** | Paket npm resmi `n8n` yang dijalankan di atas runtime `node` terkelola MyEnv (terisolasi di `<DataDir>\services\n8n\`). | `5678` | Automation workflow visual lokal dengan `N8N_USER_FOLDER` persisten di `<DataDir>\data\n8n`; kontrol lifecycle & peluncuran terintegrasi langsung di halaman `25 Local AI`. |

*(Catatan: `CLIProxyAPI` ditunda ke v1.5 / v2.0 — lihat §5.)*

### 2.6 Bundled developer tools & database admin launchers (9 komponen)

| ID | Komponen | Sumber & fungsi |
| :--- | :--- | :--- |
| `dbgate` | **DbGate (Universal Hybrid Launcher)** | Web client modern lintas 6 engine DB v1.0 (`MySQL`, `MariaDB`, `PostgreSQL`, `SQLite/LibSQL`, `MongoDB`, `Qdrant` external/DSN); dijalankan di atas managed Node MyEnv (Adminer menjadi fallback ringan bila Node belum terpasang). |
| `phpmyadmin` | **phpMyAdmin** | Rilis resmi `phpmyadmin.net` ZIP; disajikan sebagai site internal lokal melalui PHP + web server aktif, otomatis terhubung ke MySQL `:3306` dan MariaDB `:3307`. |
| `adminer` | **Adminer** | File PHP tunggal resmi `adminer.org` + plugin autologin dev lokal (opsional) untuk akses instan MySQL/MariaDB/PostgreSQL. |
| `pgadmin-ui` | **PostgreSQL Web Admin / pgAdmin Launcher** | Mendukung peluncuran pgAdmin terinstal atau web admin ringan lokal yang sudah diarahkan ke host `127.0.0.1:5432`. |
| `mongo-ui` | **Mongo Web UI** | Antarmuka web admin lokal (berbasis `mongo-express` atau UI ringan di atas managed Node) yang menunjuk langsung ke instance MongoDB `:27017` (standalone maupun 1-node `rs0`). |
| `tableplus` | **TablePlus / External DB Client Launcher** | Mendeteksi instalasi lokal TablePlus/DBeaver/DataGrip di Windows dan memicu URI koneksi (`mysql://`, `postgres://`, `redis://`, `mongodb://`) 1-klik. |
| `git-gh` | **Portable Git & GitHub CLI (`gh`)** | Portable Git (`git-for-windows` MinGit) + `cli/cli` (`gh.exe`) untuk mendukung Per-Site Git Panel (`10B`) tanpa mewajibkan instalasi Git global. |
| `cloudflared` | **Cloudflare Tunnel (`cloudflared`)** | GitHub Releases `cloudflare/cloudflared` `cloudflared-windows-amd64.exe` untuk Quick Tunnel & Named Tunnel (`33`) lengkap dengan `APP_DEBUG=true` Public Exposure Guard & `Stop all tunnels`. *(`frpc` ditunda ke v1.5/v2.0).* |
| `mkcert` | **mkcert** | GitHub Releases `FiloSottile/mkcert` Windows binary sebagai alat bantu opsional di samping generator Local CA `rcgen` native Rust dan Multi-Runtime Local CA Trust Matrix (`35`). |

### 2.7 Built-in Lean Offline Developer Toolbox (10 Utilities — Zero Installer Bloat)

Untuk menjaga target ketat **NSIS installer `< 25 MB`** (proyeksi `< 20 MB`) dan **idle RAM `< 120 MB`**, v1.0 menyertakan tepat **10 utilitas offline ringan** di dalam `06 Developer Toolbox Drawer` dengan persistensi state berbasis **Zustand** (DOM di-unmount saat drawer ditutup — tanpa `keep-mounted` bloat):

| # | Utilitas v1.0 | Implementasi Ringan | Catatan Keamanan & UX |
| :-: | :--- | :--- | :--- |
| 1 | **Code Playground** | Eksekusi lokal via runtime terkelola MyEnv (`PHP`, `Node`, `Python`, `Go`, `Rust`) + `CodeMirror 6`. | Menggunakan `CreateProcessW` argv array + timeout eksekusi. |
| 2 | **JSON / YAML / TOML** | Converter & formatter dua arah (`serde_json`, `serde_yaml`, `toml` / JS ringan). | Validasi inline dengan posisi baris error. |
| 3 | **Base64 / URL / JWT** | Encode/decode lokal 100% offline. | Nol trafik jaringan; peringatan eksplisit bahwa decode JWT bukan verifikasi signature server. |
| 4 | **Hash & UUID** | MD5, SHA-256, SHA-512, Bcrypt, UUID v4/v7 (`sha2`, `uuid`). | Pure-Rust/WebCrypto ringan. |
| 5 | **Regex Tester** | Live match & capture groups. | Guard anti-ReDoS (batas waktu/eksekusi di worker). |
| 6 | **Timestamp & Timezone** | Unix epoch <-> ISO 8601 <-> timezone lokal/UTC. | Tabular numerals. |
| 7 | **`.env` Diff** | Perbandingan dua berkas `.env` berbasis key-value. | Nilai rahasia dimask secara default (`reveal` per baris). |
| 8 | **Port & Process Killer** | Terhubung ke `GlobalPortRegistry` & Win32 IP Helper API. | Verifikasi start-time PID & **blokir mutlak kill pada `PID 4 (HTTP.sys)`**. |
| 9 | **Chmod & Cron Helper** | Kalkulator oktal/simbolik + deskripsi ekspresi cron manusiawi. | Peringatan keamanan `.env` `0600`; **nol preset footgun `chmod -R 0755`**. |
| 10 | **QR Local URL** | Generator SVG/PNG ringan (`qrcode`) untuk URL `.test`/LAN/tunnel. | **Wajib white quiet zone (`#FFFFFF`)** pada Light maupun Dark Mode. |

*(Galeri 32-Tool Studio, Offline Rust WebP/AVIF/MozJPEG Image Studio [`+4,5–8,5 MB`], Custom Webview Tools [`+45–80 MB` RAM & HWND Airspace], dan Remote SSH/SFTP/Deploy Engine [`russh`] ditunda secara resmi ke v2.0 Open Plugin Market pada §5.)*

---

## 3. Lifecycle, Global Port Registry & konfigurasi Windows per service

### 3.1 Aturan non-destructive database data safety
1. **Separasi folder binary vs data:** Binary MySQL `8.0.x` vs `8.4.x` berada di `<DataDir>\services\mysql\<ver>\`, sedangkan folder data berada di `<DataDir>\data\mysql\<major>\` (terpisah tegas dari MariaDB `<DataDir>\data\mariadb\<major>\`).
2. **Guard sebelum inisialisasi:** Driver DB wajib memeriksa keberadaan berkas sistem (`ibdata1` / `mysql/` untuk MySQL & MariaDB; `PG_VERSION` untuk PostgreSQL; `WiredTiger` untuk MongoDB). Jika ada, proses `initialize-insecure` / `initdb` **diblokir mutlak**.
3. **Anti Cloud-Sync Corruption Guard:** Onboarding (`20`) dan Settings (`19`) mendeteksi jika path `DataDir` berada di dalam folder sinkronisasi cloud (`OneDrive`, `Dropbox`, `Google Drive`, `iCloudDrive`) dan menampilkan peringatan keras bahwa meletakkan database aktif di folder cloud-sync berisiko merusak InnoDB/WAL.
4. **Auto Pre-Restore Safety Snapshot:** Aksi *Restore Snapshot* (`42A`) selalu meminta konfirmasi dan secara default membuat snapshot keselamatan sebelum menimpa database live.

### 3.2 Penanganan Windows PHP FastCGI Worker Pool & `.dll` TS/NTS Extension Catalog
Di Windows, satu proses `php-cgi.exe` standar hanya memproses **satu request secara serial** (akan memblokir atau crash pada request konkuren atau setelah `PHP_FCGI_MAX_REQUESTS` tercapai).
* **Solusi MyEnv:** Driver `php` di Windows menjalankan **supervisi pool worker FastCGI** (4–8 instance `php-cgi.exe` di bawah satu upstream `upstream php_<ver>` pada Nginx, atau `mod_fcgid` pada Apache) pada **band port terdedikasi `9500–9599`** dengan `PHP_FCGI_MAX_REQUESTS=0` (atau auto-respawn otomatis oleh `ProcessSupervisor`), sehingga **nol konflik** dengan MinIO (`:9000`) maupun Elasticsearch (`:9200`/`:9300`).
* **Xdebug On-Demand Pool:** Pool kedua dialokasikan pada **band port `9600–9699`** dengan `zend_extension=php_xdebug.dll`; web server merutekan request ke pool Xdebug hanya saat cookie/query/header `XDEBUG_TRIGGER` atau `XDEBUG_SESSION` aktif.
* **Windows `.dll` Extension Catalog (`22B`):** Memvalidasi matriks kompatibilitas `PHP Major.Minor × Thread Safety (NTS vs TS) × Compiler (VS16/VS17) × x64` sebelum mengunduh `.dll` terverifikasi SHA-256 dan menerapkan perubahan lewat lossless CST span-patcher di `php.ini`.

### 3.3 Dedicated Global Port Registry & Port-Conflict Auto-Diagnosis (`PID 4 HTTP.sys` Guard)

Seluruh port layanan MyEnv didaftarkan dalam **`GlobalPortRegistry`** terpusat (Rust + tabel SQLite `allocated_ports`) sehingga **tabrakan port antar-layanan diblokir secara struktural sebelum proses di-spawn**:

| Band / Port | Alokasi Resmi v1.0 | Catatan Anti-Tabrakan |
| :--- | :--- | :--- |
| `53` | Embedded Wildcard DNS (`dns`, opt-in) | Default OFF; NIC auto-restore saat stop/crash/uninstall. |
| `80`, `443` | Web Server Primer (`nginx` / `apache` / `caddy` — eksklusif 1 aktif) | Deteksi khusus `PID 4 (HTTP.sys)` / IIS (`W3SVC`); auto-shift aman ke `8080`/`8443`. |
| `1025`, `8025` | Mailpit SMTP & Web UI (`16` sandboxed `<iframe>`) | Tetap terisolasi di `127.0.0.1`. |
| `2121` | Embedded FTP Server (`ftp-srv`) | Non-privileged port (`> 1024`). |
| `3306` | MySQL (`mysql`) | Terpisah tegas dari MariaDB. |
| `3307` | MariaDB (`mariadb`) | **Default paralel berdampingan dengan MySQL `:3306`**. |
| `5432` | PostgreSQL (`postgresql`) | Standalone multi-port (`5433+` jika multi-versi). |
| `5672`, `15672` | RabbitMQ AMQP & Management UI | Membutuhkan Erlang/OTP portable. |
| `5678` | `n8n` Local Automation | Dijalankan di atas managed Node.js. |
| `6333`, `6334` | Qdrant Vector DB (HTTP & gRPC) | Web UI di `:6333/dashboard`. |
| `6379`, `11211` | Redis & Memcached | Community Windows builds (SHA-256 verified). |
| `7685` | MyEnv Hardened MCP Server (Streamable HTTP) | Loopback `127.0.0.1` only + Bearer token. |
| `7700` | Meilisearch | Single binary. |
| `8080`, `8081` | Static HTTP Server (`8080`) & `llama.cpp` (`8081`) | Dinamis via Global Port Registry bila dipakai dev server lain. |
| `9000`, `9001` | MinIO S3 API & Console | Bebas bentrok (ClickHouse v2.0; PHP-FPM pindah ke `9500+`). |
| `9200`, `9300` | Elasticsearch HTTP & Transport | Bebas bentrok (Xdebug pindah ke `9600+`). |
| `9500–9599` | **PHP FastCGI Worker Pools** (per versi PHP) | Dikelola otomatis oleh `GlobalPortRegistry`. |
| `9600–9699` | **PHP Xdebug On-Demand Pools** (per versi PHP) | Dikelola otomatis oleh `GlobalPortRegistry`. |
| `9912`, `9913` | Live Dumps VarDumper TCP (`9912`) & Telemetry HTTP (`9913`) | Loopback `127.0.0.1` only. |
| `11434`, `27017` | Ollama (`11434`) & MongoDB (`27017`, standalone / 1-node `rs0`) | Loopback `127.0.0.1` default. |
| `13300–13999` / `23300–23999` / `33300–33999` | **Reserved Future Port Bands (v2.0)** | Reservasi arsitektur untuk v2.0 Local Clusters (`13300+`), Staging Tunnels (`23300+`), dan Production Tunnels (`33300+` Read-Only) agar **triple collision `:13306` mustahil terjadi**. |

**Prosedur Diagnosa Port-Conflict (`04`):**
1. Sebelum start service di port `P`, `GlobalPortRegistry` memeriksa konflik internal lalu `inspect_ports()` memeriksa OS Windows.
2. Jika `P` terpakai oleh **`PID 4` (`System` / `HTTP.sys`)**: MyEnv **memblokir tombol `Kill PID`**, memeriksa layanan pemakai `HTTP.sys` (`W3SVC`/IIS, `ReportServer`/SSRS, `WinRM`, `MsDepSvc`), dan menawarkan 2 opsi aman: (a) hentikan layanan IIS/W3SVC terkait via elevasi terverifikasi, atau (b) **Auto Port-Shift** ke `:8080`/`:8443`.
3. Jika `P` terpakai oleh proses user/non-MyEnv lain (mis. XAMPP `httpd.exe`/`mysqld.exe`): MyEnv menampilkan `pid`, `process_name`, `exe_path`, dan `start_time` agar user memilih *Hentikan proses terverifikasi (start-time verified kill)* atau *Auto port-shift*.

### 3.4 Variabel VHost template (Nginx, Apache, Caddy)

Template disimpan di `<DataDir>\templates\vhost\` dan dapat disunting per-engine maupun per-site via `10B` / `19` (`CodeMirror 6`):

| Variabel | Contoh nilai | Keterangan |
| :--- | :--- | :--- |
| `{{site_id}}` | `a1b2c3d4` | ID unik site (stabil meski domain di-rename). |
| `{{domain}}` | `shop.test` | Domain utama site (termasuk alias jika ada). |
| `{{root_path}}` | `"C:/Users/Dev/Sites/shop"` | Root folder proyek (selalu ter-quote & forward slash). |
| `{{doc_root}}` | `"C:/Users/Dev/Sites/shop/public"` | Document root web server. |
| `{{http_port}}` | `80` | Port HTTP aktif web server. |
| `{{https_port}}` | `443` | Port HTTPS aktif web server. |
| `{{ssl_enabled}}` | `true` | Penentu render blok HTTPS & redirect HTTP->HTTPS. |
| `{{cert_path}}` | `"C:/.../certs/sites/shop.test/cert.pem"` | Lokasi sertifikat leaf SAN site. |
| `{{key_path}}` | `"C:/.../certs/sites/shop.test/key.pem"` | Lokasi private key site. |
| `{{php_fastcgi_upstream}}` | `php_8_4_5` | Nama upstream FastCGI pool (`127.0.0.1:95xx`) sesuai versi PHP site. |
| `{{php_xdebug_upstream}}` | `php_8_4_5_xdebug` | Nama upstream Xdebug on-demand (`127.0.0.1:96xx`, bila aktif). |
| `{{proxy_target}}` | `http://127.0.0.1:5173` | Target reverse proxy untuk proyek Node/Vite/Next/Go/Python. |
| `{{access_log}}` | `"C:/.../logs/sites/shop.test-access.log"` | Path log akses terisolasi per site. |
| `{{error_log}}` | `"C:/.../logs/sites/shop.test-error.log"` | Path log error terisolasi per site. |

### 3.5 Single Multi-Call Rust Binary & Unprivileged Cron Contract
* **Multi-Call Binary (`myenv.exe`):** Satu executable Rust melayani 3 mode:
  1. `myenv.exe` — Aplikasi desktop GUI Tauri v2 + Service Supervisor + Embedded HTTP/FTP/DNS/MCP HTTP.
  2. `myenv.exe --helper` — Windows Service Named Pipe berprivilese minimal (HMAC-SHA256 + peer SID + Allowed-Roots ACL) **khusus** operasi OS: `hosts`, Local CA trust, NIC DNS `:53`, dan verified service/PID management.
  3. `myenv.exe --mcp-stdio` — Bridge MCP `stdio` untuk klien AI CLI yang tidak memakai Streamable HTTP.
* **Unprivileged Cron Execution (`17`):** Seluruh user Cron Jobs & Command Shortcuts diluncurkan langsung dari proses GUI user (`myenv.exe`) menggunakan **`CreateProcessW` + flag `CREATE_NO_WINDOW`** di bawah Windows Job Object — **TIDAK PERNAH** dikirim ke `myenv.exe --helper`, sehingga menutup mutlak potensi Local Privilege Escalation (LPE).

---

## 4. Matriks kompatibilitas & edge cases Windows

| Edge case | Penanganan konkret di MyEnv v1.0 | Kesiapan v2.0 (macOS / Linux) |
| :--- | :--- | :--- |
| **`PID 4 (HTTP.sys)` / IIS memegang port `:80`/`:443`** | `inspect_ports()` mendeteksi `PID 4`, memblokir `Kill PID`, mengidentifikasi layanan `W3SVC`/SSRS/WinRM, dan menyediakan opsi aman *Stop IIS Service* atau *Auto Port-Shift `:8080`/`:8443`* (`04`). | Di macOS/Linux mendeteksi `launchd`/`systemd` Apache/Nginx bawaan OS. |
| **Windows Defender memperlambat I/O `composer`/`npm` 5–10×** | Halaman `19B` menyajikan panduan transparan (nol modifikasi diam-diam) dengan perintah PowerShell terverifikasi untuk menambahkan eksklusi `<DataDir>` & `<ProjectsRoot>`, plus panduan Windows Firewall lokal. | Tidak relevan di Linux; Gatekeeper/notarization ditangani pada `MacOsPlatform`. |
| **Multi-Runtime Local CA Trust (Firefox, Node, PHP cURL, Git, Python)** | Halaman `35` menampilkan **Multi-Runtime Local CA Trust Matrix** dan mengonfigurasi Windows Root Store, Firefox Enterprise Roots, `NODE_EXTRA_CA_CERTS`, `php.ini` (`curl.cainfo`/`openssl.cafile`), `Git`, dan `Python`. | Menggunakan macOS Keychain & Linux `update-ca-certificates` + env runtime serupa. |
| **Folder Cloud-Sync (OneDrive/Dropbox) sebagai `DataDir` DB** | Deteksi path cloud-sync pada Onboarding (`20`) & Settings (`19`) dengan peringatan eksplisit anti-korupsi InnoDB/WAL; Portable Mode hanya dideteksi dari `<exe_dir>\MyEnv-Data`. | Validasi serupa untuk iCloud Drive / Dropbox di macOS & Linux. |
| **Redis & Memcached Windows** | Manifest memakai community Windows builds (`redis-windows`, `memcached` Win64) terverifikasi SHA-256 dengan badge transparan `Community Windows build`. | Native official tarball / Homebrew / apt. |
| **FrankenPHP belum native Windows stabil** | Manifest menandai `"status": "unsupported_native"` di `windows-x64` (`Linux/macOS/WSL-only`); kartu katalog menonaktifkan tombol Install secara transparan. | Otomatis aktif penuh di `macos-arm64` dan `linux-x64`. |
| **RabbitMQ butuh Erlang/OTP** | Driver `rabbitmq` mendeklarasikan dependensi ke modul `erlang`; saat user menginstal RabbitMQ, MyEnv otomatis memasang versi Erlang portable kompatibel dan menyuntikkan `ERLANG_HOME`. | Menggunakan Erlang native macOS/Linux. |
| **`llama.cpp` & pasangan CUDA runtime + GPU VRAM** | `WindowsPlatform::detect_gpu_backends()` membaca `nvcuda.dll` / Vulkan ICD dan memantau VRAM/suhu (`25`) agar model GGUF tidak menyebabkan OOM. | Otomatis menawarkan **Apple Silicon Metal** di macOS dan CUDA/Vulkan/ROCm di Linux. |
| **Path folder berisi spasi (`C:\Users\Nama User\...`)** | Konversi ke forward slash + double quotes di seluruh template config; spawn child process via arg array langsung (`CreateProcessW`), tidak pernah memakai `cmd /c` string concatenation (termasuk pada `43 Custom User Module`). | Tetap aman via arg array `execve` / quoting POSIX. |

---

## 5. Blueprint ekstensi v1.5 / v2.0 (Open Plugin Market — Sinkron PRD v1.4)

Agar fitur v1.5 dan v2.0 dapat diluncurkan sebagai plugin modular tanpa menulis ulang inti aplikasi maupun merusak NFR v1.0 (`< 25 MB` / `< 120 MB` / `< 1,5s`), v1.0 menetapkan kontrak terbuka berikut:

1. **Custom User Modules (v1.0)** memakai skema deklaratif aman (`id`, `label`, `category`, `executable`, `args[]`, `working_dir`, `ports[]`, `configs[]`, `logs[]`) yang 100% kompatibel dengan format manifest plugin `myenv-plugin.json`.
2. Trait **`ServiceDriver`**, **`GlobalPortRegistry`**, dan manifest JSON pada v1.0 diisolasi di crate `myenv-services`; UI merender katalog, form konfigurasi visual (`CodeMirror 6` + CST), dan tab secara **data-driven**.
3. **Daftar Resmi Fitur yang Ditunda dari Scope Rescue 64-Layar ke v1.5 / v2.0** *(arsip desain tersimpan aman di `design/MyEnv-UI-archive-64screens.figcraft`)*:
   * **v2.0 Official Plugin — Remote Servers BYO Linux SSH / SFTP / Dual-Mode Deploy / `systemd` / Certbot / `UFW` (`56`–`61`):** Dipisahkan menjadi plugin resmi opsional berstandar keamanan tinggi (dedicated Prod port band `33300+` Read-Only, dynamic `$SSH_CONNECTION` + 60s dead-man's switch UFW, non-mutating `.env` editor, & `Modal/ProdTypedConfirm`).
   * **v2.0 Plugin — Multi-Node DB Clustering & Exotic/Non-Portable DBs (`50`–`55`):** MySQL Group Replication (Paxos) & GTID Clusters, MariaDB GTID Cluster, PostgreSQL WAL Streaming, MongoDB 3-Node PSA, **SQL Server (MSSQL)**, **ClickHouse** (via WSL2/Linux container karena tidak ada binary server native Windows resmi), **Neo4j**, serta Kafka/OpenSearch/SamWaf/NTP Server melalui `.myenv-plugin` terverifikasi SHA-256.
   * **v2.0 Plugin — Developer Toolbox 32-Tool Studio, Offline Rust WebP/AVIF/MozJPEG Image Studio & Custom Webview Tools (`62`–`64`):** Dipisahkan agar codec gambar berat tidak menggembungkan installer inti v1.0.
   * **v1.5 / v2.0 — Containers (`Podman WSL2` & `Docker Compose`) (`32`, `48`), `frpc` TCP Tunnels, `CLIProxyAPI`, & AI Memory 3D Knowledge Graph (`24`):** Tetap menjaga v1.0 sebagai native-first Windows local dev environment yang super ringan.
   * **v2.0 Cross-Platform:** Implementasi `MacOsPlatform` (Keychain/Resolver/Launchd) dan `LinuxPlatform` (Polkit/systemd/AppImage).
