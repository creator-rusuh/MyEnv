# Red-Team Visual & Structural Design Review — Cluster 5: Wave 9 Remote Servers & Developer Toolbox (Screens 56–64)

**Dokumen Audit:** Klaster 5 (Wave 9 — Remote Servers Paket Lengkap & Developer Toolbox Power Suite)  
**Sumber Kanvas Master:** `design/MyEnv-UI.figcraft` (via `figcraft_figcraft-live`, 100% read-only visual & node-tree audit)  
**Tanggal Audit:** 8 Desember 2026  
**Auditor:** Olivia — Senior UI/UX & Design Systems Co-Designer (COLABS)  
**Kalibrasi Benchmark:** Termius, Royal TS, Laravel Forge / DeployHQ, Cyberduck / WinSCP, DevToys, Squoosh, Hoppscotch / Postman, Linear, Raycast  
**Rujukan Spesifikasi:** `docs/PRD.md` (v1.3) · `docs/DESAIN.md` (v1.4)

---

## Ringkasan klaster & scorecard (Screens 56–64)

Wave 9 adalah titik **peak scope creep** sekaligus titik risiko **blast radius produksi** tertinggi di seluruh kanvas 64 layar MyEnv. Alih-alih memperdalam keandalan *local full-stack & AI dev environment* (`< 25 MB` installer, `< 120 MB` idle RAM, `< 1,5s` cold start), Wave 9 menjejali dua aplikasi desktop penuh secara paksa ke dalam rilis v1.0:

1. **Remote Servers (`56`–`61`):** Mencoba menggabungkan Termius + WinSCP + DeployHQ/Laravel Forge + systemd/Certbot/UFW console ke dalam tata letak 2-pane yang memakan **`456px` left chrome** (`220px` App Sidebar + `236px` Server Rail) sebelum konten utama dimulai. Di atas kertas terdengar ambisius, tetapi di eksekusi visual & flow justru memicu klaustrofobia 4-panel (`57`), *production safety theater* (`root@` login + `Rollback (1-click)` tanpa konfirmasi di `58`), penggabungan 3 domain sysadmin berisiko tinggi dalam satu layar sementara tab `Logs` hilang (`59`), **Franken-Modal #2** dua modal tak berhubungan berdampingan (`60`), serta duplikat Dark Mode yang penuh regresi (`61`).
2. **Developer Toolbox Power Suite (`62`–`64`):** Mencoba menggabungkan DevToys + Squoosh + Hoppscotch WebSocket + SSH Keygen + Chmod Calculator (`32` utilitas) di dalam **slide-over drawer `90%` (`1296×900px`)** yang memotong sidebar aplikasi utama tepat di tengah huruf (`Helper: Daemon a...`), bertabrakan dengan `06 Toolbox Drawer` dan `13 Tools`, memicu ancaman langsung ke NFR installer **`< 25 MB`** lewat encoder WebP/AVIF/MozJPEG native (`63`), dan berpuncak pada **Franken-Studio (`64`)** yang menjejali 3 tool tak berkaitan lengkap dengan checkbox ASCII `[x]`/`[ ]` dan perintah default berbahaya `chmod -R 0755 /var/www/shop/current`.

### Scorecard ringkas Klaster 5 (Skala `0.0–10.0`)

| Screen | Frame ID | Vis | UX | DS | PRD | FE | QA | Avg | Verdict | Top Red-Team Issue |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| `56 Servers - Overview, Metrics & SSH Tunnels (Light)` | `25088` | 6.0 | 5.0 | 5.5 | 5.5 | 5.5 | 4.5 | **5.3** | `REWORK` | `456px` left chrome + `root@` prod anti-pattern + `Metric Net Card` tinggi `90px` vs `82px` + ThemeToggle lompat ke `55 Dark` |
| `57 Servers - Split SSH Terminal, Synced SFTP & Remote Editor (Light)` | `25547` | 6.0 | 4.5 | 5.5 | 6.0 | 4.5 | 4.0 | **5.1** | `REWORK` | Klaustrofobia 4-panel (`600×330.5px` terminal/editor) + klaim `"click eye to reveal"` palsu (nol ikon mata) + `chmod 0755` di atas `.env 0600` |
| `58 Servers - Projects, Dual-Mode Deploy & Releases (Light)` | `25884` | 6.0 | 4.5 | 5.5 | 5.0 | 5.0 | 3.5 | **4.9** | `REWORK` | `Rollback (1-click)` & `Deploy now` di Production tanpa typed-confirm + floating card `stage-shop-01` membuka modal `prod-sg-01` + nol project switcher |
| `59 Servers - Services (systemd), Domains/SSL & Firewall UFW (Light)` | `26221` | 5.5 | 4.0 | 5.0 | 4.5 | 4.5 | 3.5 | **4.5** | `REWORK` | 3 domain sysadmin berisiko dijejali ke 1 tab (`Services`), tab `Logs` hilang, UFW hardcode `22/tcp` & `Terminate & Reload` teks `16px` rawan salah klik |
| `60 Modal - Live Deployment Stream & Add SSH Server (Light)` | `26558` | 5.5 | 3.5 | 5.0 | 4.5 | 4.0 | 3.0 | **4.3** | `REWORK` | **Franken-Modal #2** dua modal tak terkait dalam 1 scrim (`18%` effective alpha) + input gabungan `22 · deploy` + nol TOFU MITM blocker |
| `61 Servers - Split SSH Terminal & Synced SFTP (Graphite Dark)` | `27147` | 6.0 | 4.5 | 6.0 | 5.0 | 5.0 | 4.0 | **5.1** | `CUT / MERGE` | Duplikat 1:1 dari `57` tanpa state baru + bug ikon `Moon` di Dark Mode + `+ Add SSH server` mati + code well `#14171C` rata dengan kanvas |
| `62 Developer Toolbox - Home Gallery, Favorites & Search (Light)` | `27447` | 5.5 | 4.0 | 5.0 | 4.5 | 3.5 | 4.0 | **4.4** | `REWORK` | Drawer `90%` memotong sidebar (`Helper: Daemon a`) + konflik `06`/`13`/`Ctrl+K` + hitung pill gagal (`26 != 32`) + 11/12 kartu mati & 29/32 tool tak didesain |
| `63 Developer Toolbox - Image Compression & WebP/AVIF Studio (Light)` | `28089` | 4.5 | 4.5 | 4.5 | 5.0 | 3.0 | 3.5 | **4.2** | `CUT / MERGE` | Pembunuh NFR installer `< 25 MB` (libwebp/AVIF/MozJPEG) + diff Before/After cuma 2 kotak teks putih kosong + slider/form statis + `4 files` vs 3 baris |
| `64 Developer Toolbox - WebSocket/SSE, Chmod & Ed25519 Key/Token Studio (Light)` | `28731` | 4.0 | 3.0 | 4.0 | 4.5 | 4.5 | 2.5 | **3.8** | `REWORK` | **Franken-Studio** 3 tool dijejali sekaligus + `chmod -R 0755 /var/www/shop/current` footgun `.env` + checkbox ASCII `[x]`/`[ ]` + WS well hanya `110px` (4 baris) |

**Rata-Rata Klaster 5:** Vis `5.4` · UX `4.2` · DS `5.1` · PRD `4.9` · FE `4.4` · QA `3.6` · **Overall `4.6 / 10.0`**  
**Distribusi Verdict Gate:** `0 SHIP` · `0 POLISH` · **`7 REWORK`** (`56`, `57`, `58`, `59`, `60`, `62`, `64`) · **`2 CUT / MERGE`** (`61`, `63`)

### Pola kegagalan sistemik lintas Wave 9
1. **Bug `Titlebar/ThemeToggle` ganda di 4 layar Servers (`56`, `58`, `59`, `60`):** Node `25111`, `25907`, `26244`, dan `26581` sama-sama menyimpan **dua trigger `onClick` bentrok** — `dest: 1018` (`dissolve 180ms`) dan `dest: 24008` (`instant 300ms`, yakni `55 MySQL Clusters Dark`). Mengklik ganti tema di halaman Servers malah melempar user ke halaman database MySQL Dark.
2. **Kebocoran fill mentah `#D9D9D9` di seluruh header Toolbox (`62`, `63`, `64`):** Tiga vektor ikon pada setiap layar Toolbox masih membawa fill default Figma/FigCraft `#D9D9D9` tanpa token (`TB Handle`: `27957`/`28599`/`29241`, `TB Close X1`: `27973`/`28615`/`29257`, `TB Close X2`: `27974`/`28616`/`29258`).
3. **Nol penggunaan ulang komponen DS di seluruh isi kanvas Wave 9:** Selain shell luar (`App/Titlebar`, `Nav/Sidebar`, `App/PageHeader`), 100% tombol, tab, kartu server, input form, pill, modal, hingga "checkbox" dibuat sebagai `FRAME` / `TEXT` manual — bukan `INSTANCE` dari Design System.
4. **Tabrakan shortcut global (`Ctrl+K` dan `Ctrl+Shift+T`):** Semua layar `56`–`61` masih mengarahkan `Ctrl+Shift+T` ke `dest: 3330` (drawer lama `06 Code Playground`), bukan `62 Home Gallery` (`27447`). Sementara `Toolbox Search Bar` (`27963`/`28605`/`29247`) mengklaim `Ctrl+K` yang bertabrakan langsung dengan global Command Palette (`PRD §6.1`).

---

## Screen 56 — `56 Servers - Overview, Metrics & SSH Tunnels (Light)`

- **Frame ID:** `25088`
- **Dimensi:** `1440×900` (`x=0, y=14700`)
- **Mode:** Architectural Light (`VariableCollectionId:1` default)
- **Posisi Kanvas:** Row 16 / Wave 9 — Remote Servers
- **Skor 6 Pilar:**
  - Visual Craft & Density: **`6.0`**
  - UX & Cognitive Load: **`5.0`**
  - Token & Component Hygiene: **`5.5`**
  - PRD & Flow Alignment: **`5.5`**
  - Frontend / Tauri Feasibility: **`5.5`**
  - Edge Cases & Destructive Safety: **`4.5`**
  - **Rata-Rata:** **`5.3 / 10.0`**
