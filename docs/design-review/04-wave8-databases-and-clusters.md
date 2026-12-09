# Red-Team Visual & Structural Review — Cluster 4: Wave 8 Databases & Clusters (Screens 50–55)

**Tanggal Audit:** 8 Desember 2026  
**Auditor:** Olivia — Senior UI/UX & Design Systems Co-Designer (Red-Team Panel)  
**Sumber Inspeksi:** `figcraft_figcraft-live` (Read-Only Visual Screenshot `maxSize: 1024` + Structural Node Audit `get_node`)  
**Cakupan:** Row 15 / Wave 8 — 6 layar (`50`, `51`, `52`, `53`, `54`, `55`)  
**Benchmark Kompetitif:** TablePlus, DataGrip, DBngin, EnvKit, PlanetScale, Supabase Dashboard  
**Referensi Kontrak:** [SERVICE_MANIFEST.md](file:///d:/Projects/MyEnv/docs/SERVICE_MANIFEST.md) · [PRD.md](file:///d:/Projects/MyEnv/docs/PRD.md) · [DESAIN.md](file:///d:/Projects/MyEnv/docs/DESAIN.md)

---

## Ringkasan Klaster & Scorecard Tabel (Screens 50–55)

> [!CAUTION]
> **Verdict Klaster 4 — RED ALERT (`Avg 4.6 / 10.0`, 0 `SHIP`, 0 `POLISH`, 2 `REWORK`, 4 `CUT / MERGE`):**  
> Wave 8 adalah **klaster dengan tingkat *scope bloat* dan pelanggaran arsitektur UI paling parah** di MyEnv. Enam layar ini mencoba menjejalkan kapabilitas orkestrasi HA enterprise (*MySQL Paxos Group Replication*, *15-replica GTID*, *MariaDB GTID*, *PostgreSQL WAL Streaming*, *MongoDB 3-node PSA Replica Set*, *SQL Server 2022 1.5 GB silent setup*, *ClickHouse* yang bahkan **tidak memiliki binary native Windows resmi**, dan *Neo4j JVM*) ke dalam alat dev lokal Windows yang sejatinya menargetkan **installer `< 25 MB` & RAM idle `< 120 MB`**. Parahnya lagi, [SERVICE_MANIFEST.md §5](file:///d:/Projects/MyEnv/docs/SERVICE_MANIFEST.md#L232-L237) sendiri **masih secara eksplisit menempatkan ClickHouse, Neo4j, SQL Server, dan MySQL/MariaDB Cluster pada v2.0 Open Plugin Market** (sementara `§2` line 85 masih bertuliskan `32 modul + 8 bundled tools`).

### Scorecard Ringkas (Screens 50–55)

| Screen | Frame ID | Vis | UX | DS | PRD | FE | QA | Avg | Verdict | Top Red-Team Issue |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| `50 Databases - MySQL Clusters & Replication (Light)` | `22408` | 6.2 | 5.0 | 5.5 | 4.8 | 4.5 | 4.2 | **5.0** | `REWORK` | Paxos Group Replication bloat di Windows + aksi `Failover test`/`Switch Primary` tanpa guard & menyatu string dengan `Snapshot` |
| `51 Databases - MariaDB Mandiri & GTID Cluster (Light)` | `22748` | 5.8 | 5.2 | 5.0 | 5.5 | 5.8 | 4.3 | **5.3** | `CUT / MERGE` | Tab `Instances & Clusters` bocor daftar DB, hilang tombol `Stop`/`Table Header`, GTID cluster mestinya DEFER-V2 & MariaDB standalone di-merge ke Screen `12` |
| `52 Databases - PostgreSQL Streaming & MongoDB Replica Set (Light)` | `23088` | 4.5 | 3.5 | 4.2 | 4.0 | 4.0 | 3.2 | **3.9** | `CUT / MERGE` | Pelanggaran fatal Master-Detail (pilih `PostgreSQL` malah tampil `MongoDB`), teks `MGN2 M` 270px terpotong di container 260px, hilang `+ Create cluster` |
| `53 Modal - Create Database Cluster & Multi-Instance (Light)` | `24298` | 6.0 | 4.8 | 5.5 | 5.0 | 4.5 | 4.0 | **5.0** | `REWORK` | Kontradiksi mock (`shop-gtid-cluster` `:13306-13308` aktif tapi dibilang `free (OK)`), 1–15 replika tanpa RAM guard, hilang input root password & tombol `X` |
| `54 Databases - Specialized Engines (SQL Server, ClickHouse, Neo4j, SQLite) (Light)` | `23428` | 5.0 | 3.5 | 4.5 | 3.2 | 2.5 | 3.8 | **3.8** | `CUT / MERGE` | **Blocker teknis:** ClickHouse tidak punya binary Windows native resmi & `:9000` bentrok MinIO/PHP; pilih `SQL Server` malah buka wall katalog 5 engine |
| `55 Databases - MySQL Clusters & Replication (Graphite Dark)` | `24008` | 5.5 | 4.5 | 4.0 | 4.2 | 4.5 | 4.0 | **4.5** | `CUT / MERGE` | Klon statis 100% mati (rail/tab/CTA nol link), bug `Theme Moon Icon`, 3 kebocoran fill `#D9D9D9` di `App/PageHeader`, dan `Active Edge Bar` nyangkut di `Dashboard` |

### Temuan Sistemik Lintas-Klaster Wave 8

1. **Bom Waktu Resource & Realita Windows Laptop:** Di `DB Engine Rail` seluruh 6 layar, sistem memamerkan skenario "normal" di mana **10 daemon database berjalan paralel sekaligus** (`MySQL 3-node` + `MariaDB 2-node` + `PostgreSQL 2-node` + `MongoDB RS-3`) — dan satu klik `Start 3-node quorum` pada `ha-quorum-gr` menjadikannya **13 proses DB aktif**. Di laptop Windows 16 GB RAM:
   - **Ledakan RAM:** 4–8 GB+ langsung tersedot hanya untuk buffer pool & WiredTiger cache idle, mengkhianati filosofi ringan DBngin/EnvKit.
   - **Windows Firewall & Port Hell:** Membuka 10–19 port TCP (`3306`, `3307`, `3308`, `5432`, `5433`, `13306–13308`, `13406–13408`, `23406–23408`, `27017–27019`, `1433`, `8123`, `9000`, `7474`, `7687`) memicu badai prompt Windows Defender Firewall dan tabrakan port (contoh nyata: ClickHouse Native `:9000` bentrok langsung dengan MinIO `:9000` & PHP FastCGI `:9000`).
   - **Kontradiksi Metrik Global:** `Stack Health & Helper Pill` di sidebar seluruh 6 layar tertulis **`6 running · MCP :7685`**, padahal `DB Engine Rail` menampilkan **`4 running`** dengan **10 node DB berjalan** (belum termasuk Nginx, PHP-CGI, Redis, Mailpit).
2. **Nol Komponen Reusabel & Anti-Pattern Single-String Action:** Seluruh `DB Engine Rail`, `DB Workspace Tabs`, `ClusterCard`, `TopoNode`, dan form modal adalah **raw `FRAME` copy-paste** (bukan `INSTANCE` komponen). Hampir seluruh bar aksi (`Config · Logs · Snapshot`, `Snapshot · Switch Primary`, `Open DbGate · pgAdmin · Promote standby · Recover WAL`, `Open DbGate · Copy replicaSet URI · Step down primary`) dibuat sebagai **1 `TEXT` node tunggal** dipisah middot `·`. Akibatnya: tidak memenuhi hit-target WCAG (`min 24×24px`), tidak mendukung focus/hover/disabled per aksi, dan **menyatukan tombol aman dengan tombol failover destruktif dalam jarak 4 pixel**.
3. **Topologi ASCII Palsu & Status Dot Rusak:** Panah `── GTID ──>`, `── WAL Stream ──>`, `<─ Paxos Quorum ─>` dan titik `●`/`○` adalah teks karakter mentah. Pada `TopoNode/*` di `50`, `51`, `52`, dan `55`, karakter `●` mewarisi warna teks utama (`#0F1729` hitam di Light Mode, `#ECEFF4` putih di Dark Mode) — gagal membedakan status sehat hijau vs error/stopped.
4. **Bug Chrome & Copy-Paste Sistematis:**
   - **Double Active Sidebar Indicator:** Di `Nav/Sidebar` semua 6 layar, `Nav/Dashboard Active` masih memiliki `Active Edge Bar` biru vertikal (`2px`) sementara `Nav/Databases` diberi kotak border biru.
   - **Layer Naming Debt:** Tab pertama di `50`, `51`, `52`, `54`, `55` masih dinamai `DBTab/Databases Active` walau tab aktifnya `DBTab/Clusters`; `RailDB/MySQL Active` di `51`, `52`, `54` masih ber-`fontWeight: 600` (Bold) mengalahkan engine yang benar-benar sedang aktif!
   - **Konflik `ThemeToggle`:** Pada `50`, `53`, dan `55`, `Titlebar/ThemeToggle` memiliki **2 `onClick` interactions bersamaan** (`dest: 1018` + `dest: 24008`/`22408`).

---

## Screen 50 — 50 Databases - MySQL Clusters & Replication (Light)

- **Metadata:** Frame ID `22408` · Dimensi `1440×900` · Mode `Architectural Light` · Row 15 / Wave 8
- **Skor 6 Pilar:**
  - Visual Craft & Density: **`6.2 / 10.0`**
  - UX & Cognitive Load: **`5.0 / 10.0`**
  - Token & Component Hygiene: **`5.5 / 10.0`**
  - PRD & Flow Alignment: **`4.8 / 10.0`**
  - Frontend / Tauri Feasibility: **`4.5 / 10.0`**
  - Edge Cases & Destructive Safety: **`4.2 / 10.0`**
  - **Rata-Rata:** **`5.0 / 10.0`**
- **Verdict Gate:** **`REWORK`**

### Yang Sudah Kuat
- **Token Binding Light Mode Bersih:** Seluruh permukaan, border, teks, dan badge semantik di kanvas (`Databases Canvas`, `id: 22573`) terikat rapi ke `VariableID:1..28` tanpa hex hardcoded liar pada kartu konten.
- **Konsep Guard Read-Only + Offloaded Snapshot Terkomunikasikan:** Penekanan visual amber pada `Replica · Read-only` (`R50B R` `id: 23824`, `R50C R` `id: 23830`) dan `Replica Safety Notice 50` (`id: 23833`) menjelaskan prinsip non-destructive DataDir retention serta offload snapshot di replica.
- **Informasi Teknis Windows Eksplisit:** Menyertakan port, Windows Named Pipe (`\\.\pipe\myenv-mysql-*`), dan DataDir terkunci pada tabel node (`NodeRow/Source 50` `id: 23815`) memudahkan debugging koneksi lokal dibanding tool yang menyembunyikan socket/pipe.

### Temuan Red-Team & Kelemahan Kritis
1. **`[Critical]` Scope Bloat Paxos Group Replication di Windows Native (`ClusterCard/GroupReplication 50`, `id: 23835`):**
   - Menawarkan `ha-quorum-gr` (3-node Single-Primary Group Replication, 6 port TCP `SQL :13406-13408` + `GR :23406-23408`) langsung di v1.0 bertentangan langsung dengan [SERVICE_MANIFEST.md §5](file:///d:/Projects/MyEnv/docs/SERVICE_MANIFEST.md#L237) yang menempatkan MySQL Cluster ke **v2.0 Open Plugin Market**. Di Windows native, 3 proses `mysqld.exe` XCom/Paxos pada `127.0.0.1` sangat rentan *quorum loss* saat laptop sleep/hibernate, memicu 6× prompt Windows Firewall, dan mengonsumsi `> 1.5 GB` RAM hanya untuk simulasi HA yang 99% lebih aman dijalankan lewat Podman Compose (`Screen 32`).
2. **`[Critical]` Aksi Destruktif Tanpa Guard & Tergabung dalam Single-String Text (`Btn Failover 50` `id: 23794`, `Btn Recover 50` `id: 23779`, `R50B A` `id: 23826`, `R50C A` `id: 23832`):**
   - `Failover test` (`23794`) dan `Recover replication` (`23779`) tampil sebagai tombol sekunder putih datar tanpa ikon warning, tanpa pratinjau dampak (memutus koneksi aktif, memutarbalikkan role, meminta kredensial root DPAPI), dan tanpa modal konfirmasi.
   - Di baris replica (`23826`, `23832`), teks **`Snapshot · Switch Primary`** adalah **1 single `TEXT` node** — aksi baca aman (`Snapshot`) menempel dengan aksi promosi/failover (`Switch Primary`). Salah klik beberapa pixel saat membackup bisa memicu perpindahan Primary tak diinginkan.
   - Aksi **`Config` dan `Logs` hilang dari baris Replica** (`mysql-rep-1`, `mysql-rep-2`), padahal saat `SQL_Thread` atau `IO_Thread` error, log error dan `my.ini` milik **Replica** adalah hal pertama yang wajib diperiksa DBA/developer!
3. **`[High]` Kontradiksi Data Port, Node Count & App Chrome (`RailDB/MySQL Active` `id: 22580`, `Tab2 Text` `id: 22616`, `Stack Health`):**
   - Rail kiri (`22582`) menyatakan **`● :3306 · 3-node`**, tetapi `shop-gtid-cluster` berjalan di **`:13306–13308`**. Ke mana instance standalone `:3306`? Tab header (`22616`) menyebut **`Instances & Clusters (3)`**, namun hanya ada 2 kartu cluster (`shop-gtid-cluster` dan `ha-quorum-gr`), sementara subtitle hero (`23775`) menyebut `3 active nodes`. Di kiri bawah, `Stack Health` melapor `6 running` padahal rail DB sendiri menjalankan 10 node!
4. **`[High]` Visual Topologi Menyesatkan & Fake ASCII Nodes (`Compact Topology Strip 50`, `id: 23798`):**
   - Panah teks `── GTID ──>` (`Topo Arrow GTID`, `id: 23802`) hanya menghubungkan `mysql-source` ke `mysql-rep-1`. Tidak ada konektor menuju `mysql-rep-2` (`23806`), sehingga secara visual `mysql-rep-2` tampak terputus atau *cascading* dari `rep-1`.
   - Status dot `●` pada `NSrc T` (`23800`), `NR1 T` (`23804`), dan `NR2 T` (`23807`) adalah karakter unicode berwarna hitam `#0F1729` (bukan emerald `#0F766E`), menciptakan kontradiksi sinyal warna dengan kolom `State & Lag` di tabel bawah.
5. **`[High]` Hilang Fitur Wajib PRD & Kontrol Operasional Dasar (`Hero50 Actions` `id: 23776`, `NodeRow/*`):**
   - `PRD.md §4.6` dan `DESAIN.md §5.7` mewajibkan **`External client ▾`** (`TablePlus`, `DBeaver`, `DataGrip`, `Copy DSN/URI`) dan **`phpMyAdmin`** — keduanya **hilang total** dari `Hero50 Actions`.
   - Tidak ada tombol **`Start / Stop` per-node**, tidak ada aksi **`Remove cluster`** (untuk membuktikan klaim *"Removing a cluster retains all DataDirs"*), dan kolom `Port, Windows Named Pipe & DataDir` (`R50A P` `id: 23817`) adalah teks datar `11px` tanpa tombol salin 1-klik yang dijanjikan `DESAIN.md §5.7`.
6. **`[Medium]` Prototype Wiring, Sidebar Leak & Typography Polish (`Titlebar/ThemeToggle` `id: 22431`, `DB Engine Rail` `id: 22574`, `Replica Safety Notice 50` `id: 23833`):**
   - `Titlebar/ThemeToggle` (`22431`) punya **2 `onClick` bentrok** (`dest: 1018` dissolve & `dest: 24008` instant).
   - 4 item rail (`SQLite` `22592`, `Qdrant` `22599`, `ClickHouse` `22603`, `Neo4j` `22606`) mati tanpa interaction; `DBTab/Users` (`22617`) mati; dan `DBTab/Databases Active` (`22613`) salah nama layer.
   - `Nav/Sidebar` menampilkan double active state (garis vertikal biru tertinggal di `Dashboard` sementara `Databases` ber-outline biru).
   - `Replica Safety Notice 50` (`23834`) wrap menjadi 2 baris dengan 1 kata yatim (*orphan*) `DataDirs` di baris kedua.

### Opini Jujur Panel (Red-Team Critique)
- **UI/UX & Visual Craft:** Secara permukaan tampak rapi layaknya dasbor PlanetScale mini, tetapi begitu dibedah, tata letaknya terlalu *"brosur arsitektur"* daripada workstation dev lokal yang pragmatis seperti **DBngin** atau **TablePlus**. Tidak ada metrik RAM/CPU per-instance (padahal 3–6 proses `mysqld.exe` menyala!), tidak ada kontrol stop per-node untuk menguji failover secara realistis, dan aksi-aksi krusial direduksi jadi deretan teks biru middot yang melanggar ergonomika klik.
- **Catatan Produk / Implementasi / QA:** Tim engineering Tauri/Rust akan tenggelam berbulan-bulan mengurus edge case Windows (`mysqld.exe` crash saat sleep, GTID `errant transactions`, `Super_read_only` race condition, Named Pipe ACL, dan Windows Firewall) hanya untuk fitur yang kurang dari 2% pengguna lokal butuhkan setiap hari. Di v1.0, MySQL **cukup mendukung Standalone Multi-Port Instances** (`:3306` MySQL 8.4 + `:3308` MySQL 8.0 bila perlu) dengan metrik RAM/CPU, `External client ▾`, dan `Snapshots`. GTID & Group Replication wajib di-defer ke **v2.0 Plugin Market** (sesuai `SERVICE_MANIFEST.md §5`) atau dialihkan ke template `Containers -> Compose` (`Screen 32`).

### Rekomendasi Aksi Konkret
1. **Pangkas Scope v1.0:** Pindahkan `ClusterCard/GroupReplication 50` (`ha-quorum-gr`) dan orkestrasi GTID multi-node ke **v2.0 Open Plugin Market**; ubah fokus Screen `50` menjadi **MySQL Multi-Instance (Standalone Multi-Port)** dengan metrik live RAM/CPU, port, Named Pipe klik-salin, dan toggle Start/Stop per-instance.
2. **Pecah Single-String Actions menjadi Komponen Tombol:** Ganti seluruh teks `Config · Logs · Snapshot` dan `Snapshot · Switch Primary` menjadi komponen tombol/ikon individual (`min 28px` height), kembalikan `Config` & `Logs` pada semua node, serta tambahkan dropdown `External client ▾` + `phpMyAdmin` di Hero.
3. **Tambahkan Safety Gate Operasional:** Jika mode clustering tetap didesain untuk blueprint v2.0, bungkus `Failover test`, `Switch Primary`, dan `Recover replication` dalam modal konfirmasi eksplisit dengan ringkasan dampak, prompt kredensial DPAPI, dan status *Degraded / Replication Lag / Broken* pada tabel.
4. **Perbaiki Data, Topologi & Chrome Hygiene:** Sinkronkan port `:3306` vs `:13306`, perbaiki hitungan `Stack Health`, ganti panah ASCII & dot teks hitam dengan SVG vector connector (fan-out 1-ke-N) + semantic status dot hijau, hapus duplicate `onClick` pada `22431`, dan bersihkan `Active Edge Bar` nyangkut di `Dashboard`.

---

## Screen 51 — 51 Databases - MariaDB Mandiri & GTID Cluster (Light)

- **Metadata:** Frame ID `22748` · Dimensi `1440×900` · Mode `Architectural Light` · Row 15 / Wave 8
- **Skor 6 Pilar:**
  - Visual Craft & Density: **`5.8 / 10.0`**
  - UX & Cognitive Load: **`5.2 / 10.0`**
  - Token & Component Hygiene: **`5.0 / 10.0`**
  - PRD & Flow Alignment: **`5.5 / 10.0`**
  - Frontend / Tauri Feasibility: **`5.8 / 10.0`**
  - Edge Cases & Destructive Safety: **`4.3 / 10.0`**
  - **Rata-Rata:** **`5.3 / 10.0`**
- **Verdict Gate:** **`CUT / MERGE`** *(Pertahankan MariaDB Mandiri Paralel `:3307` di Screen `12`; CUT/DEFER-V2 layar khusus GTID Cluster MariaDB)*

### Yang Sudah Kuat
- **Nilai Produk Coexistence Nyata (`:3307` paralel MySQL `:3306`):** Menjadikan MariaDB 11.4 LTS mandiri berdampingan dengan MySQL 8.4 adalah *pain point* riil developer Windows (migrasi proyek ERP/WordPress lama dari XAMPP/Laragon tanpa memutus proyek Laravel modern di MySQL 8.4).
- **Kepadatan Visual Lebih Bernapas:** Dengan hanya 2 kartu di bawah hero, ritme vertikal layar terasa lebih tenang dan cepat dipindai dibandingkan kepadatan berlebih di Screen `50`.

### Temuan Red-Team & Kelemahan Kritis
1. **`[Critical]` Kebocoran Information Architecture Tab (`MariaDB Parallel DBs Card 51`, `id: 23884`):**
   - Tab yang aktif adalah **`Instances & Clusters (2)`** (`DBTab/Clusters`, `id: 22955`), tetapi kartu terbawah (`23884`) malah merender **daftar database & snapshot (`erp_core`, `hr_payroll`)** yang seharusnya berada di tab pertama **`Databases & Snapshots`** (`22953`)!
   - Ketidakkonsistenan ini mematahkan model mental tab: di MySQL (`50`) dan PostgreSQL (`52`) daftar database ada di tab pertama, sementara di MariaDB (`51`) daftar database nyelonong ke tab kedua. Selain itu, label tab `(2)` tidak jelas merujuk ke 2 node, 2 database, atau 2 cluster (padahal hanya ada 1 cluster!).
2. **`[Critical]` Inkonsistensi Total Struktur Komponen vs Screen `50` (`MariaDB GTID Card 51`, `id: 23862`):**
   - `SERVICE_MANIFEST.md §5` mensyaratkan UI engine bersifat **100% data-driven**. Namun pada tab yang SAMA persis (`Instances & Clusters`), Screen `51` mendesain ulang struktur secara sembarangan dibanding `50`:
     - Header aksi kartu `C51 Acts` (`23865`) berubah dari 3 tombol bordered menjadi **1 string teks biru** (`Copy URI · Pin to Startup Group · Recover replication`).
     - Tombol **`Stop group`** dan **`Failover test`** **HILANG TOTAL** — user tidak punya cara mematikan atau me-restart MariaDB dari layar ini!
     - **`Node Table Header`** dan kolom **`State & Lag`** **HILANG** pada `Maria Row 1` (`23874`) dan `Maria Row 2` (`23879`).
     - Banner **`Read-only guard`** hilang, dan `phpMyAdmin` muncul di Hero `51` (`23858`) padahal hilang di Hero `50`.
3. **`[High]` Bug Hirarki Tipografi di `DB Engine Rail` (`RailDB/MySQL Active` `id: 22920` vs `RailDB/MariaDB` `id: 22923`):**
   - Karena dibuat via copy-paste mentah dari Screen `50`, teks `MySQL 8.4` (`RM T`, `id: 22921`) masih memiliki **`fontWeight: 600` (SemiBold)** sementara item yang SEDANG AKTIF `MariaDB 11.4` (`RMa T`, `id: 22924`) hanya **`fontWeight: 500` (Medium)**! Di screenshot `51`, mata pengguna langsung tertarik ke `MySQL 8.4` yang lebih tebal daripada `MariaDB 11.4` yang dibingkai kotak biru.
4. **`[High]` Scope Bloat GTID Cluster vs Kebutuhan Riil MariaDB Lokal:**
   - Developer yang butuh MariaDB paralel `:3307` membutuhkan **1 instance MariaDB stabil** + DB/Snapshot manager + `phpMyAdmin`/`DbGate`/`External client ▾`. Menambahkan **MariaDB GTID Source/Replica (`domain_id=1`)** ke v1.0 melanggar `SERVICE_MANIFEST.md §5` dan hanya menggandakan beban pemeliharaan driver SQL replikasi (syntax GTID MariaDB `gtid_slave_pos` / `domain_id` berbeda total dari MySQL `gtid_executed`!).
5. **`[Medium]` Prototype & Action Usability Leaks:**
   - Klik tab `Databases & Snapshots` (`22953`) melompat ke `dest: 7181` (layar MySQL, bukan MariaDB!); `ThemeToggle` (`22771`) melompat ke `1018` (Dashboard Dark); 5 item rail (`MongoDB` `22936`, `SQLite` `22932`, `Qdrant` `22939`, `ClickHouse` `22943`, `Neo4j` `22946`) mati tanpa link.
   - Seluruh aksi (`C51 Acts` `23865`, `MR1 A` `23878`, `MR2 A` `23883`, `D51A A` `23890`, `D51B A` `23893`) berupa single-string `TEXT` tanpa hit-target individual; `maria-replica-1` tidak punya `Config` & `Logs`; dan `External client ▾` hilang.

### Opini Jujur Panel (Red-Team Critique)
- **UI/UX & Visual Craft:** Screen `51` adalah bukti paling gamblang bahwa Wave 8 digambar per-frame secara ad-hoc tanpa satu *template master* `EngineWorkspace` yang konsisten. Hilangnya table header, tombol Stop, dan bocornya daftar database ke tab Cluster membuat pengalaman berpindah antara MySQL dan MariaDB terasa seperti berpindah dua aplikasi berbeda.
- **Catatan Produk / Implementasi / QA:** Fitur **MariaDB mandiri paralel `:3307`** adalah *winner* yang layak 100% dipertahankan di v1.0, tapi **TIDAK membutuhkan layar terpisah apalagi fitur GTID cluster**. Cukup render MariaDB menggunakan komponen generik Screen `12 Databases & Snapshots` (ditambah badge informatif `Parallel :3307 · Zero conflict with MySQL`) dan buang layar `51` sebagai duplikat struktural.

### Rekomendasi Aksi Konkret
1. **CUT & MERGE Screen `51` ke Template Generik Engine (Screen `12`):** Hilangkan layar khusus MariaDB GTID Cluster ini di v1.0; tampilkan MariaDB `:3307` melalui layout data-driven yang identik dengan MySQL/PostgreSQL (tab `Databases & Snapshots` untuk `erp_core` & `hr_payroll`, tab `Instances` untuk multi-port standalone).
2. **Tunda MariaDB GTID (`domain_id`) ke v2.0 Plugin Market:** Konsistenkan [SERVICE_MANIFEST.md](file:///d:/Projects/MyEnv/docs/SERVICE_MANIFEST.md) agar tidak memelihara 2 mesin replikasi SQL berbeda (MySQL vs MariaDB GTID) sebelum v1.0 stabil.
3. **Standarkan Component `DBEngineRailItem`:** Buat 1 komponen FigCraft ber-varian `State=Default | Active | Stopped | Available` agar bug `fontWeight: 600` tertinggal di `MySQL 8.4` mustahil terulang.
4. **Wajibkan Kontrol Lifecycle Dasar:** Setiap engine aktif wajib memiliki tombol `Start / Stop / Restart`, `Open DbGate`, `phpMyAdmin` (untuk MySQL/MariaDB), `External client ▾`, dan `Create database` dalam komponen tombol asli (bukan teks middot).

---

## Screen 52 — 52 Databases - PostgreSQL Streaming & MongoDB Replica Set (Light)

- **Metadata:** Frame ID `23088` · Dimensi `1440×900` · Mode `Architectural Light` · Row 15 / Wave 8
- **Skor 6 Pilar:**
  - Visual Craft & Density: **`4.5 / 10.0`**
  - UX & Cognitive Load: **`3.5 / 10.0`**
  - Token & Component Hygiene: **`4.2 / 10.0`**
  - PRD & Flow Alignment: **`4.0 / 10.0`**
  - Frontend / Tauri Feasibility: **`4.0 / 10.0`**
  - Edge Cases & Destructive Safety: **`3.2 / 10.0`**
  - **Rata-Rata:** **`3.9 / 10.0`**
- **Verdict Gate:** **`CUT / MERGE`** *(Pelanggaran Master-Detail parah — wajib dipisah total per-engine & pangkas multi-node HA ke v2.0)*

### Yang Sudah Kuat
- **Penggunaan Pure-SVG `VendorTile` Konsisten:** `VendorTile/PostgreSQL` (`id: 23897`) dan `VendorTile/MongoDB` (`id: 23924`) terpasang sebagai instance komponen vektor murni dengan proporsi bersih.
- **Kesadaran Kebutuhan Transaksi MongoDB:** Menyebut *"Transactions & change streams enabled"* (`MG S`, `id: 23929`) menangkap kebutuhan nyata developer Prisma/Mongoose modern yang membutuhkan mode `replSet` lokal (meskipun solusinya keliru memakai 3-node PSA!).

### Temuan Red-Team & Kelemahan Kritis
1. **`[Critical]` Pelanggaran Fatal Pola Master-Detail — 2 Engine Tak Terkait Ditumpuk di 1 Workspace (`RailDB/PostgreSQL` `id: 23266` vs `Mongo ReplicaSet Card 52` `id: 23921`):**
   - Di rail kiri (`23254`), item **`PostgreSQL 17`** (`23266`) dalam status **ACTIVE** (`#0284C7` border). Namun di panel detail kanan (`23291`), kartu **`MongoDB 8.0 · rs0-local (3-Node Replica Set)`** (`23921`) tampil tepat di bawah PostgreSQL — padahal MongoDB memiliki baris sendiri (`RailDB/MongoDB`, `id: 23276`) di bawah kategori berbeda (*Document & Vector*)!
   - Lebih buruk lagi, di Screen `50`, klik `PostgreSQL` (`22586`) dan klik `MongoDB` (`22596`) sama-sama melempar ke Frame `23088`, sedangkan di Frame `23088` sendiri `RailDB/MongoDB` (`23276`) mati tidak bisa diklik. Ini pintasan mockup yang merusak arsitektur frontend secara langsung.
2. **`[Critical]` Text Overflow / Clipping Nyata pada `TopoNode/Mongo2` (`id: 23936`, `MGN2 M` `id: 23938`):**
   - Bukti forensik JSON: `TopoNode/Mongo2` memiliki `width: 284.0px` dengan `padding: [8, 12, 8, 12]` (= lebar efektif konten **`260.0px`**) dan `clip: true`. Sementara anak teksnya `MGN2 M` (`"Secondary · 0s oplog · Read-only (mongodump OK)"`) memiliki lebar aktual **`270.0px`**!
   - Hasil visual di screenshot `52`: teks **`(mongodump OK)` menabrak dan terjepit/terpotong di tepi kanan kartu** `mongo-2 :27018`.
3. **`[Critical]` Hilangnya Hero Bar, `+ Create cluster`, Node Table MongoDB & Kontrol Start/Stop:**
   - Dibanding `50` & `51`, seluruh **Hero Card** dan tombol **`+ Create cluster`** menghilang tanpa jejak. User tidak bisa menambah instance/cluster baru dari layar ini.
   - `Mongo ReplicaSet Card 52` (`23921`) **tidak memiliki tabel node sama sekali** — tidak ada DataDir, tidak ada `Config`, `Logs`, `mongodump`, atau `Start/Stop`, dan meninggalkan ~300px ruang kosong menggantung di bawahnya.
4. **`[Critical]` Aksi Failover Destruktif Disatukan dalam Single-String Link Tanpa Guard (`PG Acts T` `id: 23904`, `MG Acts T` `id: 23931`, `PGR2 A` `id: 23920`):**
   - `Open DbGate · pgAdmin · Promote standby · Recover WAL` (`23904`) dan `Open DbGate · Copy replicaSet URI · Step down primary` (`23931`) adalah **1 `TEXT` node tunggal**! Klik sedikit meleset saat menyalin URI bisa memicu `rs.stepDown()` atau `pg_ctl promote` (yang di PostgreSQL bersifat **satu arah / irreversible** sampai primary lama di-`pg_rewind`!).
   - Terjadi **duplikasi istilah failover** pada kartu PostgreSQL yang sama: `Promote standby` di header kartu vs `Switch Primary` di baris `PG Row 2` (`23920`).
5. **`[High]` Realita Teknis Windows & Anti-Pattern Arsitektur DB:**
   - **PostgreSQL `replication_slot` WAL Disk Bloat:** Jika developer mematikan `pg-standby-1` (sangat sering terjadi di laptop lokal!) sementara `replication_slot: myenv_slot_1` tetap aktif, `pg_wal` akan **membengkak tanpa batas hingga mengisi habis SSD Windows**! Selain itu, PostgreSQL di Windows sangat sensitif terhadap NTFS ACL dan menolak jalan jika dipicu dari proses elevated Admin/SYSTEM. UI tidak memiliki indikator ukuran WAL, peringatan slot macet, ataupun `max_slot_wal_keep_size`.
   - **MongoDB 3-Node PSA (Primary-Secondary-Arbiter) = Anti-Pattern & Pemborosan:** Dokumentasi resmi MongoDB sudah memperingatkan bahaya topologi PSA (*cache pressure* & `readConcern: majority` stalls saat Secondary mati). Untuk dev lokal yang sekadar butuh transaksi & change streams (Prisma/Mongoose), cukup **Single-Node Replica Set** (`mongod --replSet rs0` = 1 proses, hemat 66% RAM!).
6. **`[Medium]` Broken Prototype & Rail Bold Bug:**
   - Tab `Databases & Snapshots` (`id: 23293`) mati (nol interaction — user terjebak di tab Clusters!).
   - `RailDB/MySQL Active` (`23260`) masih **`fontWeight: 600`** mengalahkan item aktif `PostgreSQL 17` (`23267`, `fontWeight: 500`); `ThemeToggle` (`23111`) melompat ke Dashboard Dark `1018`.

### Opini Jujur Panel (Red-Team Critique)
- **UI/UX & Visual Craft:** Ini adalah layar terlemah kedua di klaster ini. Menumpuk PostgreSQL dan MongoDB ke satu frame sambil memotong teks `mongo-2`, menghapus Hero/Create button, dan menanggalkan tabel node MongoDB memperlihatkan bahwa layar ini dibuat terburu-buru sekadar "mencentang kotak PRD" tanpa memikirkan bagaimana state React/Vue sebenarnya merender halaman `Databases/:engineId`.
- **Catatan Produk / Implementasi / QA:** Tidak mungkin Frontend Engineer (Noah) mengimplementasikan halaman di mana memilih `PostgreSQL` di rail kiri merender kartu `MongoDB` di kanan. **Solusi bersih untuk v1.0:**
  - **PostgreSQL:** Cukup Standalone Multi-Port (mis. PG 17 `:5432`, PG 16 `:5433` untuk proyek legacy) di template standar Screen `12`. Tunda WAL Streaming ke v2.0 Plugin / Podman Compose.
  - **MongoDB:** Sediakan **1 toggle ringan `Enable single-node Replica Set (rs0) for Transactions`** di konfigurasi instance MongoDB standar — langsung menyelesaikan 100% kebutuhan Prisma/Mongoose dengan hanya 1 proses `mongod.exe`!

### Rekomendasi Aksi Konkret
1. **CUT Layar Gabungan `52`:** Hapus konsep menumpuk dua engine dalam satu workspace; tegakkan aturan mutlak **1 item aktif di `DB Engine Rail` = 1 engine di `DB Main Workspace`**.
2. **Ganti MongoDB 3-Node PSA dengan Single-Node `rs0` Toggle (v1.0):** Sediakan opsi 1-klik `Initialize single-node Replica Set (rs0)` pada halaman detail MongoDB standar agar transaksi & change streams bekerja tanpa membakar RAM 3 proses `mongod.exe`.
3. **DEFER-V2 PostgreSQL WAL Streaming:** Jika tetap dirancang untuk v2.0, wajib tampilkan ukuran `pg_wal`, peringatan disk jika `standby` offline > 1 jam, `max_slot_wal_keep_size`, dan modal konfirmasi destruktif karena `pg_ctl promote` bersifat *irreversible* tanpa `pg_rewind`.
4. **Perbaiki Overflow & Pisahkan Tombol Aksi:** Set `textAutoResize: "height"` / wrap-safe + compact badges pada node cards agar teks 270px tidak pernah terpotong di container 260px, serta pecah semua string aksi middot menjadi tombol terpisah.

---

## Screen 53 — 53 Modal - Create Database Cluster & Multi-Instance (Light)

- **Metadata:** Frame ID `24298` (Modal Card `24589`, `660×599px`) · Dimensi `1440×900` · Mode `Architectural Light` · Row 15 / Wave 8
- **Skor 6 Pilar:**
  - Visual Craft & Density: **`6.0 / 10.0`**
  - UX & Cognitive Load: **`4.8 / 10.0`**
  - Token & Component Hygiene: **`5.5 / 10.0`**
  - PRD & Flow Alignment: **`5.0 / 10.0`**
  - Frontend / Tauri Feasibility: **`4.5 / 10.0`**
  - Edge Cases & Destructive Safety: **`4.0 / 10.0`**
  - **Rata-Rata:** **`5.0 / 10.0`**
- **Verdict Gate:** **`REWORK`** *(Sederhanakan untuk v1.0 menjadi Modal `Create Database Instance` + lengkapi interaksi nyata, validasi, & progress state)*

### Yang Sudah Kuat
- **Preview Deterministik Sebelum Provisioning (`M53 Node Preview Box`, `id: 24614`):** Menampilkan pratinjau langsung nama node, rentang port, Windows Named Pipe, dan path DataDir sebelum tombol konfirmasi diklik adalah pola UX yang sangat baik untuk mencegah *surprise side-effects* di disk Windows.
- **Hirarki Form 2×2 Cukup Terstruktur:** Pengelompokan Mode Selector -> 2 baris field -> Preview Box -> Security Strip -> Footer CTA mudah dipindai sekilas dalam ukuran modal `660px`.

### Temuan Red-Team & Kelemahan Kritis
1. **`[Critical]` Kontradiksi Data Validasi Nyata dengan Latar Belakang (`Field Cluster Name` `id: 24601`, `Field Start Port` `id: 24611`):**
   - Di belakang scrim, layar `50` secara eksplisit sudah menjalankan cluster bernama **`shop-gtid-cluster`** pada port **`:13306–13308`**.
   - Namun di dalam modal `53`, user mengetik nama persis sama **`shop-gtid-cluster`** dan port **`13306`**, lalu validasi malah menampilkan hijau **`13306 · Ports 13306-13308 free (OK)`** (`F53D V`, `id: 24613`)! Ini kontradiksi fatal yang membuktikan validasi tidak dipikirkan dengan data konsisten, sekaligus menggabungkan **nilai input** dan **pesan validasi** ke dalam satu `TEXT` node (mustahil di-implementasikan sebagai `<input type="number">`!).
2. **`[Critical]` Kontrol Palsu & Hilangnya Input Kredensial DPAPI (`M53 Security & Pin Strip`, `id: 24619`):**
   - Dua baris di strip hijau (`Sec1 T` `id: 24620`: `● Store replication root credentials encrypted via Windows DPAPI` dan `Sec2 T` `id: 24621`: `● Auto-pin cluster to Startup Group: Laravel Core`) memakai bullet `●` statis — **bukan checkbox/switch interaktif**. User tidak bisa menonaktifkan auto-pin, tidak bisa memilih Startup Group lain, dan yang paling parah: **TIDAK ADA FIELD INPUT PASSWORD ROOT** (atau generator password) di modal ini! Kredensial apa yang mau dienkripsi ke Windows DPAPI?
3. **`[Critical]` Footgun `Replica count (1-15)` Tanpa RAM Estimator & Modal Overflow (`Field Replicas`, `id: 24608`):**
   - Dropdown `Replica count (1-15)` mengizinkan user awam membuat **16 proses `mysqld.exe` sekaligus** di laptop Windows tanpa estimasi konsumsi RAM (`Est. ~2.4–4.8 GB RAM`) dan tanpa batas aman lokal.
   - Karena `M53 Node Preview Box` (`24614`) dan `Modal Create Cluster 53` (`24589`) memakai `vertical: hug` tanpa max-height/scroll area, memilih 6–15 replika akan **membuat modal meluap keluar viewport `900px`** dan mengubur tombol `Cancel` / `Create` di luar layar!
4. **`[High]` Mode Selector Hardcoded MySQL & Hilangnya Opsi Custom DataDir (`M53 Mode Selector`, `id: 24593`):**
   - Subtitle modal (`M53 S`, `24592`) menjanjikan `GTID, WAL, or Replica Set topology`, tetapi 3 tab mode di bawahnya (`Standalone multi-port | GTID Source / Replica | Group Replication (3-9)`) **terkunci khusus MySQL**. Tidak ada spesifikasi adaptasi field ketika user mengganti dropdown `Installed engine & version` (`24604`) ke PostgreSQL (butuh `replication_slot` & `wal_keep_size`), MongoDB (butuh `rsName` & Arbiter toggle), atau MySQL Group Replication (butuh 2 rentang port: SQL port + GR port + aturan quorum ganjil `3/5/7/9`).
   - Tidak ada input/picker **Base DataDir** (krusial di Windows bila drive `C:` penuh dan user ingin menaruh data DB di `D:\MyEnv-Data`), padahal DataDir akan **"locked after initialization"**.
5. **`[High]` Zero Async Provisioning / Failure Recovery State:**
   - Menginisialisasi 3 node (`mysqld --initialize` × 3 + bootstrap GTID + verify replication) memakan waktu **10–40 detik** di Windows (terutama dengan Windows Defender aktif) dan sangat mungkin gagal di tengah jalan (mis. node 2 gagal start). Di prototype, klik `Btn Confirm Cluster 53` (`24625`) langsung *instant navigate* ke `22408` tanpa step progress, tanpa tombol abort/rollback, dan tanpa error feedback.
6. **`[Medium]` Modal Chrome, Scrim Contrast & Elevation Polish (`Modal Scrim 53` `id: 24588`, `Modal Create Cluster 53` `id: 24589`):**
   - **Tidak ada tombol Close (`X`)** di pojok kanan atas `M53 Header` (`24590`).
   - `Modal Scrim 53` (`24588`) menumpuk warna semi-transparan `#0F172959` (~35% alpha) dengan properti `opacity: 0.52` (= efektif ~18% opacity!), membuat latar belakang terlalu terang dan bersaing visual dengan modal. Modal card (`24589`) sendiri tidak memiliki drop shadow (`effects` kosong).
   - Panah dropdown pada `24606` dan `24610` berupa karakter unicode `▾` yang menempel di akhir teks, bukan ikon `ChevronDown` rata kanan.
   - Tidak ada varian Dark Mode untuk modal ini, dan `Titlebar/ThemeToggle` (`24321`) di latar membawa bug 2 `onClick` bentrok.

### Opini Jujur Panel (Red-Team Critique)
- **UI/UX & Visual Craft:** Dari semua layar Wave 8, modal `53` sebenarnya punya *bone structure* paling rasional — khususnya ide **Node Preview Box** sebelum mengeksekusi perubahan sistem. Namun detail form-nya masih setara *wireframe cepat*: input bercampur badge validasi, checkbox palsu berupa bullet `●`, tanpa tombol `X`, scrim terlalu pucat, dan tidak akan bertahan terhadap skenario > 4 node.
- **Catatan Produk / Implementasi / QA:** Untuk v1.0, pangkas modal ini menjadi **`Create database instance`** (Standalone multi-port per-engine, ditambah 1 toggle opsional `Single-node Replica Set (rs0)` khusus saat engine = MongoDB). Ini langsung menghapus 80% kompleksitas UI & backend (quorum, 15 replika, DPAPI replication root user, GR port range) sambil tetap memenuhi kebutuhan *real-world* developer Windows yang ingin menjalankan MySQL 8.4 + MySQL 8.0 atau PostgreSQL 17 + PostgreSQL 16 secara bersamaan!

### Rekomendasi Aksi Konkret
1. **Sederhanakan untuk v1.0 (`Create Database Instance`):** Jadikan default modal berfokus pada *Standalone Multi-Port Instance* (Engine, Version, Instance Name, Port input terpisah dari badge validasi `Available`/`In use by PID`, Base DataDir picker, estimasi RAM, dan Startup Group dropdown opsional). Pindahkan tab GTID & Group Replication ke plugin v2.0.
2. **Perbaiki Kontrol Form Nyata:** Pisahkan `<input>` angka port dari pill status validasi; ubah dua bullet hijau `M53 Security & Pin Strip` menjadi komponen **Checkbox / Switch** sungguhan + Dropdown pemilih Startup Group; tambahkan field password (atau toggle `Auto-generate strong root password -> DPAPI`) bila mode replikasi aktif; tambahkan tombol Close `X` di kanan atas modal.
3. **Tambahkan Guard & Async Provisioning State:** Ganti nama/port contoh menjadi unik (`staging-mysql-2`, `:13310`) agar tidak bentrok dengan latar; batasi `max-height` + scroll pada Preview Box dan tampilkan **RAM Footprint Warning** bila `nodes > 2`; rancang state loading multi-langkah (`Initializing DataDir -> Booting Node -> Verifying Health`) + error rollback.
4. **Perbaiki Scrim & Elevation:** Set scrim ke solid `#0F1729` dengan `opacity: 0.45` (Light) / `0.65` (Dark) tanpa double-alpha, tambahkan subtle elevation shadow pada modal card `24589`, dan ubah dropdown `▾` ke ikon `ChevronDown` rata kanan.

---

## Screen 54 — 54 Databases - Specialized Engines (SQL Server, ClickHouse, Neo4j, SQLite) (Light)

- **Metadata:** Frame ID `23428` · Dimensi `1440×900` · Mode `Architectural Light` · Row 15 / Wave 8
- **Skor 6 Pilar:**
  - Visual Craft & Density: **`5.0 / 10.0`**
  - UX & Cognitive Load: **`3.5 / 10.0`**
  - Token & Component Hygiene: **`4.5 / 10.0`**
  - PRD & Flow Alignment: **`3.2 / 10.0`**
  - Frontend / Tauri Feasibility: **`2.5 / 10.0`**
  - Edge Cases & Destructive Safety: **`3.8 / 10.0`**
  - **Rata-Rata:** **`3.8 / 10.0`**
- **Verdict Gate:** **`CUT / MERGE`** *(Skor terendah di klaster — **BLOCKER TEKNIS** ClickHouse Windows native + pelanggaran Master-Detail + duplikasi `Services Catalog`)*

### Yang Sudah Kuat
- **Pure-SVG `VendorTile/*` Rapi untuk 5 Engine:** Kelima ikon `VendorTile/SQLServer` (`23945`), `VendorTile/SQLite` (`23958`), `VendorTile/ClickHouse` (`23971`), `VendorTile/Neo4j` (`23986`), dan `VendorTile/Qdrant` (`24000`) tajam, proporsional, dan konsisten sebagai instance komponen.
- **Pengakuan Nilai SQLite & Qdrant untuk Persona v1.0:** Memasukkan `SQLite / LibSQL` (zero-daemon local file tracker + `myenv_memory.db`) dan `Qdrant` (native Rust vector DB tanpa Docker untuk RAG bersama Ollama/`llama.cpp`) sangat tepat sasaran bagi developer web & AI lokal.

### Temuan Red-Team & Kelemahan Kritis
1. **`[Critical]` BLOCKER TEKNIS — ClickHouse Tidak Memiliki Binary Native Windows Resmi + Konflik Port `:9000` (`Card ClickHouse 54`, `id: 23969`):**
   - Kartu mengklaim *"SHA-256 verified binary downloads"*, `"Available · HTTP :8123 · Native :9000"`, dan CTA `"Install v25.1"` (`Ch A2`, `23983`). **Fakta teknis:** ClickHouse **TIDAK merilis `clickhouse-server.exe` native untuk Windows** — di Windows, ClickHouse hanya dapat berjalan lewat **WSL2 atau Docker/Podman**! Ini kontradiksi tajam dengan perlakuan jujur pada FrankenPHP di [SERVICE_MANIFEST.md §2.1](file:///d:/Projects/MyEnv/docs/SERVICE_MANIFEST.md#L94) (`Linux/macOS/WSL-only`).
   - Port default **`Native :9000`** (`Ch St`, `23979`) **bentrok langsung** dengan **MinIO S3 API (`:9000`)** di `SERVICE_MANIFEST.md §2.4` dan **PHP-FPM (`:9000`)** di `DESAIN.md §5.2`!
2. **`[Critical]` Realita Pahit SQL Server 2022 Silent Setup di Windows (`Card SQLServer 54`, `id: 23943`):**
   - Menawarkan `"Official Windows Setup silent install with manual on-demand startup"` (`Ms Desc`, `23952`) menghancurkan prinsip inti MyEnv (*portable, zero OS pollution, non-intrusive*): SQL Server Developer berukuran **~1.5 GB**, mewajibkan **UAC Administrator penuh**, menanam puluhan registry key & **Windows Services permanen**, membutuhkan penerimaan Microsoft EULA, dan **sama sekali tidak bisa bekerja di `Portable Mode` (`MyEnv-Data`)**! Di Windows, menjalankan SQL Server lewat image kontainer `mcr.microsoft.com/mssql/server` di layar **`32 Containers`** jauh lebih bersih, cepat, dan mudah dibuang.
   - Ditambah lagi, `SERVICE_MANIFEST.md §5` sudah secara eksplisit menempatkan **SQL Server, ClickHouse, dan Neo4j** ke **v2.0 Open Plugin Market**!
3. **`[Critical]` Pelanggaran Fatal Master-Detail #2 & Krisis Identitas Halaman (`RailDB/SQLServer` `id: 23609` vs `DB Workspace Tabs` `id: 23632`):**
   - Di rail kiri, **`SQL Server (MSSQL)`** (`23609`) sedang **TERSELEKSI** (kotak biru `#0284C7`), TETAPI panel kanan malah **menghapus seluruh tab workspace engine** (`Databases & Snapshots | Instances & Clusters | Users & Access`) dan menggantinya dengan katalog **`Specialized Engines (5) | Installed & Ready (3) | Available to install (2)`** berisi 5 engine berbeda!
   - Lebih aneh lagi, klik `+ Install engine` di layar `50`/`51`/`52` juga mengarah ke layar `54` ini — menduplikasi langsung fungsi **`Services Catalog`** (yang sudah memiliki kategori *Databases*!). Akibatnya: tidak ada satu pun workspace detail untuk mengelola file `.sqlite`, koleksi `Qdrant`, atau database `SQL Server`.
4. **`[High]` Logika State Cacat & False Affordance (`Card SQLServer 54` `id: 23943`, `Card Neo4j 54` `id: 23984`, `Card Qdrant 54` `id: 23998`):**
   - **Connection Refused Trap:** Pada `SQL Server` (`Ready`, belum jalan) dan `Qdrant` (`Ready`, belum jalan), link **`Open DbGate`** (`23954`) dan **`Open Qdrant Web UI`** (`24007`) tampil aktif penuh berwarna biru — mengkliknya pasti menghasilkan error koneksi karena daemon-nya masih mati!
   - **Pre-Install Binding Bug:** Pada `Neo4j Graph DB`, statusnya masih **`Available`** (belum terinstal!), tetapi footer-nya sudah mengklaim **`● Java 21.0.5 runtime bound`** (`N4 A1`, `23996`)! Semestinya `Detected: Temurin Java 21.0.5 (compatible)`.
5. **`[High]` Asimetri Layout & Action Links Tanpa Chrome Tombol:**
   - Layout 2×2 grid (`460×155px`) ditambah 1 kartu gepeng full-width (`Card Qdrant 54`, `936×70px`, `23998`) terlihat jelas sebagai tambalan paksa untuk menampung 5 engine sekaligus.
   - Seluruh aksi primer (`Start service` `23955`, `+ Attach file` `23967`, `Install v25.1` `23983`, `Install v5.26` `23997`) adalah teks biasa `12px` tanpa frame tombol, dan aksi kiri (`Open DbGate · Copy MSSQL URI`, `Open DbGate · Snapshot .sqlite`, `Open Qdrant Web UI · Start Qdrant`) berupa 1 single `TEXT` node.
6. **`[Medium]` Styling Item Rail Aktif Rusak & Dead Links:**
   - Pada `RailDB/SQLServer` (`23609`) yang sedang aktif, teks **`SQL Server (MSSQL)`** (`RMs T`, `23610`) masih berwarna **abu-abu muted `#526071` `fontWeight: 400`** (tidak berubah menjadi `#0F1729` SemiBold), sedangkan `MySQL 8.4` (`23601`) tetap hitam bold `fontWeight: 600`!
   - 5 item rail (`SQLite`, `MongoDB`, `Qdrant`, `ClickHouse`, `Neo4j`) dan `+ Install engine` (`23629`) mati tanpa interaction; layer tab masih copy-paste `DBTab/Databases Active`, `DBTab/Clusters`, `DBTab/Users`.

### Opini Jujur Panel (Red-Team Critique)
- **UI/UX & Visual Craft:** Screen `54` adalah anti-pattern "tumpukan kartu brosur" (*marketing catalog disguised as an app workspace*). User yang mengklik `SQLite / LibSQL` atau `Qdrant` di rail kiri ingin melihat daftar file `.sqlite` miliknya atau daftar *collections* Qdrant + tombol Start/Stop — bukan membaca ulang deskripsi paragraf 2 baris tentang apa itu ClickHouse dan Neo4j!
- **Catatan Produk / Implementasi / QA:** Secara engineering, mencantumkan **ClickHouse binary Windows native** di PRD/UI adalah cacat riset serius yang akan langsung kandas di hari pertama implementasi Rust driver (`myenv-services`). Dan membundel installer **SQL Server 2022 1.5 GB** akan merusak reputasi MyEnv sebagai tool portable yang bersih. **Keputusan tegas untuk v1.0:**
  - **SIMPAN di v1.0 (Native Windows ringan):** `MySQL`, `MariaDB`, `PostgreSQL`, `MongoDB`, `SQLite / LibSQL`, dan `Qdrant` (**6 engine native 100% portable**!).
  - **CUT & DEFER-V2 (Plugin Market / Podman Compose `32`):** `SQL Server (MSSQL)`, `ClickHouse`, dan `Neo4j` — kembalikan mereka ke **v2.0 Open Plugin Market** persis seperti ketetapan awal [SERVICE_MANIFEST.md §5](file:///d:/Projects/MyEnv/docs/SERVICE_MANIFEST.md#L237), atau tawarkan preset 1-klik **Compose Template** di halaman **`Containers`** (`Screen 32`)!

### Rekomendasi Aksi Konkret
1. **CUT Layar `54` Sepenuhnya:** Hapus layar "Specialized Engines wall" ini dari navigasi `Databases`; arahkan tombol `+ Install engine` di kaki rail langsung ke **`Services Catalog`** (dengan filter kategori `Databases` pra-aktif) agar tidak ada dua katalog instalasi yang bertabrakan.
2. **DEFER-V2 SQL Server, ClickHouse, & Neo4j:** Kembalikan ketiga engine tersebut ke **v2.0 Open Plugin Market** (atau sediakan sebagai preset 1-klik di `Containers -> Compose` untuk Windows/WSL2), serta koreksi klaim palsu "ClickHouse native Windows binary" di `SERVICE_MANIFEST.md §2.3` dan `PRD.md §4.6`.
3. **Buat Workspace Detail Nyata untuk `SQLite / LibSQL` & `Qdrant`:**
   - Pilih `SQLite / LibSQL` di rail -> tampilkan tabel file `.sqlite`/`.db` proyek (`shop/database.sqlite`, `myenv_memory.db`), ukuran, mode WAL, tombol `Open in DbGate`, `Create WAL Snapshot`, `+ Attach file`, dan `Reveal in Explorer`.
   - Pilih `Qdrant` di rail -> tampilkan kontrol `Start/Stop` (`:6333` HTTP / `:6334` gRPC), metrik RAM, daftar *vector collections*, dan tombol `Open Qdrant Dashboard` yang **disabled (dengan tooltip "Start Qdrant first")** saat service belum berjalan.
4. **Rampungkan `DB Engine Rail` v1.0 menjadi 6 Engine Native:** Hapus item `Available` yang belum didukung native Windows dari rail utama (biarkan user menambahnya lewat `+ Install engine` -> `Services` atau `Containers`), agar rail kiri bersih, relevan, dan tidak menipu.

---

## Screen 55 — 55 Databases - MySQL Clusters & Replication (Graphite Dark)

- **Metadata:** Frame ID `24008` · Dimensi `1440×900` · Mode `Neutral Graphite Dark` (`VariableCollectionId:1/mode2`) · Row 15 / Wave 8
- **Skor 6 Pilar:**
  - Visual Craft & Density: **`5.5 / 10.0`**
  - UX & Cognitive Load: **`4.5 / 10.0`**
  - Token & Component Hygiene: **`4.0 / 10.0`**
  - PRD & Flow Alignment: **`4.2 / 10.0`**
  - Frontend / Tauri Feasibility: **`4.5 / 10.0`**
  - Edge Cases & Destructive Safety: **`4.0 / 10.0`**
  - **Rata-Rata:** **`4.5 / 10.0`**
- **Verdict Gate:** **`CUT / MERGE`** *(Klon statis mati dari Screen `50` yang mengulang 5 bug Dark Mode global — hapus sebagai layar duplikat setelah bug token/master diperbaiki)*

### Yang Sudah Kuat
- **Konversi Token Variable Mode Berjalan di Permukaan Utama:** Penggunaan `variableModes: {"VariableCollectionId:1": "VariableCollectionId:1/mode2"}` otomatis memetakan kanvas `#14171C`, permukaan `#191D24`, elevated `#21262F`, aksen `#58A6FF`, teks `#ECEFF4`, dan status emerald `#34D399` / amber `#FBBF24` dengan keterbacaan teks yang kuat tanpa glare putih.
- **Kontras Tombol Primary Dark Mode Lulus AAA:** Teks `#0D1117` di atas tombol `#58A6FF` (`Btn Create Cluster 50` `id: 24232`, `Btn Start GR 50` `id: 24294`) tajam dan mematuhi spesifikasi `--brand-cta-fill`/`--brand-cta-ink` di `DESAIN.md §2.2`.

### Temuan Red-Team & Kelemahan Kritis
1. **`[Critical]` Dark Mode Bug #1 — Ikon `Theme Moon Icon` Masih Tampil di Dark Mode (`Titlebar/ThemeToggle`, `id: 24031` -> `id: 24032`):**
   - Bukti forensik `get_node(24031)`: child-nya masih vektor **`Theme Moon Icon` (`id: 24032`)** berwarna `#8E96A4`! Pada Dark Mode, ikon toggle tema wajib menampilkan **Sun Icon** (aksi beralih ke Light Mode), bukan bulan sabit yang identik dengan Light Mode.
   - Ditambah lagi, `24031` membawa **2 conflicting `onClick` interactions**: `dest: 1018` (dissolve) dan `dest: 22408` (instant).
2. **`[Critical]` Dark Mode Bug #2 — 3 Kebocoran Hardcoded Fill `#D9D9D9` pada Ikon `App/PageHeader` (`id: 24134`):**
   - Inspeksi langsung terhadap `App/PageHeader` (`24134`) membongkar kebocoran default fill `#D9D9D9` pada 3 ikon vektor stroke-only:
     - `Icon/Reload` (`24153`): `Reload Arc` (`24154`) & `Reload Arrow` (`24155`) punya **`fills: [{"color": "#D9D9D9"}]`**.
     - `Icon/Terminal` (`24159`): `Term Prompt` (`24160`) punya **`fills: [{"color": "#D9D9D9"}]`**.
     - `Icon/Toolbox` (`24166`): `Box Handle` (`24168`) punya **`fills: [{"color": "#D9D9D9"}]`**.
   - Di screenshot Dark Mode `55`, kebocoran `#D9D9D9` ini terlihat langsung sebagai noda isian abu-abu terang di dalam garis ikon `Reload`, `>_`, dan gagang `Toolbox`!
3. **`[Critical]` Dark Mode Bug #3 — 100% Dead Workspace (Nol Interaksi pada Rail, Tab, dan Primary CTA):**
   - Seluruh 9 item di `DB Engine Rail` (`24174`), tombol `+ Install engine` (`24209`), ketiga tab `DB Workspace Tabs` (`24212`), serta tombol primary `+ Create cluster` (`24232`) memiliki **0 `interactions`**! Pengguna yang mengklik tema gelap dari Screen `50` langsung masuk ke **jalan buntu mati total**.
4. **`[High]` Dark Mode Bug #4 — Surface Depth Datar, White Status Dots (`●`), & `VendorTile/MySQL` Gelap:**
   - **Flat Surface Hierarchy:** `TopoNode/Primary` (`24250`) dan `TopoNode/Replica1/2` (`24254`, `24257`) memakai fill `#191D24` (`VariableID:3`) yang **identik** dengan latar kartu induk `ClusterCard/GTID 50` (`24234`, `#191D24`), sehingga hanya bertumpu pada hairline `rgba(255,255,255,0.07)` dan terasa datar. Semestinya node kartu di dalam inset well memakai `--bg-surface-elevated` (`#21262F`).
   - **White Status Dots:** Karakter `●` pada `NSrc T` (`24251`), `NR1 T` (`24255`), dan `NR2 T` (`24258`) berubah menjadi **titik putih terang `#ECEFF4`** (sangat mencolok dan ambigu — tampak seperti status netral/pending, bukan *Running* hijau `#34D399`!).
   - **`VendorTile/MySQL` (`24221`) Tidak Memakai Token `vendor/*`:** Lingkaran `#00758F` di atas latar gelap `#1E232C` kehilangan kejernihan (kontras rendah ~3.4:1), padahal `DESAIN.md §2.2` sudah mendefinisikan 14 token `vendor/*` (`VariableID:30..43`) khusus agar ikon tetap luminous di Dark Mode.
5. **`[High]` Dark Mode Bug #5 — Double Active Sidebar Edge Bar & Maintenance Drift Duplikat (`Nav/Dashboard Active` `id: 24045`):**
   - Bukti forensik `get_node(24042)`: `Active Edge Bar` (`id: 24046`, `#58A6FF`) masih menempel di **`Dashboard`**, sementara **`Databases`** (`24073`) diberi fill `#21262F` + stroke `#58A6FF` — menciptakan 2 indikator aktif sekaligus di sidebar!
   - Seluruh layer internal masih membawa nama copy-paste dari Screen 50 (`Cluster Hero 50`, `ClusterCard/GTID 50`, `Btn Create Cluster 50`, `DBTab/Databases Active`), dan layar `51`–`54` tidak memiliki varian Dark Mode sama sekali. Menduplikasi layar hanya untuk menampilkan Dark Mode di FigCraft (padahal sistem sudah berbasis Variable Modes) terbukti langsung menimbulkan *drift* dan *dead links*.

### Opini Jujur Panel (Red-Team Critique)
- **UI/UX & Visual Craft:** Palet Neutral Graphite Dark MyEnv (`#14171C` / `#191D24` / `#58A6FF`) secara fundamental **enak dilihat dan berwibawa**, tetapi eksekusi Screen `55` merusak impresi profesionalnya melalui 4 detail kecil yang sangat memalukan di mata desainer & developer: noda fill `#D9D9D9` di ikon header, ikon Bulan di mode gelap, titik status putih di topologi, dan bar aktif biru yang tertinggal di `Dashboard`.
- **Catatan Produk / Implementasi / QA:** Dalam implementasi Tauri/React/Tailwind, Dark Mode dirender otomatis lewat class `html.dark` pada CSS custom properties — **tidak ada komponen layar terpisah untuk `55`**. Mempertahankan Frame `55` sebagai duplikat statis yang mati di FigCraft justru merugikan QA karena mewarisi seluruh bug Screen `50` sambil menambah bug baru. Perbaiki 3 bug komponen master global (`App/Titlebar`, `App/PageHeader`, `Nav/Sidebar`), lalu verifikasi Dark Mode langsung pada Screen `50` hasil rework melalui toggle Variable Mode!

### Rekomendasi Aksi Konkret
1. **Perbaiki 3 Bug Global Component Master (Berdampak ke Seluruh 64 Layar):**
   - `App/Titlebar` (`ThemeToggle`): Buat varian `Theme=Light (Moon)` vs `Theme=Dark (Sun)` dan bersihkan duplicate `onClick` interactions.
   - `App/PageHeader`: Hapus seluruh hardcoded `fills: ["#D9D9D9"]` pada `Reload Arc`, `Reload Arrow`, `Term Prompt`, dan `Box Handle` (jadikan stroke-only / `fills: []`).
   - `Nav/Sidebar`: Pindahkan `Active Edge Bar` agar selalu eksklusif pada satu item aktif (hapus dari `Dashboard` saat berada di `Databases`).
2. **CUT / MERGE Frame `55` sebagai Duplikat Mati:** Setelah Screen `50` di-rework menjadi MySQL Multi-Instance berbasis komponen, hapus duplikat klon mati `55` (atau jika tetap dipertahankan sebagai *Dark Mode QA Snapshot*, wajib sambungkan ulang seluruh interaction, ganti `TopoNode` ke `VariableID:4` `#21262F`, gunakan dot status SVG hijau, dan pakai token `vendor/*` luminous).
3. **Audit Kontras `VendorTile/*` di Mode Dark:** Pastikan seluruh 6 ikon database v1.0 (`MySQL`, `MariaDB`, `PostgreSQL`, `MongoDB`, `SQLite`, `Qdrant`) memakai pasangan token `vendor/*` (`VariableID:30..43`) sehingga kontras ikon terhadap tile `#1E232C` minimal `>= 4.5:1`.

---

## Ringkasan Keputusan Arsitektur Klaster 4 (Rekomendasi Final ke Orchestrator)

| Kategori | Cakupan v1.0 (Ship Lean & Solid di Windows Native) | Dipangkas / Ditunda ke v2.0 Plugin Market atau `Containers (32)` |
| :--- | :--- | :--- |
| **Database Engines (6 Native Portable)** | `MySQL 8.4/8.0`, `MariaDB 11.4` (paralel `:3307`), `PostgreSQL 17/16`, `MongoDB 8.0`, `SQLite / LibSQL` (file tracker), `Qdrant` (Rust native) | `ClickHouse` (**tidak punya binary Windows native** -> WSL2/Containers), `SQL Server 2022` (1.5 GB UAC non-portable -> Containers `mcr.microsoft.com/mssql/server`), `Neo4j` (Java 21 JVM bloat -> v2.0 Plugin) |
| **Multi-Instance & Clustering** | Standalone multi-port per-engine (1 modal `Create Database Instance` bersih) + 1-klik toggle **MongoDB Single-Node Replica Set (`rs0`)** untuk transaksi lokal | MySQL GTID (`1–15` replika), MySQL Group Replication (`3–9` node Paxos), MariaDB GTID (`domain_id`), PostgreSQL WAL Streaming + `replication_slot`, MongoDB 3-node PSA Replica Set -> **DEFER-V2 Plugin Market** (selaras dengan [SERVICE_MANIFEST.md §5](file:///d:/Projects/MyEnv/docs/SERVICE_MANIFEST.md#L237)) |
| **Struktur Layar FigCraft Wave 8** | Rework `50` (Multi-Instance Workspace generik data-driven) & `53` (`Create Database Instance` Modal); tambah 2 detail workspace ringan untuk `SQLite` & `Qdrant` di bawah pola Screen `12` | **CUT / MERGE** `51` (gabung ke template `12`), `52` (ilegal 2-engine stack), `54` (marketplace wall + blocker teknis), dan `55` (klon statis mati — verifikasi via Variable Mode) |
