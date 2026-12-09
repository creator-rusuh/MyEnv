# Red-Team Visual & Structural Review — Stack, Debug, Onboarding, Tray & Core Modals (Screens 11–23 & 38–42)

**Reviewer:** Olivia (Senior UI/UX & Design Systems Co-Designer — Red-Team Audit Mode) · Disintesis oleh Atlas  
**Sumber Inspeksi:** [design/MyEnv-UI.figcraft](../../design/MyEnv-UI.figcraft) (`figcraft_figcraft-live`, 100% read-only visual `screenshot` + `get_node`/`design_context` untuk seluruh 18 layar) · Cross-checked terhadap [docs/PRD.md](../PRD.md), [docs/DESAIN.md](../DESAIN.md), [docs/USER_FLOW.md](../USER_FLOW.md), dan [design/README.md](../../design/README.md)  
**Benchmark Kompetitor:** Linear, Raycast, Warp, TablePlus, EnvKit, DataGrip, Laravel Herd, Laragon, Mailpit, LaraDumps, VS Code  

---

## Ringkasan Eksekutif & Scorecard (18 Layar: `11`–`23` & `38`–`42`)

* **Skor Rata-Rata Gabungan (18 Layar):** **`5.8 / 10.0`** (Bagian 2A `11`–`19`: **`5.9`** · Bagian 2B `20`–`23`, `38`–`42`: **`5.7`**)
* **Distribusi Verdict Gate:** `0 SHIP` · **`3 POLISH`** (`14`, `21`, `22`) · **`12 REWORK`** (`11`, `12`, `15`, `16`, `17`, `18`, `20`, `23`, `38`, `40`, `41`, `42`) · **`3 CUT / MERGE`** (`13`, `19`, `39`)

| Screen | Frame ID | Vis | UX | DS | PRD | FE | QA | Avg | Verdict | Top Red-Team Issue |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| `11 Services (Light)` | `6697` | 6.2 | 5.8 | 5.5 | 5.5 | 7.8 | 5.5 | **6.1** | `REWORK` | 12 kartu seragam tanpa hierarki aksi (`Stop`=`Start`=`Install`), hanya `PHP` punya tombol `Config`, 5 engine DB Wave 8 absen |
| `12 Databases (Light)` | `7181` | 6.5 | 5.5 | 5.2 | 6.2 | 7.2 | 6.5 | **6.2** | `REWORK` | Kartu `Users · 3` menduplikasi tab `Users & Access (3)`; 9-engine rail tanpa `VendorTile/*`; nama layer basi & tanpa search DB |
| `13 Tools & Binaries (Light)` | `7665` | 6.0 | 4.5 | 5.0 | 4.8 | 6.5 | 5.2 | **5.3** | `CUT / MERGE` | Skizofrenia navigasi: 3 pintu masuk Toolbox + tab `Utility Gallery (32)` bentrok rail lokal; `PATH` & `Public sharing` salah rumah |
| `14 Logs (Light)` | `8641` | 7.8 | 7.2 | 7.0 | 7.8 | 7.0 | 6.2 | **7.2** | `POLISH` | Console well solid, namun `11px` mono + gutter nomor baris tidak fixed (`9–15px`), tanpa Pause/Regex, `Clear file` rawan misclick |
| `15 Dumps & Debug Inspector (Light)` | `9125` | 7.2 | 5.2 | 5.8 | 5.8 | 5.5 | 6.0 | **5.9** | `REWORK` | Tanpa search, tanpa Pause, tanpa request grouping; `api.test` bocor saat filter `shop.test`; `EXPLAIN` & `Order::with()` tidak realistis |
| `16 Mailpit (Light)` | `9609` | 7.4 | 6.2 | 4.8 | 3.8 | 4.5 | 5.5 | **5.4** | `REWORK` | Kontradiksi arsitektur total: PRD/DESAIN minta `iframe :8025` tapi UI desain custom client; ikon masih monogram teks `"M"` |
| `17 Cron & Scheduled Tasks (Light)` | `10516` | 6.0 | 6.0 | 5.2 | 5.5 | 6.5 | 4.5 | **5.6** | `REWORK` | Copy bahaya: klaim Cron jalan via privileged Helper Daemon (risiko LPE!); 40% ruang kosong, tanpa run-output well, tanpa state `Failed` |
| `18 AI & MCP Hub (Light)` | `11000` | 6.2 | 5.5 | 5.0 | 6.2 | 7.2 | 5.8 | **6.0** | `REWORK` | 26 tool tanpa search, tanpa toggle `Enabled`, policy pill tanpa chevron; `Connected clients` duplikat tab `36`; token chip kopong `794px` |
| `19 Settings (Light)` | `11484` | 6.2 | 5.0 | 4.5 | 5.2 | 7.8 | 5.0 | **5.6** | `CUT / MERGE` | Duplikat `HTTPS`/`DNS` milik `Network`, split artifisial dengan `37`, logo MyEnv jadi ikon hamburger `≡`, copy basi `"Polar Light"` |
| `20 Onboarding - Step 1 Privilege & Import (Light)` | `12382` | 7.4 | 6.2 | 5.8 | 6.5 | 5.5 | 6.0 | **6.2** | `REWORK` | Dual conflicting `onClick` (`#13785`), nol native window chrome Tauri, UAC/HMAC jargon shock, ghost `opacity:0` back button (`#13713`) |
| `38 Onboarding - Step 2 Stack Preset & Import Preview (Light)` | `20024` | 5.8 | 5.2 | 4.0 | 5.4 | 5.0 | 4.5 | **5.0** | `REWORK` | Drift parah vs Wave 1: teks kasar `(Selected)` tanpa radio/ikon, +1px height shift (`99px` vs `98px`), zombie `Onb1`/`Btn Back Disabled`, Laragon preview bocor |
| `39 Onboarding - Step 3 Directories & Portable Mode (Light)` | `20100` | 6.0 | 5.0 | 4.2 | 4.8 | 4.5 | 4.2 | **4.8** | `CUT / MERGE` | Paradoks arsitektur Portable Mode pasca-Helper Daemon + promosi berbahaya "cloud sync" untuk DB aktif; layar 1-fungsi penuh dead void |
| `40 Onboarding - Step 4 Install Stack, SHA-256 & Local CA (Light)` | `20176` | 6.8 | 4.8 | 5.2 | 5.6 | 4.5 | 4.0 | **5.2** | `REWORK` | CTA `Continue` aktif penuh & `< Back` clickable saat MySQL masih `74%`; Redis & Mailpit hilang dari daftar paket; nol retry/cancel/proxy recovery |
| `21 Onboarding - Step 5 First Site (Light)` | `12383` | 8.0 | 6.8 | 6.2 | 6.8 | 6.5 | 6.0 | **6.7** | `POLISH` | Domain `hello.test` terkunci tanpa input nama proyek; `Btn Back Step 5` (`#13788`) bentrok 2 `onClick`; Node/Vite ditawarkan padahal preset hanya PHP |
| `22 Service Detail - PHP Config Editor (Light)` | `12384` | 8.2 | 7.0 | 7.4 | 7.2 | 7.6 | 6.6 | **7.3** | `POLISH` | Tidak ada inline PHP version switcher (`8.4`/`8.3`/`8.2`), Visual Form cuma 4 direktif (tanpa `post_max_size`), Monaco tanpa `Ctrl+F`/Raw-only |
| `23 Modern System Tray Popover (280x440)` | `12784` | 6.6 | 5.8 | 4.2 | 6.4 | 6.0 | 5.0 | **5.7** | `REWORK` | 4 `MiniTile/*` manual dgn hardcoded `#FFFFFF` stroke & `#D9D9D9` fill; target klik mikro (`28×16px` switch, `4px` gap `Stop all` vs `Quit`); nol kontrol per-service |
| `41 Modal - New Project & Site Creator (Light)` | `20315` | 7.0 | 5.8 | 5.6 | 6.2 | 6.2 | 4.8 | **5.9** | `REWORK` | Provision options (`#20768`) cuma teks `✓` statis (bukan checkbox/pilihan DB); hilang field folder path, tombol `×`, WordPress/PHP starter, & validasi |
| `42 Modal - Database Snapshots & Destructive Confirm (Light)` | `20776` | 5.5 | 4.2 | 4.8 | 5.8 | 4.0 | 3.8 | **4.7** | `REWORK` | **Franken-Modal:** merender 2 modal terpisah berdampingan di atas 1 scrim; nol guard Read-Only Replica (`AC-DB-01`); kontras disabled rusak; `Restore` tanpa confirm |

---

## Ringkasan Pola Sistemik Lintas 18 Layar

1. **Zero Component Reuse pada Kanvas Konten (`DS Debt` Kronis):** Audit `design_context` & `get_node` atas ke-18 layar membuktikan **0% komponen UI kontrol dari `Component State Matrix` yang di-instantiate di area konten**. Setiap tombol, pill, toggle switch, input, tab, dan modal adalah `FRAME` manual yang terlepas (*detached*).
2. **Kegagalan Kontras Non-Teks WCAG 2.2 SC 1.4.11 pada Toggle Switch `OFF`:** Pada `17` (`Switch 4 Off` `12095`) dan `19` (`Switch/ReduceMotion Off` `12347`), track `#F1F5F9` + border `#DBE4EE` di atas `#FFFFFF` menghasilkan kontras **`1.09:1` / `1.27:1`** — jauh di bawah syarat minimum **`3.0:1`** WCAG 2.2 SC 1.4.11.
3. **Wave 1–2 vs Wave 6–7 Wizard Drift & Wabah Duplicate `onClick`:** Layar `20` & `21` (Wave 1–2) memiliki kualitas visual jauh lebih rapi daripada `38`, `39`, `40` (Wave 6–7) yang menempelkan teks kasar `(Selected)`, mengalami layout shift `+1px` (`strokesIncluded`), dan menyisakan nama layer zombie (`Onb1*`, `Btn Back Disabled`). Seluruh **5 dari 5** layar onboarding juga memiliki interaksi `onClick` duplikat yang saling bertabrakan (`#13785`, `#20098`, `#20097`, `#20174`, `#20173`, `#20250`, `#20249`, `#13788`).
4. **Fragmentasi IA Lintas Wave & Franken-Modal:** `13 Tools`, `12 Databases`, dan `19 Settings` menyimpan duplikasi modul dari Wave 6–9 (`Public sharing`, `HTTPS/DNS`, `Users · 3`, 3 pintu masuk Toolbox). Sementara `42` merender 2 dialog independen sekaligus di atas satu scrim.
5. **Kelelahan Template (*White-Box Fatigue*) & Tipografi `11px` Mono:** Enam layar (`11`, `12`, `13`, `17`, `18`, `19`) mengulang kartu putih identik dengan ruang mati bawah `150px–330px`, `13` & `19` mengunci lebar `840px` menyisakan right gutter `~120px`, dan `11px` `JetBrains Mono` terlalu sempit untuk log/SQL/path Windows.