- **Verdict Gate:** **`REWORK`**

### Yang sudah kuat
- Pengelompokan inventaris di `Server Inventory Rail` (`25262`) berdasarkan environment (`PRODUCTION` crimson `#DC2626`, `STAGING` amber `#B45309`, `DEV / LAB` teal `#0F766E`) langsung membantu orientasi risiko lintas host secara visual.
- Integrasi `Active SSH Port Forwards (Local -> Remote)` (`25488`) dengan CTA `Open Remote DB in DbGate` (`25494` -> `7181`) memberi jembatan workflow konkret antara server remote dan katalog database MyEnv.
- Catatan transparansi *"Zero remote daemon installed"* (`25541`) mempertegas positioning vendor-neutral BYO SSH tanpa agen intrusif.

### Temuan Red-Team & kelemahan kritis
1. `[Critical]` **Klaustrofobia left chrome `456px` (hancur di viewport sempit):** `Nav/Sidebar` (`25122`, `220px`) + `Server Inventory Rail` (`25262`, `236px`) ditambah padding/gap `40px` menyisakan hanya `928px` untuk `Servers Main Workspace` (`25299`). Pada viewport split-screen `960×900` (standar Wave 7B MyEnv), `Servers Workspace Tabs` (`25424`, 7 tab selebar `643px`) dan 4 kartu metrik (`25460`) akan tabrakan parah karena tidak ada aturan auto-collapse `Server Inventory Rail` menjadi dropdown host switcher.
2. `[Critical]` **Production safety theater & anti-pattern login `root@`:** Hero (`25441`) menampilkan koneksi aktif **`root@103.145.22.14:22`** pada server `Production` — mendorong praktik berisiko tinggi (login `root` langsung lewat port `22`). `Prod Safety Banner` (`25457`) mengklaim *"destructive actions require typed hostname confirm"*, tetapi `Btn Reboot Guard` (`25455`, `Reboot (confirm)`) mati total tanpa modal konfirmasi, sedangkan `Btn Hero Deploy Now` (`25453`, `Deploy now`) langsung melompat ke `26558` (deploy stream yang sudah jalan 64%!) tanpa gerbang ketik hostname — melanggar `AC-SRV-03`.
3. `[High]` **Bug geometri tinggi kartu metrik (`82px` vs `90px`) & telemetri dangkal:** `Metric CPU Card` (`25461`), `Metric RAM Card` (`25468`), dan `Metric Disk Card` (`25475`) bertinggi `82px`, sedangkan `Metric Net Card` (`25482`) bertinggi **`90px`** sehingga menonjol `8px` lebih rendah dari ketiga saudara sejajarnya. Selain itu, metrik hanya angka statis sesaat tanpa *sparkline*/timeframe, tanpa ambang batas warning, dan klaim `25541` (*"reuse a multiplexed OpenSSH connection every 5s"*) mengandung jebakan teknis Windows: OpenSSH bawaan Windows (`ssh.exe`) **tidak mendukung `ControlMaster` Unix domain socket multiplexing**, sehingga implementasi Tauri wajib membangun multiplexing penuh berbasis crate Rust `russh`.
4. `[High]` **Wiring prototipe rusak & kontrol tunnel tidak lengkap:** `Titlebar/ThemeToggle` (`25111`) memiliki 2 aksi `onClick` bentrok (`dest: 1018` dan `dest: 24008` -> `55 MySQL Clusters Dark`). Keempat tab `Services` (`25431`), `Domains & SSL` (`25433`), `Firewall` (`25435`), dan `Logs` (`25437`) semua mengarah ke layar yang sama (`26221`). Pada `Srv56 Tunnels Card` (`25488`), tidak ada tombol **Stop tunnel** untuk tunnel `Active` (`25507`, `25515`), sementara `+ New tunnel` (`25496`), `Start tunnel` (`25523`), dan 3 host lain di rail (`25402`, `25408`, `25414`) semuanya mati.
5. `[Medium]` **Kontradiksi domain & false-alarm crimson di rail:** `Recent Activity Card` (`25542`) menulis `Deployed shop.test release 20261208-1940` (`25544` — domain lokal `.test`!) tepat di atas `Renewed TLS cert shop.myenv.dev` (`25545`). Di rail kiri, `P1 Metrics` (`25401`: `CPU 34% · RAM 58% · Guard on`) diwarnai seluruhnya dengan merah error `#DC2626` sehingga beban normal `34%` terbaca seperti insiden outage.

### Opini jujur panel (Red-Team critique)
- **UI/UX & Visual Craft:** Secara permukaan terlihat rapi dan tenang di `1440px`, tetapi terlalu banyak komponen yang masih "hiasan poster" daripada alat sysadmin presisi sekelas Termius atau Laravel Forge. Kartu metrik yang miring `8px` di ujung kanan dan teks merah `CPU 34%` langsung memecah kesan *precision engineering*.
- **Produk, Implementasi & QA:** Menaruh modul `Remote Servers` penuh di rilis v1.0 untuk tool lokal dev membuka liabilitas operasional besar (akses `root` ke produksi dari laptop dev). Bila tetap masuk, arsitektur `russh` multiplexing, reconnect backoff, offline/unreachable host state, dan modal typed-confirm nyata harus dirancang eksplisit sebelum baris kode pertama ditulis.

### Rekomendasi aksi konkret
1. Samakan tinggi seluruh 4 kartu di `Srv56 Metrics Row` (`25460`) dengan auto-layout `stretch` (`88px` seragam), tambahkan mini sparkline 15-menit + indikator interval polling/pause, dan pisahkan tag `Guard on` dari metrik `CPU/RAM` agar angka sehat tidak berwarna merah error (`#DC2626`).
2. Ganti contoh user produksi dari `root@` ke non-root sudoer (`deploy@103.145.22.14:2222`) dan desain modal **Typed-Hostname Confirm** (`prod-sg-01`) yang wajib muncul saat klik `Deploy now` (`25453`) maupun `Reboot (confirm)` (`25455`).
3. Tambahkan aksi `Stop` & `Copy -L` pada setiap baris tunnel aktif (`25507`, `25515`), perbaiki copy `shop.test` -> `shop.myenv.dev` (`25544`), dan sediakan tombol collapse/drawer untuk `Server Inventory Rail` (`25262`) demi kesiapan viewport `960px`.
4. Bersihkan aksi `onClick` ganda pada `Titlebar/ThemeToggle` (`25111`) agar tidak melompat ke `24008`, dan pisahkan rute 4 tab kanan agar tidak menumpuk di `26221`.

---

## Screen 57 — `57 Servers - Split SSH Terminal, Synced SFTP & Remote Editor (Light)`

- **Frame ID:** `25547`
- **Dimensi:** `1440×900` (`x=1520, y=14700`)
- **Mode:** Architectural Light (+ Hybrid Neutral Graphite Dark Code Wells `mode2`)
- **Posisi Kanvas:** Row 16 / Wave 9 — Remote Servers
- **Skor 6 Pilar:**
  - Visual Craft & Density: **`6.0`**
  - UX & Cognitive Load: **`4.5`**
  - Token & Component Hygiene: **`5.5`**
  - PRD & Flow Alignment: **`6.0`**
  - Frontend / Tauri Feasibility: **`4.5`**
  - Edge Cases & Destructive Safety: **`4.0`**
  - **Rata-Rata:** **`5.1 / 10.0`**
- **Verdict Gate:** **`REWORK`**

### Yang sudah kuat
- Konsep sinergi `Synced SFTP Browser` (`26909`) yang mengikuti `cd` di `xterm.js` ditambah Hybrid Contrast Dark Wells (`26940`, `26951`) menjawab pain point nyata developer saat menginspeksi server Linux.
- Satu-satunya layar Light di Wave 9 yang memiliki wiring `Titlebar/ThemeToggle` (`25570`) bersih tanpa trigger ganda (`dest: 27147`).

