# Red-Team Visual & Structural Review — Cluster 2A (Screens 11–19: Stack, Debug, Automation, AI & Settings)

**Reviewer:** Olivia (Senior UI/UX & Design Systems Co-Designer — Red-Team Audit Mode)  
**Sumber Inspeksi:** `design/MyEnv-UI.figcraft` (`figcraft_figcraft-live`, 100% read-only `screenshot` + `design_context` + `get_node`) · Cross-checked terhadap [docs/PRD.md](file:///d:/Projects/MyEnv/docs/PRD.md), [docs/DESAIN.md](file:///d:/Projects/MyEnv/docs/DESAIN.md), [docs/USER_FLOW.md](file:///d:/Projects/MyEnv/docs/USER_FLOW.md), dan [design/README.md](file:///d:/Projects/MyEnv/design/README.md)  
**Benchmark Kompetitor:** Linear, Raycast, Warp, TablePlus, EnvKit, DataGrip, Mailpit, LaraDumps, VS Code

---

## Ringkasan Temuan Sistemik Cluster 2A (`11`–`19`)

Sebelum membedah setiap layar satu per satu, inspeksi forensik atas ke-9 layar mengungkapkan **5 penyakit sistemik** yang memengaruhi seluruh klaster ini:

1. **Zero Component Reuse pada Kanvas Konten (`DS Debt` Kronis):** Halaman `01 Tokens & Components` mengklaim memiliki `Component State Matrix` lengkap (`Button/Primary/*`, `Toggle/*`, `Badge/*`, `Input/*`, `Chip/Mono`, `Badge/Running`). Faktanya, audit `design_context` atas ke-9 frame membuktikan **0% komponen UI kontrol yang di-instantiate di dalam area konten**! Hanya App Chrome (`App/Titlebar`, `Nav/Sidebar`, `App/PageHeader`, `Button/SidebarToggle`) dan sebagian `VendorTile/*` yang berstatus `INSTANCE`. Setiap tombol, pill, toggle switch, input, tab, dan baris tabel pada `11`–`19` adalah `FRAME` manual yang terlepas (*detached*).
2. **Kegagalan Kontras Non-Teks WCAG 2.2 SC 1.4.11 pada Toggle Switch `OFF`:** Klaim `"100.0/100 WCAG 2.2 AA"` di `design/README.md` meloloskan bug aksesibilitas nyata: pada layar `17` (`Switch 4 Off`, ID `12095`) dan `19` (`Switch/ReduceMotion Off`, ID `12347`), track memakai `#F1F5F9` + border `#DBE4EE` di atas kartu `#FFFFFF` dengan knob putih `#FFFFFF` (`VariableID:44`). Rasio kontras batas border `#DBE4EE` terhadap `#FFFFFF` hanya **`1.27:1`** (dan track `#F1F5F9` terhadap `#FFFFFF` **`1.09:1`**) — jauh di bawah ambang wajib **`3.0:1`** WCAG 2.2 SC 1.4.11.
3. **Kelelahan Template (*Card-Grid / White-Box Fatigue*) & Ruang Mati Vertikal:** Enam layar (`11`, `12`, `13`, `17`, `18`, `19`) mengulang anatomi identik kartu putih `border/subtle` di atas `#F4F8FC` dengan ruang kosong vertikal `150px–330px` di bawah (serta *right gutter* timpang `~120px` pada `13` dan `19` akibat lebar kolom di-hardcode `840px`).
4. **Fragmentasi Scope Lintas Wave (Wave 1 vs Wave 6/8/9):** Tambal-sulam lintas Wave meninggalkan tumpang tindih IA yang parah: `13 Tools` masih mencantumkan `Public sharing` (duplikat `Network 33`), `Xdebug` (milik `Services -> PHP`), dan menyisipkan tab palsu `Utility Gallery (32)` di samping rail lokal; `12 Databases` menyisakan kartu `Users · 3` di tab 1 padahal sudah ada tab `Users & Access (3)`; `19 Settings` menduplikasi `HTTPS & CA` dan `Local DNS & Hosts` milik `Network 34–35` serta membelah `Appearance` secara artifisial dengan `37`.
5. **Tipografi `11px` Mono & Prototipe Chrome Patah:** `design_context` mencatat `Geist` (`installed: false`, terpecah antara `"Semi Bold"` dan `"SemiBold"`) serta `JetBrains Mono` `11px` untuk stream log, path Windows, dan SQL—terlalu rapat untuk keterbacaan sesi debugging panjang. Di luar itu, tombol `Titlebar/ThemeToggle` pada 6 layar (`12`, `13`, `15`, `16`, `17`, `19`) melempar pengguna kembali ke `03 Dashboard - Graphite Dark` (`dest: 1018`) karena keenam layar tersebut belum memiliki paritas Dark Mode.

### Ringkasan Scorecard Cluster 2A (`11`–`19`)

| Screen | Frame ID | Vis | UX | DS | PRD | FE | QA | Avg | Verdict | Top Red-Team Issue |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| `11 Services (Light)` | `6697` | 6.2 | 5.8 | 5.5 | 5.5 | 7.8 | 5.5 | **6.1** | **REWORK** | 12 kartu seragam tanpa hierarki aksi (`Stop`=`Start`=`Install`), hanya `PHP` punya tombol `Config`, 5 engine DB Wave 8 absen |
| `12 Databases (Light)` | `7181` | 6.5 | 5.5 | 5.2 | 6.2 | 7.2 | 6.5 | **6.2** | **REWORK** | Kartu `Users · 3` menduplikasi tab `Users & Access (3)`; 9-engine rail tanpa `VendorTile/*`; nama layer basi & tanpa search DB |
| `13 Tools & Binaries (Light)` | `7665` | 6.0 | 4.5 | 5.0 | 4.8 | 6.5 | 5.2 | **5.3** | **CUT / MERGE** | Skizofrenia navigasi: 3 pintu masuk Toolbox + tab `Utility Gallery (32)` bentrok rail lokal; `PATH` & `Public sharing` salah rumah |
| `14 Logs (Light)` | `8641` | 7.8 | 7.2 | 7.0 | 7.8 | 7.0 | 6.2 | **7.2** | **POLISH** | Console well solid, namun `11px` mono + gutter nomor baris tidak fixed (`9–15px`), tanpa Pause/Regex, `Clear file` rawan misclick |
| `15 Dumps & Debug Inspector (Light)` | `9125` | 7.2 | 5.2 | 5.8 | 5.8 | 5.5 | 6.0 | **5.9** | **REWORK** | Tanpa search, tanpa Pause, tanpa request grouping; `api.test` bocor saat filter `shop.test`; `EXPLAIN` & `Order::with()` tidak realistis |
| `16 Mailpit (Light)` | `9609` | 7.4 | 6.2 | 4.8 | 3.8 | 4.5 | 5.5 | **5.4** | **REWORK** | Kontradiksi arsitektur total: PRD/DESAIN minta `iframe :8025` tapi UI desain custom client; ikon masih monogram teks `"M"` |
| `17 Cron & Scheduled Tasks (Light)` | `10516` | 6.0 | 6.0 | 5.2 | 5.5 | 6.5 | 4.5 | **5.6** | **REWORK** | Copy bahaya: klaim Cron jalan via privileged Helper Daemon; 40% ruang kosong, tanpa run-output well, tanpa state `Failed` |
| `18 AI & MCP Hub (Light)` | `11000` | 6.2 | 5.5 | 5.0 | 6.2 | 7.2 | 5.8 | **6.0** | **REWORK** | 26 tool tanpa search, tanpa toggle `Enabled`, policy pill tanpa chevron; `Connected clients` duplikat tab `36`; token chip kopong `794px` |
| `19 Settings (Light)` | `11484` | 6.2 | 5.0 | 4.5 | 5.2 | 7.8 | 5.0 | **5.6** | **CUT / MERGE** | Duplikat `HTTPS`/`DNS` milik `Network`, split artifisial dengan `37`, logo MyEnv jadi ikon hamburger `≡`, copy basi `"Polar Light"` |

---

## Screen 11 — 11 Services (Light)

* **Frame ID:** `6697`
* **Dimensi:** `1440×900` (`Services Canvas` ID `6853`: `1220×816`)
* **Mode:** Architectural Light
* **Row / Wave:** Row 4 (Stack & Ops · Core Wave + Wave 7 `VendorTile/*`)

### Skor 6 Pilar
| Visual Craft & Density | UX & Cognitive Load | Token & Component Hygiene | PRD & Flow Alignment | Frontend / Tauri Feasibility | Edge Cases & Destructive Safety | **Rata-Rata** |
| :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **6.2** | **5.8** | **5.5** | **5.5** | **7.8** | **5.5** | **6.1 / 10.0** |

**Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Seluruh 12 kartu katalog (`Services Grid Row 1–4`, ID `8218`–`8221`) sudah memakai `INSTANCE` dari `VendorTile/*` (`Nginx`, `Apache`, `Caddy`, `FrankenPHP`, `PHP`, `MySQL`, `PostgreSQL`, `Redis`, `Mailpit`, `NodeJS`, `MongoDB`, `Meilisearch`), memberikan identitas visual yang jauh lebih rapi dibanding teks monogram generik.
* Penandaan eksplisit platform Windows (`WSL only` pada `SvcCard/FrankenPHP`, ID `8261`, dan `(Win build)` pada `SvcCard/Redis`, ID `8320`) langsung mencegah ekspektasi keliru developer Windows sebelum mengunduh binary.
* Baris ringkasan `6 running · 2 ready · 24 available` (`Catalog Summary Text`, ID `8208`) memberi orientasi cepat status stack secara keseluruhan.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Ketimpangan Affordance Drill-Down & Hierarki Tombol Datar:** Dari 12 kartu di grid, **hanya `SvcCard/PHP` (ID `8275`, `PHP Card Actions` ID `19458`)** yang menampilkan tombol `Config` (`Btn Config PHP`, ID `19459`). Seluruh service aktif lainnya (`Nginx` `8222`, `MySQL` `8290`, `PostgreSQL` `8305`, `Redis` `8320`, `Mailpit` `8335`, `MongoDB` `8365`) hanya punya satu tombol tunggal (`Stop` / `Start`), tanpa pintu masuk visual ke 5-tab Service Detail (`Service | Versions | Config | Extensions | Logs`). Lebih parah, tombol `Stop` (`8235`, `8288`, `8303`, `8318`, `8333`, `8348`), `Start` (`8378`), `Manage` (`8363`), dan `Install...` (`8247`, `8259`, `8390`) semuanya memakai gaya outline putih identik—melanggar `DESAIN.md` §2.2 yang menetapkan `--status-error` untuk tombol `Stop` (seperti yang dipakai di `16 Mailpit` ID `10413`).
* **[Critical] Katalog & Rail Tertinggal dari PRD v1.3 / Wave 8:** Toolbar mengklaim `All statuses (32)` (`8211`), bertentangan dengan `PRD.md` §5 (`~36 Modul Built-in + 9 Database Engines`). Pada `Services Inner Rail` (`8149`) grup `Databases & cache` (`Rail Group DB`, ID `8179`), lima engine Wave 8 (**MariaDB, SQL Server, Qdrant, ClickHouse, Neo4j**) tidak ada sama sekali, sementara di Screen `12 Databases` engine-engine tersebut sudah berstatus Running/Ready.
* **[High] Card-Grid Fatigue & Urutan Visual Kacau:** Enam service yang sedang berjalan bercampur acak dengan service belum terpasang (`Apache`, `Caddy`) dan bahkan **`SvcCard/FrankenPHP` (`8261`, `Native Win N/A`)** menduduki slot premium Baris 2 Kolom 1 di atas `PHP`, `MySQL`, dan `PostgreSQL`! Selain itu, `SvcCard/FrankenPHP` (`8261`) melanggar aturan `USER_FLOW.md` (*"rendered at `45%` disabled opacity"*)—node tersebut tetap opacity `100%` dan hanya berganti fill ke `#F1F5F9` dengan tombol `Unavailable` putih solid (`8273`).
* **[High] Redundansi Filter Kategori Ganda:** `Services Inner Rail` (`8149`) di kiri sudah menampilkan 4 grup kategori plus `Input Filter Services` (`8151`), tetapi `Services Catalog Toolbar` (`8202`) di kanan mengulang dropdown `Select Category Filter` (`8214`, `"All categories"`). Ini membingungkan state aktif (apa yang terjadi jika rail di `Overview` tapi dropdown memilih `Databases`?).
* **[High] Kebersihan Token, Layer & Ikon Tidak Konsisten:**
  * 0% tombol/badge/select memakai master dari `Component State Matrix` (semuanya `FRAME` manual).
  * Pada `SvcCard/PHP` (`19458`), `Btn Config PHP` (`19459`) memakai `VariableID:8` (`#0F17291A`), sedangkan `Btn Stop` (`8288`) tepat di sebelahnya memakai `VariableID:7` (`#DBE4EE`)—perbedaan border yang tampak jelas saat di-zoom.
  * Tiga item tambahan di rail (`Rail/Python` `19452`, `Rail/Meilisearch` `19454`, `Rail/LlamaCpp` `19456`) berdimensi tinggi `26px`, meleset `2px` dari saudara-saudaranya (`28px`), dengan nama layer warisan yang menyesatkan (`Rail/OtherRuntimes` `8177` isinya `"Go"`, `Rail/MongoMeili` `8190` isinya `"MongoDB"`).
  * `VendorTile/PHP` (`19293`) masih memakai teks `Geist 11px` `"php"` di atas elips `#4F5B93` hardcoded, bukan kurva SVG murni.
* **[Medium] Ruang Mati Bawah & Absennya Telemetri:** Area di bawah `Services Grid Row 4` (`8221`) menyisakan `~200px` ruang kosong tanpa indikator scroll untuk 20 service lain, dan kartu tidak menampilkan badge jumlah versi terpasang (`2 versions`), konsumsi RAM/CPU, atau konflik port.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Di atas kertas layar ini terlihat "rapi dan tenang", tetapi ketika dipakai harian oleh engineer, ini adalah contoh klasik **card-grid fatigue**. Dibanding Raycast/EnvKit/FlyEnv, memaksa 32 service ke dalam 12 kartu seragam berukuran sama persis membuat mata gagal membedakan antara daemon kritis yang sedang menyala (Nginx/MySQL) dengan katalog instalasi yang belum pernah disentuh (Apache/Caddy) atau binary yang bahkan tidak bisa diinstal di Windows (FrankenPHP). Menempatkan kartu `Unavailable` di baris kedua hanya karena urutan alfabet/kategori web server adalah pemborosan piksel fatal.
* **Catatan Produk, Implementasi & QA:** Implementasi frontend React/Tauri cukup lugas, tetapi QA akan langsung menemukan celah *destructive safety*: tombol `Stop` pada `MySQL` (`8303`) atau `Nginx` (`8235`) tidak memberi petunjuk dampak (*"4 sites depend on Nginx"*), tidak menampilkan state `Downloading (SHA-256 64%)` maupun `Port conflict`, serta status `MongoDB` (`Ready` di `11` vs `Running :27017 RS-3` di `12`) saling bertentangan.

### Rekomendasi Aksi Konkret
1. **Pisahkan Seksi *Installed & Running* (di atas, compact horizontal row/list dengan RAM/CPU, versi terpasang, dan aksi `Config` + `Logs` + `Stop` soft-red) dari *Available Catalog* (di bawah, grid sekunder dengan tombol `Install` beraksen cyan),** lalu dorong item `WSL only / Unavailable` ke paling bawah dengan `opacity: 0.5`.
2. **Hapus `Select Category Filter` (`8214`) di toolbar kanan** (biarkan `Services Inner Rail` menjadi satu-satunya sumber navigasi kategori), atau ganti rail menjadi pure-filter kategori yang tersinkron dengan seluruh 36+ modul termasuk 5 engine DB Wave 8.
3. **Standarkan aksi kartu & komponen DS:** Instansiasi master `Button/*`, `Badge/*`, dan `Input/*`; samakan border token `Btn Config` & `Btn Stop`; tampilkan tombol `Manage / Config` konsisten di seluruh service terinstal; konversi teks `"php"` pada `VendorTile/PHP` menjadi vektor murni.

---

## Screen 12 — 12 Databases (Light)

* **Frame ID:** `7181`
* **Dimensi:** `1440×900` (`Databases Canvas` ID `7337`: `1220×816`)
* **Mode:** Architectural Light
* **Row / Wave:** Row 4 (Stack & Ops · Wave 8 9-Engine Multi-DB Upgrade)

### Skor 6 Pilar
| Visual Craft & Density | UX & Cognitive Load | Token & Component Hygiene | PRD & Flow Alignment | Frontend / Tauri Feasibility | Edge Cases & Destructive Safety | **Rata-Rata** |
| :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **6.5** | **5.5** | **5.2** | **6.2** | **7.2** | **6.5** | **6.2 / 10.0** |

**Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Pemisahan tegas `MySQL 8.4 (:3306)` dan `MariaDB 11.4 (:3307)` pada `DB Engine Rail` (`22188`) dengan grup semantik (*Relational SQL*, *Document & Vector*, *Analytics & Graph*) memecahkan masalah klasik Laragon/XAMPP tanpa menambah 9 item ke sidebar utama.
* Badge **`Non-destructive lock active`** (`Badge/DataLock`, ID `8418`) dan jalur backup eksplisit `%LOCALAPPDATA%\MyEnv\backups\mysql` (`8438`) sangat efektif membangun rasa aman pengguna terhadap keselamatan `DataDir`.
* Setiap baris database (`DBRow/shop_local` `8445` s.d. `8502`) menampilkan jumlah snapshot dan ukuran terkompresi (`2 snapshots · 18.4 MB`) dengan akses 1-klik ke modal `Snapshots` (`42`).

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Duplikasi IA Fatal (`Users · 3` Card vs Tab `Users & Access (3)`):** `DB Workspace Tabs` (`22190`) sudah membagi ruang kerja menjadi tiga tab: `Databases & Snapshots` (`22191`), `Instances & Clusters (3)` (`22193`), dan **`Users & Access (3)`** (`22195`). Namun tepat di bawah daftar database pada Tab 1, layar ini masih menampilkan seluruh kartu **`Database Users Card`** (`8521`: `"Users · 3"`, `"+ Add user"`, plus 3 chip user `8527`–`8533`)! Ini sisa tempelan desain pra-Wave 8 yang membuat Tab 3 (`Users & Access`) kehilangan alasan eksistensi atau malah menduplikasi CRUD user di dua tempat.
* **[High] Rail 9 Engine Padat Teks Tanpa Ikon `VendorTile/*` & Menyalahi Bahasa State Aktif:** `DB Engine Rail` (`22188`, `228×780px`) menumpuk 9 engine teks polos (`42px` per baris) **tanpa satu pun ikon `VendorTile/*`**, padahal Page `01` sudah susah payah membuat 9 Pure-SVG master (`MariaDB`, `SQLServer`, `SQLite`, `ClickHouse`, `Neo4j`, `Qdrant`). Dot hijau status (`● :3306 · 3-node`, `22204`) ternyata bukan komponen dot melainkan karakter Unicode `●` di dalam string mono! Lebih buruk lagi, state aktif `RailDB/MySQL Active` (`22202`) memakai kotak border cyan 4-sisi (`#0284C7` + fill `#0284C714`), inkonsisten dengan bahasa item aktif sidebar/rail di `11`, `13`, `16`, `19` (kartu putih + garis tepi kiri cyan `2px`). Di bagian bawah rail tersisa ruang kosong `~180px` sebelum tombol `+ Install engine` (`22231`).
* **[High] Ambiguitas Launcher & Nama Layer Basi Warisan Wave 1:** Pada `Engine Hero Actions` (`8422`), keempat tombol (`Open DbGate` `8423`, `phpMyAdmin` `8427`, `External client ▾` `8429`, `Reload` `8431`) seluruhnya flat outline putih dengan bobot visual sama—`Open DbGate` seharusnya menjadi aksi utama (*secondary-primary* atau subtle accent). Di belakang layar, nama layer masih mencerminkan desain lama yang cuma ditimpa teksnya: `Btn Open phpMyAdmin` (`8423`) -> teks `"Open DbGate"`, `Btn Adminer` (`8427`) -> teks `"phpMyAdmin"`, `Btn TablePlus` (`8429`) -> teks `"External client ▾"`. Di setiap baris DB, tombol `Open` (`8456`) juga ambigu: membuka di DbGate, phpMyAdmin, atau TablePlus?
* **[High] Form `Create DB` Boros Ruang `813px`, Nol Pencarian/Filter, Nol Pemilih Node Cluster:** `Input New DB Name` (`8440`) membentang `813px` kosong hanya untuk mengetik satu nama database, sementara untuk developer dengan 20+ database lokal **tidak ada search/filter database**, **tidak ada pemilih `Charset / Collation`** (esensial di MySQL/MariaDB), **tidak ada relasi site** (`Linked: shop.test`), dan **tidak ada Node Switcher** di header padahal engine `MySQL 8.4` sedang berjalan sebagai **`3-node` cluster** (`Primary writable` vs `Replica Read-only`).
* **[Medium] Inkonsistensi Status Lintas Layar & Ruang Kosong Bawah:** `DB Engine Rail` menampilkan `MongoDB 8.0` berstatus Running (`:27017 · RS-3`) dan `MariaDB 11.4` Running (`:3307 · 2-node`), bertentangan dengan `11 Services` di baris yang sama. Di bawah `Database Users Card` (`8521`) tersisa `~150px` ruang kosong.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Jika dibandingkan dengan **TablePlus** atau **DataGrip**, pengalaman memilih 9 engine di rail kiri tanpa ikon brand membuat seluruh daftar terlihat monoton dan memaksa pengguna membaca teks satu per satu. Menaruh `Users · 3` sebagai tiga chip pasif yang tidak bisa diedit di bawah `Databases & Snapshots` sambil menaruh tab `Users & Access (3)` di atas terasa seperti desain hasil *merge conflict* antar-gelombang fitur yang tidak pernah dirapikan.
* **Catatan Produk, Implementasi & QA:** Dari sisi Tauri/Rust, wiring 9 engine sekaligus + auto-inject koneksi multi-node ke DbGate + fallback Adminer adalah beban integrasi serius—desain harus memperjelas tombol default launcher dan memisahkan aksi per-node (Primary vs Replica) agar QA dapat memverifikasi `AC-DB-01` (blokir `Create DB` di Replica dengan shortcut `Switch to Primary`, sementara `Snapshots` tetap aktif).

### Rekomendasi Aksi Konkret
1. **Hapus `Database Users Card` (`8521`) dari Tab 1 (`Databases & Snapshots`)** dan pindahkan manajemen user sepenuhnya ke Tab 3 (`Users & Access`), lalu manfaatkan ruang tersebut untuk menampilkan detail kolom database (Site terkait, Engine/Collation, Jumlah Tabel, Ukuran, Last Snapshot).
2. **Tambahkan `20×20px` `VendorTile/*` mini icon** pada setiap baris di `DB Engine Rail` (`22188`), ganti Unicode `●` dengan dot komponen sejajar kanan, seragamkan gaya active rail ke `2px` left-accent bar, dan tampilkan status 3-node cluster melalui inline **Active Node Selector pill** (`Primary :3306 ▾`) di `Engine Hero Card`.
3. **Refaktor `Create DB Form Row` (`8439`)** menjadi bar gabungan: **Search databases (`flex-1`)** + tombol primary **`+ Create database`** (yang membuka popover/inline bar berisi Nama DB, Charset/Collation `utf8mb4_unicode_ci`, dan target Node), serta perbaiki nama layer basi `8423`/`8427`/`8429` dan jadikan `Open DbGate` tombol beraksen jelas.

---

## Screen 13 — 13 Tools & Binaries (Light)

* **Frame ID:** `7665`
* **Dimensi:** `1440×900` (`Tools Canvas` ID `7821`: `1220×816`)
* **Mode:** Architectural Light
* **Row / Wave:** Row 4 (Stack & Ops · Wave 9 Dual-Entry Toolbox Upgrade)

### Skor 6 Pilar
| Visual Craft & Density | UX & Cognitive Load | Token & Component Hygiene | PRD & Flow Alignment | Frontend / Tauri Feasibility | Edge Cases & Destructive Safety | **Rata-Rata** |
| :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **6.0** | **4.5** | **5.0** | **4.8** | **6.5** | **5.2** | **5.3 / 10.0** |

**Verdict Gate:** `CUT / MERGE`

### Yang Sudah Kuat
* Kartu **`Windows PATH Visual Editor`** (`8624`) dengan deteksi otomatis entri rusak (`03 C:\xampp\php` + badge amber `Path not found` + tombol merah `Remove`, `PathRow 3 Broken` ID `16101`) adalah fitur *killer* nyata bagi eks-pengguna Laragon/XAMPP di Windows.
* Penjelasan arsitektur **`Xdebug on-demand`** (`Row/Xdebug`, ID `8615`: routing `XDEBUG_TRIGGER` ke FastCGI pool sekunder `:9100` agar request lokal biasa tidak melambat) sangat cerdas dan langsung menjawab pain point utama developer PHP/Laravel.
* Dukungan **`PIE (PHP Installer for Extensions)`** (`Row/PIE`, ID `8604`) menunjukkan kesadaran ekosistem PHP modern pengganti PECL.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Skizofrenia Navigasi & Tumpang Tindih Total dengan Wave 9 `62 Toolbox Gallery`:** Di satu layar `1440×900` yang sama, pengguna digempur oleh **TIGA pintu masuk berbeda ke Floating Developer Toolbox**: (1) tombol global `Toolbox Ctrl+Shift+T` di `App/PageHeader`, (2) **`Toolbox Callout Card`** besar (`8575`, `228×126px`) di bawah `Tools Inner Nav`, dan (3) tab **`Utility Gallery (32)`** (`ToolsTab/Gallery`, ID `25022`) di dalam `Tools Detail Pane` (`8582`)! Lebih fatal lagi, menempatkan tab `Utility Gallery (32)` **di dalam pane kanan** sementara di kiri terpampang `Tools Inner Nav` (`8536`, berisi sub-halaman `Stack & Environment`) merusak hierarki mental: ketika user klik `Utility Gallery (32)`, apakah rail kiri mendadak menghilang, tetap menggantung tidak relevan, atau tiba-tiba meledak membuka Slide-Over Drawer `62`?! Tab TIDAK BOLEH membajak menjadi modal drawer!
* **[Critical] IA Kacau di Dalam `Tools Inner Nav` & Duplikasi Modul Lintas Aplikasi:**
  * Item aktif di kiri adalah **`Composer & PIE`** (`8541`), padahal **`CLI shims & binaries`** (`8549`) dan **`Environment (PATH)`** (`8564`) punya menu sendiri di rail kiri. Namun di halaman `Composer & PIE` itu sendiri, layar ini justru merender penuh kartu **`Windows PATH Visual Editor`** (`8624`) lengkap dengan 6 chip shims (`php`, `composer`, `node`, `npm`, `mysql`, `psql`) dan tabel reorder `PATH`! Lalu apa isi menu `CLI shims & binaries` dan `Environment (PATH)`?!
  * **`Public sharing`** (`ToolsNav/Sharing`, ID `8556`) adalah peninggalan basi Wave 1 yang kini **100% duplikat** dengan modul sidebar khusus **`Network -> Tunnels (Cloudflared & frpc)`** (`33`).
  * **`Xdebug on-demand`** (`8615`) adalah konfigurasi PHP runtime yang seharusnya hidup di **`Services -> PHP -> Extensions`** (`22`), bukan tersembunyi di bawah `Tools -> Composer & PIE`.
* **[High] Layout Timpang (`840px` Hardcoded) & Duplikasi Ikon Composer:** `Tools Detail Pane` (`8582`) dikunci pada lebar `840px` di dalam kanvas `1220px`, meninggalkan **ruang kosong kanan timpang `~120px`** (berbeda dari `12`, `14`, `15`, `16`, `17`, `18`). Selain itu, ikon `VendorTile/Composer` (`19324` dan `19343`) muncul **dua kali** bertumpuk dalam jarak 60px (di header halaman dan di baris pertama kartu).
* **[High] Ergonomi & Keamanan Windows PATH Editor Belum Matang:**
  * `+ Add path  ·  Open sysdm.cpl >` (`8627`) adalah **satu node teks tunggal** yang menggabungkan dua aksi berbeda dengan titik tengah—buruk secara aksesibilitas maupun implementasi.
  * Tombol `Up` (`16086`, `33×24px`) dan `Down` (`16088`, `48×24px`) terlalu kecil (gagal target klik nyaman `>= 32px`), tidak menyediakan drag-to-reorder, dan **tidak membedakan `User PATH` vs `System PATH`**—di Windows, menulis `System PATH` butuh elevasi UAC/Helper dan rawan batas karakter `2048`/`4096` serta potensi merusak binary OS jika tidak ada backup PATH otomatis!
* **[Medium] Kebersihan Komponen:** 0 komponen tombol/toggle/chip/badge dari `Component State Matrix`; `Switch/Xdebug On` (`8617`) dan 6 shim chips (`8629`–`8639`) seluruhnya frame manual; `VendorTile/PHP` (`19346`) masih memakai teks `"php"`.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Screen `13` adalah "laci serba ada" (*junk drawer*) tempat semua fitur yang tidak tahu mau ditaruh di mana akhirnya dilempar. Hasilnya: pengguna dihadapkan pada 3 CTA berbeda menuju Toolbox 32, sub-navigasi kiri yang isinya sudah bocor ke halaman pertama, dan ruang kanan yang timpang. Benchmark seperti **Raycast** atau **EnvKit** selalu menjaga batasan tegas antara *System Environment Setup* dengan *Quick Utility Launcher*.
* **Catatan Produk, Implementasi & QA:** Daripada mempertahankan layar gado-gado ini, MyEnv perlu keputusan produk tegas (**CUT / MERGE**): **potong total** overlap dengan `62` Toolbox Drawer (`Ctrl+Shift+T`), `Network` (`Public sharing`), dan `Services/PHP` (`Xdebug`). Sisanya (`CLI Shims & Windows PATH`, `Bundled CLI Tools: Composer/PIE/Git/gh`, `Config Backup`, `Laragon/Herd Importer`) jauh lebih jujur dan bersih jika dirombak menjadi halaman fokus **`Environment & Shims`** (atau `Setup & Migration` tanpa tab palsu `Utility Gallery (32)`).

### Rekomendasi Aksi Konkret
1. **CUT / MERGE scope tumpang tindih:**
   * **Hapus** tab `Utility Gallery (32)` (`25022`) dan `Toolbox Callout Card` (`8575`)—jadikan tombol header `Toolbox (Ctrl+Shift+T)` (`62`) sebagai satu-satunya pintu masuk kanonis untuk 32 utilitas (atau jika tetap ingin akses dari sidebar, jadikan `Toolbox` destinasi terpisah, bukan tab di dalam pane kanan `Tools`).
   * **Hapus** `Public sharing` (`8556`) -> arahkan sepenuhnya ke `Network` (`33`).
   * **Pindahkan** `Xdebug on-demand` (`8615`) ke `Services -> PHP -> Extensions` (`22`).
2. **Perbaiki IA internal & isi halaman sesuai sub-nav aktif:** Halaman `Composer & PIE` hanya memuat Composer, PIE, dan global packages; pindahkan **`Windows PATH Visual Editor`** (`8624`) secara penuh ke tab **`Environment (PATH)`** (`8564`) dengan pemisahan eksplisit **`User PATH` vs `System PATH (Helper)`**, tombol terpisah `+ Add path` dan `Open sysdm.cpl`, serta **`Export PATH backup`** sebelum mutasi.
3. **Hapus lebar fixed `840px`** pada `Tools Detail Pane` (`8582`) agar *fill* penuh selaras layar lain, dan hapus duplikasi ikon `VendorTile/Composer` (`19324`).

---

## Screen 14 — 14 Logs (Light)

* **Frame ID:** `8641`
* **Dimensi:** `1440×900` (`Logs Canvas` ID `8797`: `1220×816`)
* **Mode:** Architectural Light + Hybrid Neutral Graphite Dark Code Well (`variableModes: mode2` pada ID `10134`)
* **Row / Wave:** Row 5 (Debug & Observability)

### Skor 6 Pilar
| Visual Craft & Density | UX & Cognitive Load | Token & Component Hygiene | PRD & Flow Alignment | Frontend / Tauri Feasibility | Edge Cases & Destructive Safety | **Rata-Rata** |
| :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **7.8** | **7.2** | **7.0** | **7.8** | **7.0** | **6.2** | **7.2 / 10.0** |

**Verdict Gate:** `POLISH`

### Yang Sudah Kuat
* **Eksekusi Hybrid Dark Code Well Terbaik di Klaster 2A:** `Logs Dark Console Well` (`10134`, `896×772px`) memanfaatkan `variableModes: mode2` secara rapi, menghasilkan keterbacaan stream log yang tinggi dengan sorotan baris `[error]` (`#F871711A`) dan `[warn]` (`#FBBF241A`) yang langsung menonjol tanpa membuat mata lelah.
* Struktur informasi ringkas namun akurat: menampilkan path lengkap `%LOCALAPPDATA%\MyEnv\logs\nginx\error.log` (`10141`), ukuran file (`1.9 KB`), hitungan `All 12 / Errors 3 / Warnings 2`, serta metadata footer `Auto-scroll on · UTF-8 · CRLF` (`10238`) yang sangat relevan untuk Windows.
* `VendorTile/Nginx` (`19446`) beradaptasi bersih ke permukaan gelap well (`#1E232C`).

### Temuan Red-Team & Kelemahan Kritis
* **[High] Keterbacaan `11px` Mono & Gutter Nomor Baris Tidak Terkunci di Volume Tinggi:** Seluruh 12 baris log (`LogLine 01–12`, ID `10173`–`10228`) memakai **`JetBrains Mono 11px`**—di layar laptop Windows 1080p/1440p, `11px` mono cepat melelahkan mata saat membaca stack trace PHP panjang (benchmark Warp/VS Code memakai `12px–13px` dengan line-height `1.5`). Lebih teknis lagi, lebar teks nomor baris (`L1 Num`..`L12 Num`) tidak fixed—berubah-ubah antara **`9px` (`"11"`, ID `10224`) dan `15px` (`"04"`, ID `10189`)**, dan kotak teks pesan (`L1 Msg` `10177`) berdimensi tinggi `15px` sementara timestamp `20px`! Pada log produksi lokal `15,000+` baris, kolom timestamp akan bergeser miring (*ragged gutter*).
* **[High] Absennya Kontrol Krusial untuk High-Volume Live Tail:**
  * `Badge/LiveStream` (`10143`, `● Live`) hanya badge pasif, **tidak ada tombol `Pause / Resume stream`**! Saat loop error memuntahkan 100 baris/detik, pengguna tidak bisa membekukan stream untuk menyalin pesan error (meski footer bilang `Auto-scroll on`, tidak ada tombol interaktifnya).
  * `Input Filter Lines` (`10159`) tidak menyediakan toggle **Regex (`.*`)** atau **Match Case (`Aa`)**, dan tidak ada indikator jumlah match (`3 of 12,480 lines`).
  * Empat tombol ikon di kanan atas (`Btn Copy Log` `10146`, `Btn Wrap Log` `10149`, `Btn Clear File` `10152`, `Btn Reveal Explorer` `10155`) seluruhnya `28×28px` tanpa label atau tooltip cue; **`Btn Wrap Log` (`10149`) bahkan tidak menampilkan state aktif** padahal Line 06 & 11 jelas sedang di-wrap!
* **[High] Bahaya Misclick `Clear File` & Kunci File Windows (`OS Error 32`):** Tombol hapus file (`Btn Clear File`, ID `10152`, ikon tempat sampah netral) diletakkan berdempetan `4px` antara `Wrap` dan `Reveal in Explorer` tanpa pemisah atau warna danger. Di bawah rail kiri, `Btn Clear All Logs` (`10131`) langsung membersihkan seluruh log tanpa menyebutkan cakupan jumlah/ukuran file, dan baik desain maupun flow tidak menangani error klasik Windows ketika `nginx.exe`/`mysqld.exe` mengunci file log (wajib *truncate handle* atau `reopen`, bukan `unlink`).
* **[Medium] Pohon Log Kiri Terlalu Dangkal & Memecah `laravel.log`:** `Logs Tree Card` (`10093`) hanya menampilkan 3 service (dua di antaranya bernama sama persis `"error.log"`, `10104` & `10114`, tanpa `access.log`, `PostgreSQL`, `Redis`, atau `Mailpit`), meninggalkan `~320px` ruang putih kosong, dan memaksa developer pindah ke `Sites -> shop.test -> Logs` hanya untuk membaca `storage/logs/laravel.log` (`Log Tree Helper`, ID `10133`).
* **[Medium] Component Hygiene:** 0 komponen `Button/*`, `Input/*`, atau `Badge/*` ter-instantiate di kanvas.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Ini adalah **satu-satunya layar di Cluster 2A yang sudah mendekati standar `SHIP`**, dengan komposisi visual yang matang dan kontras gelap-terang yang nikmat dilihat. Namun sebagai alat kerja developer harian melawan **Warp** atau **VS Code Output Panel**, kekurangannya terasa jelas pada detail mikro: font `11px` terlalu kecil, `Wrap` tidak punya active state, tidak ada `Pause`, dan dua file bernama `error.log` tanpa badge service di rail kiri memaksa pembacaan dua baris setiap kali berpindah file.
* **Catatan Produk, Implementasi & QA:** Implementasi frontend wajib memakai **virtualized list** (mis. `@tanstack/react-virtual`) + *ring buffer* (mis. tail 5.000 baris terakhir + tombol `Load older lines` untuk file `> 10 MB`), agar WebView2 tidak freeze saat PHP mengeluarkan 50 MB fatal loop. QA wajib menguji pembersihan log saat Nginx/MySQL sedang *Running* (Windows file lock test).

### Rekomendasi Aksi Konkret
1. **Naikkan ukuran teks stream ke `JetBrains Mono 12px / 20px`**, kunci lebar gutter nomor baris (`min-w-[44px] text-right`) dengan `tabular-nums`, dan samakan tinggi box baris pesan ke `20px`.
2. **Upgrade toolbar console:** Ubah `● Live` (`10143`) menjadi toggle interaktif **`● Live (Pause)`**, tambahkan tombol `Aa` & `.*` di dalam `Input Filter Lines` (`10159`), beri active highlight cyan pada `Btn Wrap Log` (`10149`), pisahkan `Btn Clear File` (`10152`) dengan divider + warna soft-red hover, dan tambahkan tombol **`Jump to bottom`**.
3. **Tambahkan grup collapsible `App logs` (mis. `shop.test/laravel.log`) dan `access.log` / `PostgreSQL` / `Redis`** di `Logs Tree Card` (`10093`) lengkap dengan ikon mini `16px` untuk menghilangkan ruang kosong `320px` sekaligus menyatukan debugging log di satu layar.

---

## Screen 15 — 15 Dumps & Debug Inspector (Light)

* **Frame ID:** `9125`
* **Dimensi:** `1440×900` (`Dumps Canvas` ID `9281`: `1220×816`)
* **Mode:** Architectural Light + Hybrid Neutral Graphite Dark Inspector Well (`variableModes: mode2` pada ID `10338`)
* **Row / Wave:** Row 5 (Debug & Observability)

### Skor 6 Pilar
| Visual Craft & Density | UX & Cognitive Load | Token & Component Hygiene | PRD & Flow Alignment | Frontend / Tauri Feasibility | Edge Cases & Destructive Safety | **Rata-Rata** |
| :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **7.2** | **5.2** | **5.8** | **5.8** | **5.5** | **6.0** | **5.9 / 10.0** |

**Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Split master-detail antara feed event terang (`Dumps Event Feed Card`, ID `10269`) dan panel inspektor Hybrid Dark (`Dumps Dark Inspector Well`, ID `10338`) memberikan pemisahan visual yang tegas antara pemindaian daftar dan pembacaan detail SQL/JSON.
* Badge **`N+1 (14x)`** (`10281`) dan **`Slow 245 ms`** (`10283`) + banner diagnostik merah lembut (`NPlusOne Banner`, ID `10349`) serta tombol **`Open in editor`** (`Caller Box`, ID `10386`) sangat jelas mengarahkan perhatian developer ke bottleneck performa.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Kolaps Total di Bawah Volume Nyata (Nol Search, Nol Pause, Nol Request Grouping):** Satu kali memuat halaman dashboard Laravel nyata menghasilkan **40–120 query SQL, 10+ views, 15 events, dan beberapa `dump()`** dalam 200ms. `Dumps Filter Bar` (`10239`) **TIDAK memiliki kotak pencarian** (tidak bisa cari nama tabel, controller, atau trace ID `#tr_88a2`), **TIDAK memiliki tombol Pause/Freeze**, **TIDAK memiliki toggle cepat `Issues only (N+1 & Slow)`**, dan **TIDAK mengelompokkan event per HTTP Request / Job Trace**! Dibandingkan **LaraDumps, Spatie Ray, atau Laravel Telescope**, feed datar tanpa grouping akan langsung menjadi banjir log tak terbaca dalam 3 detik.
* **[Critical] Kontradiksi State Filter & Tab Hilang dari PRD:**
  * `Select Dump Site` (`10241`) sedang memilih **`shop.test`**, tetapi `EventRow 4 HTTP` (`10307`) justru menampilkan event milik **`api.test · main`**! Data mockup tidak konsisten dengan filternya sendiri.
  * Tab **`Views`** yang wajib ada menurut `DESAIN.md` §5.9 (`All, Dumps, SQL, Mail, Views, Events, Jobs, HTTP`) dan `PRD.md` §4.7 **hilang sama sekali** dari `Type Segmented Tabs` (`10247`).
  * `Chip/GitBranch` (`10245`, `"main"`) tidak memiliki ikon chevron dropdown meski `DESAIN.md` mensyaratkan dropdown filter branch Git.
* **[High] Data Mockup "Sihir" yang Menyesatkan Implementasi (`EXPLAIN` & Eloquent Eager-Load):** Di dalam `Dumps Dark Inspector Well` (`10338`):
  * Bagian `BINDINGS & EXECUTION PLAN` (`10369`) memajang `explain: ALL table scan · 4,820 rows`. Dari mana datangnya hasil `EXPLAIN`? Collector HTTP/VarDumper hanya menerima telemetri pasif dari PHP—menjalankan `EXPLAIN` otomatis berarti MyEnv harus menyadap kredensial DB proyek lalu mengeksekusi query ulang ke MySQL secara aktif (berisiko deadlock/side-effect dan gagal jika koneksi berbeda). Fitur ini **tidak ada di `PRD.md` §4.7** dan menjadi jebakan ekspektasi bagi engineer!
  * Demikian pula saran otomatis `Order::with('items')` (`Alert Banner Hint`, ID `10351`) membutuhkan AST/ORM introspection yang jauh melampaui deteksi pola query identik (`AC-DBG-02`).
* **[High] Keterbatasan Layout Inspektor untuk Payload Besar:** `SQL Code Box` (`10355`) hanya mendapat tinggi `118px` (dibangun dari 4 baris teks manual `SQL L1`–`SQL L4` `10356`–`10366`) tanpa expand/wrap toggle, sementara di bawah `Caller Box` (`10386`) terdapat **`~200px` ruang kosong hitam** di `Dark Inspector Body` (`10352`). Di panel kiri, baris event memiliki tinggi sempit `84px` dengan tinggi teks query `15px` (`E1 Query` `10285`) tanpa wrap/ellipsis guard untuk SQL panjang.
* **[High] Kebersihan Komponen & Nama Layer Terbalik:** 0 komponen UI ter-instantiate di kanvas; layer `Tab/SQL Active` (`10252`) dinamai `Active` padahal secara visual **`Tab/All` (`10248`)** yang aktif! Selain itu, `Badge/Collector` (`10263`, `"Collector :9912 / :7686"`) tidak menjelaskan port mana yang VarDumper TCP vs HTTP telemetry dan tidak memberi akses cepat ke pengaturan `auto_prepend_file` / snippet integrasi.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Visualnya terlihat "canggih" pada demo 6 baris yang dikurasi, tetapi akan **hancur di dunia nyata**. Memakai `15 Dumps` tanpa search bar, tanpa pengelompokan per request (`GET /orders · 18 queries · 245ms`), dan tanpa tombol Pause saat mengembangkan Laravel sama saja seperti memakai DevTools Network tanpa filter dan tanpa clear-on-preserve.
* **Catatan Produk, Implementasi & QA:** Hapus janji palsu `EXPLAIN` otomatis (ganti dengan tombol on-demand **`Run EXPLAIN`** jika DB lokal terdeteksi, atau tampilkan `Occurrences: 14x · Total: 245.4 ms · Avg: 17.5 ms` yang 100% akurat dari collector). Pastikan arsitektur backend membatasi ring buffer (mis. maks 1.000 event) agar memori tidak bocor saat menjalankan seeder/queue batch besar.

### Rekomendasi Aksi Konkret
1. **Tambahkan toolbar debugging esensial:** Kotak **Search** (`Filter query, dump, controller...`), tombol **Pause/Resume capture**, chip filter cepat **`Alerts only (N+1 / Slow)`**, toggle **`Group by Request`**, serta kembalikan tab **`Views`** dan tambahkan chevron pada dropdown branch `main ▾` (`10245`).
2. **Perbaiki kejujuran data & konsistensi mockup:** Hapus `api.test` dari hasil filter `shop.test` (`10307`), ubah `explain: ALL table scan` menjadi metrik riil collector + tombol opsional **`Run EXPLAIN on shop_local`**, dan ganti saran ajaib `Order::with('items')` menjadi diagnosis jujur (`"14 identical normalized queries from OrderController.php:84"`).
3. **Perbaiki ergonomika inspektor & collector:** Jadikan `Badge/Collector` (`10263`) klikabel membuka popover status `auto_prepend_file` per site + copyable snippet; jadikan `SQL Code Box` (`10355`) fleksibel mengisi ruang mati `200px`; perbaiki nama layer `Tab/SQL Active` (`10252`).

---

## Screen 16 — 16 Mailpit (Light)

* **Frame ID:** `9609`
* **Dimensi:** `1440×900` (`Mailpit Canvas` ID `9765`: `1220×816`)
* **Mode:** Architectural Light
* **Row / Wave:** Row 5 (Debug & Observability)

### Skor 6 Pilar
| Visual Craft & Density | UX & Cognitive Load | Token & Component Hygiene | PRD & Flow Alignment | Frontend / Tauri Feasibility | Edge Cases & Destructive Safety | **Rata-Rata** |
| :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **7.4** | **6.2** | **4.8** | **3.8** | **4.5** | **5.5** | **5.4 / 10.0** |

**Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* `Mailpit Service Control Strip` (`10392`) merangkum informasi penting secara instan: versi `Mailpit 1.22`, status `Running`, chip `SMTP 127.0.0.1:1025`, chip `Web UI :8025`, plus tombol bernilai tinggi **`Copy SMTP config`** (`10405`, langsung salin blok `.env` Laravel/Node!) dan `Open in browser` (`10407`).
* Secara estetika murni, mockup 3-kolom inbox (`Mailpit Embedded Inbox Card`, ID `10415`) terlihat sangat bersih, tenang, dan selaras dengan bahasa visual Light Mode MyEnv.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Kontradiksi Arsitektur Total (PRD `<iframe>` vs Mockup Custom Client):** Baik `PRD.md` §4.7 maupun `DESAIN.md` §5.10 menyatakan secara eksplisit bahwa halaman Mailpit **menyematkan Web UI Mailpit `:8025` melalui `<iframe>` localhost**. Namun Screen `16` (`10415`) justru menggambar **aplikasi email client React kustom penuh** bergaya Geist dengan fitur **`By site` (`shop.test`, `api.test`, `portal.test`, ID `10432`)** yang **TIDAK ADA** di Mailpit UI bawaan!
  * **Konsekuensi Fatal:** Jika frontend mengikuti PRD (`<iframe src="http://127.0.0.1:8025">`), hasil implementasi akan terlihat 0% mirip dengan Screen `16` (muncul Bootstrap UI Mailpit dengan double sidebar, tema bentrok, double scrollbar, dan tanpa filter `By site`). Sebaliknya, jika frontend harus membangun ulang klien email seperti Screen `16` via Mailpit REST API (`/api/v1/messages`) + WebSocket + HTML sandboxed preview, itu adalah fitur besar yang belum dibudgetkan di PRD dan justru **menghilangkan fitur emas Mailpit bawaan** (Desktop/Tablet/Mobile viewport preview, HTML Check/Spam score, Attachment download, Release SMTP, Mark all read)!
* **[High] Pelanggaran Aturan Monogram (`Tile/MailpitHero` Memakai Huruf `"M"`):** `DESAIN.md` §3.2 melarang keras ikon monogram huruf, dan Page `01` sudah menyediakan **`VendorTile/Mailpit`** (yang sudah dipakai di `11 Services`, ID `19306`). Namun di Screen `16`, `Tile/MailpitHero` (`10394`) masih memakai teks mentah `"M"` (`M Glyph`, ID `10395`) di atas kotak `#EFF6FF`!
* **[High] Kliping Snippet & Lebar Preview Sempit untuk Email HTML Nyata (`600px`):**
  * Di `Mailpit Message List` (`10443`, `348px`), seluruh 5 baris snippet (`M1`–`M5`, ID `10454`–`10480`) terpotong mendadak (`"Total IDR 1,450,..."`, `"returned 503 on attemp..."`) dalam kotak tinggi `15px`.
  * Di `Mailpit Preview Pane` (`10481`, `626px`), kartu `Rendered Email Card` (`10499`) hanya selebar `520px`—padahal 90% template email HTML produksi (Laravel Mail, MJML, React Email) berlebar standar **`600px–680px`**, sehingga akan langsung meluber horizontal tanpa tombol collapse `Mailpit Inbox Rail` (`196px`) atau toggle viewport `Desktop / Mobile`!
  * Tidak ada aksi per-pesan (`Delete message`, `Download .eml`, `Mark unread`), tidak ada indikator lampiran pada baris pesan (meski rail kiri mengklaim `Attachments 3`), dan tidak ada utilitas developer tercepat di lokal: deteksi/salin **OTP / Verification URL** 1-klik.
* **[High] Risiko Keamanan XSS & Inkonsistensi Destructive Button:**
  * Merender HTML email di dalam WebView2 Tauri (jika memilih custom client) tanpa **`<iframe sandbox="" srcdoc=...>`** ketat membuka celah XSS / akses `window.__TAURI__`! Tidak ada anotasi atau guard keamanan ini di desain.
  * **`Btn Delete All Mail` (`10411`)** bergaya netral putih biasa tepat di sebelah **`Btn Stop Mailpit` (`10413`)** yang berwarna soft-red—padahal `Delete all` menghancurkan seluruh pesan uji coba secara permanen (sedangkan `Stop` reversibel), dan warna merah `Stop` di sini juga tidak konsisten dengan tombol `Stop` putih di `11 Services`.
* **[Medium] Component Hygiene & Redundansi Counter:** 0 komponen ter-instantiate di seluruh `Mailpit Canvas` (`9765`); counter `Inbox (12)` dan `2 unread` diulang dua kali berdekatan (`10422`/`10426` dan `10445`/`10446`).

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Screen `16` adalah jebakan klasik "mockup cantik tapi bohong secara teknis". Sebagai desainer, menggambar inbox kustom yang manis lalu menulis *"pakai iframe Mailpit"* di dokumen spesifikasi hanya memindahkan krisis ke tahap coding. Anda harus memilih satu jalur jujur: **Opsi A (Native API Client — mahal tapi superior)** di mana MyEnv memanggil Mailpit REST API/WS dan benar-benar menghadirkan `By site` + `Copy OTP` + `Desktop/Mobile toggle` + `sandbox iframe`, atau **Opsi B (Honest Thin Iframe Host — murah & zero maintenance)** di mana kanvas hanya merender kontrol strip atas + full-bleed iframe `:8025` dengan tema sinkron.
* **Catatan Produk, Implementasi & QA:** Rekomendasi paling pragmatis untuk v1.0: **Opsi B (Iframe Host jujur)** untuk menghemat 2 minggu engineering + mempertahankan 100% fitur asli Mailpit (HTML check, SpamAssassin, Responsive preview, Release SMTP, Attachments), ATAU jika produk bersikeras memilih **Opsi A**, maka PRD & Screen `16` wajib diperbarui dengan spesifikasi REST API `/api/v1/*`, `sandbox=""` CSP guard, attachment bar, per-row delete, dan collapsible rail agar email `600px` tidak terpotong.

### Rekomendasi Aksi Konkret
1. **Selesaikan kontradiksi arsitektur PRD vs Desain (Wajib sebelum dev):** Putuskan tegas antara **Native API Mailpit UI** (update `PRD.md`/`DESAIN.md` + tambahkan collapsible rail, viewport switcher `600px/375px`, attachment panel, per-message actions, dan spesifikasi `sandbox=""` iframe) ATAU **Embedded Mailpit Web UI (`:8025`)** (ganti area bawah `10415` menjadi frame embed jujur + state `Mailpit stopped` dengan tombol Start).
2. **Ganti `Tile/MailpitHero` (`10394` / `"M"` `10395`) dengan `INSTANCE` `VendorTile/Mailpit`** agar 100% patuh standar Pure-SVG.
3. **Beri semantik danger/konfirmasi pada `Delete all` (`10411`)** (dengan jumlah pesan: `"Delete all (12)"` + konfirmasi atau undo) dan seragamkan gaya tombol `Stop` dengan seluruh aplikasi.

---

## Screen 17 — 17 Cron & Scheduled Tasks (Light)

* **Frame ID:** `10516`
* **Dimensi:** `1440×900` (`Cron Canvas` ID `10672`: `1220×816`)
* **Mode:** Architectural Light
* **Row / Wave:** Row 6 (Automation, AI & Settings)

### Skor 6 Pilar
| Visual Craft & Density | UX & Cognitive Load | Token & Component Hygiene | PRD & Flow Alignment | Frontend / Tauri Feasibility | Edge Cases & Destructive Safety | **Rata-Rata** |
| :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **6.0** | **6.0** | **5.2** | **5.5** | **6.5** | **4.5** | **5.6 / 10.0** |

**Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Terjemahan ekspresi cron ke bahasa manusia (`Every minute` + `* * * * *`, `Daily at 02:00 AM` + `0 2 * * *`) berpasangan dengan hitung mundur (`Next in 14 sec`) dalam `JetBrains Mono` membuat jadwal mudah diverifikasi sekilas tanpa menebak sintaks POSIX cron.
* Badge keterkaitan proyek (`shop.test`, `shop_local`, `api.test`, `docs.test`) di samping judul job langsung menjelaskan konteks *working directory* eksekusi.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Celah Keamanan Privilege Escalation pada Copy Arsitektur Helper Daemon:** Lihat `Cron Daemon Status Card` (`12108`, teks `Daemon Info Text` ID `12111`):
  > *"Executed silently via MyEnv Per-SID Helper Daemon without console popup flashes."*
  **INI BAHAYA KEAMANAN SERIUS!** Mengapa perintah cron buatan user (`php artisan ...`, `npm run ...`, `mysqldump ... > ...`) dieksekusi oleh **Per-SID Helper Daemon yang berjalan dengan privilege elevated**?! Menjalankan arbitrary user shell commands melalui daemon berhak istimewa membuka lubang *Local Privilege Escalation (LPE)* total! Di Windows/Rust, menjalankan proses latar belakang tanpa popup konsol sama sekali **tidak membutuhkan Helper Daemon**—cukup `Command::new(...).creation_flags(CREATE_NO_WINDOW)` di proses user-space Tauri! Selain itu, `CronRow 2` (`12024`: `mysqldump -u root shop_local > %LOCALAPPDATA%\MyEnv\backups\shop.sql`) memakai shell redirection `>` yang rawan *command injection* dan setiap malam **menimpa** file `shop.sql` yang sama secara destruktif tanpa timestamp (sekaligus menduplikasi fitur `Databases -> Snapshots`).
* **[High] Ruang Kosong 40% (`~330px`) & Tidak Ada Output/History Run maupun State `Failed`:**
  * Di bawah `Cron Daemon Status Card` (`12108`), hampir separuh layar (`~330px`) dibiarkan kosong melompong. Padahal pain point #1 developer membuka layar Cron adalah **melihat stdout/stderr dan riwayat eksekusi terakhir** (exit code, durasi, error trace)!
  * Seluruh 3 job aktif (`J1`–`J3`) hanya menampilkan happy-path `last run OK`—nol visualisasi state **`Failed (exit 1)`** (merah) atau **`Running...`** (spinner + tombol `Kill`).
  * Tidak ada **header kolom tabel** (`Job / Command`, `Schedule`, `Status / Last run`, `Actions`), tidak ada **search/filter** (by site/status), dan ada **pengulangan judul 3 tingkat** (`Cron` di PageHeader -> `MyEnv Cron Jobs` di Tab -> `Scheduled tasks (Cron)` di header kartu `11976` setinggi `72px`).
* **[High] Kegagalan Kontras WCAG 1.4.11 pada `Switch 4 Off` & Risiko Overflow Perintah:**
  * `Switch 4 Off` (`12095` di `CronRow 4 DocsIndex`) memakai knob putih `#FFFFFF` (`Knob 4`, `12096`) di atas track `#F1F5F9` dengan border `#DBE4EE` — kontras batas hanya **`1.27:1`** (GAGAL WCAG 2.2 SC 1.4.11 `>= 3:1`!).
  * `J2 Cmd` (`12024`) sudah memakan lebar **`414px`** dari kolom `432px` (`12018`)—hanya tersisa `18px` sebelum menabrak kolom Schedule (`J2 Col Sched`, `12025`)! Perintah nyata yang lebih panjang (`php artisan queue:prune-batches --hours=48 --unfinished=72`) pasti terpotong/meluber.
* **[High] 3 Tab + Modal `+ New job` Tanpa Spesifikasi Layar & `Command shortcuts` Salah Tempat:** `Cron Tabs Bar` (`11968`) menjanjikan 3 tab lain (`Command shortcuts (6)` `16109`, `Templates` `11971`, `System Tasks` `11973`) plus tombol `+ New job` (`11984`), namun **nol frame** di seluruh 64 layar yang mendesain modal pembuat Cron maupun isi 3 tab tersebut. Apalagi `Command shortcuts (6)` adalah perintah on-demand (bukan jadwal berkala)—jauh lebih cocok menyatu di Command Palette (`Ctrl+K`) atau tab `Scripts` per site daripada mengotori modul `Cron`.
* **[Medium] Kebersihan Komponen & Ikon Aksi:** 0 komponen ter-instantiate di kanvas (`Switch 1–4`, `Btn Run/Log/More 1–4` semua manual); tombol `Run` (`12006`) dan `Log` (`12009`) berupa ikon `28×28px` polos tanpa label/tooltip, dan `Run now` tidak memiliki guard anti-overlap (jika job 1 menit masih berjalan).

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Screen `17` terasa seperti halaman CRUD versi awal yang berhenti setengah jalan: atasnya mengulang judul tiga kali, tengahnya berupa 4 baris padat tanpa header kolom dan nyaris overflow pada baris 2, lalu separuh bawah layar kosong total. Bandingkan dengan **Laravel Forge / GitHub Actions / Cronicle**: layar scheduler yang hebat langsung menempelkan **Hybrid Dark Run Output Drawer/Pane** di separuh bawah saat baris diklik, sehingga developer langsung melihat output `artisan schedule:run` tanpa lompat-lompat halaman.
* **Catatan Produk, Implementasi & QA:** Temuan keamanan soal `Helper Daemon` (`12111`) adalah **blocker P0** bagi arsitektur security—jangan pernah mengeksekusi cron job user dengan privilege elevated! Ganti narasi ke **Unprivileged Background Scheduler (`CREATE_NO_WINDOW`)** yang mewarisi `.myenv` runtime shim milik proyek terkait, serta wajib lengkapi desain modal **`+ New Cron Job`** (visual cron builder + preview 3 jadwal berikutnya + working directory + overlap lock + timeout).

### Rekomendasi Aksi Konkret
1. **Perbaiki arsitektur & copy keamanan (`12111`):** Ubah menjadi *"Executed silently in user space (`CREATE_NO_WINDOW`) using each site's pinned `.myenv` runtime—zero elevated privileges, zero console popup flashes."* dan ganti contoh `CronRow 2` agar tidak menimpa `shop.sql` dengan shell redirect `>`.
2. **Manfaatkan `330px` ruang mati bawah untuk Hybrid Dark `Last Run Inspector`:** Menampilkan riwayat 5 eksekusi terakhir (`OK / Failed · exit code · duration`) + output `stdout/stderr` saat baris job dipilih, serta tampilkan minimal 1 contoh baris **`Failed (exit 1)`** untuk verifikasi visual error state.
3. **Perbaiki tabel, kontras & cakupan:** Hapus duplikasi header kartu `72px` (`11976`), tambahkan column headers + search/site filter + ellipsis truncation pada `Col Job`, perbaiki kontras `Switch 4 Off` (`12095`) dengan track `#CBD5E1` / border `#94A3B8` (`>= 3:1`), desain modal `+ New job`, dan evaluasi memindahkan `Command shortcuts` ke `Ctrl+K` / `Sites -> Scripts`.

---

## Screen 18 — 18 AI & MCP Hub (Light)

* **Frame ID:** `11000`
* **Dimensi:** `1440×900` (`AI MCP Canvas` ID `11156`: `1220×816`)
* **Mode:** Architectural Light
* **Row / Wave:** Row 6 (Automation, AI & Settings · Tab 1 dari 4 bersama `24`, `36`, `25` + Modal `26`)

### Skor 6 Pilar
| Visual Craft & Density | UX & Cognitive Load | Token & Component Hygiene | PRD & Flow Alignment | Frontend / Tauri Feasibility | Edge Cases & Destructive Safety | **Rata-Rata** |
| :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **6.2** | **5.5** | **5.0** | **6.2** | **7.2** | **5.8** | **6.0 / 10.0** |

**Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Hero security posture (`MCP Server Status Hero Card`, ID `12122`) langsung mengomunikasikan tiga prinsip *defense-in-depth* MyEnv: `127.0.0.1 only · CORS & secret masking active`, switcher transport `Streamable HTTP | stdio bridge`, dan Bearer token bermasker (`myenv_tok_••••••••a9f2`).
* Klasifikasi risiko warna pada tabel policy (`Read-only` netral, `Mutating` amber, `Destructive` merah pada `delete_site`, `12208`) membantu pengguna memindai permukaan serangan MCP dengan cepat.
* Kartu **`Recent audit log`** (`12237`) menampilkan klien pemanggil (`Claude Code`, `Cursor`, `Antigravity`), latensi (`18 ms`, `142 ms`), dan status persetujuan (`Auto`, `Allow once`, `Denied`).

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Tabel 26 Tool Tidak Bisa Dioperasikan (Nol Search, Nol Toggle `Enabled`, Nol Affordance Dropdown):**
  * `Tool Policies Card` (`12153`) mencantumkan **`26 built-in tools`** (`12155`), namun **tidak ada kotak pencarian** untuk mencari tool tertentu (mis. `server_exec` atau `memory_save`).
  * `DESAIN.md` §5.12 secara eksplisit mensyaratkan *"Daftar 26 built-in tools dengan toggle `Enabled` dan selector kebijakan (`Auto allow`, `Confirm prompt`, `Disabled`)"*, tetapi **kolom toggle `Enabled` lenyap sama sekali** dari tabel!
  * Seluruh pill policy (`R1–R6 Policy Pill`, ID `12174`, `12182`, `12190`, `12198`, `12206`, `12214`) tampil seperti **badge read-only polos tanpa ikon chevron `▾`**—tidak ada indikasi visual bahwa pengguna bisa mengkliknya untuk mengubah kebijakan ke `Auto allow` / `Confirm prompt` / `Disabled`!
  * Filter `Policy Filter Group` (`12156`) hanya memiliki `All | Read-only | Mutating`, meninggalkan kategori **`Debug`** (`list_sql_n_plus_one`, `12189`) dan **`Destructive`** (`delete_site`, `12213`) tanpa filter yang jelas.
* **[High] Duplikasi Scope dengan Tab 3 (`36 AI Hub - Coding CLIs & Agents`):** Kolom kanan atas diisi **`Connected Clients Card`** (`12217`, `396×198px`) yang mendaftar `Claude Code`, `Antigravity`, `Cursor IDE` + catatan tentang `Codex CLI, Gemini CLI, OpenCode`, padahal **Tab 3 (`36`) sudah didedikasikan penuh untuk 6 AI Coding CLIs tersebut**! Kartu duplikat ini memakan `198px` tinggi kolom kanan sehingga **`Recent audit log`** (`12237`) terhimpit menjadi 4 baris sempit tanpa bisa menampilkan detail argumen/error atau filter per klien.
* **[High] Cacat Presisi Visual (Token Chip Kopong `794px`, Kolom Tabel Zig-Zag, Ruang Kosong Card):**
  * `MCP Token Chip` (`12145`) membentang selebar **`794px`** dengan **`~530px` ruang abu-abu kosong** antara token bermasker (`221px`) dan tautan `Copy` (`30px`)! Area seluas itu mubazir—seharusnya memuat tombol `Reveal`, `Copy MCP JSON`, dan toggle interaktif `Mask secrets` / `Allow remote (OFF)`.
  * Pada `ToolRow 1–6` (`12168`–`12208`), container kanan (`R1–R6 Right`, ID `12172`=`191px`, `12188`=`170px`, `12196`=`182px`, `12212`=`197px`) menggunakan *hug-content* alih-alih lebar kolom tetap—mengakibatkan teks `Read-only`, `Debug`, `Mutating`, dan `Destructive` **bergeser zig-zag** dan tidak sejajar dengan header kolom `Category` (`12166`, dalam `180px`)!
  * Di bawah `ToolRow 6` (`12208`), masih ada **`~120px` ruang putih kosong** di dalam `Tool Policies Card` (`12153`, tinggi `581px`) tanpa indikator scroll `"Showing 6 of 26 tools"`, sehingga sekilas terlihat seolah hanya ada 6 tool.
* **[High] Risiko Operasional `Rotate token` & Celah Integrasi Wave 9:**
  * Mengklik `Rotate token` (`12150`) seketika memutus autentikasi seluruh klien AI aktif (`Claude Code`, `Cursor`, `Antigravity`). Tidak ada konfirmasi, peringatan dampak, atau opsi *"Rotate & re-inject ke klien terhubung"*.
  * Tidak ada **Panic Kill-Switch / Lock all mutating tools**, dan tidak mencerminkan kebijakan Wave 9 (**Remote Servers `Production` = MCP locked `Read-only`**).
* **[Medium] Beban Kognitif 4 Tab Lintas Domain & Component Hygiene:** Menyatukan *Security Governance* (`18`), *Knowledge Graph* (`24`), *Agent CLI Orchestration* (`36`), dan *Local LLM Inference* (`25`) dalam 1 hub cukup padat—penting agar tiap tab tidak saling menduplikasi widget. Secara DS, 0 komponen UI ter-instantiate di `AI MCP Canvas` (`11156`).

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Sebagai pusat kendali keamanan AI (*security control plane*), Screen `18` terlihat bagus dari jauh tapi gagal saat diuji interaksi nyata. Pill kebijakan tanpa chevron `▾` membuat tabel terlihat statis; kolom `Category` yang zig-zag merusak kesan *precision dev-tool* ala Linear; dan `MCP Token Chip` selebar `794px` yang 70%-nya kosong terlihat seperti layout *flex-grow* yang lupa diberi konten.
* **Catatan Produk, Implementasi & QA:** Pemisahan peran antara `18` (MCP Server + Policies + Audit) dan `36` (AI CLIs + Skills + Sessions) harus tegas: hilangkan kartu `Connected AI clients` dari `18` (cukup tampilkan pill ringkas `3 clients connected >` yang melompat ke Tab 3), lalu dedikasikan seluruh kolom kanan `18` untuk **Live MCP Audit Log & Inspector** (klik baris audit -> lihat argumen JSON ter-mask + durasi + hasil, konsisten dengan modal `26`).

### Rekomendasi Aksi Konkret
1. **Perbaiki `Tool Policies Card` (`12153`):** Tambahkan **Search input** di header card, tambahkan filter **`Destructive`**, kembalikan kolom toggle **`Enabled`** sesuai `DESAIN.md`, tambahkan ikon chevron **`▾`** pada seluruh policy selector pill (`Auto allow ▾` / `Confirm prompt ▾` / `Disabled ▾`), kunci lebar kolom `Category` (`w-[100px]`), dan beri indikator scroll (`Showing 6 of 26 tools`).
2. **Hapus duplikasi `Connected Clients Card` (`12217`)** (ganti menjadi link pill `3 AI clients connected >` di hero bar menuju Tab 3 `36`) dan perluas **`Recent Audit Log`** mengisi penuh kolom kanan dengan filter klien/status serta preview payload saat baris dipilih.
3. **Padatkan `MCP Endpoint Bar` (`12141`):** Kecilkan `MCP Token Chip` (`12145`), tambahkan tombol `Eye (Reveal)` + `Copy JSON config`, jadikan `Secret masking` & `Prod servers: Read-only` kontrol eksplisit, serta tambahkan konfirmasi + opsi *"Rotate & re-inject"* pada `Btn Rotate Token` (`12150`).

---

## Screen 19 — 19 Settings (Light)

* **Frame ID:** `11484`
* **Dimensi:** `1440×900` (`Settings Canvas` ID `11640`: `1220×816`)
* **Mode:** Architectural Light
* **Row / Wave:** Row 6 (Automation, AI & Settings · Berpasangan dengan Wave 6/7 `37 Settings - Appearance, Editor & Sidebar Modules`)

### Skor 6 Pilar
| Visual Craft & Density | UX & Cognitive Load | Token & Component Hygiene | PRD & Flow Alignment | Frontend / Tauri Feasibility | Edge Cases & Destructive Safety | **Rata-Rata** |
| :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **6.2** | **5.0** | **4.5** | **5.2** | **7.8** | **5.0** | **5.6 / 10.0** |

**Verdict Gate:** `CUT / MERGE`

### Yang Sudah Kuat
* Tata letak 2-pane (`Settings Inner Nav` `224px` + `Settings Detail Column`) familiar bagi pengguna desktop modern (Linear/Raycast/macOS Settings) dengan jarak antar-baris lega.
* Penjelasan drop-in locale i18n (`Open language files`, `12358`) dan dukungan switch `Modern popover | Classic menu` (`12364`) memberi kendali penuh pada power-user Windows.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Duplikasi Modul Penuh dengan `Network` (`34`–`35`) & Split Tidak Masuk Akal dengan `37`:**
  * Lihat grup `Web & network` (`12297`) di `Settings Inner Nav`: **`HTTPS (*.test) & CA`** (`12300`) dan **`Local DNS & Hosts`** (`12304`) adalah **duplikasi 1-lawan-1** dari halaman penuh **`35 Network - Proxy & Local CA`** dan **`34 Network - Hosts & Local DNS`**! Menaruh 2 panel pengaturan jaringan yang sama di dua destinasi sidebar berbeda (`Network` vs `Settings`) menciptakan *split-brain UX* yang membingungkan.
  * Lihat split antara `19 Settings (General)` vs `37 Settings (Appearance, Editor & Sidebar Modules)`: `19` menyimpan `Theme` dan `Reduce motion` di dalam kartu `Appearance, language & tray` (`12330`), sedangkan `37` menyimpan **App UI Font**, **Code Monospace Font**, **Monaco Editor**, dan **Sidebar Modules Visibility**! Akibatnya `19` terasa sangat tipis (setelah dikurangi `Theme` & `Language` yang sudah ada di `App/Titlebar`, plus `Check for updates` yang menduplikasi sub-nav `Updates` `12289`, plus `Helper Card` yang menduplikasi sub-nav `Privilege & helper` `12281` dan widget sidebar `11589`), sementara pengaturan visual `Appearance` terpecah di dua layar!
* **[Critical] Bug Logo Brand Jadi Ikon Hamburger (`≡`) & Copy Brand Basi (`"Polar Light"`):**
  * Lihat `Tile/MyEnvIdentity` (`12319` -> `Icon/MyEnvMark` `12320` -> `Logo Bars Path` `12321`) di sudut kiri atas `App Identity Card`: alih-alih memakai brand mark resmi **`Logo/StackedTerminalNode`** (seperti di `App/Titlebar` ID `11489`), kartu identitas aplikasi justru merender **ikon 3 garis datar seperti tombol menu hamburger (`≡`)**!
  * Lihat `RowA Sub` (`12335`): tertulis **"Switch between `Polar Light`, Neutral Graphite Dark, or Windows system theme."** Padahal `DESAIN.md`, `PRD.md`, dan `design/README.md` seluruhnya menamai tema terang sebagai **`Architectural Light`**! Copy usang yang lolos review.
* **[Critical] Kegagalan Kontras Non-Teks WCAG 2.2 SC 1.4.11 pada Toggle Switch `OFF`:** `Switch/ReduceMotion Off` (`12347` + `Motion Knob` `12348`) memakai knob putih `#FFFFFF` di atas track `#F1F5F9` dengan border `#DBE4EE` di atas kartu `#FFFFFF`—rasio kontras batasnya hanya **`1.27:1`** (di bawah syarat minimum **`3.0:1`** WCAG 2.2 SC 1.4.11), membuat switch hampir tak terlihat pada layar monitor TN/IPS terang!
* **[High] 9 dari 11 Sub-Halaman Settings Tidak Punya Desain (Termasuk Destructive `Reset`) & Tanpa Search Settings:** Dari 11 item di `Settings Inner Nav` (`12265`), hanya `General` (`19`) dan `Editor & sidebar modules` (`37`) yang didesain. Sembilan halaman lainnya—terutama **`Reset`** (`12293`, aksi paling destruktif di seluruh aplikasi!) serta **`Paths & portable mode`** (`12273`) dan **`Privilege & helper`** (`12281`)—tidak memiliki spesifikasi visual maupun guard konfirmasi. Selain itu, dengan 11 kategori settings, ketiadaan input **`Search settings...`** kalah jauh dibanding VS Code/Raycast.
* **[High] Lebar Timpang `840px`, Ruang Kosong `220px`, & Kebocoran Jargon Teknis pada Copy:**
  * Sama seperti `13 Tools`, `Settings Detail Column` (`12316`) di-hardcode `840px` sehingga meninggalkan margin kanan kosong `~130px` dan ruang kosong bawah `~220px`.
  * Copy di `RowC Sub` (`12352`: `"Drop a <code>.json file into DataDir\lang"`) menampilkan teks mentah `<code>` tanpa styling chip kode, dan `RowD Sub` (`12363`: `"Modern 280x440 tray popover"`) membocorkan dimensi piksel internal desain kepada pengguna akhir!
* **[Medium] Kebersihan Komponen:** 0 komponen UI ter-instantiate di `Settings Canvas` (`11640`); seluruh segmented control, select, toggle, dan kartu dibangun manual.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Screen `19` terasa seperti halaman "About + 4 toggle" yang dipanjangkan menjadi 11 menu sidebar demi terlihat lengkap, tetapi justru melanggar prinsip keringkasan **Linear / Raycast**: 2 menu menduplikasi modul `Network`, 2 kartu di halaman `General` menduplikasi 2 menu lain di rail kirinya sendiri (`Updates` dan `Privilege & helper`), logo aplikasi sendiri salah gambar jadi ikon hamburger `≡`, dan toggle `Reduce motion` nyaris menghilang karena gagal kontras `1.27:1`.
* **Catatan Produk, Implementasi & QA:** Jangan biarkan dua *source of truth* untuk `Hosts/DNS` dan `Local CA` hidup di `Network` sekaligus di `Settings`—itu resep pasti bug sinkronisasi state dan kebingungan pengguna. Rampingkan `Settings` dari 11 item menjadi **6–7 item kohesif** dan wajib tambahkan spesifikasi layar/modal untuk **`Reset` (typed confirm + preserve `Sites/` & `backups/`)** sebelum implementasi.

### Rekomendasi Aksi Konkret
1. **CUT / MERGE struktur navigasi Settings (11 -> 7 item bersih):**
   * **CUT** `HTTPS (*.test) & CA` (`12300`) dan `Local DNS & Hosts` (`12304`) dari `Settings` (ganti dengan 1 kartu tautan cepat `Open Network Hub >` pada `Global ports & VHost` agar tidak menduplikasi `34`/`35`).
   * **MERGE** `Theme` + `Reduce motion` dari `19` ke **`Appearance, Editor & Sidebar`** (`37`) sehingga seluruh pengaturan visual terkumpul satu atap; biarkan **`General` (`19`)** fokus pada *App Identity & Updates*, *Language*, *Startup & Autostart*, *System Tray*, dan *Paths & Portable Mode* (menghapus ruang kosong `220px` sekaligus memangkas redundansi sub-nav `Updates` & `Startup`).
2. **Perbaiki bug visual, brand & WCAG segera:**
   * Ganti `Icon/MyEnvMark` (`12320`) dengan `INSTANCE` **`Logo/StackedTerminalNode`** resmi.
   * Perbaiki copy `"Polar Light"` (`12335`) -> **`"Architectural Light"`**; hapus jargon `"280x440"` (`12363`) menjadi *"Modern tray popover with Master Power Switch..."*; ubah `<code>.json` (`12352`) menjadi `"locale JSON file (e.g. id.json)"`.
   * Perbaiki token track/border toggle switch state `OFF` (`12347` & `12095` secara global di `MyEnv Tokens`) ke kontras **`>= 3.0:1`** (mis. track `#CBD5E1` + border `#94A3B8` di Light Mode).
3. **Tambahkan `Search settings...` di puncak `Settings Inner Nav` (`12265`)**, hilangkan hardcode lebar `840px` (atau pusatkan secara intentional dengan `max-w-[960px]` yang konsisten), dan desain state **`Reset (Danger Zone)`** dengan konfirmasi ketik `"RESET"` + jaminan folder `Sites` dan `backups` tidak dihapus.