---

# Bagian A — Stack, Debug, Automation, AI & Settings (Screens `11`–`19`)

## Screen 11 — 11 Services (Light)

* **Frame ID:** `6697` · **Dimensi:** `1440×900` (`Services Canvas` `6853`: `1220×816`) · **Mode:** Architectural Light · **Row / Wave:** Row 4 (Core + Wave 7 `VendorTile/*`)
* **Skor 6 Pilar:** Visual `6.2` · UX `5.8` · DS `5.5` · PRD `5.5` · FE `7.8` · QA `5.5` · **Rata-Rata: `6.1 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Seluruh 12 kartu katalog (`Services Grid Row 1–4`, ID `8218`–`8221`) sudah memakai `INSTANCE` dari `VendorTile/*`, memberikan identitas visual jauh lebih rapi dibanding teks monogram generik.
* Penandaan eksplisit platform Windows (`WSL only` pada `SvcCard/FrankenPHP` `8261`, dan `(Win build)` pada `SvcCard/Redis` `8320`) langsung mencegah ekspektasi keliru developer Windows sebelum mengunduh binary.
* Baris ringkasan `6 running · 2 ready · 24 available` (`Catalog Summary Text`, ID `8208`) memberi orientasi cepat status stack.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Ketimpangan Affordance Drill-Down & Hierarki Tombol Datar:** Dari 12 kartu di grid, **hanya `SvcCard/PHP` (`8275`, `PHP Card Actions` `19458`)** yang menampilkan tombol `Config` (`Btn Config PHP`, `19459`). Seluruh service aktif lain (`Nginx` `8222`, `MySQL` `8290`, `PostgreSQL` `8305`, `Redis` `8320`, `Mailpit` `8335`, `MongoDB` `8365`) hanya punya 1 tombol tunggal (`Stop` / `Start`), tanpa pintu masuk visual ke 5-tab Service Detail (`Service | Versions | Config | Extensions | Logs`). Tombol `Stop` (`8235`, `8288`, `8303`, `8318`, `8333`, `8348`), `Start` (`8378`), `Manage` (`8363`), dan `Install...` (`8247`, `8259`, `8390`) semuanya memakai gaya outline putih identik—melanggar `DESAIN.md` §2.2 yang menetapkan `--status-error` untuk tombol `Stop`.
* **[Critical] Katalog & Rail Tertinggal dari PRD v1.3 / Wave 8:** Toolbar mengklaim `All statuses (32)` (`8211`), bertentangan dengan `PRD.md` §5 (`~36 Modul Built-in + 9 Database Engines`). Pada `Services Inner Rail` (`8149`) grup `Databases & cache` (`8179`), lima engine Wave 8 (**MariaDB, SQL Server, Qdrant, ClickHouse, Neo4j**) tidak ada sama sekali, sementara di Screen `12 Databases` engine-engine tersebut sudah berstatus Running/Ready.
* **[High] Card-Grid Fatigue & Urutan Visual Kacau:** Enam service yang sedang berjalan bercampur acak dengan service belum terpasang (`Apache`, `Caddy`) dan bahkan **`SvcCard/FrankenPHP` (`8261`, `Native Win N/A`)** menduduki slot premium Baris 2 Kolom 1 di atas `PHP`, `MySQL`, dan `PostgreSQL`. Kartu `8261` juga melanggar aturan `USER_FLOW.md` (*"rendered at `45%` disabled opacity"*): tetap opacity `100%` hanya berganti fill ke `#F1F5F9` dengan tombol `Unavailable` putih solid (`8273`).
* **[High] Redundansi Filter Kategori Ganda:** `Services Inner Rail` (`8149`) di kiri sudah menampilkan 4 grup kategori plus `Input Filter Services` (`8151`), tetapi `Services Catalog Toolbar` (`8202`) di kanan mengulang dropdown `Select Category Filter` (`8214`, `"All categories"`).
* **[High] Kebersihan Token, Layer & Ikon Tidak Konsisten:** 0% kontrol UI memakai master dari `Component State Matrix`; pada `SvcCard/PHP` (`19458`), `Btn Config PHP` (`19459`) memakai `VariableID:8` (`#0F17291A`) sedangkan `Btn Stop` (`8288`) di sebelahnya memakai `VariableID:7` (`#DBE4EE`); tiga item rail (`Rail/Python` `19452`, `Rail/Meilisearch` `19454`, `Rail/LlamaCpp` `19456`) tingginya `26px` meleset `2px` dari saudara `28px` dengan nama layer warisan (`Rail/OtherRuntimes` `8177` isinya `"Go"`, `Rail/MongoMeili` `8190` isinya `"MongoDB"`); `VendorTile/PHP` (`19293`) masih memakai teks `Geist 11px` `"php"` alih-alih kurva SVG murni.
* **[Medium] Ruang Mati Bawah & Absennya Telemetri:** Area di bawah `Services Grid Row 4` (`8221`) menyisakan `~200px` ruang kosong tanpa indikator scroll untuk 20 service lain, tanpa badge jumlah versi terpasang, konsumsi RAM/CPU, atau status konflik port.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Contoh klasik **card-grid fatigue**: memaksa 32 service ke dalam 12 kartu seragam berukuran sama persis membuat mata gagal membedakan daemon kritis yang sedang menyala dari katalog instalasi yang belum pernah disentuh atau binary yang tidak tersedia di Windows.
* **Catatan Produk / Implementasi / QA:** Tombol `Stop` pada `MySQL` (`8303`) atau `Nginx` (`8235`) tidak memberi petunjuk dampak (*"4 sites depend on Nginx"*), tidak menampilkan state `Downloading (SHA-256)` maupun `Port conflict`, serta status `MongoDB` (`Ready` di `11` vs `Running :27017 RS-3` di `12`) saling bertentangan.

### Rekomendasi Aksi Konkret
1. **Pisahkan Seksi *Installed & Running* (di atas, compact horizontal rows dengan RAM/CPU, versi terpasang, `Config` + `Logs` + `Stop` soft-red) dari *Available Catalog* (di bawah, grid sekunder dengan `Install` cyan),** lalu dorong `WSL only / Unavailable` ke paling bawah dengan `opacity: 0.5`.
2. **Hapus `Select Category Filter` (`8214`) di toolbar kanan** (jadikan rail kiri satu-satunya filter kategori yang sinkron dengan seluruh modul aktif).
3. **Instansiasi master `Button/*`, `Badge/*`, dan `Input/*`**, samakan border token `Btn Config` & `Btn Stop`, tampilkan `Manage / Config` di semua service terinstal, dan konversi teks `"php"` di `VendorTile/PHP` menjadi path SVG.

---

## Screen 12 — 12 Databases (Light)

* **Frame ID:** `7181` · **Dimensi:** `1440×900` (`Databases Canvas` `7337`: `1220×816`) · **Mode:** Architectural Light · **Row / Wave:** Row 4 (Wave 8 9-Engine Upgrade)
* **Skor 6 Pilar:** Visual `6.5` · UX `5.5` · DS `5.2` · PRD `6.2` · FE `7.2` · QA `6.5` · **Rata-Rata: `6.2 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Pemisahan tegas `MySQL 8.4 (:3306)` dan `MariaDB 11.4 (:3307)` pada `DB Engine Rail` (`22188`) dengan grup semantik memecahkan masalah klasik Laragon/XAMPP tanpa menambah 9 item ke sidebar utama.
* Badge **`Non-destructive lock active`** (`Badge/DataLock`, `8418`) dan jalur backup eksplisit `%LOCALAPPDATA%\MyEnv\backups\mysql` (`8438`) membangun rasa aman terhadap keselamatan `DataDir`.
* Setiap baris database (`8445`–`8502`) menampilkan jumlah snapshot dan ukuran terkompresi dengan akses 1-klik ke modal `Snapshots` (`42`).

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Duplikasi IA Fatal (`Users · 3` Card vs Tab `Users & Access (3)`):** `DB Workspace Tabs` (`22190`) sudah menyediakan tab `Users & Access (3)` (`22195`), namun tepat di bawah daftar database Tab 1 masih terpajang seluruh kartu **`Database Users Card`** (`8521`: `"Users · 3"`, `"+ Add user"`, 3 chip `8527`–`8533`)—sisa tempelan pra-Wave 8 yang menduplikasi CRUD user di dua tempat.
* **[High] Rail 9 Engine Padat Teks Tanpa Ikon `VendorTile/*` & Gaya Active Inkonsisten:** `DB Engine Rail` (`22188`, `228×780px`) menumpuk 9 engine teks polos **tanpa satu pun ikon `VendorTile/*`**; dot hijau status (`22204`) ternyata karakter Unicode `●` di dalam string mono; `RailDB/MySQL Active` (`22202`) memakai kotak border cyan 4-sisi (`#0284C7`) yang menyalahi pola bar tepi kiri `2px`; bagian bawah rail menyisakan ruang kosong `~180px` sebelum `+ Install engine` (`22231`).
* **[High] Ambiguitas Launcher & Nama Layer Basi Warisan Wave 1:** Keempat tombol `Engine Hero Actions` (`8422`: `Open DbGate`, `phpMyAdmin`, `External client ▾`, `Reload`) memiliki bobot visual putih flat identik; nama layer masih basi (`Btn Open phpMyAdmin` `8423` -> teks `"Open DbGate"`, `Btn Adminer` `8427` -> `"phpMyAdmin"`, `Btn TablePlus` `8429` -> `"External client ▾"`). Tombol `Open` (`8456`) di tiap baris DB juga ambigu membuka klien yang mana.
* **[High] Form `Create DB` Boros Ruang `813px`, Nol Search/Collation/Node Selector:** `Input New DB Name` (`8440`) membentang `813px` kosong tanpa kotak pencarian DB, tanpa pemilih `Charset / Collation`, tanpa kolom relasi site (`Linked: shop.test`), dan tanpa **Node Switcher** di header padahal `MySQL 8.4` sedang berjalan sebagai **`3-node` cluster** (`Primary writable` vs `Replica Read-only`).
* **[Medium] Inkonsistensi Status Lintas Layar & Ruang Kosong:** Status Running `MongoDB` & `MariaDB` bertentangan dengan `11 Services`, dan masih ada `~150px` ruang kosong bawah.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Dibanding **TablePlus** atau **DataGrip**, rail 9 engine tanpa ikon membuat pemindaian lambat, sementara kartu `Users · 3` yang tertinggal di Tab 1 terlihat jelas sebagai *merge conflict* lintas wave yang tidak dibersihkan.
* **Catatan Produk / Implementasi / QA:** Wajib memperjelas default launcher dan pemisah aksi per-node (Primary vs Replica) agar `AC-DB-01` (blokir `Create DB` di Replica dengan shortcut `Switch to Primary`) dapat diuji secara deterministik.

### Rekomendasi Aksi Konkret
1. **Hapus `Database Users Card` (`8521`) dari Tab 1** (pindahkan seluruh manajemen user ke Tab 3 `Users & Access`), lalu pakai ruang tersebut untuk kolom detail database (Site terkait, Collation, Jumlah Tabel, Ukuran, Last Snapshot).
2. **Tambahkan `20×20px` `VendorTile/*` mini icon** pada setiap baris `DB Engine Rail` (`22188`), ganti Unicode `●` dengan dot komponen sejajar kanan, seragamkan gaya active rail ke `2px` left-accent bar, dan tambahkan **Active Node Selector pill** (`Primary :3306 ▾`) di Hero Card.
3. **Refaktor `Create DB Form Row` (`8439`)** menjadi bar gabungan **Search databases (`flex-1`) + tombol primary `+ Create database`** (popover berisi Nama DB, Charset/Collation, target Node), perbaiki nama layer `8423`/`8427`/`8429`, dan beri aksen jelas pada `Open DbGate`.

---

## Screen 13 — 13 Tools & Binaries (Light)

* **Frame ID:** `7665` · **Dimensi:** `1440×900` (`Tools Canvas` `7821`: `1220×816`) · **Mode:** Architectural Light · **Row / Wave:** Row 4 (Wave 9 Dual-Entry Toolbox Upgrade)
* **Skor 6 Pilar:** Visual `6.0` · UX `4.5` · DS `5.0` · PRD `4.8` · FE `6.5` · QA `5.2` · **Rata-Rata: `5.3 / 10.0`**
* **Verdict Gate:** `CUT / MERGE`

### Yang Sudah Kuat
* Kartu **`Windows PATH Visual Editor`** (`8624`) dengan deteksi otomatis entri rusak (`03 C:\xampp\php` + badge `Path not found` + tombol `Remove`, `16101`) adalah fitur bernilai sangat tinggi bagi eks-pengguna Laragon/XAMPP.
* Penjelasan **`Xdebug on-demand`** (`8615`: routing `XDEBUG_TRIGGER` ke pool FastCGI `:9100`) dan dukungan **`PIE`** (`8604`) tepat sasaran untuk developer PHP modern.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Skizofrenia Navigasi & Tumpang Tindih Total dengan Wave 9 `62 Toolbox Gallery`:** Di satu layar `1440×900`, muncul **3 pintu masuk berbeda ke Developer Toolbox**: (1) tombol global `Toolbox Ctrl+Shift+T` di `App/PageHeader`, (2) **`Toolbox Callout Card`** (`8575`, `228×126px`) di rail kiri, dan (3) tab **`Utility Gallery (32)`** (`25022`) di dalam `Tools Detail Pane` (`8582`)! Menaruh tab `Utility Gallery (32)` di pane kanan yang ternyata meledak membuka Slide-Over Drawer `62` di atas Dashboard melanggar mental model navigasi tab secara brutal.
* **[Critical] IA Kacau & Duplikasi Modul Lintas Aplikasi:** Item aktif kiri adalah **`Composer & PIE`** (`8541`), tetapi halamannya justru merender penuh **`Windows PATH Visual Editor`** (`8624`) dan 6 shim chips (padahal `CLI shims & binaries` `8549` dan `Environment (PATH)` `8564` punya menu sendiri di rail kiri!). **`Public sharing`** (`8556`) 100% menduplikasi `Network -> Tunnels (33)`, dan **`Xdebug on-demand`** (`8615`) seharusnya hidup di `Services -> PHP -> Extensions (22)`.
* **[High] Layout Timpang (`840px` Hardcoded) & Duplikasi Ikon:** `Tools Detail Pane` (`8582`) dikunci `840px` di kanvas `1220px` (menyisakan margin kanan kosong `~120px`), dan ikon `VendorTile/Composer` (`19324` & `19343`) muncul dua kali dalam jarak `60px`.
* **[High] Ergonomi & Keamanan Windows PATH Editor:** `+ Add path  ·  Open sysdm.cpl >` (`8627`) adalah satu node teks tunggal gabungan; tombol `Up` (`16086`, `33×24px`) dan `Down` (`16088`, `48×24px`) terlalu mikro; dan **tidak membedakan `User PATH` vs `System PATH`** (menulis System PATH butuh elevasi, rawan batas karakter Windows, dan wajib backup PATH otomatis).
* **[Medium] Kebersihan Komponen:** 0 komponen ter-instantiate; `VendorTile/PHP` (`19346`) masih teks `"php"`.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Screen `13` adalah *junk drawer* tempat fitur yatim dilempar—tiga CTA menuju Toolbox 32, sub-nav kiri yang bocor ke tab pertama, dan gutter kanan timpang.
* **Catatan Produk / Implementasi / QA:** Wajib **`CUT / MERGE`**: potong total overlap dengan `62` Toolbox Drawer, `Network (33)`, dan `Services/PHP (22)`. Sisa fitur riilnya (`CLI Shims & .myenv Manager`, `Windows PATH`, `Composer/PIE`, `Config Backup`, `Laragon Importer`) jauh lebih kohesif sebagai halaman terfokus **`Environment & Shims`**.

### Rekomendasi Aksi Konkret
1. **CUT / MERGE seluruh overlap:** Hapus tab `Utility Gallery (32)` (`25022`) dan `Toolbox Callout Card` (`8575`); hapus `Public sharing` (`8556` -> `Network 33`); pindahkan `Xdebug on-demand` (`8615`) ke `Services -> PHP -> Extensions (22)`.
2. **Rapikan IA internal & fokuskan ke `.myenv` + `PATH`:** Pindahkan `Windows PATH Visual Editor` (`8624`) ke tab `Environment (PATH)` (`8564`) dengan pemisahan tegas **`User PATH` vs `System PATH (Helper)`**, tombol terpisah `+ Add path` dan `Open sysdm.cpl`, serta **`Export PATH backup`**.
3. **Hapus lebar fixed `840px`** pada `Tools Detail Pane` (`8582`) agar *fill* penuh, dan hapus duplikasi ikon `VendorTile/Composer` (`19324`).

---

## Screen 14 — 14 Logs (Light)

* **Frame ID:** `8641` · **Dimensi:** `1440×900` (`Logs Canvas` `8797`: `1220×816`) · **Mode:** Architectural Light + Hybrid Dark Code Well (`10134`, `mode2`) · **Row / Wave:** Row 5
* **Skor 6 Pilar:** Visual `7.8` · UX `7.2` · DS `7.0` · PRD `7.8` · FE `7.0` · QA `6.2` · **Rata-Rata: `7.2 / 10.0`**
* **Verdict Gate:** `POLISH`

### Yang Sudah Kuat
* **Eksekusi Hybrid Dark Code Well terbaik di klaster ini:** `Logs Dark Console Well` (`10134`, `896×772px`) memanfaatkan `variableModes: mode2` secara bersih dengan sorotan baris `[error]` (`#F871711A`) dan `[warn]` (`#FBBF241A`) yang tajam.
* Menampilkan path lengkap `%LOCALAPPDATA%\MyEnv\logs\nginx\error.log` (`10141`), ukuran file, hitungan `All 12 / Errors 3 / Warnings 2`, dan footer `Auto-scroll on · UTF-8 · CRLF` (`10238`).
* `VendorTile/Nginx` (`19446`) beradaptasi bersih ke permukaan gelap well (`#1E232C`).

### Temuan Red-Team & Kelemahan Kritis
* **[High] Tipografi `11px` Mono & Gutter Nomor Baris Tidak Terkunci:** Seluruh 12 baris log (`10173`–`10228`) memakai **`JetBrains Mono 11px`** (terlalu kecil untuk sesi debugging panjang di laptop Windows). Lebar nomor baris berubah-ubah antara `9px` (`10224`) dan `15px` (`10189`), dan box pesan `15px` tidak sejajar dengan timestamp `20px`—pada log `15,000+` baris kolom akan bergeser miring.
* **[High] Absennya Kontrol High-Volume Live Tail:** `Badge/LiveStream` (`10143`, `● Live`) hanya badge pasif **tanpa tombol `Pause / Resume stream`**; `Input Filter Lines` (`10159`) tanpa toggle **Regex (`.*`)** / **Match Case (`Aa`)**; keempat tombol ikon (`10146`, `10149`, `10152`, `10155`) `28×28px` tanpa tooltip, dan **`Btn Wrap Log` (`10149`) tidak menampilkan active state** padahal Line 06 & 11 sedang di-wrap.
* **[High] Risiko Misclick `Clear File` & Kunci File Windows (`OS Error 32`):** `Btn Clear File` (`10152`, ikon sampah netral) berdempetan `4px` antara `Wrap` dan `Reveal Explorer` tanpa pemisah/warna danger; `Btn Clear All Logs` (`10131`) tidak menyebutkan jumlah/ukuran file; dan belum ada spesifikasi penanganan Windows file lock saat `nginx.exe`/`mysqld.exe` aktif.
* **[Medium] Pohon Log Dangkal & Memecah `laravel.log`:** `Logs Tree Card` (`10093`) hanya menampilkan 3 service (dua file sama-sama bernama `"error.log"`, `10104` & `10114`), meninggalkan `~320px` ruang kosong, dan memaksa user pindah ke `Sites -> Logs` untuk melihat `laravel.log`. 0 komponen DS ter-instantiate.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Satu-satunya layar di Bagian 2A yang sudah dekat dengan standar `SHIP`. Hanya perlu polesan mikro ala Warp/VS Code (naikkan ke `12px`, `Pause` interaktif, active state `Wrap`, pemisahan tombol `Clear`, dan ikon mini pada pohon log).
* **Catatan Produk / Implementasi / QA:** Wajib implementasi **virtualized list** (`@tanstack/react-virtual`) + *ring buffer* (tail 5.000 baris + `Load older lines`), serta uji QA pembersihan log saat daemon Windows mengunci file handle.

### Rekomendasi Aksi Konkret
1. **Naikkan ukuran stream ke `JetBrains Mono 12px / 20px`** dan kunci lebar gutter nomor baris (`min-w-[44px] text-right tabular-nums`).
2. **Upgrade toolbar console:** Jadikan `● Live` (`10143`) toggle **`● Live (Pause)`**, tambahkan `Aa` & `.*` pada `10159`, beri active highlight pada `Btn Wrap Log` (`10149`), pisahkan `Btn Clear File` (`10152`) dengan divider + soft-red hover, dan tambahkan **`Jump to bottom`**.
3. **Tambahkan grup collapsible `App logs` (`shop.test/laravel.log`) dan `access.log` / `PostgreSQL` / `Redis`** di `Logs Tree Card` (`10093`) untuk mengisi ruang kosong `320px`.

---

## Screen 15 — 15 Dumps & Debug Inspector (Light)

* **Frame ID:** `9125` · **Dimensi:** `1440×900` (`Dumps Canvas` `9281`: `1220×816`) · **Mode:** Architectural Light + Hybrid Dark Inspector (`10338`, `mode2`) · **Row / Wave:** Row 5
* **Skor 6 Pilar:** Visual `7.2` · UX `5.2` · DS `5.8` · PRD `5.8` · FE `5.5` · QA `6.0` · **Rata-Rata: `5.9 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Split master-detail feed terang (`10269`) dan inspektor Hybrid Dark (`10338`) memisahkan pemindaian daftar dari analisis detail SQL/JSON dengan sangat tegas.
* Badge **`N+1 (14x)`** (`10281`), **`Slow 245 ms`** (`10283`), banner diagnostik merah lembut (`10349`), dan tombol **`Open in editor`** (`10386`) langsung mengarahkan perhatian ke bottleneck.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Kolaps di Bawah Volume Nyata (Nol Search, Nol Pause, Nol Request Grouping):** Satu halaman Laravel menghasilkan 40–120 query dalam 200ms. `Dumps Filter Bar` (`10239`) **tidak punya kotak pencarian**, **tidak punya Pause/Freeze**, **tidak punya filter `Issues only (N+1 & Slow)`**, dan **tidak mengelompokkan event per HTTP Request / Job Trace**.
* **[Critical] Kontradiksi State Filter & Tab Hilang dari PRD:** `Select Dump Site` (`10241`) memilih **`shop.test`**, tapi `EventRow 4 HTTP` (`10307`) menampilkan **`api.test · main`**! Tab wajib **`Views`** (`DESAIN.md` §5.9 / `PRD.md` §4.7) hilang dari `Type Segmented Tabs` (`10247`), dan `Chip/GitBranch` (`10245`) tanpa chevron dropdown.
* **[High] Data Mockup "Sihir" yang Menyesatkan (`EXPLAIN` & `Order::with('items')`):** `10369` memajang `explain: ALL table scan · 4,820 rows` padahal collector pasif tidak memiliki kredensial/izin menjalankan ulang query ke MySQL (tidak ada di PRD §4.7!), dan saran otomatis `Order::with('items')` (`10351`) mensyaratkan AST/ORM introspection yang jauh melampaui deteksi pola `AC-DBG-02`.
* **[High] Layout Inspektor Kaku & Nama Layer Terbalik:** `SQL Code Box` (`10355`) fixed `118px` menyisakan `~200px` ruang kosong hitam di bawah `Caller Box` (`10386`); layer `Tab/SQL Active` (`10252`) dinamai `Active` padahal `Tab/All` (`10248`) yang aktif; `Badge/Collector` (`10263`) tidak menjelaskan fungsi `:9912` vs `:7686` atau status `auto_prepend_file`.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Tampak manis untuk demo 6 baris, tapi langsung hancur dalam 3 detik saat dipakai debugging Laravel nyata dibanding LaraDumps / Spatie Ray / Telescope.
* **Catatan Produk / Implementasi / QA:** Hapus janji `EXPLAIN` otomatis (ganti tombol on-demand **`Run EXPLAIN`** jika DB terhubung), dan wajib batasi ring buffer backend (mis. maks 1.000 event) agar memori tidak meledak saat seeder/queue batch.

### Rekomendasi Aksi Konkret
1. **Tambahkan toolbar debugging esensial:** Search bar, tombol **Pause/Resume**, chip **`Alerts only (N+1/Slow)`**, toggle **`Group by Request`**, tab **`Views`**, dan chevron dropdown pada branch (`10245`).
2. **Perbaiki kejujuran data:** Hapus `api.test` dari filter `shop.test` (`10307`), ganti auto-`EXPLAIN` dengan metrik riil collector + tombol opsional `Run EXPLAIN`, serta perbaiki copy diagnosis `10351`.
3. **Jadikan `Badge/Collector` (`10263`) klikabel** (status `auto_prepend_file` & snippet), buat `SQL Code Box` (`10355`) fleksibel mengisi ruang mati `200px`, dan perbaiki nama layer `10252`.

---

## Screen 16 — 16 Mailpit (Light)

* **Frame ID:** `9609` · **Dimensi:** `1440×900` (`Mailpit Canvas` `9765`: `1220×816`) · **Mode:** Architectural Light · **Row / Wave:** Row 5
* **Skor 6 Pilar:** Visual `7.4` · UX `6.2` · DS `4.8` · PRD `3.8` · FE `4.5` · QA `5.5` · **Rata-Rata: `5.4 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* `Mailpit Service Control Strip` (`10392`) merangkum versi `Mailpit 1.22`, `SMTP 127.0.0.1:1025`, `Web UI :8025`, tombol **`Copy SMTP config`** (`10405`), dan `Open in browser` (`10407`) dengan jelas.
* Secara estetika permukaan, mockup 3-kolom inbox (`10415`) terlihat sangat bersih dan selaras dengan Light Mode MyEnv.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Kontradiksi Arsitektur Total (PRD `<iframe>` vs Mockup Custom Client):** `PRD.md` §4.7 dan `DESAIN.md` §5.10 secara eksplisit menspesifikasikan **embedded `<iframe>` Web UI Mailpit `:8025`**, namun Screen `16` (`10415`) menggambar **email client React kustom penuh** dengan fitur `By site` (`10432`) yang tidak ada di Mailpit! Mengikuti PRD = 0% mirip Screen `16`; membangun custom client = biaya 2+ minggu engineering belum dibudgetkan sekaligus membuang fitur bawaan Mailpit (HTML Check, SpamAssassin, Viewport preview, Attachments, Release SMTP).
* **[High] Pelanggaran Aturan Monogram (`Tile/MailpitHero` `10394`):** Masih memakai teks mentah `"M"` (`10395`) alih-alih `INSTANCE` `VendorTile/Mailpit` yang sudah ada di Page `01`.
* **[High] Kliping Snippet & Lebar Preview Sempit (`520px` vs Email HTML `600px`):** Kelima snippet (`10454`–`10480`) terpotong mendadak dalam tinggi `15px`; `Rendered Email Card` (`10499`) hanya `520px` sehingga template email standar `600–680px` pasti meluber tanpa collapsible rail (`196px`) atau viewport toggle; tidak ada per-message actions (`Delete`, `.eml`), attachment preview, maupun fitur *Copy OTP*.
* **[High] Risiko XSS WebView2 & Inkonsistensi Tombol Destruktif:** Tidak ada anotasi wajib `<iframe sandbox="" srcdoc=...>` untuk isolasi HTML email dari `window.__TAURI__`; `Btn Delete All Mail` (`10411`) bergaya putih netral di sebelah `Btn Stop Mailpit` (`10413`) yang merah, terbalik secara semantik destruktif.
* **[Medium] Component Hygiene & Redundansi Counter:** 0 komponen ter-instantiate; counter `Inbox (12)` dan `2 unread` diulang dua kali berdekatan (`10422`/`10426` vs `10445`/`10446`).

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** "Mockup cantik yang bohong secara teknis." Wajib memutus ambiguitas sebelum coding: pilih **Opsi B (Honest Thin Iframe Host `:8025`)** untuk menghemat 2 minggu engineering & mempertahankan 100% fitur Mailpit asli, atau jika tetap ingin **Opsi A (Native API Client)** maka revisi PRD + tambahkan spesifikasi `/api/v1/*`, `sandbox=""` CSP, collapsible rail, dan attachment/OTP tools.

### Rekomendasi Aksi Konkret
1. **Kunci keputusan arsitektur PRD vs Desain** (Rekomendasi v1.0: Thin `<iframe>` Host `:8025` dengan kontrol strip atas + state `Mailpit stopped`; atau update penuh spek Native API Client dengan `<iframe sandbox="">` dan collapsible rail agar email `600px` tidak terpotong).
2. **Ganti `Tile/MailpitHero` (`10394`) dengan `INSTANCE` `VendorTile/Mailpit`**.
3. **Beri semantik danger/konfirmasi pada `Delete all` (`10411`)** (`"Delete all (12)"`) dan seragamkan gaya tombol `Stop` lintas aplikasi.

---

## Screen 17 — 17 Cron & Scheduled Tasks (Light)

* **Frame ID:** `10516` · **Dimensi:** `1440×900` (`Cron Canvas` `10672`: `1220×816`) · **Mode:** Architectural Light · **Row / Wave:** Row 6
* **Skor 6 Pilar:** Visual `6.0` · UX `6.0` · DS `5.2` · PRD `5.5` · FE `6.5` · QA `4.5` · **Rata-Rata: `5.6 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Terjemahan ekspresi cron ke bahasa manusia (`Every minute` + `* * * * *`, `Daily at 02:00 AM`) beserta hitung mundur monospace (`Next in 14 sec`) mudah diverifikasi sekilas.
* Badge proyek (`shop.test`, `shop_local`, `api.test`, `docs.test`) langsung menjelaskan konteks working directory.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Celah Keamanan Local Privilege Escalation (LPE) pada Copy Arsitektur Helper Daemon (`12111`):** `Daemon Info Text` (`12111`) menulis: *"Executed silently via MyEnv Per-SID Helper Daemon without console popup flashes."* Menjalankan arbitrary user commands (`php artisan`, `npm run`, `mysqldump`) lewat Helper Daemon yang elevated adalah **lubang LPE fatal**! Di Windows/Rust, menjalankan proses tanpa popup konsol cukup memakai `CREATE_NO_WINDOW` di user-space tanpa elevasi! Selain itu `CronRow 2` (`12024`: `mysqldump ... > ...shop.sql`) memakai shell redirect `>` rawan command injection dan menimpa file backup tanpa timestamp.
* **[High] Ruang Kosong 40% (`~330px`) & Absennya Output/History Run maupun State `Failed`:** Separuh layar bawah kosong melompong tanpa panel riwayat/stdout/stderr; seluruh job hanya happy-path `last run OK` tanpa state `Failed (exit 1)` atau `Running...`; tidak ada column headers, search/filter, dan ada pengulangan judul 3 tingkat (`Cron` -> `MyEnv Cron Jobs` -> `Scheduled tasks (Cron)` `11976`).
* **[High] Kegagalan Kontras WCAG 1.4.11 (`Switch 4 Off` `12095`) & Risiko Overflow Perintah:** `Switch 4 Off` (`12095`) hanya mencapai kontras batas **`1.27:1`** (gagal `>= 3:1`). `J2 Cmd` (`12024`) sudah memakan `414px` dari kolom `432px` (`12018`)—hanya tersisa `18px` sebelum menabrak kolom Schedule.
* **[High] 3 Tab + Modal `+ New job` Tanpa Desain & `Command shortcuts` Salah Tempat:** Tab `Command shortcuts (6)` (`16109`), `Templates` (`11971`), `System Tasks` (`11973`) dan modal `+ New job` (`11984`) tidak pernah didesain; `Command shortcuts` lebih tepat di Command Palette (`Ctrl+K`) atau tab `Scripts` per site.
* **[Medium] Component Hygiene & Anti-Overlap:** 0 komponen ter-instantiate; tombol ikon `Run`/`Log` (`12006`/`12009`) `28×28px` tanpa tooltip, dan `Run now` tanpa guard anti-overlap.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Terasa seperti CRUD setengah jadi: 3 lapis judul berulang di atas, 4 baris tanpa header di tengah, dan `330px` kehampaan di bawah.
* **Catatan Produk / Implementasi / QA:** Temuan `Helper Daemon` (`12111`) adalah **security blocker P0**—Cron wajib berjalan unprivileged (`CREATE_NO_WINDOW`) mewarisi `.myenv` shim proyek.

### Rekomendasi Aksi Konkret
1. **Perbaiki arsitektur & copy keamanan (`12111`):** Tegaskan eksekusi user-space `CREATE_NO_WINDOW` (nol elevated privilege) dan hapus contoh shell redirect `>` destruktif pada `CronRow 2`.
2. **Isi `330px` ruang mati bawah dengan Hybrid Dark `Last Run Inspector`:** Riwayat 5 eksekusi terakhir (`OK / Failed · exit code · duration`) + `stdout/stderr`, plus tampilkan 1 baris contoh `Failed (exit 1)`.
3. **Rapikan tabel & kontras:** Hapus duplikasi header `72px` (`11976`), tambah column headers + search + ellipsis truncation, perbaiki kontras `Switch 4 Off` (`12095`) ke `>= 3.0:1`, dan desain modal `+ New job` (visual cron builder + overlap lock + timeout).

---

## Screen 18 — 18 AI & MCP Hub (Light)

* **Frame ID:** `11000` · **Dimensi:** `1440×900` (`AI MCP Canvas` `11156`: `1220×816`) · **Mode:** Architectural Light · **Row / Wave:** Row 6 (Tab 1 dari 4 bersama `24`, `36`, `25` + Modal `26`)
* **Skor 6 Pilar:** Visual `6.2` · UX `5.5` · DS `5.0` · PRD `6.2` · FE `7.2` · QA `5.8` · **Rata-Rata: `6.0 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Hero security posture (`12122`) langsung mengomunikasikan `127.0.0.1 only · CORS & secret masking active`, transport switcher `Streamable HTTP | stdio bridge`, dan Bearer token bermasker.
* Klasifikasi risiko warna (`Read-only`, `Mutating` amber, `Destructive` merah) dan `Recent audit log` (`12237`) menampilkan klien pemanggil, latensi, dan status persetujuan dengan jelas.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Tabel 26 Tool Tidak Operasional (Nol Search, Nol Toggle `Enabled`, Nol Affordance Dropdown):** `Tool Policies Card` (`12153`) menyebut `26 built-in tools` tanpa search input; **kolom toggle `Enabled`** yang diwajibkan `DESAIN.md` §5.12 hilang total; seluruh policy pill (`12174`–`12214`) tanpa ikon chevron `▾` sehingga tampak read-only; filter (`12156`) melewatkan kategori `Debug` dan `Destructive`.
* **[High] Duplikasi Scope dengan Tab 3 (`36 AI Hub - Coding CLIs`):** `Connected Clients Card` (`12217`, `396×198px`) menduplikasi isi penuh Tab 3 (`36`) dan menjepit `Recent audit log` (`12237`) menjadi 4 baris sempit tanpa inspeksi payload.
* **[High] Cacat Presisi Visual:** `MCP Token Chip` (`12145`) membentang `794px` dengan `~530px` ruang abu-abu kosong tanpa tombol `Reveal` / `Copy JSON`; kolom `Category` bergeser zig-zag akibat hug-content width (`170px`–`197px` vs header `180px`); bawah tabel menyisakan `~120px` ruang putih tanpa indikator `Showing 6 of 26 tools`.
* **[High] Risiko Operasional `Rotate token` (`12150`) & Celah Wave 9:** Tanpa konfirmasi dampak pemutusan 3 klien aktif maupun opsi *"Rotate & re-inject"*; absen panic kill-switch / lock mutating tools.
* **[Medium] Component Hygiene:** 0 komponen ter-instantiate di `AI MCP Canvas` (`11156`).

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Sebagai security control plane, pill tanpa chevron, kolom zig-zag, dan token chip `794px` kopong merusak presisi ala Linear.
* **Catatan Produk / Implementasi / QA:** Pisahkan tegas `18` (MCP Server + Policies + Full Audit Inspector) dari `36` (AI CLIs & Skills).

### Rekomendasi Aksi Konkret
1. **Perbaiki `Tool Policies Card` (`12153`):** Tambahkan Search bar, filter `Destructive`, kolom toggle `Enabled`, ikon chevron `▾` pada seluruh policy pill, lebar kolom `Category` fixed `100px`, dan footer `Showing 6 of 26 tools`.
2. **Hapus duplikasi `Connected Clients Card` (`12217`)** (ganti menjadi link pill `3 AI clients connected >` menuju Tab 3 `36`) dan perluas `Recent Audit Log` mengisi penuh kolom kanan dengan inspektor payload.
3. **Padatkan `MCP Endpoint Bar` (`12141`):** Tambahkan `Copy` endpoint, `Reveal` token, `Copy JSON`, dan konfirmasi *"Rotate & re-inject"* pada `12150`.

---

## Screen 19 — 19 Settings (Light)

* **Frame ID:** `11484` · **Dimensi:** `1440×900` (`Settings Canvas` `11640`: `1220×816`) · **Mode:** Architectural Light · **Row / Wave:** Row 6 (Pasangan Wave 6/7 `37 Settings`)
* **Skor 6 Pilar:** Visual `6.2` · UX `5.0` · DS `4.5` · PRD `5.2` · FE `7.8` · QA `5.0` · **Rata-Rata: `5.6 / 10.0`**
* **Verdict Gate:** `CUT / MERGE`

### Yang Sudah Kuat
* Tata letak 2-pane (`Settings Inner Nav` `224px` + `Settings Detail Column`) familiar dengan jarak baris lega.
* Penjelasan drop-in locale i18n (`Open language files`, `12358`) dan pilihan `Modern popover | Classic menu` (`12364`) memberi kendali jelas pada power-user.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Duplikasi Modul Penuh dengan `Network` (`34`–`35`) & Split Artifisial dengan `37`:** `HTTPS (*.test) & CA` (`12300`) dan `Local DNS & Hosts` (`12304`) di `Settings Inner Nav` adalah **duplikasi 1-lawan-1** dari `35 Network` dan `34 Network` (*split-brain UX*). Sementara `Theme` & `Reduce motion` ditaruh di `19`, padahal `Font`, `Editor`, dan `Sidebar Modules` dipisah ke `37`—membuat `19` terasa kopong (diperparah duplikasi `Check for updates` & `Helper Card` terhadap sub-nav kirinya sendiri).
* **[Critical] Bug Logo Brand Jadi Ikon Hamburger (`≡`) & Copy Brand Basi (`"Polar Light"`):** `Tile/MyEnvIdentity` (`12319` -> `12320` -> `12321`) merender **ikon 3 garis hamburger (`≡`)** alih-alih `Logo/StackedTerminalNode`; `RowA Sub` (`12335`) masih menyebut **`"Polar Light"`** padahal seluruh spek memakai **`Architectural Light`**.
* **[Critical] Kegagalan Kontras Non-Teks WCAG 2.2 SC 1.4.11 (`12347`):** `Switch/ReduceMotion Off` (`12347`) hanya mencapai rasio batas **`1.27:1`** (gagal `>= 3.0:1`).
* **[High] 9 dari 11 Sub-Halaman Tanpa Desain (Termasuk Destructive `Reset`) & Tanpa Search:** `Reset` (`12293`), `Paths & portable mode` (`12273`), `Privilege & helper` (`12281`), `Updates` (`12289`) tidak pernah didesain; absen input `Search settings...`.
* **[High] Lebar Timpang `840px`, Ruang Kosong `220px`, & Kebocoran Jargon Teknis:** `12316` di-hardcode `840px` menyisakan margin kanan `~130px` + bawah `~220px`; copy `12352` menulis tag mentah `<code>.json` dan `12363` membocorkan dimensi piksel `"280x440"` ke user.
* **[Medium] Component Hygiene:** 0 komponen ter-instantiate di `Settings Canvas` (`11640`).

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Halaman "About + 4 toggle" yang dipanjangkan jadi 11 menu sidebar dengan 2 duplikat Network, logo hamburger yang salah, copy `"Polar Light"` basi, dan toggle OFF yang nyaris tak terlihat.
* **Catatan Produk / Implementasi / QA:** Wajib memangkas Settings menjadi 6–7 sub-menu kohesif, menyatukan `Appearance` (`19` + `37`), dan mendesain state `Reset (Danger Zone)` sebelum fase coding.

### Rekomendasi Aksi Konkret
1. **CUT / MERGE struktur Settings (11 -> 7 item):** Hapus `HTTPS & CA` (`12300`) & `Local DNS & Hosts` (`12304`) -> link ke `Network Hub`; gabungkan `Theme` + `Reduce motion` ke `Appearance, Editor & Sidebar` (`37`); fokuskan `General` (`19`) pada *Identity & Updates*, *Language*, *Startup*, *Tray*, dan *Paths/Portable*.
2. **Perbaiki bug brand, copy & WCAG:** Ganti `12320` dengan `INSTANCE` `Logo/StackedTerminalNode`; perbaiki `"Polar Light"` -> `"Architectural Light"`, hapus `"280x440"` & raw `<code>`; gelapkan token track/border switch OFF ke kontras `>= 3.0:1`.
3. **Tambahkan `Search settings...`**, hapus hardcode lebar `840px`, dan desain modal **`Reset (Danger Zone)`** dengan konfirmasi ketik `"RESET"` + jaminan folder `Sites` & `backups` tidak terhapus.

---

# Bagian B — Onboarding Wizard, PHP Config Editor, System Tray & Core Modals (Screens `20`–`23` & `38`–`42`)

## Screen 20 — 20 Onboarding - Step 1 Privilege & Import (Light)

* **Frame ID:** `12382` · **Dimensi:** `1440×900` · **Mode:** Architectural Light · **Row / Wave:** Row 7 / Wave 1–2
* **Skor 6 Pilar:** Visual `7.4` · UX `6.2` · DS `5.8` · PRD `6.5` · FE `5.5` · QA `6.0` · **Rata-Rata: `6.2 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Mematuhi `AC-ONB-02`: pilihan sadar antara *Persistent helper daemon* (`#13752`) dan *On-demand UAC prompts* (`#13761`) tanpa instalasi diam-diam.
* Radio circle + checkmark sejati (`#13769`, `#13776`), corner radius seragam `12px`, badge kontekstual (`Recommended`, `Laragon detected at C:\laragon`), dan pengikatan token warna utama (`VariableID:1..14`) cukup rapi.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Dual Conflicting `onClick` (`Btn Continue Step 1` `#13785`):** Memiliki **2 interaksi `onClick` bentrok**: `dest: 12383` (lompat ke Step 5!) DAN `dest: 20024` (Step 2).
* **[Critical] Hilangnya Window Chrome Tauri v2 (`App/Titlebar`):** `Wizard Top Bar` (`#13712`, `56px`) tanpa tombol Minimize/Maximize/Close dan drag region; logo `MyEnv` (`#13740`) justru dibuang ke pojok kanan atas (`x: 1352`), tempat pengguna Windows mengharapkan tombol Close `×`.
* **[High] UAC & Security Jargon Shock di Detik Pertama:** Langsung menyuguhkan jargon *"Scoped install under `%ProgramData%\MyEnv\Helper` using HMAC Named Pipe auth"* (`#13752`) tanpa penjelasan manfaat sederhana.
* **[High] Kontradiksi `Skip for now` vs `AC-ONB-02` (`#13784`):** Melompat langsung ke Dashboard (`258`) tanpa menegaskan fallback default ke *On-demand UAC*.
* **[High] Ghost Button Hack `opacity: 0.0` & Zero Component Reuse:** `Btn Back Disabled` (`#13713`) memakai `opacity: 0.0` + `visible: true` demi simetri `spaceBetween` (anti-pattern aksesibilitas focusable ghost element); seluruh wizard chrome raw `FRAME`.
* **[Medium] Coupling 2 Keputusan & 34% Dead Void:** Kolom tengah `#13745` hanya `590px` dari `900px`, dan menggabungkan Privilege + Starting Source di Step 1 memicu kebocoran state di Screen `38`.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Bersih secara permukaan, tetapi terasa kaku seperti dialog driver enterprise tanpa native Windows window frame.
* **Catatan Produk / Implementasi / QA:** Wajib menetapkan kontrak jelas untuk `data-tauri-drag-region`, window controls, dan default privilege paling aman saat `Skip for now` diklik.

### Rekomendasi Aksi Konkret
1. Pertahankan native Windows `Window Controls` di kanan atas, kembalikan wordmark `MyEnv` ke kiri atas, dan konversi `Wizard/TopBar` + `Wizard/Stepper` menjadi komponen master.
2. Hapus trik `opacity: 0.0` pada `Btn Back Disabled` (`#13713`) dan hapus interaksi duplikat `dest: 12383` pada `#13785`.
3. Ubah copy ke bahasa manfaat (*"Zero UAC popups when creating `.test` sites & HTTPS"*) + accordion *"Security details"*, serta perjelas label `Skip setup (uses On-demand UAC)`.

---

## Screen 38 — 38 Onboarding - Step 2 Stack Preset & Import Preview (Light)

* **Frame ID:** `20024` · **Dimensi:** `1440×900` · **Mode:** Architectural Light · **Row / Wave:** Row 12 / Wave 6–7
* **Skor 6 Pilar:** Visual `5.8` · UX `5.2` · DS `4.0` · PRD `5.4` · FE `5.0` · QA `4.5` · **Rata-Rata: `5.0 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Empat kartu preset (`PHP & Laravel`, `Node.js & Full-stack`, `AI & Local LLM Lab`, `Custom minimal`) mencerminkan persona PRD dengan daftar layanan transparan.
* Jaminan non-destruktif (`Original files stay untouched`) menenangkan migrasi Laragon.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Drift Visual Brutal vs Screen 20 & 21 (Franken-Wizard):** Radio circle hilang diganti teks mentah **`PHP & Laravel stack (Selected)`** (`#20255`); corner radius menyusut ke `8px` tanpa `VendorTile/*`; `strokeWeight: 1.5` + `strokesIncluded: true` membuat kartu terpilih membengkak **+1px** (`334.5×99.0px` vs `333.5×98.0px` — grid bergetar saat klik!); `Btn Back Disabled` (`#20026`) berteks muted meski aktif, dan konektor stepper `Conn 1` (`#20033`) tetap abu-abu alih-alih teal `#0D9488`.
* **[Critical] Kontradiksi State Flow & Gagal `AC-ONB-03`:** Di Step 1 user memilih `Start fresh`, tapi `Laragon Import Preview Card` (`#20267`) tetap muncul permanen tanpa opt-out; 1 kalimat statis (`4 sites detected · 0 port conflicts`) gagal memenuhi `AC-ONB-03` (tidak ada daftar site/DB yang bisa dicentang atau UI resolusi konflik).
* **[Critical] Zombie Layer Naming & Duplicate `onClick`:** Seluruh container masih bernama `Onb1*` (`#20058`, `#20096`, `#20098`); `#20098` punya 2 `onClick` bentrok (`12383` & `20100`); `#20097` duplikat `onClick`.
* **[High] 50% Dead Whitespace & Tanpa Estimasi Ukuran Download:** Konten `#20058` hanya `447px` dari `900px`, tanpa estimasi footprint (`~260 MB` vs `~2.4 GB` CUDA).

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Transisi dari `20` ke `38` langsung memecah ilusi satu aplikasi kohesif—terlihat jelas dibuat terburu-buru di wave belakangan.
* **Catatan Produk / Implementasi / QA:** `Custom minimal stack` butuh checklist modul; mode `Import Laragon` wajib punya daftar item + konflik port aktual.

### Rekomendasi Aksi Konkret
1. Samakan kartu dengan `20`/`21` (`12px` radius, radio circle sejati, hapus teks `(Selected)`, tambah mini `VendorTile/*` + estimasi ukuran MB, dan hilangkan +1px shift).
2. Jadikan `Laragon Import Preview` kondisional (atau beri toggle opt-in + tombol `Review items (4)` dengan checklist konflik `AC-ONB-03`).
3. Bersihkan nama layer zombie `Onb1*`, warna konektor teal `#0D9488`, warna teks `< Back` `#0F1729`, dan interaksi duplikat `#20098`/`#20097`.

---

## Screen 39 — 39 Onboarding - Step 3 Directories & Portable Mode (Light)

* **Frame ID:** `20100` · **Dimensi:** `1440×900` · **Mode:** Architectural Light · **Row / Wave:** Row 12 / Wave 6–7
* **Skor 6 Pilar:** Visual `6.0` · UX `5.0` · DS `4.2` · PRD `4.8` · FE `4.5` · QA `4.2` · **Rata-Rata: `4.8 / 10.0`**
* **Verdict Gate:** `CUT / MERGE`

### Yang Sudah Kuat
* Baris validasi proaktif `Writable paths verified · Space-safe quoting active · 142 GB free on C:` (`#20287`) mencegah error klasik Windows sejak awal.
* Input path (`#20280`, `#20284`) dengan tombol `Browse` inline lugas dibaca.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Paradoks Arsitektur Portable Mode & Promosi Berbahaya "Cloud Sync":** Setelah user memasang Windows Service Helper Daemon global di Step 1 (`20`), Step 3 (`#20275`) menawarkan *Portable Mode next to MyEnv.exe*—mustahil ditulis jika terinstal di `C:\Program Files\MyEnv` dan bertentangan dengan `PRD §3` (auto-deteksi distribusi ZIP portable). Lebih berbahaya lagi, copy **"for USB or cloud sync"** mendorong user menaruh binary & database aktif MySQL/PostgreSQL ke OneDrive/Dropbox—resep pasti **korupsi InnoDB tablespace**!
* **[Critical] Copy-Paste Structural & Interaction Rot:** Mewarisi seluruh cacat Screen `38`: duplicate `onClick` pada `#20174` (`12383` vs `20176`) dan `#20173`, teks `(Selected)` tanpa radio, +1px height shift (`334.5×99.0px` vs `333.5×98.0px`), `Btn Back Disabled` (`#20102`), dan konektor stepper abu-abu.
* **[High] Over-Wizarded Friction (45% Dead Void):** Membuka layar penuh `900px` hanya untuk 2 default path yang 90% developer tidak pernah ubah memperlambat *Time-to-First-Site*.
* **[High] Blind Install Trigger & Nol Error State:** CTA `Install selected stack` (`#20175`) tidak merangkum paket/ukuran MB yang akan diunduh, dan nol desain error path read-only, disk `< 2 GB`, atau peringatan `%OneDrive%`.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Kandidat **`CUT / MERGE`** paling jelas di onboarding—leburkan ke section *collapsible* di bawah Step 2 (`38`) untuk memangkas onboarding menjadi 3–4 langkah gesit sekaligus menghilangkan ruang kosong 50% di kedua layar.
* **Catatan Produk / Implementasi / QA:** Portable Mode harus murni status auto-deteksi build portable (otomatis kunci privilege ke *On-demand UAC*), bukan toggle di tengah installer NSIS.

### Rekomendasi Aksi Konkret
1. **`CUT / MERGE`:** Leburkan path `DataDir` & `SitesRoot` menjadi accordion *collapsible* di bawah Step 2 (`38`), dan ubah Portable Mode menjadi badge read-only auto-deteksi.
2. **Hapus segera frasa "or cloud sync"** (`#20275`) dan tambahkan peringatan eksplisit jika path berada di dalam `%OneDrive%` / `Program Files`.
3. Tambahkan ringkasan paket + total ukuran unduhan di atas CTA install dan bersihkan seluruh cacat copy-paste bila layar tetap dipertahankan.

---

## Screen 40 — 40 Onboarding - Step 4 Install Stack, SHA-256 & Local CA (Light)

* **Frame ID:** `20176` · **Dimensi:** `1440×900` · **Mode:** Architectural Light · **Row / Wave:** Row 12 / Wave 6–7
* **Skor 6 Pilar:** Visual `6.8` · UX `4.8` · DS `5.2` · PRD `5.6` · FE `4.5` · QA `4.0` · **Rata-Rata: `5.2 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Sudah memakai `VendorTile/*` instances (`#20303`, `#20306`, `#20309`, `#20312`), membuat kartu jauh lebih tajam dibanding `38`–`39`.
* Menampilkan transparansi keamanan `SHA-256 verified · Ready` dan `Trusted · HMAC OK` (`AC-SVC-01`).

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Race-Condition UX: `Continue` Aktif Penuh & `< Back` Clickable Saat MySQL Masih `74%`!** Ketika `InstRow 3 MySQL` (`#20295`) baru berjalan `74%`, tombol primary **`Continue to first site`** (`#20250`) sudah biru solid clickable, **`< Back`** (`#20178`) tetap bisa mundur ke Step 3 mengubah direktori saat ekstraksi berlangsung, dan **`Skip for now`** (`#20249`, duplicate `onClick`) ambigu di tengah download aktif!
* **[Critical] Paket Hilang vs Step 2 & Copy Progress Keliru Teknis:** Preset Step 2 (`38`) menjanjikan `Redis` & `Mailpit`, namun keduanya lenyap di kartu `#20288`; versi MySQL tidak konsisten (`8.4` vs `8.4.3`); label **`74% · Checking SHA-256`** (`#20297`) mustahil secara teknis karena hash SHA-256 baru bisa diverifikasi setelah unduhan 100% selesai!
* **[High] Nol Recovery, Proxy Escape Hatch, & Error State (`AC-SVC-01`):** Tanpa kecepatan download/ETA, tanpa `Retry`/`Cancel` per baris, tanpa tautan **Configure HTTP/SOCKS5 Proxy** (developer di kantor ber-proxy langsung buntu), tanpa desain state `SHA-256 mismatch`, dan tanpa peringatan akan munculnya prompt UAC saat memasang Local CA & Helper.
* **[High] Micro-Spacing Bug (`gap: 0`) & 56% Dead Void:** Pada `InstRow 1..4`, `VendorTile` menempel langsung ke teks dengan `gap: 0`; `MySQL Progress Track` (`#20298`) bertabrakan dengan border bawah baris; konten `#20210` hanya `392px` dari `900px` (**56% ruang kosong**) plus zombie `Onb1*` & duplicate `onClick` (`#20250`).

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Terlalu statis dan "optimis"—tanpa MB/s, ETA, atau log lipat, user akan mengira installer macet saat koneksi melambat di 74%.
* **Catatan Produk / Implementasi / QA:** Wajib mendukung mode *Continue in background* (atau kunci tegas tombol `Continue` & `< Back`) + escape hatch proxy + error state `AC-SVC-01`.

### Rekomendasi Aksi Konkret
1. Kunci `Continue` (state disabled `Installing 3/6...` atau eksplisit *Continue in background*) dan nonaktifkan `< Back` saat instalasi berjalan.
2. Sinkronkan daftar paket dengan Step 2 (tambahkan `Redis` & `Mailpit`), perbaiki copy ke **`Downloading 109 / 148 MB (74%) · 12.4 MB/s`**, dan pindahkan progress bar ke dalam `InstRow 3`.
3. Tambahkan `gap: 12px` pada `InstRow 1..4`, collapsible *"Show install log"*, link *"Configure HTTP/SOCKS5 proxy"*, serta varian error `SHA-256 mismatch` + tombol `Retry`.

---

## Screen 21 — 21 Onboarding - Step 5 First Site (Light)

* **Frame ID:** `12383` · **Dimensi:** `1440×900` · **Mode:** Architectural Light · **Row / Wave:** Row 7 / Wave 1–2
* **Skor 6 Pilar:** Visual `8.0` · UX `6.8` · DS `6.2` · PRD `6.8` · FE `6.5` · QA `6.0` · **Rata-Rata: `6.7 / 10.0`**
* **Verdict Gate:** `POLISH`

### Yang Sudah Kuat
* **Layar onboarding terbaik di seluruh seri:** proporsi vertikal nyaman (`602px`), `VendorTile/*` instances lengkap (`#19402`, `#19405`, `#19408`, `#19410`), radio circle asli, dan badge ekspektasi waktu (`Recommended`, `Takes longer`).
* Satu-satunya layar wizard dengan stepper progres benar (konektor teal `#0D9488`, aktif `#0284C7`, teks `< Back` `#0F1729`) serta preview `https://hello.test` + CTA spesifik `Create hello.test`.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Nama Site `hello.test` Terkunci Mati:** `URL Preview Row` (`#13864`) hanya teks statis tanpa input nama proyek—memaksa user membuat dummy `hello.test`.
* **[Critical] Broken Duplicate `onClick` pada `Btn Back Step 5` (`#13788`):** Bentrok antara `dest: 12382` (Step 1) dan `dest: 20176` (Step 4).
* **[High] Kontradiksi Preset Step 2:** Kartu `Node.js` (`#13837`) dan `Vite` (`#13854`) ditawarkan tanpa indikator *"Will also install Node 22.14 (~38 MB)"* padahal preset PHP tidak memasang Node.
* **[High] State `Link existing folder` & Post-Laragon Import Tidak Tuntas:** `Link Existing Folder Card` (`#13867`) tanpa alur lanjutan, dan jika user baru saja mengimpor 4 site dari Laragon tidak ada jalur *"Open Dashboard (4 imported sites ready)"*.
* **[Medium] Vertical Jump `8px` & Missing Window Chrome:** `paddingTop: 32px` (`#13819`) meleset `8px` dari `40px` di layar `20/38/39/40`; tanpa window controls Tauri.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Bukti bahwa tim mampu merancang onboarding yang tajam—jadikan layar ini *single source of truth* visual untuk merombak `20` & `38`–`40`.
* **Catatan Produk / Implementasi / QA:** Opsi `Takes longer` (Composer Laravel / Vite) wajib memiliki progress/output feedback saat `Create` ditekan.

### Rekomendasi Aksi Konkret
1. Ubah `URL Preview Row` (`#13864`) menjadi inline editable input `Site name: [ hello ] .test -> https://hello.test` dengan validasi karakter & konflik.
2. Hapus duplicate `onClick -> 12382` pada `#13788`, beri badge auto-download pada starter Node/Vite bila Node belum terinstal, dan tambahkan varian post-import Laragon.
3. Samakan `paddingTop: 40px`, jadikan `Wizard Top Bar` + `Stepper` komponen master, dan pasang native window controls.

---

## Screen 22 — 22 Service Detail - PHP Config Editor (Light)

* **Frame ID:** `12384` · **Dimensi:** `1440×900` · **Mode:** Architectural Light + Hybrid Dark Monaco Well · **Row / Wave:** Row 7 / Wave 1–2
* **Skor 6 Pilar:** Visual `8.2` · UX `7.0` · DS `7.4` · PRD `7.2` · FE `7.6` · QA `6.6` · **Rata-Rata: `7.3 / 10.0`**
* **Verdict Gate:** `POLISH`

### Yang Sudah Kuat
* **Salah satu signature screen terbaik di MyEnv:** Two-Way Synced Split Editor (`#14011` `372px` + Hybrid Dark Monaco `#14038` `798px`) dengan sinkronisasi highlight baris `Line 07` (`#14017` ↔ `#14060`) berkelas FlyEnv/Linear.
* Shell memakai component instances (`#12385`, `#12418`, `#12502`, `#19327`), warna sintaks terikat semantic variables Dark, serta safeguard operasional lengkap (`• Unsaved changes`, `Auto-restart on save`, `Syntax OK`).

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Tidak Ada Inline PHP Version Switcher (`Versions (3)`):** Tidak ada dropdown cepat di `PHP Service Header Card` (`#13960`) untuk beralih mengedit `php.ini` PHP 8.4.5 / 8.3 / 8.2 tanpa keluar dari tab Config.
* **[Critical] Visual Form Terlalu Dangkal (4 Field!) & Celah `post_max_size`:** Panel kiri (`#14011`) hanya memuat 4 direktif (40% kosong di bawah) dan **melewatkan `post_max_size`** yang padahal muncul di Monaco baris 09 (`#14068`)—jebakan klasik PHP ketika user menaikkan `upload_max_filesize` namun upload tetap gagal.
* **[High] Monaco Kekurangan Kontrol IDE & Mode `Raw only`:** `Editor Mode Segmented` (`#13990`) tidak menyediakan mode **`Raw only`**; absen `Ctrl+F` search bar, section jump (`[PHP]`, `[opcache]`, `[xdebug]`), scrollbar untuk `php.ini` 1.900+ baris, dan diff/revert unsaved changes.
* **[High] 5 Tab Non-Interactive, `Extensions (.dll)` Absen, & Toolbar Height Drift:** Seluruh tab `#13976` (termasuk `Extensions (.dll)`) mati tanpa frame tujuan; underline aktif hanya `1px`; tinggi tombol di `#13988` tidak seragam (`32px` vs `28px`).
* **[Medium] Active Line Boxiness & Missing Resizable Splitter:** `IniL07 Active` (`#14060`) memakai border biru 4 sisi kaku (lebih rapi pakai `2px` border kiri + tint); absen `col-resize` drag splitter & guard *Unsaved changes* saat pindah tab.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Layar paling matang di Bagian 2B—hanya butuh ~15% polish fungsional untuk benar-benar unggul atas FlyEnv.
* **Catatan Produk / Implementasi / QA:** Wajib memakai INI parser *comment-preserving* (jangan regex naif!) + validasi `php -c <temp_ini> -v` sebelum timpa file asli (`AC-SVC-02`).

### Rekomendasi Aksi Konkret
1. Tambahkan **PHP Version Dropdown (`v8.4.5 ▾`)** di `#13960` dan lengkapi Visual Form (`post_max_size` + auto-warning `< upload_max_filesize`, `max_input_vars`, `date.timezone`, `display_errors`, `xdebug.mode`) dalam kontainer scrollable.
2. Tambahkan mode **`Raw (Monaco)`** di `#13990`, samakan tinggi tombol toolbar (`28px`/`32px`), tambah mini search/jump header di Monaco, dan ubah `IniL07 Active` ke `2px` left-accent bar.
3. Tambah konfirmasi pada `Load default` (`#14006`), guard *Unsaved changes*, dan desain tab **`Extensions (.dll)`** + **`Versions`** sesuai PRD `4.5`.

---

## Screen 23 — 23 Modern System Tray Popover (280x440)

* **Frame ID:** `12784` · **Dimensi:** `280×440` · **Mode:** Architectural Light · **Row / Wave:** Row 7 / Wave 1–2
* **Skor 6 Pilar:** Visual `6.6` · UX `5.8` · DS `4.2` · PRD `6.4` · FE `6.0` · QA `5.0` · **Rata-Rata: `5.7 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Arsitektur 3-zona (`48px` / `346px` / `44px`) cepat dipindai dalam 1 detik dan memetakan *Startup Groups* + *Master Power Switch* (`AC-GRP-02`).
* Penjajaran port monospace (`:80/443`, `:9000`, `:3306`, `:6379`) + dot status kanan terasa presisi.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] 4 `MiniTile/*` Manual Penuh Hardcoded `#FFFFFF` Strokes & `#D9D9D9` Ghost Fills:** `MiniTile/N` (`#19471`), `MiniTile/P` (`#19486`, terdistorsi abu-abu!), `MiniTile/M` (`#19479`), dan `MiniTile/R` (`#19483`) semuanya raw `FRAME` bocor `#D9D9D9` fill + `#FFFFFF` stroke hardcoded; seluruh switch (`#13883`, `#13897`–`#13909`) bukan component instances.
* **[Critical] Micro Click Targets & Bahaya Kedekatan `Stop all` vs `Quit` (`4px`!):** Lebar `280px` terlalu sempit; switch `MiniSw 1/2/3` hanya **`28×16px`** (gagal WCAG 2.2 AA `24×24px`); tombol `Stop all` (`#13952`, `57×24px`) dan `Quit` (`#13954`, `40×24px`) hanya berjarak **`4px`**—satu slip mouse menutup seluruh aplikasi + stack tanpa konfirmasi!
* **[Critical] Zero Per-Service Controls (Hanya Status Read-Only!):** Baris `Nginx`, `PHP`, `MySQL`, `Redis` tidak punya tombol **Restart / Stop / Open Log**—mustahil me-restart PHP dari tray tanpa membuka jendela utama.
* **[High] Overflow Failure (`View all (8) >`) & Ambiguitas Dual-Toggle:** Fixed `440px` hanya memuat 4 baris tanpa scroll/Sites/Custom Modules; `Switch/MasterPower` (`#13883`) tanpa label membingungkan vs `MiniSw 1` (`Laravel Core [Default]`) dan `Stop all`.
* **[Medium] Semantic Token Misuse:** Badge `Default` (`#13895`) memakai token **Amber Warning** (`VariableID:27/22`) alih-alih Brand/Neutral.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Tampak manis dari jauh, namun saat diperiksa 100% penuh cacat grafis `#D9D9D9`, target klik mikro, dan jebakan `Stop all` vs `Quit` berjarak `4px`. Baru selevel "status widget", belum "control popover" harian.

### Rekomendasi Aksi Konkret
1. Perlebar ke **`320×480` (max-height `540px` scrollable)** dan ganti 4 `MiniTile/*` dengan **scalable `VendorTile/*` instances (`20px`)** bebas `#D9D9D9`/`#FFFFFF` hardcoded.
2. Perbesar switch ke `>= 32×18px` (row hitbox `36px`), tambahkan hover/inline action **`Restart` & `Stop/Start`** per service, dan pisahkan **`Stop all`** dari **`Quit`** (gap `>= 12px` atau pindah `Quit` ke menu `⋯` dengan confirm).
3. Beri label eksplisit pada Master Switch dan ubah badge `Default` (`#13895`) dari Amber Warning ke Brand/Subtle.

---

## Screen 41 — 41 Modal - New Project & Site Creator (Light)

* **Frame ID:** `20315` · **Dimensi:** `1440×900` · **Mode:** Light Modal Overlay · **Row / Wave:** Row 12 / Wave 6–7
* **Skor 6 Pilar:** Visual `7.0` · UX `5.8` · DS `5.6` · PRD `6.2` · FE `6.2` · QA `4.8` · **Rata-Rata: `5.9 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Backdrop scrim `#0F172959` (`#20741`) + modal `560px` (`#20742`), `VendorTile/*` instances pada framework picker (`#20753`, `#20755`, `#20758`), dan CTA kontekstual `Create billing.test` (`#20774`).

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Provision Options Cuma Teks `✓` Statis (Bukan Checkbox & Memaksa MySQL!):** `Provision Options Strip` (`#20768`) hanya 2 node teks hijau dengan karakter `✓`—tidak bisa di-uncheck dan memaksa MySQL padahal Laravel 12 default memakai SQLite atau PostgreSQL!
* **[Critical] Field Wajib PRD Hilang & Tanpa Tombol Close `×`:** Hanya 3 framework (minus **WordPress**, **PHP starter**, **Node.js/Blank**); **tidak ada field Target Folder / Path** padahal Sites punya 2 parked directories; `M41 Header` (`#20743`) tanpa tombol Close `×` dan `Cancel` tanpa cue `Esc`.
* **[High] Inkonsistensi Pola Input & +1px Stroke Shift:** Label ditaruh di dalam kotak abu-abu `67px` (`#20762`, `#20765`) yang menyalahi pola standar label-di-atas-input putih `36px`; `billing -> https://billing.test` digabung dalam satu string tanpa pemisah; `strokeWeight: 1.5` memicu shift `+1px` (`59px` vs `58px` & `67px` vs `66px`).
* **[High] Nol Validation, Collision, & Scaffolding Progress:** Tidak ada state domain bentrok, karakter invalid, MySQL stopped, atau progress stream `composer create-project` / `npm create` (20–90 detik).
* **[Medium] Off-Center & Non-Componentized:** Modal duduk di `y: 156` (terlalu atas) dan bukan master component `Overlay/Modal`.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Terlalu banyak "magic assumptions" yang tidak bisa dikontrol user (lokasi folder, jenis DB, framework terbatas).
* **Catatan Produk / Implementasi / QA:** Saat ganti framework ke Next.js/Vite, field PHP runtime wajib dinamis berganti ke Node.js runtime (`.myenv`) dan auto-create MySQL otomatis uncheck.

### Rekomendasi Aksi Konkret
1. Konversi `Provision Options` (`#20768`) menjadi **real checkboxes** + inline DB engine dropdown (`MySQL 8.4 / SQLite / PostgreSQL 17`).
2. Tambahkan tombol Close **`×`**, field **`Location / Parent directory`** + `Browse`, dan perluas Framework Picker ke 5–6 opsi (termasuk WordPress, PHP, Blank).
3. Standarkan input label-di-atas `36px` + suffix `.test`, hilangkan +1px shift, tambahkan state Error/Collision & Scaffolding Progress, serta jadikan `Overlay/Modal` master centered.

---

## Screen 42 — 42 Modal - Database Snapshots & Destructive Confirm (Light)

* **Frame ID:** `20776` · **Dimensi:** `1440×900` · **Mode:** Light Dual Modal Overlay · **Row / Wave:** Row 12 / Wave 6–7
* **Skor 6 Pilar:** Visual `5.5` · UX `4.2` · DS `4.8` · PRD `5.8` · FE `4.0` · QA `3.8` · **Rata-Rata: `4.7 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Banner `Non-Destructive Notice` (`#21092`, `AC-DB-02`), pola *Typed-Confirm* (`Type shop_local to confirm deletion`, `#21103`) beserta dampak kuantitatif (`Drops all 24 tables`), serta transparansi path arsip backup (`#21101`).

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] FRANKEN-MODAL ANTI-PATTERN (Dua Modal Independen Bersamaan di Atas Satu Scrim!):** Menjejalkan `Modal DB Snapshots` (`#21088`, `x: 196`) DAN `Modal Delete Confirm` (`#21103`, `x: 784`) berdampingan di atas 1 scrim (`#21087`) merusak konteks prototype dan berisiko fatal bagi handoff/codegen. Wajib dipecah jadi 2 frame terpisah (`42a` & `42b`) masing-masing centered tunggal.
* **[Critical] Nol Guard Read-Only Replica (`AC-DB-01`) & Aksi `Restore` Tanpa Konfirmasi Destruktif:** Background menunjukkan klaster `3-node`, namun tidak ada state guard memblokir `Restore` pada node Replica (`AC-DB-01`). Lebih berbahaya lagi, klik **`Restore`** (`#21096`, `#21099`) langsung menimpa live database **tanpa konfirmasi**, tanpa opsi *"Safety snapshot before restore"*, dan tidak ada aksi `Open folder` / `Delete snapshot`!
* **[Critical] Kontras Disabled Button Rusak (`opacity: 0.55`) & Input Border Merah Prematur:** `Btn Confirm Delete Disabled` (`#21113`) memakai fill merah pucat + `opacity: 0.55` (estimasi kontras `< 2.1:1`, nyaris hilang!); `Typed Guard Input` (`#21107`) memberi border merah `1.5px` saat user baru mengetik setengah kata (*false error feedback*).
* **[High] Hit Target Mikro Gagal WCAG & Tanpa Close `×`:** Di `#21088`, `+ Create snapshot` (`#21091`), `Restore` (`#21096`, `44×16px` — gagal WCAG `24px`!), dan `Close (Esc)` (`#21102`) hanyalah plain `TEXT` nodes tanpa button container; kedua modal absen tombol `×`.
* **[Medium] Missing Snapshot Name Input, Empty State, & Active-Site Warning:** Tidak ada form nama snapshot, progress `mysqldump | gzip`, empty state `0 snapshots`, maupun peringatan bahwa `shop_local` direferensikan oleh `shop.test/.env`.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Titik terlemah secara struktural di klaster ini (`4.7/10`): ironi antara *over-protected Delete* (typed confirm) vs *under-protected Restore* (1-klik teks `44×16px` menimpa database tanpa konfirmasi!).

### Rekomendasi Aksi Konkret
1. **Pecah segera menjadi 2 frame terpisah & centered:** **`42a Modal - Database Snapshots`** (tombol nyata `>= 28px`, tombol `×`, input nama snapshot, overflow `Open file` / `Delete`, empty/progress state, dan varian `Read-only Replica` `AC-DB-01`) dan **`42b Modal - Destructive Delete Confirm`** (warning referensi `shop.test/.env`, label-di-atas input, disabled button netral `#F1F5F9`/`#64748B` tanpa `opacity: 0.55`, aktif merah solid `#DC2626`/`#FFFFFF`).
2. **Tambahkan konfirmasi 2-langkah saat `Restore`** dengan checkbox default-on: `[x] Create safety snapshot of current shop_local before restoring`.