### Temuan Red-Team & kelemahan kritis
1. `[Critical]` **Klaustrofobia 4-panel horizontal (`600×330.5px` untuk Terminal & Monaco!):** Empat kolom sejajar (`Nav/Sidebar` `220px` + `Server Inventory Rail` `236px` + `Synced SFTP Pane` `316px` + `SSH & Editor Stack` `600px`) menjepit `Srv57 Terminal Well` (`26940`) dan `Srv57 Editor Well` (`26951`) ke kotak mungil **`600×330.5px`** (~72 kolom × 11 baris). Dibandingkan Termius, Royal TS, atau VS Code Remote, ruang ini terlalu sempit untuk membaca `laravel.log`, mengedit `nginx.conf`, atau menjalankan TUI seperti `htop`/`vim`. Tidak ada *drag-resize handle* antar-panel dan tidak ada tombol *Focus / Collapse Rails* untuk menyembunyikan `456px` navigasi kiri saat sesi terminal aktif.
2. `[Critical]` **UX "Click Eye to Reveal" palsu & bahaya overwrite `.env` di Production (`26951`):** Baris `05` (`26963`) menampilkan `05  DB_PASSWORD=••••••••••••  # masked (click eye to reveal)` — tetapi **tidak ada ikon mata (`Eye`) di mana pun** pada baris maupun header `Editor Well Header` (`26952` hanya berisi pill pasif `Secrets masked` `26955` dan `Save (Ctrl+S)` `26957`). Lebih parah secara engineering: menaruh karakter peluru `••••••••••••` langsung di dalam buffer teks Monaco yang bisa diedit dan disimpan lewat `Ctrl+S` berisiko fatal **menimpa password database Production dengan string titik literal** jika sinkronisasi shadow-buffer meleset!
3. `[Critical]` **Footgun `chmod 0755` saat file `.env (0600)` sedang terpilih (`26902`):** Pada `Srv57 Session Toolbar` (`26895`), tombol cepat `Btn Chmod Quick` (`26902`) berlabel hardcoded **`chmod 0755`**, padahal baris yang aktif terpilih di SFTP (`FileRow/env Active`) adalah **`.env` dengan izin `0600`**! Selain tidak konsisten dengan item terpilih, tombol ini juga mati (nol interaksi) dan tidak menampilkan banner/badge merah `Production` di toolbar meski user sedang berada di shell `root@prod-sg-01` dan membuka `.env` produksi.
4. `[High]` **SFTP Browser terlalu primitif & asumsi teknis `SFTP synced with cd` rapuh (`26909`):** Daftar file menggunakan tag teks ASCII `[DIR]`, `[ENV]`, `[CFG]`, `[PHP]` alih-alih ikon vektor; tidak ada tombol naik direktori (`..`), tidak ada kolom `Owner/Group` (`www-data`), timestamp modifikasi, aksi download/rename/delete, maupun pencarian file. Area bawah `SFTP Drop Zone` (`26937`) menyisakan ruang kosong `272px` dan memajang klaim palsu `"42 MB/s"` padahal nol transfer berjalan. Di sisi backend Rust/Tauri, `SFTP synced with cd` membutuhkan integrasi `OSC 7` / injeksi `PROMPT_COMMAND` ke shell remote — yang rapuh di shell non-bash (`sh`, `fish`, `zsh`), di dalam `sudo -i`, atau sesi `tmux`, dan perlu fallback mode *manual sync* yang tidak pernah ditampilkan di UI.
5. `[High]` **Nol proteksi edit remote file & seluruh aksi toolbar mati:** Tidak ada indikator *unsaved/dirty* (`•`), tidak ada deteksi konflik *mtime* jika file diubah orang lain di server, tidak ada konfirmasi simpan ke Production, dan seluruh tombol (`Btn Chmod Quick` `26902`, `Btn Upload SFTP` `26904`, `Btn Toggle Editor` `26906`, `+ New folder`, `+ New SSH tab`, `Btn SSH Keys Vault` `25758`) tidak terhubung ke aksi apa pun.

### Opini jujur panel (Red-Team critique)
- **UI/UX & Visual Craft:** Menumpuk 4 kolom penuh di dalam frame `1440px` membuat workstation terasa seperti kokpit sempit. Begitu user masuk tab `Terminal & Files`, prioritas nomor satu adalah ruang kerja terminal/editor — bukan daftar 4 server yang statis di kiri.
- **Produk, Implementasi & QA:** Jangan pernah memalsukan fitur keamanan seperti *secret masking* di editor teks bebas tanpa mekanisme arsitektur yang nyata (gunakan mode *Key-Value Masked Inspector* dengan tombol per-baris *Reveal / Copy / Edit* + *Atomic Save Confirm*, bukan bullet palsu di Monaco).

### Rekomendasi aksi konkret
1. Jadikan `Server Inventory Rail` **auto-collapse (atau toggleable drawer)** saat masuk tab `Terminal & Files`, sehingga ruang `Servers Main Workspace` meluas dari `928px` ke `~1164px`, dan tambahkan *draggable splitters* horizontal (SFTP vs SSH) serta vertikal (SSH vs Editor).
2. Hapus komentar palsu `# masked (click eye to reveal)` dari raw Monaco; ganti tampilan default file `.env` menjadi **Structured Key-Value Secret Editor** (setiap secret punya tombol `Eye` temporer 10 detik + `Copy` + `Edit`), atau jika tetap raw Monaco, wajibkan mode **Read-only by default** hingga user klik `Unlock Production Edit` + *diff preview* sebelum simpan atomik.
3. Ikat label tombol `Btn Chmod Quick` (`26902`) secara dinamis ke izin file terpilih (`chmod 0600` untuk `.env`, bukan hardcoded `0755`), tambahkan pill merah **`PRODUCTION · root@prod-sg-01`** di `Srv57 Session Toolbar` (`26895`), serta lengkapi SFTP dengan ikon tipe file, baris `..`, kolom `Owner`, menu aksi baris, dan status fallback jika `OSC 7` sync tidak terdeteksi.

---

## Screen 58 — `58 Servers - Projects, Dual-Mode Deploy & Releases (Light)`

- **Frame ID:** `25884`
- **Dimensi:** `1440×900` (`x=3040, y=14700`)
- **Mode:** Architectural Light
- **Posisi Kanvas:** Row 16 / Wave 9 — Remote Servers
- **Skor 6 Pilar:**
  - Visual Craft & Density: **`6.0`**
  - UX & Cognitive Load: **`4.5`**
  - Token & Component Hygiene: **`5.5`**
  - PRD & Flow Alignment: **`5.0`**
  - Frontend / Tauri Feasibility: **`5.0`**
  - Edge Cases & Destructive Safety: **`3.5`**
  - **Rata-Rata:** **`4.9 / 10.0`**
- **Verdict Gate:** **`REWORK`**

### Yang sudah kuat
- Pemisahan visual antara dua strategi deploy (`ModeCard/GitAtomic Active` `26977` vs `ModeCard/SFTPDelta` `26980`) langsung mudah dipindai tanpa teks bertele-tele.
- Tabel `Atomic Release History` (`26983`) menyajikan informasi inti (folder rilis, branch + commit hash, durasi, serta pointer `current -> releases/20261208-1940`) dengan tata letak bersih.

### Temuan Red-Team & kelemahan kritis
1. `[Critical]` **`Rollback (1-click)` & `Deploy now` di Production tanpa guard keamanan (`27005`, `26974`):** Di atas server **`prod-sg-01` (Production)**, baris `RelRow/2 Prev` (`27000`) menaruh tombol **`Rollback (1-click)`** (`27005`) dengan warna biru lembut tanpa peringatan bahaya, padahal `Hooks Chain` (`27016`) mengeksekusi **`php artisan migrate --force`**! Mengembalikan symlink kode secara 1-klik setelah migrasi skema DB berjalan di produksi dapat meruntuhkan aplikasi secara instan. Di samping itu, `Btn Deploy Now 58` (`26974`) langsung melompat ke `26558` (deploy sedang berjalan!) tanpa modal typed-confirm walau subtitle `26968` mengklaim *"Production typed-confirm active"*.
2. `[Critical]` **Kontradiksi konteks & kolisi z-index pada `Floating Bottom Deploy Progress Card` (`27017`):** Kartu melayang `460×81px` di `x=956, y=768` melanggar tiga prinsip sekaligus:
   - **Mismatch host/proyek:** Layar aktif adalah **`prod-sg-01` (`shop.myenv.dev`)**, kartu melayang menulis **`Deploying stage-shop-01 · Step 3/5 (64%)`**, tetapi klik `Expand live stream >` (`27022`) membuka `60` (`26558`) yang mendeploy **`shop.myenv.dev` pada `prod-sg-01` (`root@103.145.22.14`)**!
   - **Risiko tumpang-tindih konten:** Diposisikan *absolute* tanpa shadow elevasi dan tanpa tombol minimize/dismiss, sehingga saat daftar rilis mencapai 5 baris (sesuai judul `"keep last 5"`) atau hooks diperluas, kartu ini menabrak tombol aksi tabel di belakangnya.
   - **Tidak ada tombol `Abort` atau status `Failed`:** Jika build gagal saat diminimize, tidak ada pola notifikasi error yang dirancang.
3. `[High]` **Tab bernama `Projects & Deploy`, tetapi NOL project switcher / `+ Add project`:** Header `26968` menempelkan satu proyek hardcoded (`shop.myenv.dev`) seolah satu VPS hanya punya 1 aplikasi — bertentangan langsung dengan Screen `59` yang menampilkan 3 aplikasi di `prod-sg-01` (`shop.myenv.dev`, `api.myenv.dev`, `stage.myenv.dev`). Tidak ada selector proyek, tidak ada pemilihan branch/tag sebelum deploy, dan `Srv58 Hooks Card` (`27014`) hanyalah satu baris teks statis tak bisa diedit (`27016`).
4. `[High]` **Blindspot `rsync` di Windows & bug prototipe berulang:** `ModeCard/SFTPDelta` (`26980`) menjanjikan **`Incremental SFTP / rsync Delta Upload`**, padahal Windows 10/11 tidak memiliki binary `rsync` bawaan (membundel Cygwin/MSYS2 `rsync` menambah bloat & konflik path Windows, sedangkan SFTP checksum-diff pure Rust bukan delta-transfer secepat `rsync`). Selain itu, `Titlebar/ThemeToggle` (`25907`) masih lompat ke `24008` (`55 MySQL Dark`), `Btn Diff Env` (`26972`) dan `View log` (`26996`) mati, dan `Btn SSH Keys Vault` (`26095`) tak terhubung.
5. `[Medium]` **Inkonsistensi label & ruang kosong `243px` di bawah:** Tombol rollback baris 2 berlabel `Rollback (1-click)` (`27005`, biru) sementara baris 3 berlabel `Rollback` (`27011`, netral putih) untuk aksi identik. Ruang kosong `~243px` antara `Srv58 Hooks Card` (`y=537`) dan batas bawah kanvas terasa hampa di sisi kiri kartu melayang.

### Opini jujur panel (Red-Team critique)
- **UI/UX & Visual Craft:** Secara visual terlihat bersih, tetapi rasa "1-klik deploy ke Production" terasa terlalu santai dan tidak menghormati risiko downtime. DeployHQ dan Laravel Forge selalu menampilkan *Pre-deploy summary* (commit diff, target branch, env diff, dan peringatan migrasi) sebelum tombol peluncuran ditekan.
- **Produk, Implementasi & QA:** Hapus label `1-click` pada Rollback Production; ganti dengan alur **Rollback Guard** yang memeriksa apakah rilis terakhir menjalankan migrasi DB (`migrate:status`), dan wajibkan typed hostname confirm. Jika `rsync` tidak dibundel di Windows, ubah namanya secara jujur menjadi *Incremental SFTP Sync (SHA-256 delta)*.

