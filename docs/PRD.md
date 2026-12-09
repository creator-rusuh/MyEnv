# Product Requirements Document (PRD) — MyEnv

**Versi Dokumen:** 1.4  
**Tanggal:** 9 Desember 2026  
**Workspace Target:** `d:\Projects\MyEnv`  
**Status:** Disetujui Owner melalui **v1.0 Scope Rescue** (`64 -> 42` layar inti v1.0 di `design/MyEnv-UI.figcraft`, **10 destinasi sidebar + Pinned Stack Health Pill & Settings**, **33 modul built-in + 9 bundled tools + 10 utilitas offline ringan**, nol bloat v2.0, seluruh NFR `< 25 MB` / `< 120 MB` / `< 1.5s` terlindungi, dan seluruh celah Red-Team produk/keamanan ditutup; arsip penuh eksplorasi 64 layar tersimpan aman di `design/MyEnv-UI-archive-64screens.figcraft`)

---

## 1. Ringkasan eksekutif & visi produk

**MyEnv** adalah aplikasi desktop *native local full-stack & AI development environment* untuk Windows yang gratis, cepat, ringan, dan berarsitektur terbuka (*open-architecture*). MyEnv dibangun untuk menggantikan alat tradisional seperti Laragon, XAMPP, dan Laravel Herd dengan menggabungkan dua kekuatan terbaik dari dua referensi utama:

1. **Kejelasan UI/UX & efisiensi native dari EnvKit** — arsitektur ringan berbasis **Tauri v2 (Rust)** dalam satu multi-call binary, antarmuka Architectural Light & Neutral Graphite Dark yang bersih, diagram topologi stack interaktif, Site Detail multi-tab dengan metrik proses real-time, onboarding 3 langkah non-blocking, dan alur debug modern.
2. **Kedalaman sistem & kekuatan workflow dari FlyEnv** — Startup Groups untuk orkestrasi multi-layanan, isolasi CLI per proyek (`.myenv`) di PowerShell dan Git Bash, Dual-Mode Config Editor (**CodeMirror 6** Raw + Visual Form), Embedded PTY Terminal, ekosistem AI/MCP yang diperketat (*hardened*) dengan AI Memory FTS5 persisten, serta Lean Offline Developer Toolbox Drawer.

### Visi produk

> Memberikan lingkungan pengembangan lokal Windows berbasis proses *native* (tanpa Docker/WSL wajib) yang langsung siap pakai dalam hitungan menit, aman secara privilege di Windows, terintegrasi erat dengan asisten AI melalui MCP, terlindungi secara ketat oleh disiplin NFR (`< 25 MB` installer, `< 120 MB` idle RAM, `< 1,5s` cold start), dan nyaman dikelola untuk proyek PHP, JavaScript/TypeScript, Python, Go, Java, Rust, maupun workload AI lokal.

---

## 2. Target pengguna & persona

| Persona | Kebutuhan utama | Fitur kunci MyEnv v1.0 |
| :--- | :--- | :--- |
| **Web / PHP / Laravel developer** | Multi-versi PHP terisolasi per site, `.test` HTTPS tanpa peringatan browser, database lokal yang aman dari reset, Xdebug cepat, queue/Reverb/scheduler, dan live `dump()`/SQL inspector. | Per-site PHP pinning, FastCGI worker pool, PHP `.dll` TS/NTS Extension Catalog (`22B`), Multi-Runtime Local CA HTTPS (`35`), Unified Debug Hub (`Logs`, Live Dumps & SQL N+1, Mailpit iframe), Migrasi Laragon/XAMPP/WampServer/Herd. |
| **Full-stack JS / Node / Go / Python developer** | Menjalankan frontend dev server (Vite/Next.js) dan backend API sekaligus di domain `.test`, manajemen versi Node/Python/Go per direktori CLI, dan sharing lokal ke klien/webhook. | Node `.nvmrc`/`.node-version` switching, `.myenv` CLI auto-switch & PATH Editor (`13`), Startup Groups (`08`), Cloudflare Tunnel (`cloudflared`) 1-klik dengan guard eksposur (`33`). |
| **AI-assisted developer** | Menghubungkan Claude Code, Codex, Antigravity, Cursor, VS Code, atau Gemini CLI secara aman ke stack lokal agar AI bisa diagnosa log, buat site, atau kelola DB dengan persetujuan eksplisit. | Built-in Hardened MCP Server (Streamable HTTP + `myenv.exe --mcp-stdio`), `30s` Fail-Closed Approval Modal (`26`), Audit Log, AI Coding CLI Hub dengan Diff/Backup (`36`), Built-in FTS5 AI Memory List (`24`). |
| **Local LLM & automation builder** | Menjalankan model LLM lokal, vector database, dan workflow automation secara native tanpa setup kontainer yang rumit atau crash OOM VRAM. | Ollama model manager, `llama.cpp` (CPU/CUDA/Vulkan + Hugging Face GGUF browser dengan Pause/Resume/SHA-256), GPU VRAM & suhu monitor (`25`), Qdrant Vector DB (`12`), `n8n` native (`25`). |

---

## 3. Target platform & mode distribusi

| Aspek | Spesifikasi v1.0 (Windows-first) | Kesiapan masa depan (v1.5 / v2.0) |
| :--- | :--- | :--- |
| **Sistem operasi utama** | Windows 10 & Windows 11 (x64). | Arsitektur trait `OsPlatform` modular agar siap port ke macOS (Apple Silicon) dan Linux (AppImage/`.deb`/`.rpm`). |
| **Mode instalasi** | 1. **NSIS Installer** (`MyEnv-Setup-<ver>.exe`, target **`< 25 MB`**) dengan opsi per-user / machine.<br>2. **Portable Windows Mode** (auto-deteksi folder `MyEnv-Data` di sebelah `myenv.exe` sebelum memuat `%LOCALAPPDATA%\MyEnv`). | Jalur Auto-Updater terpisah untuk NSIS vs Portable Mode (`19B`) dengan verifikasi SHA-256 & *graceful stop*. |
| **Konvensi direktori default** | Data, manifest, binary portable, log, dan database internal: `%LOCALAPPDATA%\MyEnv` (atau `<exe_dir>\MyEnv-Data` pada Portable Mode).<br>Root proyek default: `%USERPROFILE%\Sites`. | **Aturan Data-Safety Wajib:** MyEnv **tidak pernah menyarankan** penempatan `DataDir` database aktif (MySQL/MariaDB/PostgreSQL/MongoDB) di folder cloud-sync (OneDrive/Dropbox/Google Drive) karena risiko korupsi InnoDB/WAL. |
| **Arsitektur binary** | **Single Multi-Call Rust Binary** (`myenv.exe` sebagai shell GUI, `myenv.exe --helper` untuk Windows Service Named Pipe, dan `myenv.exe --mcp-stdio` untuk bridge stdio MCP) — nol duplikasi runtime `std`/`tokio`. | Menjaga installer tetap ringan dan mempermudah penandatanganan kode (*Authenticode*) serta eksklusi Windows Defender. |
| **Model runtime** | **Portable native self-managed** — mengunduh binary portable resmi langsung dari upstream via manifest JSON terverifikasi **SHA-256**, tanpa ketergantungan Docker atau WSL. | Pengecualian Windows (Redis & Memcached community build, FrankenPHP ditandai `Linux/macOS/WSL-only`) ditampilkan transparan di katalog (`SERVICE_MANIFEST.md`). |

---

## 4. Matriks fitur v1.0, user stories & acceptance criteria

Navigasi utama v1.0 dikonsolidasikan menjadi **10 destinasi sidebar yang bersih + Pinned Stack Health Pill & Settings** agar bebas *overflow* vertikal pada laptop 14" Windows 11 (`1920×1080 @ 150% DPI = 1280×672` CSS px):
* **Top Primary (3):** `Dashboard`, `Startup Groups`, `Sites`
* **Stack & Network (4):** `Services`, `Databases`, `Network`, `Environment`
* **Observability & AI (3):** `Debug` *(3 tab: Logs | Dumps & SQL N+1 | Mailpit)*, `Cron`, `AI & MCP`
* **Pinned Footer (selalu terlihat):** `Stack Health & Helper Pill` + `Settings`

---

### 4.1 Onboarding & migrasi — Streamlined 3-Step Non-Blocking Setup (`20`, `40`, `21`)

**User stories:**
* Sebagai pengguna baru, saya ingin memilih preset stack dan langsung melihat pratinjau konflik jika sudah ada Laragon/XAMPP/Herd tanpa langsung dihadang prompt UAC di detik pertama, serta bisa memantau atau membatalkan unduhan dengan tenang.
* Sebagai pengguna Laragon, XAMPP, WampServer, atau Laravel Herd, saya ingin mengimpor proyek dan database eksisting secara selektif dan non-destruktif lalu langsung masuk ke Dashboard tanpa langkah redundant.