### Rekomendasi aksi konkret
1. Tambahkan **Project Switcher Bar** (`shop.myenv.dev ▾` + `+ New project` + `Branch: main ▾` + `Configure pipeline`) di atas `Srv58 Deploy Mode Card` (`26966`) agar mendukung multi-proyek per server.
2. Ganti `Rollback (1-click)` (`27005`) di server `Production` menjadi `Rollback...` yang membuka modal konfirmasi berketik hostname + peringatan eksplisit *"Database migrations are NOT automatically reverted by symlink rollback"*.
3. Ubah `Floating Bottom Deploy Progress Card` (`27017`) menjadi **docked status bar** di dasar workspace (atau toast dengan drop-shadow tegas + padding bawah aman agar tidak menimpa baris tabel), dan samakan target host/proyek dengan layar `60` (`prod-sg-01` vs `stage-shop-01`).
4. Perbaiki `Titlebar/ThemeToggle` (`25907`) agar tidak lompat ke `24008`, aktifkan tampilan nyata untuk `Diff .env (masked)` (`26972`) serta `Edit Hooks`, dan klarifikasi mekanisme SFTP incremental tanpa asumsi `rsync.exe` native di Windows.

---

## Screen 59 — `59 Servers - Services (systemd), Domains/SSL & Firewall UFW (Light)`

- **Frame ID:** `26221`
- **Dimensi:** `1440×900` (`x=4560, y=14700`)
- **Mode:** Architectural Light
- **Posisi Kanvas:** Row 16 / Wave 9 — Remote Servers
- **Skor 6 Pilar:**
  - Visual Craft & Density: **`5.5`**
  - UX & Cognitive Load: **`4.0`**
  - Token & Component Hygiene: **`5.0`**
  - PRD & Flow Alignment: **`4.5`**
  - Frontend / Tauri Feasibility: **`4.5`**
  - Edge Cases & Destructive Safety: **`3.5`**
  - **Rata-Rata:** **`4.5 / 10.0`**
- **Verdict Gate:** **`REWORK`**

### Yang sudah kuat
- Prinsip proteksi **SSH Anti-Lockout Guard** (`27075`) dan penandaan `Restart (confirm)` merah (`27048`) untuk `mysql.service` menunjukkan kesadaran awal atas dua skenario bencana paling umum di VPS Linux.
- Sorotan amber pada sertifikat yang mendekati kedaluwarsa (`Expiring 11d · Renew now`, `27067`) dan catatan `nginx -t validation before reload` (`27070`) memberi sinyal operasional yang tepat.

### Temuan Red-Team & kelemahan kritis
1. `[Critical]` **Pelanggaran IA parah — 3 domain sysadmin berisiko dijejali ke 1 tab (`Services`), sementara 3 tab lain palsu:** `Servers Workspace Tabs` (`26435`) menjanjikan 4 tab terpisah: `Services` (`26442`), `Domains & SSL` (`26444`), `Firewall` (`26446`), dan `Logs` (`26448`). Kenyataannya, keempat tab di seluruh `56`–`61` **semua jatuh ke layar tunggal `26221`**, hanya tab `Services` yang aktif bergaris biru, sementara `Domains & Let's Encrypt TLS` (`27057`) dan `Firewall (UFW · Active)` (`27071`) dipaksa berdesakan di bawahnya, dan **tab `Logs` (journalctl / nginx / php-fpm remote logs) sama sekali tidak didesain!** Akibatnya, manajemen VHost, DNS-01/HTTP-01 Certbot, dan aturan firewall kehilangan ruang untuk alur CRUD yang aman.
2. `[Critical]` **Blindspot SSH Anti-Lockout Guard (`22/tcp` hardcoded) & kesalahan konsep UFW (`27075`–`27088`):**
   - Banner `27075` mengunci port **`22/tcp ALLOW IN Anywhere`** secara kaku. Bagaimana jika Production menggunakan **port SSH non-standar** (`2222`/`22022`), atau sengaja membatasi SSH hanya ke IP VPN/kantor (menghapus `Anywhere`), atau VPS berbasis **Rocky/Alma/Debian memakai `firewalld` / `nftables` / Cloud Security Group**, bukan Ubuntu `UFW`?
   - `FWRow/DB` (`27083`) menulis **`DB · 3306/tcp · DENY PUBLIC (loopback)`** — sintaks/konsep UFW yang keliru (`ufw` mengontrol interface jaringan, sedangkan binding `127.0.0.1:3306` diatur di `my.cnf`, bukan rule `DENY PUBLIC (loopback)`).
   - `FWRow/Custom` (`27086`) menaruh teks merah **`Remove`** (`27088`) telanjang tanpa konfirmasi di server Production!
3. `[Critical]` **Target klik `16px` yang melanggar WCAG & jebakan salah klik pada daemon Production (`27026`):** Pada `Srv59 Services Card`, aksi `Reload`, `Restart`, `Restart (confirm)`, `Terminate & Reload`, dan `Logs` (`27033`, `27040`, `27047`, `27053`) hanyalah node `TEXT` `12px` bertinggi **`16px`** dengan jarak `12px` — melanggar WCAG 2.2 AA minimum target size (`24×24px`)! Mencoba mengklik `Logs` di baris `supervisor:horizon` (`27055`) berada tepat `12px` dari `Terminate & Reload` (`27054`), dan `nginx`/`php8.4-fpm` punya aksi `Restart` (`27035`, `27042`) tanpa guard konfirmasi meski me-restart-nya di Production akan memutus koneksi/upload aktif!
4. `[High]` **100% aksi di dalam workspace mati + kesalahan konteks domain Staging di server Production:** Nol interaksi pada seluruh tombol di `27026`, `27057`, dan `27071` (`+ Add domain`, `Renew`, `+ Add rule`, `Remove`, `Logs`, `Restart`). Selain itu, `DomRow/3` (`27067`) menampilkan **`stage.myenv.dev`** di dalam server **`prod-sg-01` (Production)** padahal `stage-shop-01` adalah server Staging terpisah di rail kiri! Dan `Titlebar/ThemeToggle` (`26244`) masih mengarah ke `24008` (`55 MySQL Dark`).
5. `[Medium]` **Ketidakseimbangan whitespace masif (`250px+` ruang mati) & nol state error daemon:** Kedua kartu bawah (`27057`, `27071`) dipaksa setinggi `508px`, menyisakan lebih dari separuh kartu berupa kekosongan putih polos. Di tabel `Systemd`, status `Active (running)` tidak memakai badge warna semantik, tidak ada filter/pencarian unit, tidak ada state `failed`/`inactive`, dan tidak ada tombol `Start`/`Stop` maupun `Enable on boot`.

### Opini jujur panel (Red-Team critique)
- **UI/UX & Visual Craft:** Layar ini adalah bukti paling jelas dari *"desain jalan pintas untuk memenuhi checklist tab"*. Daripada mendesain 4 tab secara utuh, 3 domain berbeda dilempar ke satu papan lalu `Logs` ditinggalkan begitu saja. Hasilnya adalah kepadatan salah tempat di atas (`16px` text-link rapat) dan kekosongan putih raksasa di bawah.
- **Produk, Implementasi & QA:** Mengelola `UFW` dan `systemd` dari GUI lokal pada server Production tanpa deteksi otomatis port SSH aktif (`sshd -T | grep port`), tanpa deteksi engine firewall (`ufw` vs `firewalld` vs `none`), dan tanpa *dry-run preview* perintah shell yang akan dijalankan (`sudo ufw ...`) adalah resep lockout server sungguhan.

### Rekomendasi aksi konkret
1. **Pecah atau rapikan IA tab secara jujur:** Jika tetap 7 tab, buat layar dedikasi terpisah untuk `Services (systemd)`, `Domains & SSL`, `Firewall`, dan **`Logs` (`journalctl -u` + tail Nginx/PHP)**; atau konsolidasikan tab di `Servers` menjadi maksimal 5 tab (`Overview`, `Terminal & Files`, `Deploy`, `Ops & Security`, `Logs`) dengan sub-navigasi internal yang jelas.
2. Ubah semua aksi baris daemon (`Reload`, `Restart`, `Logs`, `Remove`) dari teks `16px` menjadi komponen tombol/icon-button minimal **`28×28px`**, beri guard konfirmasi pada semua aksi `Restart`/`Stop`/`Remove` di server `Production`, dan tampilkan status pill semantik (`Running` / `Degraded` / `Failed`).
3. Perbaiki `SSH Anti-Lockout Guard` agar membaca **port SSH aktual dari koneksi aktif + `sshd_config`** (tidak hardcoded `22/tcp`), tampilkan *preview command* sebelum eksekusi `ufw`, perbaiki copy `FWRow/DB` (`27083`), dan pindahkan `stage.myenv.dev` dari `prod-sg-01`.
4. Bersihkan bug `Titlebar/ThemeToggle` (`26244` -> `24008`) dan hilangkan ruang putih `250px` berlebih di kartu bawah.

---

## Screen 60 — `60 Modal - Live Deployment Stream & Add SSH Server (Light)`

- **Frame ID:** `26558`
- **Dimensi:** `1440×900` (`x=6080, y=14700`)
- **Mode:** Architectural Light (+ Hybrid Neutral Graphite Dark Log Well `mode2`)
- **Posisi Kanvas:** Row 16 / Wave 9 — Remote Servers
- **Skor 6 Pilar:**
  - Visual Craft & Density: **`5.5`**
  - UX & Cognitive Load: **`3.5`**
  - Token & Component Hygiene: **`5.0`**
  - PRD & Flow Alignment: **`4.5`**
  - Frontend / Tauri Feasibility: **`4.0`**
  - Edge Cases & Destructive Safety: **`3.0`**
  - **Rata-Rata:** **`4.3 / 10.0`**
- **Verdict Gate:** **`REWORK`**

### Yang sudah kuat
- `Modal/LiveDeployStream` (`27091`) menampilkan strip pipeline 5 langkah yang jelas (`Git Clone -> Composer -> Vite Build -> Migrate -> Symlink Flip`) dengan `Srv60 Deploy Log Well` (`27097`) berkontras tinggi.
- `Modal/AddSSHServer` (`27111`) menyertakan kebutuhan penting developer power-user: `Import ~/.ssh/config` (`27114`), `ProxyJump bastion` (`27134`), `Test SSH connection` (`27140`), serta transparansi penyimpanan lokal Windows DPAPI (`27137`).

### Temuan Red-Team & kelemahan kritis
1. `[Critical]` **Franken-Modal #2 — Dua modal tak berhubungan ditumpuk berdampingan di atas satu scrim (`27090`):** `Modal/LiveDeployStream` (`27091`, `640×329px`) dan `Modal/AddSSHServer` (`27111`, `640×391px`) digabung ke `Modal60 Dual Container` (`27090`, lebar `1304px`!). Akibatnya:
   - Mengklik `+ Add SSH server` (`25420`), `SSH Keys Vault` (`25422`), `Deploy now` (`25453`/`26974`), `Expand live stream >` (`27022`), hingga `Save to Servers SSH Vault (DPAPI)` dari Screen `64` (`29584`) **semuanya membuka dua dialog sekaligus**!
   - Bahkan **tidak ada UI SSH Keys Vault Manager** di dalam frame ini walau dua tombol mengarah ke sini untuk mengelola vault! Bagi engineer frontend, "showcase dual modal" di dalam prototipe interaktif merusak spesifikasi perilaku dialog, focus trap, `Esc` handling, dan arsitektur state.
2. `[Critical]` **Field input gabungan mustahil (`22 · deploy`) & form tanpa affordance kontrol (`27111`):**
   - `Field Port User` (`27127`) menggabungkan dua input berbeda tipe ke satu kotak berlabel `"SSH port & username"` berisi teks **`22 · deploy`** (`27129`)! User tidak mungkin mengedit port numerik dan string username yang disatukan tanda titik tengah di satu input.
   - `Field Env Tag` (`27120`) dan `Field SSH Key` (`27131`) tidak memiliki ikon dropdown (`▾`), tidak ada opsi metode autentikasi (Key vs Windows OpenSSH Agent/Pageant vs Password), tidak ada field *Passphrase*, tidak ada tombol *Browse/Generate Key*, dan kedua modal sama-sama **kehilangan tombol tutup `×`** di kanan atas!
   - Ironisnya, modal kanan mendaftarkan user **`deploy`** (`27129`), sedangkan log deploy di sebelah kiri masih berjalan sebagai **`root@103.145.22.14`** (`27098`).
3. `[Critical]` **Nol alur verifikasi TOFU interaktif & nol peringatan MITM Host Key Changed (`27137`):** Kotak `TOFU DPAPI Notice` (`27137`) sudah menulis *"SHA256:9xK4mN...qP2w · Verified on first connect"* secara statis bahkan sebelum koneksi dites! Tidak ada desain state **First-Connect Fingerprint Prompt** (*"Trust this host key?"*) maupun state blokir merah **MITM / `REMOTE HOST IDENTIFICATION HAS CHANGED`** saat fingerprint server berubah — membuat klaim `AC-SRV-04` berhenti di tataran copywriting.
4. `[High]` **Scrim tembus pandang (`~18%` effective opacity) + footgun dismiss backdrop & `Abort` mid-migration (`27089`, `27109`):**
   - `Modal60/BackdropScrim` (`27089`) menggunakan warna `#0F172959` (`35%` alpha) dikalikan properti layer `opacity: 0.52` = **opasitas efektif `18,2%`**! Hasilnya, konten layar `56` di belakangnya (banner merah, tabel tunnel, sidebar) tembus mengganggu fokus dialog.
   - Mengklik area scrim (`27089`) langsung melempar kembali ke `25088` tanpa melindungi form yang sudah diisi user di `Add SSH Server` maupun memberi kejelasan apakah deploy tetap berjalan di background.
   - `Btn Abort Deploy` (`27109`) mengklaim *"Abort keeps live symlink untouched"* (`27105`), padahal jika user menekan `Abort` setelah langkah **`4. Migrate`** mulai mengeksekusi `php artisan migrate --force`, database Production bisa berakhir dalam kondisi setengah termigrasi! `Abort` juga langsung keluar ke `25884` tanpa dialog konfirmasi.
5. `[Medium]` **Bug wiring & nol state error:** `Titlebar/ThemeToggle` (`26581`) masih lompat ke `24008` (`55 MySQL Dark`); `Btn Import SSH Config` (`27114`) dan `Btn Test SSH` (`27140`) mati total; tidak ada spesifikasi visual untuk state gagal (`Auth failed`, `Connection timed out`, `Composer exit code 1`, `Retry step`).

### Opini jujur panel (Red-Team critique)
- **UI/UX & Visual Craft:** Franken-Modal adalah anti-pattern terburuk dalam file desain yang akan diserahkan ke engineer. Menghemat satu artboard dengan menjejalkan dua modal tak berhubungan di atas scrim `18%` justru menaikkan biaya miskomunikasi di implementasi React/Tauri dan QA E2E.
- **Produk, Implementasi & QA:** SSH adalah gerbang keamanan tertinggi. Tanpa pemisahan 3 dialog bersih (`Add/Edit SSH Server`, `SSH Keys Vault Manager`, `Live Deployment Stream`) + state TOFU/MITM + pemisahan input `Port` & `Username`, fitur ini tidak layak masuk sprint implementasi.

### Rekomendasi aksi konkret
1. **Pecah Screen `60` menjadi 3 frame modal mandiri (`560–680px` terpusat):**
   - `60A Modal - Live Deployment Stream` (tambahkan status *Running / Failed / Succeeded*, tombol `Copy log`, konfirmasi `Abort` dengan peringatan khusus bila sudah masuk tahap `Migrate`, dan larang *click-outside dismiss* saat sedang running).
   - `60B Modal - Add / Edit SSH Server` (pisah input `Host/IP`, `Port` numerik, `Username`, dropdown `Environment Tag`, selector `Auth Method` + `SSH Key` + `Passphrase`, tombol `×`, dan inline hasil `Test SSH connection` termasuk prompt **TOFU Trust** serta alert **MITM Host Key Mismatch**).
   - `60C Modal / Drawer - SSH Keys Vault Manager (DPAPI)` untuk mengelola daftar 3 key (`Import`, `Generate`, `Copy public key`, `Delete with confirm`).
2. Perbaiki opasitas scrim menjadi solid `rgba(15, 23, 41, 0.52)` (hapus perkalian double-alpha `#0F172959` × `0.52`) dan perbaiki `Titlebar/ThemeToggle` (`26581`).

---

## Screen 61 — `61 Servers - Split SSH Terminal & Synced SFTP (Graphite Dark)`

- **Frame ID:** `27147`
- **Dimensi:** `1440×900` (`x=7600, y=14700`)
- **Mode:** Neutral Graphite Dark (`VariableCollectionId:1/mode2`)
- **Posisi Kanvas:** Row 16 / Wave 9 — Remote Servers
- **Skor 6 Pilar:**
  - Visual Craft & Density: **`6.0`**
  - UX & Cognitive Load: **`4.5`**
  - Token & Component Hygiene: **`6.0`**
  - PRD & Flow Alignment: **`5.0`**
  - Frontend / Tauri Feasibility: **`5.0`**
  - Edge Cases & Destructive Safety: **`4.0`**
  - **Rata-Rata:** **`5.1 / 10.0`**
- **Verdict Gate:** **`CUT / MERGE`**

### Yang sudah kuat
- Pergantian mode variabel (`VariableCollectionId:1/mode2`) bekerja bersih di seluruh struktur kartu dan teks tanpa kebocoran hex Light Mode di body workspace; tombol utama `#58A6FF` dengan teks `#0D1117` mencapai kontras tinggi.
- Memberikan bukti visual bahwa layout Dark Mode untuk `Terminal & Files` dapat diturunkan langsung dari token semantik tanpa warna khusus.

### Temuan Red-Team & kelemahan kritis
1. `[Critical]` **Duplikat Dark Mode 1:1 tanpa nilai tambah — kandidat mutlak `CUT / MERGE`:** Layar `61` adalah klon persis dari `57` (`25547`) yang mewarisi **100% cacat struktural** layar `57` (4-panel `600×330.5px` sempit, komentar palsu `# masked (click eye to reveal)` tanpa ikon mata, `chmod 0755` di atas `.env 0600`, tanpa badge `Production` di toolbar `root@prod-sg-01`) dan tidak memperkenalkan satu pun state baru. Mengalokasikan satu frame penuh untuk duplikat Dark Mode sementara tab `Logs`, modal `Typed-Confirm`, `SSH Keys Vault`, dan `TOFU MITM` belum ada sama sekali adalah salah prioritas aset desain.
2. `[High]` **Bug ikon `Moon` di Dark Mode (`27170` / `27171`) & putusnya persistensi tema:** Di kanan atas titlebar, `Titlebar/ThemeToggle` (`27170`) masih menampilkan `Theme Moon Icon` (`27171`) padahal aplikasi **sudah berada di Dark Mode** (seharusnya berganti ke ikon `Sun` untuk mengindikasikan aksi kembali ke Light Mode). Lebih lanjut, mengklik salah satu dari 6 tab lain di `Servers Workspace Tabs` (`27362`, `27366`, `27368`, `27370`, `27372`, `27374`) atau menekan `Ctrl+Shift+T` / `Ctrl+B` langsung melempar user kembali ke layar **Light Mode** (`25088`, `25884`, `26221`, `3330`, `636`).
3. `[High]` **CTA utama `+ Add SSH server` mati (`27356`) & permukaan Code Well rata dengan kanvas (`27421`, `27432`):**
   - Berbeda dengan Screen `57` (`25756` -> `26558`), tombol `+ Add SSH server` (`27356`) di Screen `61` **kehilangan interaksi `onClick`** sehingga mati total (bersama `Btn SSH Keys Vault` `27358`, `Btn Chmod Quick` `27383`, `Btn Upload SFTP` `27385`, `Btn Toggle Editor` `27387`).
   - Secara visual, `Srv57 Terminal Well` (`27421`) dan `Srv57 Editor Well` (`27432`) memakai token `VariableID:1` (`#14171C`) — **warna yang sama persis** dengan `Main Viewport Column` (`27280`, `#14171C`)! Akibatnya di Dark Mode, terminal dan editor kehilangan kontras kedalaman dan terasa menyatu datar dengan latar kanvas (seharusnya memakai token khusus `--bg-code-well: #0D1117` yang lebih dalam daripada `--bg-canvas: #14171C`).