**Cakupan fitur (3 Langkah Non-Blocking + Window Controls Penuh):**
* **Step 1 — Stack Preset, Real Conflict Preview & Storage (`20`):**
  * Memilih *Stack Preset* (`PHP / Laravel`, `Full-Stack Node`, `AI & Automation`, `Custom`) sekaligus menampilkan **Guided Importer** otomatis apabila instalasi Laragon, XAMPP, WampServer, atau Herd terdeteksi.
  * **Real Laragon/XAMPP/Herd Conflict Preview (`AC-ONB-03`):** Menampilkan tabel pratinjau proyek dan database eksisting, menandai konflik nama domain, bentrok port (mis. `:80`, `:3306`), dan perbedaan versi PHP sebelum eksekusi impor selektif non-destruktif (tidak menghapus atau memindahkan folder sumber).
  * **Collapsible Storage Directories:** Bagian terlipat (*collapsed by default*) untuk mengubah `DataDir` (`%LOCALAPPDATA%\MyEnv`) dan `ProjectsRoot` (`%USERPROFILE%\Sites`). Jika folder `MyEnv-Data` terdeteksi di sebelah `myenv.exe`, badge **Portable Mode (Auto-Detected)** ditampilkan otomatis — **tanpa klaim atau rekomendasi "cloud sync" untuk data database aktif** (menyertakan peringatan merah jika user memilih path OneDrive/Dropbox untuk `DataDir`).
* **Step 2 — Non-Blocking Stack Install & Just-in-Time Helper/CA Primer (`40`):**
  * Menampilkan daftar paket aktual sesuai preset (termasuk Redis/Mailpit bila dipilih), progres per artefak dengan kecepatan (**`MB/s`**), **`ETA`**, tombol **`Cancel`** / **`Retry`**, dan tombol inline **`Configure Proxy`** untuk lingkungan kantor/firewall.
  * **Fase Verifikasi SHA-256 Eksplisit:** Di `100%` unduhan, setiap artefak melewati fase `Verifying SHA-256...`; tombol `Continue` terkunci hingga instalasi selesai bersih atau user menekan `Skip for now`. Ketidakcocokan hash langsung menghentikan ekstraksi dan membersihkan berkas staging.
  * **Just-in-Time Helper Daemon & Local CA Primer:** Alih-alih *UAC shock* di layar pembuka, penjelasan transparan tentang **Persistent Helper Daemon** vs fallback aman **On-Demand UAC** dan instalasi **Local Root CA** muncul tepat saat dibutuhkan; penolakan UAC tidak memblokir wizard dan otomatis turun ke mode *On-Demand UAC*.
* **Step 3 — First Site atau Direct-to-Dashboard (`21`):**
  * Field domain **editable inline (`[ hello ] .test`)** dengan pilihan starter (*PHP starter*, *Laravel*, *Node/Vite*, atau *Link existing folder*).
  * Apabila pengguna menyelesaikan impor dari Laragon/XAMPP/Herd pada Step 1–2, Step 3 menawarkan tombol primer **`Open Dashboard with Imported Sites`** (*Direct-to-Dashboard*) sebagai jalur cepat.
* **Win32 Chrome Onboarding:** Seluruh layar onboarding wajib menyertakan tombol window controls (`Minimize`, `Maximize`, `Close` `46×40px` flush kanan) dan `< Back` yang mempertahankan seluruh input.

**Acceptance criteria (`AC-ONB`):**
* `AC-ONB-01`: Onboarding 3 langkah menyelesaikan setup preset dan membuka `https://<editable-site>.test` dengan status sertifikat terpercaya (*trusted*) apabila Local CA telah diinstal, atau langsung masuk Dashboard pasca-impor proyek eksisting.
* `AC-ONB-02`: Pengguna memilih secara eksplisit antara *Persistent Helper Daemon* dan *On-Demand UAC* pada Step 2 (*Just-in-Time*); pembatalan UAC menurunkan mode ke *On-Demand UAC* secara bersih tanpa memblokir penyelesaian wizard.
* `AC-ONB-03`: Importer Laragon/XAMPP/WampServer/Herd mendeteksi proyek & database eksisting, menampilkan pratinjau konflik domain/port/PHP sebelum eksekusi, dan melakukan impor selektif secara 100% non-destruktif.
* `AC-ONB-04`: Selama unduhan berlangsung pada Step 2 (`< 100%` atau SHA-256 belum lulus), tombol `Continue` non-aktif; pengguna dapat membatalkan, mencoba ulang, atau membuka `Configure Proxy` tanpa kehilangan pilihan Step 1; memilih path OneDrive/Dropbox untuk `DataDir` memicu peringatan korupsi database.

---

### 4.2 Dashboard, stack topology & port conflict diagnosis (`01`, `02`, `03`, `04`, `46`)

**User stories:**
* Sebagai developer, saya ingin melihat hubungan antara web server, site aktif, versi PHP/Node, dan status seluruh service dalam satu layar ringkas, serta mendapat diagnosis akurat jika port 80/443 diblokir oleh `PID 4 HTTP.sys` atau proses lain.