4. `[Medium]` **False-alarm crimson di rail kiri (`27337`):** Sama seperti `56`–`59`, `CPU 34% · RAM 58% · Guard on` (`27337`) diwarnai `#F87171` (status error) di atas `#21262F`, memberi kesan server sedang kritis padahal metrik sehat.

### Opini jujur panel (Red-Team critique)
- **UI/UX & Visual Craft:** Di Dark Mode, kebocoran *surface flatness* antara kanvas `#14171C` dan terminal/editor `#14171C` membuat area kerja paling penting kehilangan panggung. Menambah satu token `--bg-code-well: #0D1117` langsung memecahkan masalah ini di seluruh 12 Hybrid Code Wells.
- **Produk, Implementasi & QA:** Daripada merawat klon Dark Mode yang rentan drift (terbukti `+ Add SSH server` sudah putus dan ikon `Moon` lupa diganti), **hapus (`CUT / MERGE`) frame duplikat ini** dan pakai slot kanvasnya untuk mendesain state wajib yang hilang (`Typed-Confirm / TOFU MITM` atau `Remote Logs`).

### Rekomendasi aksi konkret
1. **CUT / MERGE Screen `61`** ke dalam dokumentasi `MyEnv Tokens` / verifikasi `variable.setMode -> Dark` di Screen `57` setelah seluruh perbaikan struktur `57` selesai, lalu alihkan slot artboard ke layar yang belum ada (`Remote Logs` atau `SSH Keys Vault & Typed-Confirm`).
2. Tambahkan token baru **`--bg-code-well` (`#0D1117` Dark / `#14171C` Hybrid Light)** pada `MyEnv Tokens` agar Terminal, Monaco, dan Log Well selalu terpisah kontras dari kanvas `#14171C` di Dark Mode.
3. Perbaiki komponen master `App/Titlebar` varian Dark agar `Titlebar/ThemeToggle` (`27170`) otomatis menukar `Theme Moon Icon` (`27171`) menjadi ikon `Sun`.

---

## Screen 62 — `62 Developer Toolbox - Home Gallery, Favorites & Search (Light)`

- **Frame ID:** `27447`
- **Dimensi:** `1440×900` (`x=0, y=15680`)
- **Mode:** Architectural Light
- **Posisi Kanvas:** Row 17 / Wave 9 — Developer Toolbox Power Suite
- **Skor 6 Pilar:**
  - Visual Craft & Density: **`5.5`**
  - UX & Cognitive Load: **`4.0`**
  - Token & Component Hygiene: **`5.0`**
  - PRD & Flow Alignment: **`4.5`**
  - Frontend / Tauri Feasibility: **`3.5`**
  - Edge Cases & Destructive Safety: **`4.0`**
  - **Rata-Rata:** **`4.4 / 10.0`**
- **Verdict Gate:** **`REWORK`**

### Yang sudah kuat
- Grid 4-kolom (`249.75×106px`) dan pembedaan visual antara baris `Favorites` (border `#0284C7`) dengan katalog umum (`#DBE4EE`) terasa rapi dan disiplin secara spasi.
- Gagasan `State preserved across screens` (`27959`, keep-mounted) sangat relevan agar developer tidak kehilangan payload JSON/JWT/regex saat bolak-balik mengecek Logs atau Sites.

### Temuan Red-Team & kelemahan kritis
1. `[Critical]` **Krisis identitas arsitektur — aplikasi 32-tool dijejali ke slide-over drawer `90%` yang memotong sidebar aplikasi:**
   - `Developer Toolbox Drawer` (`27949`, lebar `1296px` mulai `x=144px`) menyisakan celah `144px` di kiri yang **memotong `Nav/Sidebar` (`220px`) tepat di tengah teks** — terlihat jelas `"Helper: Daemon a"` terpotong kasar oleh tepi drawer!
   - MyEnv kini memiliki **3 permukaan Tools yang saling bertabrakan**: halaman penuh `13 Tools & Binaries` (dengan tab `Utility Gallery (32)`), drawer lama `06 Code Playground` (`3330` — yang masih menjadi target `Ctrl+Shift+T` di seluruh `56`–`61`!), dan drawer raksasa `62`–`64` yang membawa sidebar kedua (`220px`), topbar sendiri, search bar sendiri, dan galeri sendiri. Memasukkan "aplikasi penuh dengan sidebar" ke dalam "drawer 90% di atas aplikasi dengan sidebar" adalah anti-pattern *nested shell*. Bandingkan dengan **DevToys** (halaman/jendela penuh) atau **Raycast** (quick-launcher ringkas).
2. `[Critical]` **Kebohongan hitungan angka, 11/12 kartu mati & 29/32 utilitas tidak pernah didesain (`28030`):**
   - **Hitungan filter pill salah (`29377`):** Pill menampilkan `All (32)`, `System (7)`, `Code (9)`, `Crypto (6)`, `Media (4)`. Total `7 + 9 + 6 + 4 = 26`, **bukan `32`** — kategori `References (4)` dan `Custom webviews (2)` hilang dari filter!
   - **Daftar rail kiri tidak sinkron (`27976`):** Label kategori menulis `(7)`, `(9)`, `(6)`, `(4)`, `(4)`, `(2)`, tetapi isinya cuma menampilkan 17 baris gabungan (`Diff, Regex & Cron`, `JWT & Base64 File`, `HTTP Status & MIME`). Selain itu, grup `Favorites (pinned)` di rail kiri hanya berisi **2 item** (`27977`), kontradiksi dengan **4 kartu Favorites** di area utama (`29389`)!
   - **11 dari 12 kartu utama mati total:** Di blok `All Curated Utilities` (`29407`–`29441`), hanya `ToolCard/Chmod` (`29416` -> `28731`) yang memiliki interaksi. Secara keseluruhan, **29 dari 32 utilitas yang dijanjikan PRD v1.0 belum memiliki desain layar sama sekali** — menjanjikan "32 Curated Offline Utilities" di v1.0 tanpa spec desain adalah bom waktu bagi tim frontend.
3. `[High]` **Tabrakan shortcut `Ctrl+K` & bug indikator aktif ganda di rail kiri (`27963`, `27995`):**
   - `Toolbox Search Bar` (`27963`) memajang badge **`Ctrl+K`** (`27965`), bertabrakan langsung dengan **`Ctrl+K` Global Command Palette** (`PRD §6.1`). Saat drawer terbuka, pengguna bingung shortcut mana yang aktif.
   - Di `Toolbox Tool Rail` (`27976`), baris `TB Row Code Playground Active` (`27995`) masih meninggalkan bilah biru `TB Active Edge` (`27996`, `#0284C7`, `x=8`) aktif terlihat, padahal view yang sedang dibuka adalah **`Home · Gallery (32)`** (`27961`)!
4. `[High]` **Kebocoran hex mentah `#D9D9D9` & kontrol manajemen Favorites hilang (`27950`):** Tiga vektor ikon header bocor dengan fill `#D9D9D9` tanpa variabel (`TB Handle` `27957`, `TB Close X1` `27973`, `TB Close X2` `27974`). Tombol `Btn Toolbox Fold` (`27952`), `Toolbox Search Bar` (`27963`), `Btn Add Custom Tool` (`27968`), dan `ToolCard/CustomAdd` (`29454`) semua mati, dan **tidak ada ikon bintang / pin** di satu pun dari 16 kartu untuk menambah/menghapus Favorites.
5. `[Medium]` **Card fatigue tanpa ikon & pesan internal PM di UI produk (`29458`):** 16 kartu teks-polos dalam grid 4-kolom tanpa ikon kategori/tool sulit dipindai cepat (bandingkan dengan ikon khas tiap tool di DevToys). Lebih canggung lagi, `G62 Footprint Strip` (`29458`) mencetak catatan pembelaan internal PRD ke hadapan pengguna (*"Installer footprint discipline: All 32 tools run natively via lightweight Rust crates & Webview2 (zero Chromium bloat; skips heavy site-sucker/obfuscator tools)."*) — ini kalimat arsitektur internal, bukan UX copy untuk user!

### Opini jujur panel (Red-Team critique)
- **UI/UX & Visual Craft:** Drawer `90%` yang menyisakan potongan `144px` sidebar di kiri adalah kompromi yang tidak elegan — terlalu lebar untuk terasa seperti *drawer*, tetapi belum penuh untuk terasa seperti *page*. Kartu tanpa ikon dan angka filter yang tidak cocok (`26 != 32`) menurunkan kredibilitas produk.
- **Produk, Implementasi & QA:** Membangun 32 utilitas offline berkualitas tinggi (termasuk Monaco Diff, Regex PCRE, Image Studio, WebSocket, Custom Webview sandbox, QR, Crypto) untuk v1.0 adalah **scope explosion** klasik. Pangkas v1.0 ke **8–10 utilitas high-leverage yang terintegrasi nyata dengan stack MyEnv** (Port Killer, Code Playground, WebSocket/Reverb Tester, Env/JWT/Hash, Diff/JSON/Cron, SSH Keygen), jadikan sisanya v1.1/v2.0.

### Rekomendasi aksi konkret
1. **Selesaikan arsitektur shell Tools:** Promosikan `Developer Toolbox` sebagai **mode full-page (tab utama di halaman `Tools`)** dengan shortcut `Ctrl+Shift+T` membuka **Quick Tool Switcher (modal `640px` ala Raycast)** atau full-width overlay `100%` (jangan `90%` yang memotong sidebar menjadi `144px`). Satukan `06` (`3330`) agar tidak ada dua drawer berbeda.
2. **Pangkas & jujurkan katalog v1.0:** Tetapkan katalog realistis v1.0 (mis. `10–12` utilitas inti dengan 1 layar per utilitas), samakan hitungan pill filter dengan jumlah aktual, sinkronkan daftar `Favorites` antara rail kiri dan grid utama, tambahkan ikon per kartu + tombol Pin (`☆/★`), dan hapus strip pembelaan internal `G62 Footprint Strip` (`29458`).
3. Ganti shortcut pencarian internal Toolbox dari `Ctrl+K` ke **`/`** atau **`Ctrl+F`** agar tidak bentrok dengan Global Command Palette (`Ctrl+K`), hapus `TB Active Edge` (`27996`) saat di halaman Gallery, dan bersihkan seluruh fill `#D9D9D9` (`27957`, `27973`, `27974`).

---

## Screen 63 — `63 Developer Toolbox - Image Compression & WebP/AVIF Studio (Light)`

- **Frame ID:** `28089`
- **Dimensi:** `1440×900` (`x=1520, y=15680`)
- **Mode:** Architectural Light
- **Posisi Kanvas:** Row 17 / Wave 9 — Developer Toolbox Power Suite
- **Skor 6 Pilar:**
  - Visual Craft & Density: **`4.5`**
  - UX & Cognitive Load: **`4.5`**
  - Token & Component Hygiene: **`4.5`**
  - PRD & Flow Alignment: **`5.0`**
  - Frontend / Tauri Feasibility: **`3.0`**
  - Edge Cases & Destructive Safety: **`3.5`**
  - **Rata-Rata:** **`4.2 / 10.0`**
- **Verdict Gate:** **`CUT / MERGE`**

### Yang sudah kuat
- Pola `Safe Output Guard (No Overwrite)` (`29511`) yang mengarahkan hasil ekspor ke subfolder `./optimized/` secara default adalah pagar pengaman non-destruktif yang sangat baik untuk aset proyek.
- Pembagian ruang makro (split preview besar di kiri + kolom parameter kompresi di kanan + antrean batch di bawah) mengikuti pola familiar Squoosh / ImageOptim.

### Temuan Red-Team & kelemahan kritis
1. `[Critical]` **Pembunuh NFR installer `< 25 MB` & mimpi buruk build Windows (Tauri/Rust feasibility fail):** Membundel pipeline kompresi gambar penuh secara offline native di dalam binary Tauri — **`libwebp` (WebP) + `rav1e`/`libaom` (AVIF) + `mozjpeg-sys` (C + NASM) + `imagequant`/`oxipng` (PNG palette) + `resvg`/font renderer (Watermark text/SVG)** — secara langsung **menghancurkan NFR ukuran NSIS installer `< 25 MB`** (`PRD §6`) dengan tambahan `8–16 MB` binary terkompilasi, memperumit toolchain build MSVC/NASM di Windows, dan berpotensi memicu lonjakan RAM `> 500 MB` + 100% CPU saat meng-encode batch AVIF `2400×1350` di dalam proses shell aplikasi utama! Utilitas ini sama sekali bukan inti dari *local PHP/Node/AI server environment* — jika diinginkan, seharusnya menjadi **optional downloadable binary/plugin** (v2.0), bukan ditanam permanen di installer v1.0.
2. `[Critical]` **Kanvas "Split Visual Diff" palsu — cuma 2 kotak teks putih kosong (`29476`):** `Before Mock Frame` (`29480`, `288.5×420px`) dan `After Mock Frame` (`29486`, `288.5×420px`) sama sekali **tidak menampilkan sampel gambar, tidak ada pola kotak-kotak alpha transparency (checkerboard), tidak ada kontrol zoom (`- / 100% / + / Fit`), dan tidak ada pegangan drag (`↔`)** pada `Diff Divider Handle` (`29482`, hanya garis biru `2px`!). Keduanya cuma kotak putih kosong berisi paragraf spesifikasi (*"Lossless 24-bit RGBA bitmap · 2,458,112 bytes..."* vs *"Optimized WebP Q82 · Visual PSNR 42.8 dB..."*). Ini wireframe mentah yang menyamar sebagai desain hi-fi.
3. `[Critical]` **Kontrol parameter 100% statis (bukan input/slider nyata) & kontradiksi jumlah file (`4 files` vs `3 baris`):**
   - `Quality Slider Box` (`29500`): `QL Track` (`29504`) + `QL Bar Fill` (`29505`) **tidak memiliki thumb/knob slider**, sementara `Lossless: OFF · Encoder effort: 4/6 · Strip EXIF: ON` (`29506`) hanyalah satu string teks mati tanpa toggle atau stepper!
   - `Resize & Watermark Card` (`29507`): nol input angka width/height, nol toggle lock rasio aspek, nol file-picker/posisi/opasitas watermark — seluruhnya hanya 2 baris teks statis!
   - **Kontradiksi data:** Tombol `Btn Export Batch` (`29468`) berlabel **`Export batch (4 files)`** dan `QT Title` (`29516`) menulis **`Batch Queue (4 images · 6.84 MB -> 1.62 MB · -76.3% total reduction)`**, padahal tabel hanya memuat **3 baris** (`2.40 + 1.82 + 2.62 = 6.84 MB`; `610 + 420 + 590 = 1.62 MB`)! File ke-4 tidak ada.
4. `[High]` **Nol error handling, progress encoding & kontrol baris di `Batch Queue` (`29514`):** Tidak ada progress bar saat encoding AVIF yang lambat, tidak ada tombol `Cancel` atau hapus item (`×`), tidak ada state error untuk file korup / format tak didukung (`HEIC`, `TIFF`, `RAW`) / izin folder `./optimized/` ditolak / file output lebih besar dari input (sering terjadi pada PNG atau WebP Q95), dan tidak ada status *overwrite warning* jika file bernama sama sudah ada di `./optimized/`.
5. `[Medium]` **Cacat warisan Drawer Shell & ruang mati vertikal:** Mewarisi potongan sidebar `144px` (`Helper: Daemon a`), konflik `Ctrl+K` (`28605`), 3 kebocoran fill `#D9D9D9` (`28599`, `28615`, `28616`), duplikasi item `Image Compress Studio` di rail kiri (`Favorites` tidak aktif, `Images & QR` aktif), serta ruang kosong putih `~225px` di bagian bawah `Compression Controls Panel` (`29489`).

### Opini jujur panel (Red-Team critique)
- **UI/UX & Visual Craft:** Dari semua layar Wave 9, kanvas Before/After yang isinya cuma dua kotak teks putih kosong adalah yang paling tampak "belum selesai". Pengguna Squoosh menilai kualitas WebP/AVIF dari *artifact visual* di tepi teks dan gradien — mustahil mendesain pengalaman itu dengan paragraf `"Visual PSNR 42.8 dB"`.
- **Produk, Implementasi & QA:** Ini adalah contoh buku teks *feature creep* yang menabrak langsung NFR `< 25 MB` installer MyEnv. Developer sudah punya Squoosh (browser) atau Sharp/Vite image plugin di proyeknya; memaksakan encoder C/Rust/NASM raksasa ke dalam shell Tauri v1.0 menciptakan biaya maintenance tinggi dengan nilai diferensiasi rendah.

### Rekomendasi aksi konkret
1. **Keputusan utama (`CUT / MERGE` dari v1.0 core):** Keluarkan `Image Compression & WebP/AVIF Studio` dari binary inti v1.0 agar NFR installer `< 25 MB` dan waktu build Windows terjaga. Pindahkan ke **Roadmap v2.0 (Open Plugin Market)** atau mekanisme **on-demand downloadable CLI (`cwebp`/`avifenc`)** terpisah dari shell Tauri.
2. **Jika Engineering Owner tetap memerintahkan masuk v1.0 (syarat rework wajib):**
   - Ganti kotak teks putih `29480`/`29486` dengan contoh gambar nyata + latar checkerboard alpha + handle drag `↔` bulat + toolbar zoom (`50% / 100% / 200% / Fit`).
   - Bangun kontrol interaktif riil untuk Slider (dengan thumb + input angka), toggle `Lossless` & `Strip EXIF`, input `Max width`/`Height` + lock aspect, dan hapus fitur `Watermark` dari v1.0 agar bebas dependency font/SVG rasterizer.
   - Samakan hitungan batch (`3 images` vs `4 images`), tambahkan state `Encoding...`, `Cancel`, `Error`, dan `Larger than original` di `Batch Queue`.

---

## Screen 64 — `64 Developer Toolbox - WebSocket/SSE, Chmod & Ed25519 Key/Token Studio (Light)`

- **Frame ID:** `28731`
- **Dimensi:** `1440×900` (`x=3040, y=15680`)
- **Mode:** Architectural Light (+ Hybrid Neutral Graphite Dark Frame Well `mode2`)
- **Posisi Kanvas:** Row 17 / Wave 9 — Developer Toolbox Power Suite
- **Skor 6 Pilar:**
  - Visual Craft & Density: **`4.0`**
  - UX & Cognitive Load: **`3.0`**
  - Token & Component Hygiene: **`4.0`**
  - PRD & Flow Alignment: **`4.5`**
  - Frontend / Tauri Feasibility: **`4.5`**
  - Edge Cases & Destructive Safety: **`2.5`**
  - **Rata-Rata:** **`3.8 / 10.0`**
- **Verdict Gate:** **`REWORK`**