**Cakupan fitur:**
* **Interactive Stack Topology Card:** Visualisasi aliran Web Server (`Nginx`/`Apache`/`Caddy`) menuju runtime aktif (`PHP` dengan breakdown framework & switcher versi global inline, `Node.js` dev server), serta strip runtime sekunder (`Go`, `Python`, `Bun`, dll.).
* **Quick Health & Global Controls:** Master Stack Toggle (dipisahkan secara semantik antara tombol label status dan kontrol switch — nol nested interactive controls), tombol `Re-apply`, `Reload all`, global **`Stop all`**, serta akses cepat ke **Embedded Terminal Drawer (`` Ctrl+` ``)**, **Lean Toolbox Drawer (`Ctrl+Shift+T`)**, dan **Command Palette (`Ctrl+K`)**.
* **Services Master-Detail Inspector:** Tabel service terinstal (status, port dari Global Port Registry, start/stop/restart) dengan panel inspektor kanan (slide-over otomatis di layout sempit `960×900` `46`).
* **Port-Conflict Diagnosis & `PID 4 HTTP.sys` / IIS Detection (`04`):**
  * Modal & banner diagnosis non-destruktif yang menampilkan `PID`, nama proses, jalur executable, dan waktu mulai proses (*start-time*).
  * **Guard Khusus `PID 4` (`System` / `HTTP.sys`):** Apabila port `:80`/`:443` dipegang kernel Windows `PID 4`, tombol *Stop PID* **diblokir keras** (kernel tidak boleh di-kill). MyEnv mendeteksi layanan pemakai `HTTP.sys` (`W3SVC`/IIS, `SQL Server Reporting Services`, `WinRM`, `Web Deployment Agent`) dan menawarkan 2 resolusi aman: (1) hentikan layanan Windows terkait via elevasi terverifikasi, atau (2) **Auto Port-Shift** web server MyEnv ke `:8080`/`:8443` dengan pembaruan vhost otomatis.
* **Dedicated Global Port Registry:** Registri port terpusat di Rust + SQLite (`allocated_ports`) yang mencatat seluruh port aktif/terpesan lintas 33 service, PHP FastCGI pools (`9500–9599`), Xdebug pools (`9600–9699`), dev servers, MCP (`7685`), Local AI (`8081`, `11434`), dan target tunnel sehingga tabrakan port internal dicegah sebelum proses dijalankan.

**Acceptance criteria (`AC-DASH`):**
* `AC-DASH-01`: Mengubah versi PHP default dari dropdown inline di Topology Card memicu regenerasi vhost yang memakai `Global PHP` dan me-reload web server aktif dalam satu alur.
* `AC-DASH-02`: Memilih baris service di tabel Dashboard langsung memperbarui Configuration Inspector di sisi kanan tanpa navigasi halaman (dan membuka slide-over inspector pada lebar `< 1080px`).
* `AC-DASH-03`: Menekan `Stop all` menghentikan seluruh service dan companion process sesuai urutan *clean shutdown* dan memperbarui seluruh indikator menjadi *Stopped*.
* `AC-DASH-04`: Ketika port `:80` dipakai `PID 4 (HTTP.sys)`, modal diagnosis `04` menonaktifkan aksi `Kill PID`, menampilkan layanan Windows penyebab (`W3SVC`/IIS/SSRS), dan menyediakan opsi aman *Stop IIS Service* atau *Shift to :8080*.

---

### 4.3 Sites, domains, HTTPS & project workflows (`09`, `10`, `10B`, `41`, `47`)

**User stories:**
* Sebagai developer, saya ingin setiap folder proyek otomatis mendapatkan domain `.test` dengan HTTPS lokal yang valid, kontrol worker/queue/Reverb/Git/`.env`/VHost di satu tempat, serta bisa dibagikan secara aman melalui Cloudflare Tunnel.

**Cakupan fitur:**
* **Site Lifecycle & New Project Modal (`09`, `41`):**
  * Grid 3-kolom dan **List View** (tervirtualisasi untuk `150+` sites) dengan filter teknologi, pencarian, favorit, badge konsumsi **RAM & CPU live**, serta quick actions (`Open site`, `Editor`, `Terminal`, `Folder`).
  * **Modal New Project & Site Creator (`41`):** Pilihan framework (Laravel, WordPress, Vite, Node, PHP starter, *Add existing*, *Clone Git*), field **Folder Path** eksplisit dengan validasi spasi/keberadaan direktori, pemilih **Database Engine** interaktif (MySQL, MariaDB, PostgreSQL, SQLite, atau *None* — bukan teks statis memaksa MySQL!), tombol tutup `×`, dismiss `Esc`, dan validasi inline.
  * **Folder Park:** Mendaftarkan folder induk agar setiap subfolder otomatis menjadi site `.test`.
* **Site Detail 3-Pane (`10`, `10B`, `47`):**
  * *Header Bar:* Breadcrumb `<- Sites / shop.test`, status enabled/disabled, badge framework, branch Git aktif, `Open in editor`, `Terminal`, `Open folder`, `Share online`, dan `Open site`. *(Tombol `Deploy` ke Remote Servers ditunda ke plugin v2.0).*
  * *Navigasi Inner (`10` Overview + **`10B` Operational Tabs**):*
    * `Overview` (`10`): Isolasi versi PHP & **Node.js switcher**, `Run dev`, URL HTTPS, path proyek, ringkasan `.env`.
    * `Workers & Processes` (`10B`): Supervisi worker proyek (Laravel Queue `queue:work`, **Laravel Reverb** WebSocket server, Horizon/custom background scripts) dengan start/stop, restart-on-crash, status PID/RAM, dan live log per worker.
    * `Git` (`10B`): **Per-Site Git Panel** memakai portable MinGit & `gh` CLI (status working tree, stage/unstage, commit, switch/create branch, fetch/pull/push, PR status).
    * `Env & Project Config` (`10B`): **Structured Key-Value `.env` Editor** dengan masking rahasia opsional (`reveal` per baris, nol risiko overwrite nilai `••••`) + penyunting & validator **`myenv.json` / `myenv.local.json`**.
    * `VHost & Rewrites` (`10B`): Editor template VHost Nginx/Apache/Caddy berbasis **CodeMirror 6**, preset rewrite (Laravel, WordPress, SPA fallback), reverse proxy, toggle IPv6, dan pre-reload syntax test (`nginx -t` / `httpd -t`).
    * `Scripts`, `Scheduled tasks`, `Dumps`, `Logs`, `Terminal`, `Backups` (terintegrasi lintas modul).
  * *Panel Kanan (`At a glance`):* Ringkasan worker, scheduler, proses aktif; pada layar sempit `< 1080px` (`47`) otomatis melipat menjadi 4-chip horizontal bar.
* **Public Site Sharing (`ShareProvider`):** Default **Cloudflare Tunnel (`cloudflared` portable)** untuk Quick/Named Tunnel dengan guard `APP_DEBUG=true` (rincian di §4.5.1).

**Acceptance criteria (`AC-SITE`):**
* `AC-SITE-01`: Menambahkan site baru `toko.test` secara otomatis memperbarui `MyEnv Managed Block` di `hosts` (atau DNS lokal), menerbitkan sertifikat SAN Local CA, membuat vhost aktif, dan me-reload web server dalam `< 5` detik (ketika helper aktif).
* `AC-SITE-02`: Mengaktifkan **Folder Park** pada direktori berisi `N` subfolder proyek langsung mendeteksi dan mendaftarkan seluruh `N` subfolder sebagai site `.test` aktif tanpa duplikasi.
* `AC-SITE-03`: Menyunting `myenv.json` di tab `Env & Project Config` (`10B`) memvalidasi serta menerapkan versi PHP, ekstensi `.dll`, dan `php.ini` override tanpa menimpa override pribadi di `myenv.local.json`; worker Laravel Queue/Reverb di tab `Workers & Processes` (`10B`) berhenti bersih saat aplikasi ditutup.
* `AC-SITE-04`: Menekan `Share online` (`cloudflared`) menghasilkan URL publik HTTPS aktif, memperingatkan jika `.env` mengandung `APP_DEBUG=true`, dan menekan `Stop sharing` langsung menghentikan proses `cloudflared` anak.

---

### 4.4 Startup Groups & Environment — `.myenv` CLI Isolation & PATH (`08`, `13`)

**User stories:**
* Sebagai developer yang mengerjakan banyak proyek sekaligus, saya ingin menyalakan kombinasi spesifik layanan dalam satu klik, serta mengelola hook `.myenv` untuk PowerShell/Git Bash dan Windows PATH secara visual dan aman dari satu modul `Environment`.

**Cakupan fitur:**
* **Startup Groups (`08`):**
  * Membuat grup bernama dengan warna, urutan item (*service version* maupun *language project*), kebijakan kegagalan (`Stop on failure` vs `Continue on failure`), dan validasi konflik port/duplikasi terhadap **Global Port Registry**.
  * **Guard Operasional:** Tombol `Delete` pada Default Startup Group yang berstatus *Running* diblokir hingga dihentikan atau dikonfirmasi; tombol `Save` non-aktif saat tidak ada perubahan (*clean state*).
  * Satu **Default Startup Group** terikat ke Master Stack Toggle dan System Tray.
* **Dedicated Module `Environment` (`13` — menggantikan junk-drawer `Tools & Binaries`):**
  * **`.myenv` CLI Auto-Switch & Shell Hook Manager (`AC-CLI-01`):**
    * **Directory Allowlist Manager:** Daftar eksplisit direktori proyek tepercaya agar file `.myenv` dari folder unduhan/tak dikenal tidak pernah dieksekusi otomatis.
    * **PowerShell 5.1 & PowerShell 7+ Hook & `ExecutionPolicy` UI:** Mendeteksi status profil `$PROFILE` dan `Get-ExecutionPolicy`; jika `Restricted`, menampilkan pratinjau perintah aman `Set-ExecutionPolicy RemoteSigned -Scope CurrentUser` sebelum meminta persetujuan user untuk menginstal fungsi `Prompt` auto-switch.
    * **Windows Git Bash Hook:** Menginstal/mencopot `PROMPT_COMMAND` berbasis `cygpath` yang mem-parsing `.myenv` tanpa mengeksekusi script PowerShell dan **mengembalikan `PATH` semula secara bersih** saat keluar folder proyek.
  * **User & System Windows PATH Visual Editor:** Daftar entri `PATH` terurut dengan pemisah jelas `User PATH` (tanpa UAC) vs `System PATH` (via Helper/UAC), deteksi otomatis entri *stale* (folder tidak ada) & duplikat, tombol *reorder*, serta penghapusan reversibel dengan **`Undo (8s, pause-on-hover/focus, Ctrl+Z)`**.
  * **Package Managers & Guided Importer Entry:** Manajemen **Composer**, **PIE** (PHP Installer for Extensions), toggle **Xdebug on-demand**, Portable Git/`gh`, Configuration Backup/Restore, dan akses ulang ke **Laragon/XAMPP/WampServer/Herd Importer**.

**Acceptance criteria (`AC-GRP` & `AC-CLI`):**
* `AC-GRP-01`: Menjalankan Startup Group mengeksekusi anggota berurutan; apabila dua anggota memiliki tabrakan port di Global Port Registry, builder menampilkan peringatan konflik sebelum eksekusi.
* `AC-GRP-02`: Mengklik Master Stack Toggle di header atau Classic/Modern Tray menjalankan/menghentikan Default Startup Group secara konsisten dan menyinkronkan seluruh status badge di UI.
* `AC-CLI-01`: Di PowerShell 7 dan Git Bash Windows, `cd <proyek-di-allowlist>` otomatis mengganti keluaran `php -v` / `node -v` sesuai `.myenv`; direktori di luar allowlist diabaikan; keluar folder di Git Bash mengembalikan `PATH` ke kondisi semula.
* `AC-CLI-02`: Menghapus entri stale di Windows PATH Visual Editor memperbarui `User PATH` secara atomik dan menyediakan toast `Undo (8s)` yang menjeda timer saat di-hover/fokus serta memulihkan entri semula via klik atau `Ctrl+Z`.

---

### 4.5 Services, runtimes, PHP extensions & custom user modules (`11`, `22`, `22B`, `43`, `44`)

**User stories:**
* Sebagai developer, saya ingin menginstal multi-versi service dan ekstensi `.dll` PHP Windows sesuai TS/NTS, menyunting konfigurasi secara dual-mode dengan perlindungan rollback otomatis, dan menambahkan custom binary dengan aman.

**Cakupan fitur:**
* **Katalog Built-in Eksak (`33` modul strategis + `9` bundled tools):** Web servers & network (`7`), languages & runtimes (`10`), portable native databases (`6`), cache/queue/search/storage/mail (`7`), dan Local AI & automation (`3`). Rincian lengkap terkunci di [SERVICE_MANIFEST.md](file:///d:/Projects/MyEnv/docs/SERVICE_MANIFEST.md) v1.3.
* **Service Detail — PHP Multi-Version & Windows `.dll` TS/NTS Extension Catalog (`22B`):**
  * **Inline Version Switcher & Multi-Version Manager:** Berpindah antar versi PHP terinstal langsung dari header `22`/`22B`, mengunduh versi baru (terverifikasi **SHA-256**), input *Custom version*, *remark*, *CLI Alias* (`php83`), dan toggle directory junction ke PATH.
  * **Windows `.dll` Extension Catalog (`22B`):** Katalog ekstensi PHP populer (`xdebug`, `redis`, `imagick`, `intl`, `gd`, `pdo_mysql`, `pdo_pgsql`, `sqlite3`, `mbstring`, `opcache`, `curl`, `zip`, `bcmath`, `igbinary`, dll.) yang memfilter secara ketat kompatibilitas **Versi PHP (`8.x`) + Thread Safety (`NTS` untuk FastCGI Nginx vs `TS` untuk modul Apache) + Compiler (`VS16`/`VS17`) + `x64`**, mengunduh `.dll` terverifikasi SHA-256, dan mengaktifkan baris `extension=`/`zend_extension=` secara aman.
* **Dual-Mode Config Editor (`22`, `44`):**
  * Switch mulus antara **CodeMirror 6 (`@codemirror/*`) Raw Editor** (`Ctrl+S` simpan, indikator *dirty*, *Load Default*, *auto-restart on save*) dan **Visual Form (`Common Settings`)** termasuk `memory_limit`, `upload_max_filesize`, `post_max_size`, `max_execution_time`, port, dan worker count.
  * **Lossless CST Span-Patcher & Rollback Guard (`44`):** Penyuntingan Visual Form memodifikasi span nilai saja tanpa menghancurkan komentar di `php.ini`. Jika validator mendeteksi syntax error, Visual Form dikunci (`Raw only`), `Save` & `Auto-restart` dinonaktifkan, dan `Revert last valid` memulihkan snapshot `.bak` dengan pratinjau diff/konfirmasi singkat.
* **Embedded PTY Terminal (`05`):** Terminal interaktif penuh (`xterm.js` + ConPTY) sebagai drawer dengan drag-resize splitter dan shortcut `` Ctrl+` ``. Tombol **`Esc` selalu diteruskan ke PTY** (tidak menutup drawer saat user berada di Vim/Neovim).
* **Custom User Modules (`43` — Anti Shell-Injection):**
  * Memisahkan field **`Executable`** (file picker -> `Command::new`, **tidak pernah** dieksekusi melalui `cmd /c`), **`Arguments[]`** (daftar argumen terpisah), **`Working Directory`**, **`Declared Port(s)`** (didaftarkan ke Global Port Registry), mode service vs one-shot, PID tracking via Job Object, serta daftar file config dan log.

**Acceptance criteria (`AC-SVC`):**
* `AC-SVC-01`: Setiap unduhan binary maupun `.dll` ekstensi PHP melewati verifikasi **SHA-256** sebelum ekstraksi/aktivasi; ketidakcocokan hash membatalkan instalasi, menghapus staging, dan melaporkan error eksplisit.
* `AC-SVC-02`: Katalog Ekstensi PHP (`22B`) menolak instalasi `.dll` dengan ketidakcocokan `TS`/`NTS` atau versi mayor/minor PHP, dan memperbarui `php.ini` tanpa merusak komentar lain.
* `AC-SVC-03`: Menyimpan perubahan valid di Dual-Mode Config Editor (`22`) pada service yang sedang *Running* menampilkan status *Restarting* lalu kembali ke *Running*; jika gagal start dalam 5 detik, sistem otomatis melakukan rollback ke `.bak` terakhir (`44`).
* `AC-SVC-04`: Custom User Module (`43`) mengeksekusi binary via `CreateProcessW` argv array terpisah (bebas shell injection), mendaftarkan port ke Global Port Registry, dan tampil di daftar service & Tray.

---

### 4.5.1 Network Hub — Tunnels, Visual Hosts & Local DNS, Proxy & Local CA (`33`, `34`, `35`)

*(Catatan: Modul `Containers (Podman/Docker)`, `frpc` TCP tunnels, dan `Remote Servers (SSH/SFTP/Deploy/UFW)` secara resmi ditunda ke roadmap v1.5 / v2.0 pada §5 agar v1.0 tetap 100% native-first, aman, dan sesuai NFR.)*

**User stories:**
* Sebagai developer, saya ingin satu pusat kendali jaringan yang tunggal (tanpa duplikasi di Settings) untuk membagikan site lokal secara aman via `cloudflared`, menyunting `hosts` & DNS `:53` dengan auto-restore NIC, mengatur proxy berautentikasi, dan memverifikasi kepercayaan Local Root CA di seluruh runtime Windows.

**Cakupan fitur:**
* **Tab 1 — Tunnels (`33` — `cloudflared` Only di v1.0):**
  * 1-klik **Cloudflare Quick Tunnel** (`https://<random>.trycloudflare.com`) dan **Cloudflare Named Tunnel** (Zero Trust token disimpan via Windows DPAPI), live stream console (`TUNNEL STREAM`), auto-cleanup proses anak saat aplikasi keluar, serta global kill-switch **`Stop all tunnels`**.
  * **Public Exposure & `APP_DEBUG` Guard:** Sebelum membuka tunnel publik, MyEnv memeriksa `.env` site target; jika `APP_DEBUG=true` (atau eksposur port sensitif non-HTTP) terdeteksi, banner peringatan kuning/merah ditampilkan lengkap dengan opsi **Auto-Expire Timer** (`30m` / `2h` / `Manual`). *(Ekspose port database MySQL `:3306` secara publik diblokir di v1.0).*
  * **Mobile Device QR Share Card:** Selalu dirender hitam-di-putih dengan **white quiet zone (`#FFFFFF`)** pada Light Mode maupun Neutral Graphite Dark Mode agar 100% terbaca kamera ponsel.
* **Tab 2 — Visual Hosts & Local DNS (`34`):**
  * Editor visual `C:\Windows\System32\drivers\etc\hosts` melalui Helper Daemon (atau UAC batching) dengan **Hosts Profiles**, pemisahan tegas **`MyEnv Managed Block`** vs **`Custom User Entries`**, toggle `Write hosts` & `IPv6 (::1)`, ekspor/impor profil, serta tombol **`Flush DNS`** (`ipconfig /flushdns`).
  * **Embedded Wildcard DNS (`:53`, opt-in):** Menjawab `*.test -> 127.0.0.1` dengan aturan presedensi eksplisit terhadap `hosts` Windows, live query log, dan **NIC DNS Auto-Restore** yang mengembalikan konfigurasi DNS adapter Windows ke kondisi semula saat DNS dihentikan, aplikasi crash, atau di-uninstall.
* **Tab 3 — Network Proxy & Multi-Runtime Local CA (`35`):**
  * **Global HTTP / SOCKS5 Proxy dengan Autentikasi:** Mendukung skema `http://`, `https://`, dan `socks5://` beserta username/password opsional yang disimpan terenkripsi via **Windows DPAPI** (nol penyimpanan plaintext di config/log), daftar bypass `NO_PROXY`, uji latensi, dan 1-klik **Copy PowerShell env**.
  * **Multi-Runtime Local CA Trust Matrix (`rcgen`, ECDSA P-256):** Menampilkan status kepercayaan sertifikat root MyEnv secara terpisah untuk:
    1. **Windows Root Store** (Chrome, Edge, WebView2)
    2. **Firefox** (`ImportEnterpriseRoots` / NSS store)
    3. **Node.js** (`NODE_EXTRA_CA_CERTS`)
    4. **PHP** (`curl.cainfo` & `openssl.cafile` di seluruh `php.ini` terkelola)
    5. **Git** (`http.sslCAInfo`) & **Python** (`REQUESTS_CA_BUNDLE`)
    Dilengkapi tombol `Export Root .crt`, `Re-trust All`, daftar sertifikat SAN per site, dan `Renew`.

**Acceptance criteria (`AC-NET`):**
* `AC-NET-01`: Menyimpan perubahan di Visual Hosts Editor hanya memutakhirkan `MyEnv Managed Block` atau baris custom terpilih tanpa merusak entri Windows lain; menonaktifkan Local DNS `:53` memulihkan pengaturan NIC DNS Windows semula secara otomatis.
* `AC-NET-02`: Mengaktifkan Global Proxy berautentikasi menerapkan pengaturan tersebut ke seluruh downloader internal MyEnv tanpa mencatat password ke file log; snippet PowerShell menyertakan placeholder aman bila kredensial aktif.
* `AC-NET-03`: Membuka Quick Tunnel pada site dengan `APP_DEBUG=true` menampilkan peringatan eksposur publik sebelum/saat tunnel aktif; QR Code pada Dark Mode tetap memiliki latar `#FFFFFF` dan dapat dipindai; matriks Local CA melaporkan status trust aktual untuk minimal Windows Root Store, Firefox, Node.js, dan PHP cURL.

---

### 4.6 Databases — 6 Portable Native Engines & Safe Snapshots (`12`, `42A`, `42B`)

**User stories:**
* Sebagai developer lokal, saya ingin menjalankan MySQL dan MariaDB secara paralel pada port berbeda bersama PostgreSQL, SQLite/LibSQL, MongoDB (termasuk transaksi 1-node `rs0`), dan Qdrant Vector DB, dengan jaminan keamanan data saat backup/restore/delete dan peluncuran GUI admin instan.

**Cakupan fitur:**
* **2-Pane Portable Native Engine Rail (`12` — Exact `6` Engines v1.0, Install On-Demand):**
  1. **MySQL** (`:3306` default, standalone multi-port/multi-version, Named Pipe `\\.\pipe\myenv-mysql-*`)
  2. **MariaDB** (`:3307` default **paralel berdampingan dengan MySQL `:3306`**, DataDir & Named Pipe terisolasi penuh)
  3. **PostgreSQL** (`:5432`, standalone multi-port, guard `PG_VERSION`)
  4. **SQLite / LibSQL** (file-based zero-daemon tracker untuk file `.sqlite`/`.db` proyek + WAL snapshots)
  5. **MongoDB** (`:27017`, standalone + **1-Node `rs0` Replica Set Toggle** lokal untuk mendukung transaksi multi-dokumen & change streams tanpa orkestrasi multi-node!)
  6. **Qdrant** (`:6333` HTTP / `:6334` gRPC, native Rust vector database + `/dashboard` untuk RAG lokal)
  *(Multi-node DB clustering & engine non-portable/eksotis seperti SQL Server, ClickHouse, dan Neo4j ditunda secara resmi ke v2.0 Open Plugin Market — lihat §5 & `SERVICE_MANIFEST.md §5`.)*
* **Non-Destructive Data Safety & Split Safe Modals (`42A`, `42B`):**
  * **DataDir Lock:** Inisialisasi ulang (`--initialize-insecure` / `initdb`) diblokir mutlak jika berkas data eksisting (`ibdata1`, `PG_VERSION`, `WiredTiger`) ditemukan.
  * **`42A` Modal — Database Snapshots & Confirmed Restore:** Membuat arsip dump terkompresi (`.sql.gz` / `.dump` / WAL copy) ke `<DataDir>\backups\` lengkap dengan metadata ukuran & waktu di SQLite. Aksi **`Restore` WAJIB menampilkan dialog konfirmasi eksplisit** yang mencantumkan tabel/database terdampak serta opsi default-tercentang **`Auto-create pre-restore safety snapshot`** (mengatasi cacat 1-klik overwrite!); state `0 snapshots` menampilkan panduan tenang.
  * **`42B` Modal — Destructive Delete Database (Typed-Confirm):** Terpisah penuh dari `42A` (nol Franken-Modal). Mengharuskan pengguna mengetik nama database persis sebelum tombol `Delete` aktif, serta menjamin arsip snapshot historis di disk tetap utuh.
* **Hybrid Smart Admin Launcher:** **DbGate** universal lintas 6 engine (dijalankan di atas managed Node MyEnv; **Adminer** sebagai fallback instan tanpa Node), **phpMyAdmin** (MySQL/MariaDB), **Qdrant Native Dashboard** (`:6333/dashboard`), serta dropdown **`External client ▾`** (`TablePlus`, `DBeaver`, `DataGrip`, `Copy DSN/URI`).

**Acceptance criteria (`AC-DB`):**
* `AC-DB-01`: Menekan `Snapshots -> Create` menghasilkan arsip backup terkompresi dengan metadata di SQLite; menekan `Restore` pada `42A` selalu meminta konfirmasi dan secara default membuat *pre-restore safety snapshot* sebelum menimpa database aktif.
* `AC-DB-02`: Memasang versi baru engine atau menjalankan `Re-apply` mempertahankan seluruh direktori `DataDir` dan file database eksisting tanpa inisialisasi ulang.
* `AC-DB-03`: MariaDB (`:3307`) dapat berjalan paralel berdampingan dengan MySQL (`:3306`) tanpa tabrakan port, Named Pipe, maupun folder data; mengaktifkan toggle **1-node `rs0`** pada MongoDB memungkinkan transaksi multi-dokumen lokal berjalan sukses.
* `AC-DB-04`: Menghapus database melalui `42B` memblokir aksi hingga nama database diketik persis, dan mempertahankan seluruh snapshot sebelumnya di `<DataDir>\backups\`.

---

### 4.7 Unified Debug Hub & Unprivileged Cron Automation (`14`, `15`, `16`, `17`)

**User stories:**
* Sebagai developer, saya ingin satu modul `Debug` terpadu untuk memantau log real-time, menangkap `dump()`/`dd()` & query SQL N+1, dan melihat inbox Mailpit tanpa berpindah 3 menu sidebar terpisah, serta menjalankan cron job lokal dengan aman di ruang user biasa.

**Cakupan fitur:**
* **Unified `Debug` Sidebar Module (3 Workspace Tabs):**
  * **Tab 1 — Live Logs (`14`):** Pemantau log real-time (*live tail*) terkelompok berdasarkan service & dev server site, tervirtualisasi (`@tanstack/react-virtual` + Rust Ring Buffer + Tauri `Channel` `32–50ms`), font monospace minimal `12px`, nomor baris gutter tetap, tombol **`Pause`**, pencarian **`Regex`**, filter `All / Errors / Warnings`, serta tombol `Clear all logs` dengan konfirmasi/undo.
  * **Tab 2 — Live Dumps & SQL N+1 Inspector (`15`):**
    * Collector TCP Symfony VarDumper lokal (`:9912`) + toggle `auto_prepend_file` & `VAR_DUMPER_SERVER` (zero-config) + HTTP telemetry collector (`:9913`) untuk **SQL queries** (deteksi **N+1** & **Slow query**), **Mail**, **Views**, **Events**, **Jobs**, dan **Outgoing HTTP**.
    * Dilengkapi **Search**, **`Pause`**, **Request Grouping**, isolasi filter site yang ketat (memilih `shop.test` tidak membocorkan event `api.test`), dan aksi **`EXPLAIN`** yang hanya aktif apabila koneksi DB lokal terkait tersedia.
  * **Tab 3 — Mailpit Honest Sandboxed `<iframe> :8025` Host (`16`):**
    * Secara arsitektural **dikunci sebagai Honest Thin `<iframe>` Host** yang memuat web UI asli Mailpit (`http://127.0.0.1:8025`) dengan atribut `sandbox="allow-scripts allow-same-origin allow-forms allow-downloads"` — **terisolasi 100% dari bridge IPC `__TAURI__`**.
    * Dilengkapi *thin host toolbar* milik MyEnv (indikator SMTP `:1025`, tombol `Start / Stop Mailpit`, `Copy SMTP config`, `Open in browser`, dan empty/degraded overlay saat service Mailpit berhenti). **Tidak membangun ulang email client kustom duplikat di v1.0.**
* **Scheduled Tasks (`17 Cron`) & Command Shortcuts:**
  * **Kontrak Keamanan Non-Negotiable (Zero LPE):** Seluruh user Cron Jobs dan Command Shortcuts dieksekusi **secara ketat di unprivileged user-space Windows menggunakan flag `CREATE_NO_WINDOW`** di bawah akun user yang sedang login dan diawasi Windows Job Object selama MyEnv aktif. **DILARANG KERAS** mengeksekusi perintah cron user melalui elevated `myenv.exe --helper`!
  * Menyediakan **Cron Job Editor Modal**, ekspresi cron dengan deskripsi bahasa manusia, hitung mundur, toggle on/off, *Run now*, **Run History (`cron_runs`) & output log well**, preset template **Laravel Scheduler / Node / NestJS**, tab **`Command shortcuts`** (muncul di `Ctrl+K`), dan tab read-only **`System Tasks`** (Windows Task Scheduler viewer).

**Acceptance criteria (`AC-DBG`):**
* `AC-DBG-01`: Pada `14 Logs`, semburan `50.000` baris log tidak membekukan UI (frame time `< 16ms`, CPU `< 1%` saat idle/paused) berkat Ring Buffer dan virtualisasi list.
* `AC-DBG-02`: Saat PHP site memanggil `dump($data)`, event muncul di tab `15 Dumps` dalam `< 1` detik dengan isolasi filter site akurat; query SQL identik berulang `>= 5×` per request ditandai badge `N+1`.
* `AC-DBG-03`: Tab `16 Mailpit` merender UI Mailpit `:8025` di dalam `<iframe>` ter-sandbox yang tidak dapat mengakses `window.__TAURI__`, dan menampilkan kontrol `Start Mailpit` yang bersih apabila service berhenti.
* `AC-DBG-04`: Job Cron pada `17` berjalan dengan token privilese user standar (`CREATE_NO_WINDOW`, nol koneksi ke Helper Daemon elevated), mencatat exit code & stdout/stderr ke `cron_runs`, dan berhenti bersih ketika MyEnv ditutup.

---

### 4.8 Ekosistem AI & MCP (`18`, `24`, `25`, `26`, `36`)

**User stories:**
* Sebagai pengguna agen AI (Claude Code, Antigravity, Cursor, Codex, Gemini CLI), saya ingin menghubungkan agen ke stack lokal melalui MCP yang aman (fail-closed `30s`, diff/backup saat injeksi config), mencari memori proyek lintas sesi secara cepat lewat FTS5, serta menjalankan Ollama/`llama.cpp`/`n8n` dengan pantauan GPU VRAM nyata.

**Cakupan fitur:**
* **Hardened MCP Server (`18`, `26`):**
  * Transport **Streamable HTTP** di `127.0.0.1:7685` (terdaftar di Global Port Registry) + mode `stdio` dari single binary (**`myenv.exe --mcp-stdio`**).
  * Keamanan berlapis: Bearer token acak per-instalasi, loopback-only (`allow_remote: false`), CORS allowlist eksplisit, `mask_secrets` pada output config/env, pencarian & toggle `Enabled` per tool untuk **26+ Built-in MCP Tools**, serta **Audit Log / Call Records** lengkap.
  * **Hardened Real-Time Approval Modal (`26`):**
    * Countdown tepat **`30 detik` fail-closed** (otomatis `Deny` pada `0s` dan tercatat di Audit Log).
    * **Hierarki CTA Anti Dark-Pattern:** Tombol primer adalah **`Allow once`** (untuk tool mutasi standar) atau fokus default **`Deny`** (untuk tool kategori *Destructive* seperti `delete_site` / `drop_database`). Opsi **`Allow & remember` selalu bergaya sekunder dan DIBLOKIR TOTAL untuk tool Destructive**.
    * Menampilkan nama klien, ringkasan dampak, payload JSON dengan rahasia dimask, peringatan merah jika path berada di luar Allowed-Roots, antrean **`1 of N`** untuk panggilan paralel, serta **Native Windows OS Toast Notification** (dengan aksi cepat `Review` / `Deny`) saat jendela MyEnv sedang diminimize ke System Tray.
* **Built-in AI Memory — FTS5 Searchable List & Markdown Diff (`24`):**
  * Default **FTS5 Full-Text Search List + Markdown Editor + Revision History & Diff Viewer** untuk ruang lingkup **Global** dan **Project-scoped** (kategori: *Preference, Fact, Decision, Procedure, Project status, Observation, Note*), ekspor/impor JSON, dan re-asosiasi path proyek.
  * *(Visualisasi 2D/3D Knowledge Graph dihapus/ditunda dari v1.0 guna menghemat `+1,2–2,5 MB` bundle JS dan `+80–180 MB` WebGL RAM).*
* **AI Coding CLIs, Safe Diff/Backup Injection & Shared Skills (`36`):**
  * Auto-deteksi **Claude Code, Antigravity, Cursor IDE, Codex CLI, Gemini CLI, OpenCode, Windsurf, VS Code**, dll.
  * **Safe MCP Injection:** Menekan `Inject MCP` wajib menampilkan **Batch Diff Preview**, mem-parsing file memakai **JSONC parser** (menjaga komentar config VS Code/Cursor), membuat backup **`.myenv.bak`** sebelum menulis, dan menyediakan aksi **`Revoke & Rotate Token Across All CLIs`**.
  * **Shared Skills & Project Rules:** Sinkronisasi `AGENTS.md` / `CLAUDE.md` dan `.agents/skills/*` menggunakan *managed copy-sync* aman di Windows (tidak gagal pada akun non-admin yang tidak memiliki privilese *SeCreateSymbolicLinkPrivilege*).
  * **Recent Agent Sessions:** Riwayat sesi agen terbaru dengan jumlah panggilan MCP, `Resume PTY`, dan tautan ke `MCP audit`.
* **Local AI & Automation (`25`):**
  * **Ollama** (`:11434`): Start/stop service, pull/delete model, API checker.
  * **`llama.cpp`** (`:8081` dinamis): Deteksi backend **CPU / CUDA / Vulkan**, unduhan binary resmi `ggml-org/llama.cpp`, browser model **GGUF** Hugging Face lengkap dengan **`Pause` / `Cancel` / HTTP Range-Resume / verifikasi SHA-256** sebelum aktivasi atomik.
  * **GPU VRAM & Temperature Monitor:** Telemetri real-time penggunaan VRAM, total VRAM, dan suhu GPU (via NVML / DXGI Windows) beserta indikator *fits in VRAM* sebelum user menjalankan model besar agar mencegah crash OOM.
  * **`n8n` Local Automation (`:5678`):** Kartu kontrol native untuk instalasi, start/stop, konfigurasi `N8N_USER_FOLDER`, dan peluncuran UI workflow lokal di atas managed Node.js.
  * *(Router `CLIProxyAPI` ditunda ke v1.5 / v2.0).*

**Acceptance criteria (`AC-AI`):**
* `AC-AI-01`: Pemanggilan tool MCP mutasi memunculkan modal `26` dengan countdown **`30s`**, tombol primer `Allow once`, menolak *remember* pada tool Destructive, melakukan *Auto-Deny* fail-closed saat timeout, dan memicu Windows OS Toast apabila jendela utama sedang diminimize ke Tray.
* `AC-AI-02`: Memori yang disimpan agen A pada scope proyek `X` dapat ditemukan via FTS5 List & menampilkan Revision Diff pada `24`, serta tidak bocor ke proyek `Y`.
* `AC-AI-03`: Aksi `Inject MCP` pada `36` menampilkan Batch Diff Preview, menyimpan `.myenv.bak` sebelum mutasi, mempertahankan komentar JSONC, dan `Revoke & Rotate` memperbarui seluruh klien terdaftar.
* `AC-AI-04`: Halaman `25 Local AI` menampilkan telemetri GPU VRAM/suhu (atau status `CPU-only`), mendukung Pause/Cancel/Range-Resume & validasi SHA-256 pada unduhan GGUF, serta menyediakan kontrol lifecycle `n8n`.

---

### 4.9 Lean Offline Developer Toolbox Drawer (`06` — 10 Curated Utilities)

**User stories:**
* Sebagai developer, saya ingin mengakses 10 utilitas harian offline paling esensial langsung dari drawer cepat tanpa membebani ukuran installer, tanpa mengorbankan RAM idle, dan tanpa bentrok shortcut keyboard.

**Cakupan fitur:**
* **Lean Slide-Over Drawer (`06`, `Ctrl+Shift+T`):**
  * Mulai di **`top: 40px`** (di bawah `App/Titlebar`, tidak pernah mengubur tombol jendela Windows), pencarian utilitas memakai shortcut **`/`** (bebas bentrok dengan `Ctrl+K` Command Palette!), dan mempertahankan input antar buka/tutup menggunakan **Zustand State Persistence** (bukan `keep-mounted` DOM berat!).
  * **Tepat 10 Utilitas Offline Ringan v1.0:**
    1. **Code Playground** — eksekusi potongan kode PHP, Node, Python, Go, atau Rust memakai runtime terkelola MyEnv (stdout, stderr, exit code, durasi).
    2. **JSON / YAML / TOML Converter & Formatter** — konversi dua arah & validasi sintaks.
    3. **Base64 / URL / JWT Inspector** — encode/decode payload lokal tanpa upload ke situs luar.
    4. **Hash & UUID Generator** — MD5, SHA-256, SHA-512, Bcrypt, serta UUID v4/v7.
    5. **Regex Tester** — live match highlighting & capture groups.
    6. **Timestamp & Timezone Converter** — Unix epoch <-> ISO 8601 <-> timezone lokal/UTC.
    7. **`.env` Diff Comparator** — membandingkan dua berkas `.env` dengan nilai rahasia dimask secara default.
    8. **Port & Process Killer** — inspeksi port lokal dengan verifikasi start-time PID & guard anti-kill `PID 4 HTTP.sys`.
    9. **Chmod & Cron Helper** — kalkulator izin oktal/simbolik (dengan peringatan keamanan `.env` `0600` dan **tanpa preset footgun `chmod -R 0755`**) + parser ekspresi cron ke bahasa manusia.
    10. **QR Local URL Generator** — generator QR (SVG/PNG) untuk URL `.test`/LAN/tunnel dengan **mandatory white quiet zone (`#FFFFFF`)** pada Light & Dark Mode.
* **Disiplin Footprint NFR (`< 25 MB`):** Galeri 32-Tool Studio, Offline Rust WebP/AVIF/MozJPEG Image Studio (`+4,5–8,5 MB` binary), dan Custom Webview Tools (`+45–80 MB` RAM & *HWND Airspace*) secara tegas ditunda ke **v2.0** (lihat §5).

**Acceptance criteria (`AC-TOOL`):**
* `AC-TOOL-01`: Membuka Toolbox Drawer (`Ctrl+Shift+T`), mengetik payload di salah satu dari 10 utilitas, menutup drawer (DOM di-unmount bersih), lalu membukanya kembali memulihkan state input terakhir dari **Zustand store** tanpa menahan RAM DOM permanen.
* `AC-TOOL-02`: Drawer Toolbox mulai di bawah `App/Titlebar` (`top: 40px`) sehingga jendela aplikasi tetap dapat digeser/ditutup, dan shortcut `/` memfokuskan kotak pencarian drawer tanpa memicu `Ctrl+K` Command Palette.
* `AC-TOOL-03`: Code Playground mengeksekusi kode memakai runtime terinstal MyEnv dan menampilkan stdout/stderr/durasi; QR Generator selalu menghasilkan gambar dengan quiet zone `#FFFFFF` pada kedua tema.

---

### 4.10 Settings, Updates, Defender/Firewall Guidance, 3-Tier Reset & System Tray (`19`, `19B`, `23`, `31`)

**User stories:**
* Sebagai developer Windows, saya ingin satu halaman Settings yang rapi tanpa duplikasi, panduan resmi untuk eksklusi Windows Defender agar `composer`/`npm` kencang, pembaruan aman untuk NSIS maupun Portable, reset bertingkat yang tidak pernah menghapus database tanpa izin, dan System Tray yang hemat RAM.

**Cakupan fitur:**
* **Unified Settings (`19` — konsolidasi `19` + `37`, nol duplikasi `Network`):**
  * **General & Appearance:** Bahasa (`Bahasa Indonesia` & `English` + tombol *Open language files* untuk JSON drop-in), Tema (**Architectural Light / Neutral Graphite Dark / System**), Paths (`DataDir`, `ProjectsRoot`, `BackupDir`), Startup & Windows Autostart, Portable Mode status, Privilege Elevation (`On-Demand UAC` vs `Persistent Helper Daemon` + status kesehatan).
  * **Editor & Sidebar Modules:** Pengaturan **CodeMirror 6 Editor & Typography** (UI font `Geist`, monospace `JetBrains Mono` minimal `12px`, tab width, word wrap, ligatures, auto-restart service on `Ctrl+S`) + **Sidebar Modules Visibility** untuk 10 destinasi utama (guard konfirmasi jika modul sedang *Running*) + `Reset defaults`.
  * **Global Port Registry & Web Defaults:** Tampilan read-only/konfigurasi alokasi **Global Port Registry**, pilihan Web Server default (`Nginx`/`Apache`/`Caddy`), dan editor global **VHost Templates**. *(Pengaturan `HTTPS/Local CA` dan `Local DNS/Hosts` dimiliki tunggal oleh modul `Network` `34`–`35` — dihapus dari Settings untuk mencegah drift!)*
* **Updates, Windows Defender/Firewall & 3-Tier Reset (`19B`):**
  * **Auto-Updater (NSIS vs Portable-Aware):** Memeriksa rilis terbaru, memverifikasi tanda tangan & **SHA-256**, melakukan *graceful stop* seluruh service, worker, dan Helper Daemon sebelum mengganti binary, dan menyediakan instruksi/updater khusus Portable Mode agar `MyEnv-Data` tetap utuh.
  * **Windows Defender & Firewall Exclusion Guidance:** Panel transparan (tidak pernah memodifikasi Windows Defender diam-diam!) menampilkan dampak performa I/O Windows Defender pada `composer`/`npm`/ekstraksi binary, dilengkapi tombol salin perintah PowerShell (`Add-MpPreference -ExclusionPath`) atau eksekusi via UAC eksplisit untuk `<DataDir>` dan `<ProjectsRoot>`, serta status aturan Windows Firewall untuk port dev lokal.
  * **3-Tier Reset Danger Zone (Melindungi `DataDir` & Backups Secara Default):**
    * **Tier 1 — Reset UI & Preferences:** Mengembalikan tema, bahasa, visibilitas sidebar, dan layout ke default (nol efek pada service, sites, atau database).
    * **Tier 2 — Reinstall Helper Daemon & Re-Trust Local CA:** Memperbaiki service `myenv.exe --helper`, Named Pipe ACL, `MyEnv Managed Block` pada `hosts`, dan instalasi sertifikat Local Root CA.
    * **Tier 3 — Factory Reset Config & Clean Uninstall Prep (Typed-Confirm):** Menghapus konfigurasi aplikasi, mencabut Local Root CA dari Windows Root Store, memulihkan NIC DNS jika pernah diubah, dan mencopot Windows Helper Service agar tidak ada residu yatim — **secara default MEMPERTAHANKAN `<DataDir>\data\`, `<DataDir>\backups\`, dan `<ProjectsRoot>` tetap utuh di disk** (penghapusan folder data DB hanya bisa dilakukan lewat checkbox terpisah yang tidak tercentang default + konfirmasi ketik eksplisit).
* **System Tray NFR-Safe (`23`, `31`):**
  * **Classic Native OS Context Menu (Default v1.0):** Menu kontekstual native Win32 (Master Stack Toggle, Startup Groups, status ringkas service aktif, `Open Dashboard`, `Stop all`, `Quit`) dengan **0 MB overhead WebView2 kedua** agar RAM idle tetap `< 120 MB`.
  * **Modern Tray Popover (`320×480`, Opt-In On-Demand):** Pengguna dapat mengaktifkan popover modern Light/Dark (`23`/`31`) di Settings; jendela dibuat *on-demand* saat ikon tray diklik dan di-destroy setelah tutup (tidak pre-warmed persisten), dilengkapi kontrol per-service dan jarak minimum **`>= 12px`** antara `Stop all` dan `Quit` (anti fat-finger!).

**Acceptance criteria (`AC-SET`):**
* `AC-SET-01`: Menonaktifkan visibilitas sebuah modul di `19 Settings -> Sidebar` langsung menyembunyikannya dari sidebar dan tray tanpa restart (dengan guard konfirmasi jika modul sedang berjalan).
* `AC-SET-02`: Mengganti bahasa antara `Bahasa Indonesia` dan `English` memperbarui seluruh label UI di jendela utama dan System Tray secara seketika tanpa merusak lebar tombol (*i18n expansion safe*).
* `AC-SET-03`: Menjalankan **Tier 3 Factory Reset** pada `19B` mewajibkan Typed-Confirm, mencabut Local Root CA & Helper Daemon secara bersih, dan mempertahankan `<DataDir>\data\` serta `<DataDir>\backups\` utuh di disk kecuali user secara eksplisit mencentang opsi penghapusan data.
* `AC-SET-04`: Pada konfigurasi default (Classic Native OS Tray Menu), konsumsi RAM idle shell aplikasi saat diminimize ke System Tray tetap **`< 120 MB`**.

---

## 5. Batasan scope v1.0 vs roadmap v1.5 / v2.0 (Single Source of Truth)

Tabel berikut merupakan **satu-satunya sumber kebenaran (*Single Source of Truth*)** yang disinkronkan 100% dengan [SERVICE_MANIFEST.md](file:///d:/Projects/MyEnv/docs/SERVICE_MANIFEST.md) v1.3 dan [USER_FLOW.md](file:///d:/Projects/MyEnv/docs/USER_FLOW.md) v1.3. Seluruh artefak desain fitur yang ditunda diarsipkan aman pada `design/MyEnv-UI-archive-64screens.figcraft`.

| Fitur / Kapabilitas | Status v1.0 | Roadmap v1.5 / v2.0 | Rasional Scope Rescue & Catatan Arsitektur |
| :--- | :---: | :---: | :--- |
| **`33` Modul Built-in (`ServiceDriver`) + `9` Bundled Tools + Custom User Modules** | **Masuk v1.0** | Diperluas | Konsisten 100% di seluruh dokumen (`7` web/net + `10` runtime + `6` DB portable + `7` cache/queue/search/mail + `3` Local AI). |
| **6 Portable Native Databases (`MySQL :3306`, `MariaDB :3307` paralel, `PostgreSQL :5432`, `SQLite/LibSQL`, `MongoDB :27017 + 1-node rs0`, `Qdrant`)** | **Masuk v1.0** | Diperluas | 100% portable native Windows tanpa installer MSI/JVM berat; mendukung transaksi MongoDB lewat toggle 1-node `rs0`. |
| **Network Hub (`cloudflared` Quick/Named Tunnel + Guards, Visual Hosts & DNS `:53` + NIC Restore, Auth Proxy & Multi-Runtime Local CA)** | **Masuk v1.0** | Diperluas | Pemilik tunggal pengaturan `Hosts/DNS/CA` (nol duplikasi di Settings); proteksi `APP_DEBUG=true` & QR white quiet zone. |
| **Environment (`.myenv` CLI Auto-Switch, PowerShell ExecutionPolicy / Git Bash Hooks, Windows PATH Editor, Composer/PIE)** | **Masuk v1.0** | Dipertahankan | Fitur pembeda inti Windows kini memiliki modul khusus (`13`) dan allowlist keamanan eksplisit. |
| **Unified Debug Hub (`Logs | Dumps & SQL N+1 | Mailpit Honest Iframe :8025`) & Unprivileged `Cron`** | **Masuk v1.0** | Diperluas | Konsolidasi 3 menu sidebar menjadi 1 modul `Debug`; Cron 100% user-space `CREATE_NO_WINDOW` (nol risiko LPE). |
| **AI & MCP Hub (`30s` Fail-Closed Approval + OS Toast, FTS5 Memory List, Safe CLI Diff/Backup Inject, Ollama + `llama.cpp` + VRAM Monitor + `n8n`)** | **Masuk v1.0** | Diperluas | Hardened MCP via `myenv.exe --mcp-stdio` & HTTP `:7685`; `n8n` dan monitor GPU VRAM hadir penuh di v1.0. |
| **Lean Offline Developer Toolbox Drawer (`10` Curated Utilities via Zustand)** | **Masuk v1.0** | Diperluas | Melindungi batas installer `< 25 MB` dan RAM `< 120 MB` sambil menyediakan 10 alat harian terpenting. |
| **Remote Servers BYO Linux SSH / SFTP / Dual-Mode Deploy / `systemd` / Certbot / `UFW` (`56`–`61`)** | **Ditunda** | **v2.0 Official Plugin** | Melindungi rilis v1.0 dari risiko liabilitas outage server produksi, UFW lockout, dan menghemat 6–8 minggu engineering; diarsipkan di `MyEnv-UI-archive-64screens.figcraft`. |
| **Multi-Node DB Clustering (MySQL Paxos GR, GTID Clusters, MariaDB GTID Cluster, PG WAL Streaming, MongoDB 3-Node PSA) (`50`–`53`, `55`)** | **Ditunda** | **v2.0 Plugin** | 100% selaras dengan `SERVICE_MANIFEST.md §5`; kompleksitas *fencing* & pemulihan multi-node tidak relevan untuk mayoritas workload dev lokal v1.0. |
| **Exotic / Non-Portable Databases (`SQL Server`, `ClickHouse`, `Neo4j`) (`54`)** | **Ditunda** | **v2.0 Plugin** | **Blocker teknis:** ClickHouse tidak memiliki binary server native Windows resmi; SQL Server butuh setup sistem non-portable; Neo4j butuh overhead JVM terpisah. |
| **32-Tool Toolbox Studio, Offline Rust WebP/AVIF/MozJPEG Image Studio & Custom Webview Tools (`62`–`64`)** | **Ditunda** | **v2.0 Plugin** | Codec gambar Rust menambah `+4,5–8,5 MB` installer (melanggar `< 25 MB`); Custom Webview rentan *HWND Airspace* & RCE IPC. |
| **Containers (`Podman WSL2` & `Docker Compose`) (`32`, `48`)** | **Ditunda** | **v1.5 / v2.0** | Menjaga v1.0 100% setia pada visi *native-first Windows local dev* tanpa dependensi WSL2/`vmmemWSL`. |
| **`frpc` TCP Tunnels, `CLIProxyAPI` Local Router & AI Memory 3D Knowledge Graph (`24`)** | **Ditunda** | **v1.5 / v2.0** | Menghilangkan risiko eksposur publik `:3306` di v1.0 (`frpc`), overhead `three.js` `+80–180 MB` RAM (`3D Graph`), dan kompleksitas router tambahan. |
| **Open Plugin Market Eksternal (`.myenv-plugin` terverifikasi SHA-256) & macOS / Linux Adapters** | **Stub Arsitektur** | **v2.0** | Kontrak `ServiceDriver`, Custom User Module JSON, dan trait `OsPlatform` sudah disiapkan sejak v1.0. |
| **Target OS Windows 10/11 (NSIS + Portable) & i18n (`id` + `en` + JSON Drop-in)** | **Masuk v1.0** | + AR, FA, DE, ES | CSS memakai logical properties + `<bdi dir="ltr">` untuk nilai teknis agar siap RTL penuh. |

---

## 6. Non-functional requirements (NFR) & keputusan arsitektur NFR-Safe

| Kategori | Target metrik & persyaratan |
| :--- | :--- |
| **Performa & efisiensi memori** | • Waktu *cold start* shell aplikasi hingga UI interaktif: **`< 1,5 detik`**.<br>• Konsumsi RAM *idle* proses shell Tauri + WebView2 (sebelum menjalankan service stack): **`< 120 MB`**.<br>• Ukuran paket installer NSIS (tanpa binary service terunduh): **`< 25 MB`** (target desain pasca-Scope Rescue **`< 20 MB`**).<br>• Sampling metrik CPU/RAM site & service tidak boleh memicu lonjakan CPU **`> 1%`**. |
| **Keamanan & privasi** | • **Zero ambient admin:** Aplikasi utama, semua child process runtime/DB, dan seluruh **Cron Jobs (`CREATE_NO_WINDOW`)** tidak pernah berjalan sebagai Administrator.<br>• Komunikasi ke `myenv.exe --helper` memakai Named Pipe bertandatangan **HMAC-SHA256**, DPAPI secret, *nonce replay cache*, validasi peer SID, Allowed-Roots ACL, dan verifikasi start-time PID sebelum `kill` (dengan blokir mutlak pada `PID 4`).<br>• Semua unduhan binary, `.dll` PHP, dan model GGUF wajib terverifikasi checksum **SHA-256**.<br>• Server MCP hanya mendengarkan di `127.0.0.1` secara default dengan Bearer token, `30s` fail-closed approval (`Allow once` primer, blokir *remember* pada Destructive), dan OS Toast.<br>• Kredensial proxy & token tunnel disimpan via **Windows DPAPI**; nol telemetri tersembunyi tanpa persetujuan user. |
| **Keandalan & integritas data** | • **Non-destructive DB policy:** Pembaruan/pemasangan engine DB, `Re-apply`, maupun Tier 3 Reset default tidak pernah menimpa atau menghapus `DataDir` / backups eksisting.<br>• **Dedicated Global Port Registry:** Mencegah tabrakan port lintas 33 service, PHP FastCGI pools (`9500–9599`), Xdebug pools (`9600–9699`), MCP, dan Local AI.<br>• **Orphan-free lifecycle:** Windows Job Objects (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) + *multi-stage clean shutdown* menjamin nol proses yatim (`php-cgi`, `mysqld`, `cloudflared`, cron, worker) setelah app keluar.<br>• **Space-safe path handling:** Seluruh template config memakai forward slash + double quotes; seluruh spawn child process memakai `CreateProcessW` argv array (nol `cmd /c`). |
| **Kegunaan, DPI & aksesibilitas** | • Kepatuhan **WCAG 2.2 AA** terverifikasi `100/100` pada **Architectural Light** DAN **Neutral Graphite Dark** (`0` unmeasured frames, kontras teks `>= 4,5:1`, kontras kontrol non-teks SC 1.4.11 `>= 3,0:1`, target sentuh/klik `>= 28px`, nol nested interactive controls).<br>• **WCAG SC 2.2.1 (Timing Adjustable):** Seluruh Actionable Undo Toast berdurasi **`8 detik`**, otomatis **menjeda countdown saat di-hover atau difokus keyboard**, dan mendukung pintasan **`Ctrl+Z`**.<br>• Dukungan penuh Windows 11 **150% DPI** (`1920×1080 @ 150% = 1280×672` CSS px) & split-screen `960×900`, `prefers-reduced-motion`, font monospace minimal `12px` (*tabular numerals*), serta `<bdi dir="ltr">` untuk teks teknis di mode RTL. |

### 6.1 Keputusan Arsitektur NFR-Safe Wajib (Dikunci untuk Fase 2 Implementasi)

Keputusan arsitektur berikut bersifat **mengikat** untuk menjamin seluruh target NFR di atas tercapai tanpa kompromi:

1. **Classic Native OS Tray Menu sebagai Default:** Mengeliminasi kebutuhan second WebView2 persisten (`+45–75 MB` idle RAM) sehingga target **`< 120 MB` idle RAM** terjamin. *Modern Tray Popover (`320×480`)* hanya bersifat opt-in dan dibuat/dihancurkan *on-demand*.
2. **CodeMirror 6 (`@codemirror/*`) menggantikan Monaco Editor:** Menggantikan Monaco (`2,2–3,8 MB` gzipped, `60–130 MB` RAM aktif) dengan CodeMirror 6 (`~200 KB` gzipped, `~15–30 MB` RAM aktif) untuk Dual-Mode `php.ini` (dipasangkan dengan lossless CST span-patcher), VHost templates, dan Code Playground.
3. **Zustand State Persistence menggantikan `keep-mounted` DOM:** State input 10 utilitas pada Lean Developer Toolbox Drawer disimpan di store Zustand ringan sehingga DOM drawer di-unmount saat ditutup (menghemat **`120–300 MB` RAM**).
4. **Single Multi-Call Rust Binary (`myenv.exe`):** Menggabungkan GUI host, Windows Helper Service (`myenv.exe --helper`), dan MCP stdio bridge (`myenv.exe --mcp-stdio`) ke dalam satu binary Rust terkompilasi agar menghindari duplikasi `std`/`tokio` dan menghemat **`4–7 MB`** pada installer NSIS.
5. **High-Throughput Stream Virtualization:** Seluruh log viewer (`14`), live dumps (`15`), dan daftar sites (`09`) wajib memakai **Rust Ring Buffer + Tauri v2 `Channel` batching (`32–50ms`) + `@tanstack/react-virtual`** agar konsumsi CPU tetap `< 1%` meski terjadi flood `50k` baris/detik.
6. **Win32 Desktop Chrome & Non-Blocking Overlay Geometry:** Tombol caption titlebar berukuran `46×40px` flush kanan (`WM_NCHITTEST` untuk Win11 Snap Layouts), window controls hadir di seluruh layar termasuk Onboarding (`20`/`40`/`21`), seluruh Modal Scrim & Drawer mulai dari **`top: 40px`** (`App/Titlebar` selalu `z-50`), dan area navigasi tengah `Nav/Sidebar` menggunakan `flex-1 overflow-y-auto min-h-0` agar 10 destinasi + footer tersemat tidak pernah terpotong pada 150% DPI.