### Yang sudah kuat
- Keterhubungan kontekstual dengan ekosistem MyEnv nyata: endpoint uji langsung menunjuk ke **Laravel Reverb** (`wss://shop.test/app/myenv-reverb-key?...`), serta jembatan integrasi `Apply in Servers SFTP >` (`29569`) dan `Save to Servers SSH Vault (DPAPI)` (`29584`).
- `TB64 WS Frame Well` (`29545`) memanfaatkan Hybrid Graphite Dark (`mode2`) dengan pemisahan warna arah pesan (`<- RECV` emerald, `-> SEND` sky blue, `<- PING` muted) yang mudah dibaca.

### Temuan Red-Team & kelemahan kritis
1. `[Critical]` **FRANKEN-STUDIO — 3 tool tak berkaitan dipaksa hidup di 1 layar sekaligus (`29314`):** Di `Toolbox Tool Rail` (`29260`), **hanya `WebSocket / SSE Tester` yang terpilih aktif**, tetapi kanvas kanan (`29314`) menumpuk tiga aplikasi mini sekaligus:
   - Atas (`29530`, `268px`): **`WebSocket & SSE Live Inspector`**
   - Bawah Kiri (`29556`, `511.5×536px`): **`Chmod Permission Calculator`**
   - Bawah Kanan (`29571`, `511.5×536px`): **`Ed25519 SSH Key & Token Studio`**
   Tidak ada workflow nyata di mana developer men-debug event Reverb WebSocket, menghitung octal `chmod`, dan membangkitkan SSH keypair + `APP_KEY` + UUID v7 di layar yang sama pada detik yang sama. Mengklik `FavCard/WebSocket`, `FavCard/KeygenStudio`, maupun `ToolCard/Chmod` dari `62` semua mendarat di Franken-Studio ini sambil menyalakan indikator `WebSocket / SSE Tester` di rail kiri!
2. `[Critical]` **Footgun keamanan fatal pada perintah Chmod default (`29568`) + Checkbox ASCII palsu (`29561`):**
   - `Chm Cmd T` (`29568`) memajang perintah default **`chmod -R 0755 /var/www/shop/current`**! Menjalankan `chmod -R 0755` secara rekursif pada root proyek Laravel akan **mengubah `.env` dari `0600` menjadi `0755` (rahasia produksi terbuka *world-readable* dan seluruh file `.php` menjadi *executable*!)** — ini pelanggaran keamanan parah yang ditanam langsung di salinan UI.
   - `Chmod Matrix Box` (`29561`) tidak memakai komponen Checkbox sungguhan; seluruh matriks izin hanyalah **3 baris teks ASCII polos** (`Owner (7)   [x] Read (4)   [x] Write (2)   [x] Execute (1)` dan `[ ] Write (0)`)! Baris `Presets: 0600 (.env) | 0644 (files) | 0755 (dirs) | 0775 (storage/)` (`29566`) juga cuma satu string statis, bukan pill yang bisa diklik.
3. `[Critical]` **WebSocket Inspector tergencet jadi `110px` (4 baris), sementara 2 kartu bawah memiliki `~300px` gurun putih kosong:**
   - Akibat berbagi ruang vertikal, `TB64 WS Frame Well` (`29545`) hanya bertinggi **`110px`** — memuat tepat 4 baris frame! Dibandingkan Hoppscotch atau Postman, alat ini kehilangan hal paling esensial: **Headers / Auth Bearer Token** (wajib untuk private channel & SSE terautentikasi), **JSON payload formatter/inspector**, tombol **Clear / Pause / Filter / Export**, toggle **Auto-reconnect**, dan composer multi-baris (bukan input 1-baris `32px` `29551`).
   - Sebaliknya, `Chmod Calculator Card` (`29556`) dan `Ed25519 Key & Token Card` (`29571`) ditarik ke tinggi **`536px`** dengan `space-between`, meninggalkan **jurang ruang putih kosong ~300px** di tengah kedua kartu!
4. `[High]` **Ed25519 Key & Token Studio tak bisa dipakai nyata (`29571`):**
   - **Nol tombol `Copy`** di sebelah `Public Key` (`29577`), `Fingerprint` (`29578`), `Laravel APP_KEY` (`29579`), maupun `UUID v7` (`29580`) — keempat output berbeda domain tersebut ditumpuk dalam satu kotak abu-abu polos (`29576`).
   - **Private Key hilang total:** Tidak ada tampilan masked private key, tidak ada tombol download `.pem`/OpenSSH, tidak ada input *Passphrase*, tidak ada pemilih algoritma (`Ed25519` vs `RSA-4096` yang dijanjikan `PRD §4.9`), dan komentar key `myenv@win11` di-hardcode.
   - Tombol `Save to Servers SSH Vault (DPAPI)` (`29584`) melompat ke **Franken-Modal `60`** (`26558`), dan `Btn Regen Key` (`29582`) mati tanpa peringatan sebelum menimpa keypair baru yang belum disimpan.
5. `[Medium]` **Cacat warisan Drawer Shell & kebocoran `#D9D9D9`:** Mewarisi potongan sidebar `144px` (`Helper: Daemon a`), konflik `Ctrl+K` (`29247`), serta 3 kebocoran fill `#D9D9D9` (`29241`, `29257`, `29258`).

### Opini jujur panel (Red-Team critique)
- **UI/UX & Visual Craft:** Skor terendah di seluruh Klaster 5 (`3.8/10.0`). Checkbox teks `[x]`/`[ ]`, jurang putih `300px` di dua kartu bawah, dan log WebSocket `110px` membuat layar ini terasa seperti *dump wireframe* terburu-buru, bukan standar *precision engineering workstation* yang dijanjikan `DESAIN.md`.
- **Produk, Implementasi & QA:** Menyajikan `chmod -R 0755 /var/www/shop/current` berdampingan dengan tombol `Apply in Servers SFTP >` adalah kerentanan keamanan nyata di tangan junior developer. Wajib dibongkar total menjadi 3 layar utilitas mandiri yang utuh atau memindahkan Chmod langsung sebagai modal kontekstual di SFTP (`57`) dan Keygen langsung ke `SSH Keys Vault` (`60C`).

### Rekomendasi aksi konkret
1. **Bongkar Franken-Studio `64` — pisahkan 3 tool secara tegas:**
   - **`64A WebSocket & SSE Live Inspector` (full workspace):** Alokasikan 60%+ tinggi untuk live frame log + detail inspector JSON di kanan, tambahkan tab `Headers / Auth / Params`, kontrol `Pause / Clear / Filter / Reconnect`, dan composer JSON multi-baris.
   - **Pindahkan `Chmod Calculator` ke popover/modal kontekstual di SFTP (`57`)** (atau layar terpisah) dengan **komponen Checkbox DS nyata**, preset pill klik-aktif, pemisahan tegas **`File (0644 / 0600)` vs `Directory (0755)`**, dan **hapus flag `-R` sebagai default** (wajibkan peringatan keras bila user mencentang *Apply recursively* agar tidak merusak `.env`).
   - **Integrasikan `Ed25519 / RSA Keygen` langsung ke `SSH Keys Vault Manager (DPAPI)`** (dan pisahkan generator `APP_KEY` / `UUID v7` ke utilitas *Crypto & Token Generator* terpisah), lengkap dengan tombol `Copy` per baris, pemilih algoritma, field `Comment` & `Passphrase`, serta alur simpan bernama langsung ke DPAPI Vault.
2. Bersihkan 3 kebocoran fill `#D9D9D9` (`29241`, `29257`, `29258`) dan seragamkan shell dengan keputusan perbaikan Screen `62`.

---

## Ringkasan prioritas remediasi Klaster 5 sebelum handoff ke engineering

| Prioritas | Cakupan | Aksi wajib sebelum Fase 2 implementasi |
| :---: | :--- | :--- |
| **P0 (Blocker Scope & NFR)** | `63`, `61`, `62` | **CUT / MERGE** `63` (Image WebP/AVIF Studio — jaga NFR installer `< 25 MB`) & `61` (duplikat Dark Mode); pangkas katalog Toolbox v1.0 dari 32 ke `10–12` utilitas inti dengan shell penuh (bukan drawer `90%` pemotong sidebar). |
| **P0 (Blocker Production Safety)** | `56`, `57`, `58`, `59`, `60`, `64` | Hapus anti-pattern `root@` & default `chmod -R 0755 /var/www/shop/current`; wajibkan modal **Typed-Hostname Confirm** pada Deploy/Rollback/Reboot/Restart daemon Production; tambahkan state **TOFU Prompt & MITM Host Key Changed**; ganti masked raw Monaco `.env` menjadi *Key-Value Masked Inspector* aman. |
| **P1 (Blocker IA & Handoff)** | `59`, `60`, `64` | Pecah **Franken-Modal `60`** (3 dialog mandiri: Deploy Stream, Add SSH Server dengan input `Port` & `User` terpisah, SSH Keys Vault), pecah **Franken-Studio `64`** (WebSocket full-height, Chmod checkbox DS nyata, Keygen lengkap dengan Copy/Passphrase), dan luruskan 4 tab kanan `59` (termasuk mendesain tab `Logs` yang hilang). |
| **P1 (Layout & Responsiveness)** | `56`, `57`, `58` | Tambahkan auto-collapse/drawer untuk `Server Inventory Rail` (`236px`) agar tab `Terminal & Files` dan viewport `960px` tidak klaustrofobik; samakan tinggi `Metric Net Card` (`82px` -> `88px` seragam); ubah `Floating Deploy Card` menjadi docked strip sinkron host. |
| **P2 (Token, A11y & Prototype Hygiene)** | `56`–`64` | Bersihkan 2 trigger bentrok `Titlebar/ThemeToggle` (`dest: 24008`) di `56`/`58`/`59`/`60`; ganti ikon `Moon` -> `Sun` di Dark Mode; tambah token `--bg-code-well: #0D1117`; perbaiki 9 kebocoran `#D9D9D9` di `62`/`63`/`64`; ubah aksi teks `16px` di `59` ke tombol `>= 28px`; pisahkan shortcut `Ctrl+K` Toolbox Search ke `/` atau `Ctrl+F`. |
