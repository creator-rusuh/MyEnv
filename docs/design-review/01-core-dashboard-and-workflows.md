# Red-Team Visual & Structural Design Review — Cluster 1: Core Dashboard & Workflows (Screens 01–10)

**Dokumen Sumber:** `design/MyEnv-UI.figcraft` (Page 2 `02 Desktop UI`, Row 1–3) · [docs/DESAIN.md](../DESAIN.md) · [docs/PRD.md](../PRD.md) · [docs/USER_FLOW.md](../USER_FLOW.md)  
**Benchmark Standar:** Linear, Raycast, Warp, TablePlus, EnvKit  
**Mode Audit:** Brutal Red-Team Stress-Test (100% Read-Only Visual PNG + Node Tree Inspection)  
**Reviewer:** Olivia — Senior UI/UX & Design Systems Co-Designer  
**Tanggal:** 8 Desember 2026  

---

## Ringkasan Klaster & Scorecard Tabel (Screens 01–10)

**Rata-Rata Skor Klaster 1:** **`6.3 / 10.0`**  
**Distribusi Verdict Gate:** `0 SHIP` · `6 POLISH` (`01`, `03`, `05`, `07`, `08`, `09`) · `3 REWORK` (`02`, `04`, `10`) · `1 CUT / MERGE` (`06`)

| Screen | Frame ID | Vis | UX | DS | PRD | FE | QA | Avg | Verdict | Top Red-Team Issue |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| `01 Dashboard - Sidebar Expanded (Light)` | `258` | 7.2 | 6.6 | 5.8 | 7.0 | 7.4 | 5.8 | **6.6** | `POLISH` | Master Stack Toggle (`18638`) menavigasi ke `08` (affordance lie) + tidak ada global `Stop all` (`AC-DASH-03`) + 2px row jitter (`489`) |
| `02 Dashboard - Sidebar Collapsed (Light)` | `636` | 5.6 | 5.4 | 5.2 | 6.2 | 6.4 | 5.0 | **5.6** | `REWORK` | `PanelLeft` (`1672`) terdampar di `x=236px` (salah varian `State=Collapse`) + `Rail/HealthIndicator` (`1622`) hanya titik hijau kriptik |
| `03 Dashboard - Graphite Dark` | `1018` | 6.8 | 6.4 | 6.2 | 6.8 | 7.6 | 5.6 | **6.6** | `POLISH` | Parity bug: `Titlebar/ThemeToggle` (`1035`) masih ikon Moon di Dark Mode + elevasi surface terlalu datar (`#14171C`/`#191D24`/`#1E232C`) |
| `04 Dashboard - Port Conflict & Empty (Light)` | `2362` | 6.6 | 5.0 | 5.8 | 5.6 | 6.2 | 4.2 | **5.6** | `REWORK` | Konflik Port 80 menimpa & menghapus Services Table + tombol 1-klik destruktif `Stop PID 4120` (`4312`) tanpa guard UAC/konfirmasi |
| `05 Dashboard - Embedded Terminal Drawer (Light)` | `2846` | 7.0 | 5.8 | 6.2 | 7.0 | 6.8 | 5.0 | **6.3** | `POLISH` | `Escape` menutup terminal (`2846`, katastrofik bagi user Vim/TUI) + drawer menimpa canvas tanpa resize split-pane + minus kontrol PTY |
| `06 Dashboard - Developer Toolbox Drawer (Light)` | `3330` | 5.2 | 4.6 | 5.4 | 6.4 | 4.8 | 4.4 | **5.1** | `CUT / MERGE` | Drawer `90%` (`4376`) menutup Windows Titlebar & tombol Close OS, memotong teks sidebar di `144px`, tabrakan `Ctrl+K`, & redundan dengan `13`/`62–64` |
| `07 Dashboard - Command Palette (Light)` | `3814` | 6.8 | 6.4 | 5.6 | 6.6 | 7.6 | 5.8 | **6.5** | `POLISH` | Hasil `Start group: Laravel Core` (`4534`) kontradiktif saat sudah Running & tidak cocok query `shop`, tanpa highlight match, ikon MySQL rusak (`4527`) |
| `08 Startup Groups (Light)` | `4565` | 7.4 | 6.8 | 6.8 | 7.4 | 7.8 | 5.6 | **7.0** | `POLISH` | `Delete` (`6096`) aktif tanpa guard pada Default group yang Running, `Save group` (`6197`) biru penuh meski "All changes saved", grip pakai ASCII `::` |
| `09 Sites (Light)` | `5049` | 7.6 | 7.0 | 6.8 | 7.4 | 7.6 | 6.4 | **7.1** | `POLISH` | 6 badge `HTTPS` seragam jadi noise, minus aksi cepat Terminal/Folder & filter Favorites/List view, copy `No background processes` rancu dengan Offline |
| `10 Site Detail - shop.test (Light)` | `5533` | 6.4 | 5.4 | 6.2 | 6.8 | 7.0 | 5.8 | **6.3** | `REWORK` | Duplikasi aksi ekstrem (`Open folder` 4×, `Terminal` 3×, URL+Copy 2×), 4 kolom sempit + `217px` top chrome, minus pemilih versi Node.js (`PRD 4.3`) |

---

### Temuan Sistemik Lintas Klaster 1 (Wajib Diselesaikan Secara Global Sebelum Implementasi)

1. **Kebocoran Fill `#D9D9D9` pada Vector Stroke (`SVG Export Blocker`):** Sebanyak puluhan ikon vektor stroke di seluruh layar Klaster 1 menyisakan properti default `fills: [{"color":"#D9D9D9"}]` yang tidak terikat variabel — termasuk `Icon/Reload` (`1705`, `1706`, `2495`, `2496`), `Icon/Terminal` (`1720`, `2505`), `Icon/Toolbox` (`1731`, `2513`), `Icon/ChevronRightSm` (`1782`), `Terminal/CloseBtn` (`4347`, `4348`), `PG Chevron Down` (`4435`), `VendorTile/Laravel` (`19265`, `19267`, `19318`, `19320`, `4507`), `VendorTile/NextJS` (`19270`), `Act Term Prompt` (`4543`), dan `Check Mark Path` (`6121`). Saat diekspor ke SVG untuk Tauri/React, jalur terbuka ini akan merender bidang abu-abu padat yang merusak bentuk ikon.
2. **Kontradiksi Master Stack Toggle & Hilangnya `Stop all` (`App/PageHeader`):** `Btn Master Stack` (`18638` / `18648`) secara visual berbentuk sakelar daya (`• Laravel Core [ON]`), tetapi interaksinya justru menavigasi ke `08 Startup Groups` (`4565`). Di saat yang sama, **tombol global `Stop all` dari PRD 4.2 (`AC-DASH-03`) lenyap total** — fatal karena pada Screen `01` ada 6 service berjalan (termasuk PostgreSQL) sementara `Laravel Core` pada Screen `08` hanya memuat 5 service (tanpa PostgreSQL).
3. **Titlebar `Language Switcher` Berikon Lingkaran Kosong (`O English`):** Di semua 10 layar, `Globe Icon` (`272`, `650`, `1032`, `2383`, `2867`, `3351`, `3835`, `4586`, `5070`, `5554`) hanyalah `ELLIPSE` kosong `12×12px` tanpa meridian/ekuator dan tanpa chevron dropdown, sehingga terbaca sebagai radio button kosong `O English`.
4. **Higiene Komponen & Token `vendor/*` Belum Konsisten:** Hanya 4 komponen chrome (`App/Titlebar`, `Nav/Sidebar`, `App/PageHeader`, `Button/SidebarToggle`) dan sebagian `VendorTile/*` pada `08`–`10` yang berupa `INSTANCE`. Seluruh tombol, badge, input, baris tabel, kartu, serta seluruh `VendorTile` di Dashboard (`01`–`07`) masih `FRAME` manual terlepas (*detached*). Token `vendor/*` (`VariableID:30..43`) yang diklaim `DESAIN.md` 2.2 tidak dipakai pada tile layanan Dashboard (semua memakai `surface/subtle` generik + hex hardcoded `#009639` pada `Nginx Hex` `411`/`1171`, `#EF4444`/`#FF2D20` pada Laravel, `#00758F` pada MySQL).
5. **Kesenjangan Shortcut Global & Ketersediaan Font:** Pintasan `` Ctrl+` `` (`DESAIN.md` 6.1) absen dari seluruh interaksi frame `01`–`10`. Selain itu `design_context` melaporkan `Geist` dan `JetBrains Mono` berstatus `"installed": false` pada mesin desain, sehingga tim FE wajib membundel WOFF2 lokal di Tauri agar metrik lebar/tabular tidak bergeser di Windows.

---

## Screen 01 — `01 Dashboard - Sidebar Expanded (Light)`

* **Metadata:** Frame ID `258` · Dimensi `1440×900` · Mode `Architectural Light` · Row 1 / Wave 1
* **Skor 6 Pilar:**
  1. Visual Craft & Density: **`7.2 / 10.0`**
  2. UX & Cognitive Load: **`6.6 / 10.0`**
  3. Token & Component Hygiene: **`5.8 / 10.0`**
  4. PRD & Flow Alignment: **`7.0 / 10.0`**
  5. Frontend / Tauri Feasibility: **`7.4 / 10.0`**
  6. Edge Cases & Destructive Safety: **`5.8 / 10.0`**
  * **Rata-Rata:** **`6.6 / 10.0`**
* **Verdict Gate:** **`POLISH`**

### Yang Sudah Kuat
* **Ketenangan visual dan keterbacaan tipografi solid:** Struktur 2-band (Stack Topology di atas + Master-Detail Services di bawah) bebas dari kartu pemasaran/donasi pihak ketiga dan menghadirkan kontras teks utama `#0F1729` di atas `#FFFFFF` yang nyaman dibaca seharian.
* **Struktur Auto-Layout makro rapi:** `App/Titlebar` (`259`), `Nav/Sidebar` (`285`), `App/PageHeader` (`370`), dan `Dashboard Canvas` (`393`) memakai vertical/horizontal auto-layout dengan pengikatan token permukaan/border (`VariableID:1..7`) yang konsisten.
* **Sinyal identitas MyEnv pada Topology Card & Footer Sidebar:** `PHP Version Dropdown` inline (`449`: `PHP 8.4.5`) dan `Stack Health & Helper Pill` (`357`: `Helper: Daemon active · 6 running · MCP :7685`) memberi konteks operasional instan yang relevan bagi developer Windows.

### Temuan Red-Team & Kelemahan Kritis

#### `[Critical]`
* **Affordance Lie pada Master Stack Toggle & Absennya Global `Stop all` (`Btn Master Stack` `18638`, `Header Actions` `377`):** Elemen `• Laravel Core [ON]` (`18638`) didesain persis seperti toggle switch daya, namun di FigCraft klik pada node ini malah memicu navigasi ke `08 Startup Groups` (`4565`). Lebih fatal lagi, tombol **`Stop all`** yang diwajibkan `PRD 4.2 (AC-DASH-03)` hilang sama sekali dari header — padahal di tabel ada `PostgreSQL` (`545`) yang aktif di luar grup `Laravel Core` (`08` hanya berisi 5 service), sehingga tidak ada 1-klik untuk menghentikan seluruh proses lokal secara bersih.

#### `[High]`
* **Configuration Inspector Tidak Bermanfaat & Membuang 35% Lebar Layar (`Configuration Inspector Pane` `604`):** Panel kanan (`340×417px`) hanya mengulang data yang sudah terlihat jelas di tabel kiri (`Version`, `Port 80/443`, `Sites 6`, `nginx.conf`) dan menyisakan ~100px ruang putih kosong di bagian bawah. Tidak ada metrik live **RAM, CPU, PID, Uptime**, maupun tombol **Restart** cepat — jauh di bawah standar kepadatan informasi TablePlus/EnvKit.
* **Tombol Stop Baris Berbahaya & Ambigu (`Btn Stop Nginx Row` `505` – `Btn Stop Mailpit Row` `598`):** Tombol kotak monokrom `28×28px` untuk mematikan service (termasuk MySQL `541` dan PostgreSQL `559`) diletakkan hanya `8px` dari tombol `...` (`507`) tanpa pembeda warna semantik merah maupun label/konfirmasi — sangat rawan salah klik yang memutus koneksi database aktif.
* **Jitter Horizontal 2px pada Baris Terpilih (`Service Row Nginx Selected` `489`):** Karena `489` menerapkan stroke kiri `2px` (`VariableID:11`) dengan `strokesIncluded: true`, seluruh sel di baris Nginx (`Nginx Cell Service` `490`) bergeser ke `x: 14px` sementara baris tidak terpilih (`510`, `528`, `546`) berada di `x: 12px`, merusak keselarasan vertikal kolom ikon layanan.
* **Redundansi Tautan & Ruang Mati pada Topology Card (`Stack Topology Card` `394`):**
  * Tautan `Manage services` muncul dobel (`407` di header Topologi dan `1779` di header tabel Services tepat di bawahnya — belum termasuk `Nav/Services` `312` di sidebar).
  * `Active Service Dots` (`400`) hanya menampilkan 6 titik hijau tanpa label dan mengabaikan 2 service berstatus `Ready` (`8 installed`), sekadar ornamen dekoratif.
  * Latar dot-grid yang dijanjikan `DESAIN.md 5.2` tidak ada (`Topology Content Band` `408` polos `#F4F8FC`).
  * `PHP Runtime Bar` (`430`, `778px`) dan `Node.js Runtime Bar` (`452`, `778px`) memakai `spaceBetween` yang menciptakan jurang whitespace kosong besar di antara nama runtime, pill framework, dan kontrol kanan.
* **Komponen Detached, Kebocoran `#D9D9D9`, dan `O English` (`410`, `491`–`1832`, `1705`–`1782`, `272`):** Seluruh `VendorTile/*` di layar ini masih manual `FRAME` (bukan `INSTANCE`), menanam hex hardcoded `#009639` pada `Nginx Hex` (`411`) tanpa memakai token `vendor/*` (`VariableID:30..43`); vektor `1705`, `1706`, `1720`, `1731`, `1782` bocor fill `#D9D9D9`; `Globe Icon` (`272`) hanyalah lingkaran kosong tanpa garis bola dunia maupun chevron dropdown.

#### `[Medium]`
* **Jargon Internal `Re-apply` vs `Reload` (`378`, `380`):** Dua tombol bersebelahan ini memiliki ikon dan label yang kabur bagi pengguna non-internal (apakah `Re-apply` menulis ulang vhost/hosts/CA atau me-restart service?).
* **Risiko Overflow Vertikal & Inkonsistensi Kolom Port (`476`, `1818`):** Dengan 8 baris, `Master-Detail Services Card` (`476`) nyaris menyentuh tepi bawah `900px` tanpa kotak filter/search atau indikator scroll untuk skenario 15–36 service (`PRD 4.5`). Baris `Node.js` (`1818`) menampilkan teks polos `On demand` tanpa kapsul chip sehingga visualnya melenceng dari pola chip di baris lain. Pintasan `` Ctrl+` `` juga hilang dari properti `interactions` frame `258`.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Secara impresi awal layar ini tampak rapi dan tenang ala EnvKit, tetapi begitu diuji dengan kacamata power-user Linear/Warp, beberapa detail terasa seperti "mock-up datar": 35% area kanan hanya mengulang metadata dasar tanpa telemetri proses, ada 3 pintu masuk ke halaman Services yang bertumpuk di layar yang sama, dan jurang whitespace di dalam bar PHP/Node membuat topologi terasa longgar bukan presisi.
* **Catatan Produk, Implementasi & QA:** Dari sisi produk, kontradiksi antara `Laravel Core` (5 service) vs `6 running` tanpa tombol `Stop all` adalah lubang fungsional terhadap `AC-DASH-03`. Dari sisi FE/Tauri, `Service Row` dan `VendorTile` yang masih berupa `FRAME` terlepas serta fill `#D9D9D9` pada ikon akan menambah beban pembersihan manual Noah sebelum implementasi; QA juga akan langsung menandai tombol Stop 1-klik di samping `...` pada baris database sebagai risiko salah tekan.

### Rekomendasi Aksi Konkret
1. **Pisahkan affordance Master Stack Toggle vs Group Switcher & tambah `Stop all`:** Jadikan switch di `Btn Master Stack` (`18638`) benar-benar toggle ON/OFF Default Startup Group (dengan chevron pemilih grup terpisah) dan tambahkan tombol `Stop all` (dengan guard konfirmasi ringan jika DB/queue aktif) di `Header Actions` (`377`) atau split-button di samping `Reload`.
2. **Perkaya `Configuration Inspector Pane` (`604`):** Tambahkan baris telemetri live (`PID`, `Memory / CPU` tabular-nums, `Uptime`) dan tombol `Restart` di sebelah `Open log` + `Service settings` agar panel 35% kanan bernilai operasional tinggi.
3. **Hilangkan duplikasi & rapikan Topologi (`394`):** Hapus `Manage services` dari header Topologi (`407`, sisakan satu di header Services `1779`), tampilkan `6/8 active` alih-alih 6 titik dekoratif tak berlabel (`400`), tambahkan pola dot-grid halus `1px` pada `408`, dan rapatkan alignment pill framework ke kiri dekat identitas runtime.
4. **Perbaiki jitter 2px (`489`) & keamanan aksi baris (`505`–`598`):** Gunakan overlay pseudo-bar absolut `2px` untuk indikator baris aktif agar kolom tidak bergeser, beri jarak/styling merah hover yang jelas pada tombol Stop (dan tooltip/konfirmasi ringan untuk database), serta bungkus `On demand` (`1818`) dalam chip subtle.
5. **Audit higiene Design System global:** Ganti seluruh `VendorTile/*` manual di Dashboard ke master `INSTANCE`, ikat ke token `vendor/*`, hapus seluruh fill `#D9D9D9` pada vektor stroke, perbaiki `Globe Icon` (`272`) + tambah chevron pada `Language Switcher` (`271`), dan sambungkan shortcut `` Ctrl+` ``.

---

## Screen 02 — `02 Dashboard - Sidebar Collapsed (Light)`

* **Metadata:** Frame ID `636` · Dimensi `1440×900` · Mode `Architectural Light` · Row 1 / Wave 1
* **Skor 6 Pilar:**
  1. Visual Craft & Density: **`5.6 / 10.0`**
  2. UX & Cognitive Load: **`5.4 / 10.0`**
  3. Token & Component Hygiene: **`5.2 / 10.0`**
  4. PRD & Flow Alignment: **`6.2 / 10.0`**
  5. Frontend / Tauri Feasibility: **`6.4 / 10.0`**
  6. Edge Cases & Destructive Safety: **`5.0 / 10.0`**
  * **Rata-Rata:** **`5.6 / 10.0`**
* **Verdict Gate:** **`REWORK`**

### Yang Sudah Kuat
* **Auto-collapse ke Icon Rail `64px` terstruktur sebagai varian komponen:** `Nav/Sidebar` (`663`) adalah real `INSTANCE` dengan varian `State=IconRail`, mengelompokkan 14 modul utama melalui 3 garis pembatas grup horizontal (`1583`, `1596`, `1608`) dan menyematkan `Settings` di bawah.
* **Transisi keyboard `Ctrl+B` sudah tersambung dua arah:** Frame `636` memiliki interaksi `keyPress: Ctrl+B` kembali ke `258` dengan `smartAnimate 200ms`.

### Temuan Red-Team & Kelemahan Kritis

#### `[Critical]`
* **Tombol `PanelLeft` Terdampar di Ruang Kosong (`Titlebar Brand Slot` `1658`, `Titlebar/SidebarToggleBtn` `1672`):** `Titlebar Brand Slot` (`1658`) dikunci tetap `width: 220px`, sehingga `Titlebar/SidebarToggleBtn` (`1672`) bertahan di koordinat `x: 236px` sementara sidebar di bawahnya menciut menjadi `64px` dan judul `Dashboard` (`749`) bergeser ke `x: 88px`. Secara visual tombol collapse tampak melayang terputus `172px` di kanan batas sidebar dan `148px` di kanan judul halaman — langsung melanggar klaim "lurus vertikal di atas judul halaman Dashboard" di `DESAIN.md 4.1`! Di atas itu, instance `1672` masih memakai varian salah **`State=Collapse`** alih-alih `State=Expand`.
* **Indikator Kesehatan Bawah Kriptik (`Rail/HealthIndicator` `1622`, `Rail Health Dot` `1623`):** Saat sidebar dilipat, kartu kaya informasi `Helper: Daemon active · 6 running · MCP :7685` berubah menjadi kotak putih `36×36px` yang hanya berisi **satu bulatan hijau polos `8×8px`** tanpa ikon shield/activity, tanpa angka `6`, dan tanpa spesifikasi tooltip. Bagi pengguna, kotak itu tampak seperti elemen rusak atau indikator status anonim.

#### `[High]`
* **Distorsi Lebar Ekstrem pada Topology Card (`Stack Topology Card` `772`):** Tambahan ruang `+156px` dari sidebar yang terlipat disuntikkan 100% ke `PHP Runtime Bar` dan `Node.js Runtime Bar` (`934px` lebar), sementara kartu `Nginx` (`288px`) dan kurva Bezier (`80px`) tetap kaku. Hasilnya dua bilah horizontal yang terlalu melar dengan celah whitespace timpang dan tidak seimbang secara optik.
* **Lumpuhnya Navigasi Prototipe & Hilangnya Badge Hitungan (`Rail Icons Top` `1567`, `Rail/Sites` `1578`):** Dari 15 tombol ikon di Icon Rail, hanya 3 yang punya interaksi klik (`16055` Containers, `16061` Network, `24988` Servers); 12 sisanya termasuk `Rail/Sites` (`1578`), `Rail/Services` (`1585`), `Rail/Databases` (`1589`), dan `Rail/Settings` (`1624`) sepenuhnya mati. `Rail/Sites` (`1578`) juga menghilangkan angka `6` menjadi titik hijau mungil tanpa konteks. Frame `636` kehilangan shortcut `Ctrl+K`, `Ctrl+Shift+T`, dan `` Ctrl+` ``.

#### `[Medium]`
* **Kepadatan Vertikal Icon Rail Rawan Clipping di DPI Windows (`1567`, `1621`):** `Rail Icons Top` (`592px`) + `Rail Bottom Pinned` (`93px`) + padding mencapai `713px` dari tinggi `860px`. Pada layar laptop Windows `1366×768` atau `1920×1080` dengan scaling OS `150%` (tinggi efektif `720px`), seluruh rail ini akan terpotong tanpa mekanisme scroll/overflow. Mewarisi pula seluruh cacat Screen `01` (`Btn Master Stack`, `#D9D9D9` fills, `O English`, detached tiles).

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Layar Collapsed Mode ini terasa seperti "dipaksa jadi" tanpa memikirkan geometri titlebar maupun tata letak responsif konten. Membiarkan tombol sidebar melayang di tengah titlebar kosong di `x=236px` langsung menurunkan kelas produk dari *precision native tool* menjadi aplikasi web setengah matang — bandingkan dengan VS Code atau Linear di mana toggle sidebar selalu menempel konsisten di slot brand atau tepat di tepi rail.
* **Catatan Produk, Implementasi & QA:** Varian `App/Titlebar` belum punya properti `Sidebar=Collapsed`, sehingga engineer FE tidak mendapat aturan jelas apakah logo `MyEnv` harus menyusut menjadi ikon mark saja di lebar `64px` agar `PanelLeft` sejajar dengan `Dashboard` di `x=88px`. QA responsif juga akan langsung menandai tidak adanya spesifikasi hover tooltip untuk 15 ikon monokrom (beberapa ikon kustom seperti `Layers`, `Dumps`, `Cron`, dan `AI & MCP` tidak intuitif tanpa label).

### Rekomendasi Aksi Konkret
1. **Buat varian `App/Titlebar` untuk `Sidebar=Collapsed`:** Saat sidebar `64px`, ubah slot brand menjadi `64px` (tampilkan Logo Mark saja atau tampilkan wordmark di kanan tombol `PanelLeft`), kunci `Titlebar/SidebarToggleBtn` (`1672`) tepat di `x=80px` lurus vertikal di atas `Dashboard`, dan ubah variannya menjadi `State=Expand`.
2. **Desain ulang `Rail/HealthIndicator` (`1622`) & badge `Rail/Sites` (`1578`):** Tampilkan ikon `Activity`/`ShieldCheck` dengan mini status dot + angka `6` di pojok kanan atas (`6` running), serta wajib definisikan desain **Tooltip kanan** (nama modul + status ringkas + shortcut) untuk semua 15 item rail.
3. **Batasi *max-width* atau gunakan proporsi fleksibel pada Topology Card (`772`):** Atur rasio flex `Nginx (~30%) : Connector (80–120px) : Runtime Bars (~60%)` atau `max-width: 1200px` terpusat pada `Dashboard Canvas` agar bar PHP/Node tidak melar ekstrem di layar lebar/collapsed.
4. **Tambahkan `overflow-y: auto` pada `Rail Icons Top` (`1567`)** dan lengkapi seluruh interaksi klik + shortcut global `Ctrl+K`, `Ctrl+Shift+T`, `` Ctrl+` ``.

---

## Screen 03 — `03 Dashboard - Graphite Dark`

* **Metadata:** Frame ID `1018` · Dimensi `1440×900` · Mode `Neutral Graphite Dark` (`VariableCollectionId:1/mode2`) · Row 1 / Wave 1
* **Skor 6 Pilar:**
  1. Visual Craft & Density: **`6.8 / 10.0`**
  2. UX & Cognitive Load: **`6.4 / 10.0`**
  3. Token & Component Hygiene: **`6.2 / 10.0`**
  4. PRD & Flow Alignment: **`6.8 / 10.0`**
  5. Frontend / Tauri Feasibility: **`7.6 / 10.0`**
  6. Edge Cases & Destructive Safety: **`5.6 / 10.0`**
  * **Rata-Rata:** **`6.6 / 10.0`**
* **Verdict Gate:** **`POLISH`**

### Yang Sudah Kuat
* **Peralihan mode berbasis Variabel asli (`variableModes`):** Frame `1018` tidak mengganti warna manual satu per satu melainkan mengaktifkan `VariableCollectionId:1/mode2` pada root frame — fondasi yang sangat sehat untuk implementasi CSS custom properties / Tailwind `html.dark`.
* **Kontras tipografi utama & warna aksen `#58A6FF` sangat nyaman:** Teks `#ECEFF4` dan aksen biru elektrik `#58A6FF` + dot emerald `#34D399` tampil bersih tanpa glare berlebih pada latar `#14171C`.

### Temuan Red-Team & Kelemahan Kritis

#### `[Critical]`
* **Light/Dark Parity Bug — Ikon Theme Toggle Masih Bulan Sabit (`Titlebar/ThemeToggle` `1034`, `Theme Moon Icon` `1035`):** Di dalam Graphite Dark Mode, tombol pengubah tema di pojok kanan atas tetap menampilkan vektor **`Theme Moon Icon`** (`1035`) yang identik dengan Light Mode, bukan ikon **`Sun`** sebagaimana disyaratkan `DESAIN.md 4.1`. Ini bug paritas paling kentara di pandangan pertama.

#### `[High]`
* **Tangga Elevasi Permukaan Terlalu Datar & Keruh (`1154`, `1168`, `1190`, `2117`):** Selisih kecerahan antar permukaan Dark Mode terlalu tipis: `--bg-canvas` (`#14171C`) -> `--bg-surface` (`#191D24`) -> `--bg-surface-subtle` (`#1E232C`) -> `--bg-surface-elevated` (`#21262F`) dengan border `#FFFFFF12` (7% putih). Akibatnya pada monitor IPS Windows standar, kartu `PHP Runtime Bar` (`1190`), chip framework (`1199`, `1201`, `1203`), chip port (`80`, `443`, `9000`, `3306`), dan tombol kontrol menyatu menjadi abu-abu datar yang kurang berdimensi dibandingkan ketajaman elevasi Linear atau Warp.
* **Klaim Token `vendor/*` Dark Glass-Tint Tidak Diterapkan (`1170`, `1192`, `1214`, `2138`–`2313`):** `DESAIN.md 2.2` secara khusus mendefinisikan 14 token `vendor/*` (`VariableID:30..43`, glass-tint `14–16%`) untuk mencegah glare/flatness di Dark Mode. Faktanya di Screen `03`, seluruh kotak ikon layanan (`VendorTile/Nginx` `1170`, `Tile MySQL` `2184`, `Tile Redis` `2226`, dst.) masih memakai `surface/subtle` polos (`#1E232C`) dengan `Nginx Hex` (`1171`) ter-hardcode `#009639` dan seluruhnya masih `FRAME` detached.
* **Layar Prototipe Buntu (*Dead-End Frame*) (`1018`, `1045`, `1676`):** Berbeda dari Screen `01`, frame `1018` memiliki **0 interaksi keyboard** (`Ctrl+B`, `Ctrl+K`, `Ctrl+Shift+T`, `` Ctrl+` `` absen total), `Titlebar/SidebarToggleBtn` (`1676`) tidak bisa diklik, dan item navigasi utama sidebar (`1057` Startup Groups, `1061` Sites, `1072` Services, `1077` Databases, `1124` Settings) kehilangan tautan navigasinya.

#### `[Medium]`
* **Affordance Tombol Aksi Tabel Melemah di Dark Mode (`2117`):** Tombol Stop kotak & Play segitiga abu-abu `#8E96A4` di atas `#21262F` terlihat seperti tombol *disabled*, mengaburkan mana aksi aktif dan mana aksi berbahaya. Mewarisi seluruh temuan struktural Screen `01` (affordance lie `Btn Master Stack`, minus `Stop all`, `O English`, fill `#D9D9D9`, 2px row jitter, dan Inspector minim telemetri).

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Graphite Dark Mode MyEnv jauh lebih baik daripada tema "pure black + neon glow" generik AI-slop, namun ia jatuh ke ekstrem sebaliknya: *terlalu datar*. Kartu, well topologi, dan chip port memiliki luminansi yang nyaris seragam sehingga mata perlu usaha ekstra untuk memisahkan elemen interaktif (seperti dropdown `PHP 8.4.5 v` atau tombol Stop) dari badge baca-saja.
* **Catatan Produk, Implementasi & QA:** Penggunaan `variableModes` memudahkan Noah menurunkan token ke CSS variables, tetapi bug ikon `Moon` di Dark Mode dan mati totalnya navigasi prototipe menunjukkan layar ini dibuat sebagai kloning statis lalu dilupakan saat Wave 6–9 memperbarui navigasi. QA visual wajib mengecek kontras border tombol & chip di layar non-OLED (`gamma 2.2`).

### Rekomendasi Aksi Konkret
1. **Perbaiki paritas `Titlebar/ThemeToggle` (`1034`):** Buat varian komponen `ThemeToggle` (`Mode=Light` menampilkan `Moon`, `Mode=Dark` menampilkan `Sun`) dan terapkan pada seluruh layar Dark Mode.
2. **Pertegas tangga elevasi Graphite Dark:** Turunkan `--bg-canvas` sedikit lebih gelap (`#0F1217`) atau naikkan kontras border kontrol interaktif (`--border-strong` menjadi `rgba(255,255,255,0.14)`) serta tambahkan inner hairline atas `rgba(255,255,255,0.06)` pada tombol/dropdown agar elemen klik langsung menonjol.
3. **Aktifkan token `vendor/*` (`VariableID:30..43`) & komponen `VendorTile/*`:** Ganti seluruh tile manual (`1170`, `2138`–`2313`) dengan master `INSTANCE` yang memakai glass-tint `14–16%` sesuai `DESAIN.md 2.2`.
4. **Pulihkan seluruh interaksi navigasi & shortcut** pada `1018` agar setara dengan `258`, dan sinkronkan seluruh perbaikan struktural Screen `01`.

---

## Screen 04 — `04 Dashboard - Port Conflict & Empty (Light)`

* **Metadata:** Frame ID `2362` · Dimensi `1440×900` · Mode `Architectural Light` · Row 2 / Wave 1
* **Skor 6 Pilar:**
  1. Visual Craft & Density: **`6.6 / 10.0`**
  2. UX & Cognitive Load: **`5.0 / 10.0`**
  3. Token & Component Hygiene: **`5.8 / 10.0`**
  4. PRD & Flow Alignment: **`5.6 / 10.0`**
  5. Frontend / Tauri Feasibility: **`6.2 / 10.0`**
  6. Edge Cases & Destructive Safety: **`4.2 / 10.0`**
  * **Rata-Rata:** **`5.6 / 10.0`**
* **Verdict Gate:** **`REWORK`**

### Yang Sudah Kuat
* **Diagnostik teknis konflik port sangat eksplisit:** `Port Conflict Banner` (`4298`) menampilkan kode error (`ERR_PORT_IN_USE`), nama proses (`httpd.exe`), PID (`4120`), hingga path biner lengkap (`C:\xampp\apache\bin\httpd.exe`) dalam monospace yang mudah diverifikasi developer.
* **Status visual terpropagasi ke Topologi:** Garis konektor Bezier (`2548`) berubah menjadi putus-putus abu-abu dan kartu `Nginx` (`2534`) menyorot border amber + pill `Port 80 conflict`, memberi sinyal visual cepat bahwa jalur routing terputus.

### Temuan Red-Team & Kelemahan Kritis

#### `[Critical]`
* **Services Table Lenyap Total Saat Port Konflik (`Empty Sites Guidance Card` `4314` menggantikan `Master-Detail Services Card`):** Screen `04` mencampuradukkan dua state ortogonal — *Port Conflict* (masalah service) dan *Zero Local Sites* (belum ada proyek) — lalu **menghapus seluruh tabel Services** demi menaruh kartu kosong `1172×386px` (`4314`). Akibatnya saat Nginx gagal jalan, pengguna sama sekali buta terhadap status 5–7 service lain yang terinstal (hanya melihat `• ○ ○ ○ ○ ○` anonim di `Active Service Dots` `2525`) dan tidak bisa melihat log Nginx atau mematikan/menyalakan service lain dari Dashboard!
* **Tombol 1-Klik Destruktif `Stop PID 4120` Tanpa Guard UAC/Konfirmasi (`4312`) & Trio CTA Ambigu (`4307`):**
  * `Conflict Banner Actions` (`4307`) menampilkan 3 tombol sejajar: `Diagnose & fix` (`4308`, biru penuh), `Shift Nginx to :8080` (`4310`), dan `Stop PID 4120` (`4312`, merah). Jika dua solusi utamanya sudah dikeluarkan sebagai tombol langsung, fungsi tombol primary `Diagnose & fix` menjadi tumpang-tindih dan membingungkan!
  * Di Windows, `C:\xampp\apache\bin\httpd.exe` sering berjalan sebagai **Windows Service (SYSTEM)** atau proses elevated. Mengekspos `Stop PID 4120` sebagai tombol 1-klik langsung tanpa ikon UAC/elevasi, tanpa modal konfirmasi + verifikasi PID start-time (`PRD 4.5`), dan tanpa peringatan jika Windows SCM otomatis me-respawn service Apache adalah jebakan fatal dan berbahaya.
  * `Shift Nginx to :8080` (`4310`) tidak menjelaskan konsekuensi langsungnya (seluruh URL `.test` menjadi `http://*.test:8080` dan konflik `:443` dari `httpd.exe` yang hampir selalu sepaket dengan `:80` di XAMPP sama sekali tidak terdeteksi — `Nginx Node Card` `2534` malah masih menampilkan chip `SSL :443` seolah sehat!).

#### `[High]`
* **Hierarki Visual Bertabrakan (Dua Primary CTA Biru Penuh):** `Diagnose & fix` (`4308`) di atas dan `Add first site` (`4323`) di bawah sama-sama memakai fill solid `--brand-cta-fill` (`#0369A1`), memecah fokus pengguna padahal menyelesaikan blokir Port 80 adalah prioritas P0 sebelum membuat site.
* **Ambiguitas `Stack blocked` (`18648`) & Sinyal Palsu pada `Stack Health & Helper Pill` (`2467`):**
  * `Btn Master Stack` (`18648`) mengganti nama grup `Laravel Core` menjadi `Stack blocked` sehingga pengguna kehilangan konteks grup mana yang gagal, sementara sakelar `Master Switch On` (`18651` — salah nama layer untuk state OFF!) masih aktif diklik menuju `08 Startup Groups`.
  * Di pojok kiri bawah, `Stack Health & Helper Pill` (`2467`) mewarnai titik di sebelah `Helper: Daemon active` menjadi **amber**, memberi kesan seolah *Helper Daemon* yang bermasalah padahal daemonnya sehat dan masalahnya ada di port conflict.
* **Seluruh Aksi Pemulihan Mati & Copy Tidak Selaras PRD (`4298`, `4314`, `2534`):** Kelima CTA utama (`4308`, `4310`, `4312`, `4323`, `4325`) tidak punya interaksi klik. `Empty State Copy` (`4321`) hanya menyebut `Laragon or XAMPP` (melupakan `WampServer` dan `Herd` dari `PRD 4.1`), sementara `Nginx Node Card` (`2534`) tetap menampilkan tautan biru aktif `https://*.test` meski Nginx terblokir dan `0 sites` terkonfigurasi.

#### `[Medium]`
* **Hilangnya Shortcut Global:** Frame `2362` kehilangan interaksi `Ctrl+K`, `Ctrl+Shift+T`, dan `` Ctrl+` ``.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Ini contoh klasik "state showcase efisiensi" yang merusak arsitektur informasi nyata: memaksa 1 layar mendemonstrasikan Port Conflict *sekaligus* Empty Sites membuat keduanya gagal maksimal. Banner konflik terasa penuh sesak dengan 3 tombol bersaing sementara setengah layar bawah didominasi ilustrasi bola dunia kosong raksasa.
* **Catatan Produk, Implementasi & QA:** Dari sudut pandang engineering Windows/Tauri, `Stop PID 4120` pada `httpd.exe` tanpa membedakan *User Process* vs *Windows Service (`sc stop Apache2.4`)* akan menghasilkan error `ACCESS_DENIED` atau proses hidup lagi 2 detik kemudian — dan jika user memencetnya saat XAMPP dipakai aplikasi lain, ini adalah aksi destruktif lintas-aplikasi. QA wajib memverifikasi skenario konflik ganda (`:80` + `:443` simultan) dan pemisahan state "0 sites" vs "Services tetap terlihat".

### Rekomendasi Aksi Konkret
1. **Pisahkan atau pertahankan Services Table saat konflik port:** Jangan mengganti `Master-Detail Services Card` dengan `Empty Sites` raksasa; tampilkan *inline* `Zero-Site Guidance Strip` ringkas di atas/bawah atau di dalam tab Sites, sementara Services Table tetap terlihat dengan baris `Nginx` disorot status `Port conflict` dan Inspector kanan langsung berfungsi sebagai panel **Conflict Resolution**.
2. **Sederhanakan aksi `Port Conflict Banner` (`4298`) menjadi 1 CTA utama + 1 sekunder yang aman:** Ganti trio tombol menjadi **`Resolve conflict...`** (membuka modal/drawer diagnosa dengan perbandingan efek: *Stop Windows Service/PID dengan guard UAC + verifikasi PID start-time* vs *Shift Nginx ke :8080/:8443*) + **`Open Nginx log`**.
3. **Deteksi konflik `:80` & `:443` bersamaan:** Perbarui chip `SSL :443` pada `Nginx Node Card` (`2534`) agar mendukung status konflik ganda dan nonaktifkan gaya tautan aktif pada `https://*.test` saat `0 sites` / Nginx blocked.
4. **Perbaiki semantik `Stack Health & Helper Pill` (`2467`) dan `Btn Master Stack` (`18648`):** Pertahankan titik hijau untuk `Helper: Daemon active` dan beri badge amber khusus di baris kedua (`1 port conflict`); tampilkan `Laravel Core · Blocked` pada `18648` alih-alih menghapus nama grup.
5. **Sinkronkan copy `Empty State Copy` (`4321`)** agar mencakup `Laragon, XAMPP, WampServer, or Herd` serta demote visual `Add first site` menjadi tombol sekunder saat server utama masih terblokir.

---

## Screen 05 — `05 Dashboard - Embedded Terminal Drawer (Light)`

* **Metadata:** Frame ID `2846` · Dimensi `1440×900` · Mode `Architectural Light` + `Hybrid Dark Code Well` (`VariableCollectionId:1/mode2`) · Row 2 / Wave 1
* **Skor 6 Pilar:**
  1. Visual Craft & Density: **`7.0 / 10.0`**
  2. UX & Cognitive Load: **`5.8 / 10.0`**
  3. Token & Component Hygiene: **`6.2 / 10.0`**
  4. PRD & Flow Alignment: **`7.0 / 10.0`**
  5. Frontend / Tauri Feasibility: **`6.8 / 10.0`**
  6. Edge Cases & Destructive Safety: **`5.0 / 10.0`**
  * **Rata-Rata:** **`6.3 / 10.0`**
* **Verdict Gate:** **`POLISH`**

### Yang Sudah Kuat
* **Hybrid Contrast Dark Terminal Well bekerja sangat baik:** Kontras antara Light Chrome dan `Embedded PTY Terminal Drawer` (`4327`, `#111317`/`#14171C`) terasa natural, tajam, dan nyaman seperti VS Code / JetBrains saat Light Mode aktif.
* **Badge `.myenv` Auto-Switch sangat informatif (`MyEnv AutoSwitch Pill` `4341`):** Menampilkan `.myenv · PHP 8.4.5 · Node 22.14` di header terminal langsung memvalidasi bahwa isolasi CLI per direktori aktif tanpa user perlu mengetik `php -v` berulang-ulang.

### Temuan Red-Team & Kelemahan Kritis

#### `[Critical]`
* **Antipattern Katastrofik: Tombol `Escape` Menutup Terminal (`2846` interactions):** Root frame `2846` mengikat `keyPress: Escape` -> kembali ke `258`! Di dalam terminal PTY interaktif (`xterm.js` + ConPTY), menekan `Esc` adalah aksi harian wajib untuk Vim/Neovim, Claude Code, `fzf`, `less`, dan PSReadLine. Mengikat `Esc` untuk menutup terminal akan menghancurkan workflow developer seketika. Sebaliknya, shortcut resmi `` Ctrl+` `` (`DESAIN.md 6.1`) justru TIDAK diikat pada `258` maupun `2846`.

#### `[High]`
* **Drawer Menimpa Canvas Tanpa Resize Split-Pane (`Dashboard Canvas` `3002` + `Embedded PTY Terminal Drawer` `4327`):** `4327` (`height: 348px`, `y: 512px`) ditumpuk absolut di atas `Dashboard Canvas` (`height: 816px`) tanpa mengecilkan area scroll konten maupun memberi elevasi bayangan atas. Akibatnya baris `PHP` dan judul `Configuration` terpotong kasar di tengah, dan 6 service terbawah (MySQL, PostgreSQL, Redis, Mailpit, Node.js, MongoDB) mustahil dilihat/digulir sambil menjalankan perintah di terminal.
* **Toolbar PTY Terlalu Miskin Dibanding Standar Warp / VS Code (`Terminal Tab Strip` `4330`):**
  * `Btn New Shell` (`4338`) hanyalah kotak `+` tanpa dropdown profil shell (tidak ada cara memilih *PowerShell 7*, *Git Bash*, *CMD*, atau *Open in specific site*).
  * Absennya tombol **Maximize / Restore** (untuk membaca stack trace panjang), **Split Pane**, **Clear Terminal**, **Search (`Ctrl+F`)**, dan **Kill/Restart Session**.
  * `Term Tab Inactive` (`4336`: `Global · Git Bash`) tidak memiliki tombol tutup atau ikon shell, sementara tombol tutup pada tab aktif (`Tab Close Glyph` `4335`) hanyalah teks `×` berukuran `9×16px` tanpa target klik memadai (`< 24×24px`).
  * `Terminal Drag Handle Bar` (`4328`) memakai pil `36×4px` berwarna `#FFFFFF1A` (`4329`) yang hampir tak kasat mata di atas `#111317`.
* **Output Simulasi Miring & Kebocoran `#D9D9D9` (`4358`–`4370`, `4347`–`4348`):** Pada output `php artisan migrate:status`, kolom `[1] Ran`..`[3] Ran` tidak rata kanan (`width` masing-masing baris `385px`, `407px`, `422px`, `418px`, `460px`), menghasilkan tangga titik miring yang langsung terlihat sebagai teks mock-up manual bukan output terminal sejati. `Terminal/CloseBtn` (`4346`) juga bocor fill `#D9D9D9` pada `Close X1`/`X2` (`4347`/`4348`).

#### `[Medium]`
* **Indikator Status Aktif Hilang di Page Header (`2964`):** Tombol `Terminal [Ctrl+\`]` di `App/PageHeader` tidak menampilkan status aktif/tertekan ketika drawer sedang terbuka, sementara chip `` Ctrl+` `` muncul dobel di header halaman DAN di sebelah tombol close drawer (`4344`).

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Secara estetika, kombinasi Hybrid Dark well dan pill `.myenv` adalah salah satu keputusan visual terbaik MyEnv. Namun detail fungsionalnya baru mencapai 50% standar Warp/VS Code: memotong tabel Dashboard di tengah-tengah tanpa docked split-pane dan menyembunyikan kontrol shell/maximize membuat terminal ini terasa sekadar "preview kotak hitam", bukan PTY kerja sungguhan.
* **Catatan Produk, Implementasi & QA:** Binding `Escape` untuk menutup drawer HARUS dihapus dari spesifikasi interaksi (`USER_FLOW.md` juga menyamaratakan semua overlay pakai `Esc` — untuk Terminal PTY, hanya `` Ctrl+` `` atau klik `×` yang boleh menutup, sementara `Esc` wajib diteruskan ke ConPTY!). Untuk Tauri/FE, ubah struktur layout `Main Viewport Column` menjadi flex split-pane (atas `flex: 1; overflow-y: auto` + resize splitter `4px` + bawah terminal `height: userResizable`).

### Rekomendasi Aksi Konkret
1. **Hapus binding `Escape` dari penutup Terminal (`2846`):** Ganti dengan `` Ctrl+` `` (toggle show/hide) pada semua layar dan teruskan seluruh penekanan `Esc` mentah ke `xterm.js`/ConPTY.
2. **Konversi dari absolute overlay ke Docked Split-Pane Resizable:** Buat `Dashboard Canvas` (`3002`) menyusut (`flex-1 overflow-auto`) di atas `4327`, tambahkan `1px` border atas tegas (`--border-strong`) + cursor `ns-resize` + pil drag beropasitas lebih jelas (`rgba(255,255,255,0.28)`).
3. **Lengkapi Chrome Terminal (`4330`):** Ubah `+` (`4338`) menjadi split-button `+ ▾` (PowerShell 7 / Git Bash / Site CWD), tambahkan ikon **Split**, **Clear**, dan **Maximize/Restore** di `Terminal Controls Right` (`4340`), hapus chip `` Ctrl+` `` duplikat (`4344`), perbesar target klik `×` tab ke `20×20px` (area klik `24×24px`), dan beri state aktif cyan pada tombol `Terminal` di `App/PageHeader`.
4. **Ratakan kolom monospace output (`4358`–`4370`)** dan bersihkan fill `#D9D9D9` pada `4347`/`4348`.

---

## Screen 06 — `06 Dashboard - Developer Toolbox Drawer (Light)`

* **Metadata:** Frame ID `3330` · Dimensi `1440×900` · Mode `Architectural Light` + `Hybrid Dark Code Wells` · Row 2 / Wave 1 (patched Wave 9)
* **Skor 6 Pilar:**
  1. Visual Craft & Density: **`5.2 / 10.0`**
  2. UX & Cognitive Load: **`4.6 / 10.0`**
  3. Token & Component Hygiene: **`5.4 / 10.0`**
  4. PRD & Flow Alignment: **`6.4 / 10.0`**
  5. Frontend / Tauri Feasibility: **`4.8 / 10.0`**
  6. Edge Cases & Destructive Safety: **`4.4 / 10.0`**
  * **Rata-Rata:** **`5.1 / 10.0`**
* **Verdict Gate:** **`CUT / MERGE`**

### Yang Sudah Kuat
* **Split Hybrid Dark Editor + Output di Code Playground (`4443`) punya proporsi baca yang bersih:** Pemisahan `snippet.php` (`4444`) dan `Output (stdout)` (`4476`) lengkap dengan pill durasi eksekusi (`Exit 0 · 28 ms` `4440`) dan aksi `Copy output` (`4479`) sesuai kebutuhan verifikasi runtime cepat.
* **Tautan Wave 9 sudah mulai dijembatani:** `Btn Toolbox Home` (`25027`) terhubung ke `62 Home Gallery` (`27447`), `TB Fav ImageStudio` (`25039`) ke `63` (`28089`), dan `TB Row WebSocket`/`Chmod`/`Keygen` ke `64` (`28731`).

### Temuan Red-Team & Kelemahan Kritis

#### `[Critical]`
* **Drawer `90%` Menutup Windows Titlebar & Tombol Close OS + Memotong Sidebar di `144px` (`Developer Toolbox Drawer` `4376`):** `4376` ditempatkan pada `x: 144, y: 0, width: 1296, height: 900` — **menutup total `App/Titlebar` (`3331`) beserta tombol Minimize/Maximize/Close Windows (`3356`) dan area drag jendela!** Di sisi kiri, sisa ruang `144px` secara brutal memotong teks kartu sidebar menjadi `"Helper: Daemon a"` dan `"6 running · MCP :7685"` di atas scrim gelap (`4375`). Ini pelanggaran ergonomi desktop Windows paling parah di seluruh Klaster 1: terlalu besar untuk melirik konteks Dashboard di belakangnya, tetapi tidak mau menjadi halaman/jendela penuh yang menghormati OS chrome!
* **Redundansi Arsitektur dengan `13 Tools` & Wave 9 `62–64` (Alasan Utama `CUT / MERGE`):** MyEnv kini memiliki **3 pintu masuk terfragmentasi** untuk 32 utilitas yang sama: tab `Utility Gallery (32)` di halaman `13 Tools`, overlay `06` di Row 2 (Code Playground), dan suite Wave 9 (`62 Home Gallery`, `63 Image Studio`, `64 WS/Chmod/Ed25519`). Mempertahankan `06` sebagai *pseudo-drawer 90%* yang menimpa titlebar di atas Dashboard menciptakan duplikasi struktur navigasi (sidebar utama `220px` + rail toolbox `220px` bertumpuk) dan kebingungan mental model ("kapan saya buka halaman Tools vs drawer Toolbox?").
* **Tabrakan Shortcut Global `Ctrl+K` (`Toolbox Search Bar` `25029`, `TB Search Kbd Chip` `25031`):** Input pencarian di header Toolbox mengklaim **`Ctrl+K`**, yang merupakan pintasan global **Command Palette (`07`)**! Menabrakkan dua shortcut primer ini akan membuat pengalaman keyboard terasa rusak dan tidak konsisten.
* **Hitungan Kategori Bohong (*Math Mismatch*) pada `Toolbox Tool Rail` (`4392`):** Header kategori mengklaim total `32` utilitas (`System & network (7)`, `Code & converters (9)`, `Crypto & security (6)`, `Images & QR (4)`, `References & cheats (4)`, `Custom webviews (2)`), namun rail hanya menampilkan `4 + 5 + 3 + 2 + 2 + 1 = 17` baris tanpa indikator "more" atau collapsible accordion — membuat pengguna merasa separuh fitur hilang atau UI tidak sinkron.

#### `[High]`
* **Baris Rail `24px` Terlalu Sempit & Dinding Teks Monoton (`25037`–`25086`):** Semua 17 item rail non-aktif hanya setinggi `24px` (di bawah kenyamanan klik desktop dan sangat mepet secara vertikal dengan gap `4px`), tanpa ikon kategori/tool, menghasilkan tembok teks abu-abu `12px` yang melelahkan mata.
* **Chrome Header Berisi Jargon Implementasi & Perangkap `Esc` (`State Preserved Pill` `4383`, `3330`):** Pill permanen `"State preserved across screens"` (`183px` lebar!) membuang ruang header demi membanggakan detail implementasi `keep-mounted` kepada pengguna. Di sisi lain, frame `3330` mengikat `Escape` untuk menutup drawer — padahal saat menulis kode di Monaco Editor (`4444`), menekan `Esc` seharusnya menutup popup autocomplete/selection, bukan menutup seluruh Toolbox!
* **Gutter Nomor Baris Meleset 3px & Nol Guard Runaway Execution (`4448`–`4475`, `4431`):**
  * Karena angka baris `LN 1` (`4450`, lebar `5px`) memakai `sizing: hug` alih-alih kolom gutter lebar tetap, baris 1 (`<?php`) dimulai di `x: 21px` sedangkan baris 2–9 (`LN 2`..`9`, lebar `7–8px`) dimulai di `x: 23–24px` — terlihat jelas `<?php` menjorok keluar ke kiri di Screenshot 06!
  * Tidak ada tombol **`Stop / Kill`** atau indikator timeout (mis. `30s limit`) jika snippet PHP/Node terjebak infinite loop.
  * Sekitar **72% tinggi kedua well hitam (`748px`) kosong melompong** dan `PG Chevron Down` (`4435`) bocor fill `#D9D9D9`.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Layar `06` adalah bukti nyata dari *scope creep* yang ditempel tambal-sulam: awalnya drawer sederhana Wave 1, lalu dijejali header Wave 9 (`Fold`, `Home · Gallery (32)`, `Search 32 tools`, `+ Custom tool`) dan 7 grup rail hingga menjadi "aplikasi di dalam aplikasi" yang memakan 90% viewport, menginjak-injak Windows Titlebar, dan mengiris teks sidebar kiri menjadi potongan tak terbaca. Tidak ada aplikasi kelas atas (Linear, Raycast, Warp) yang membiarkan slide-over menelan titlebar OS.
* **Catatan Produk, Implementasi & QA:** Dari sisi Tauri/Windows, merender `4376` di `y=0` menghancurkan `data-tauri-drag-region` dan native window controls; mempertahankan 32 utilitas + Monaco Editor *keep-mounted* di DOM belakang setiap halaman juga berisiko membengkakkan RAM WebView2 (`> 150–250 MB` idle). Rekomendasi keras panel: **CUT / MERGE** konsep drawer `90%` ini — jadikan **Developer Toolbox** bagian penuh di halaman `13 Tools` (dengan `Code Playground`, `Gallery 32`, `Image Studio`, `WS/Key Studio` sebagai sub-view terpadu) PLUS opsi tombol **`Pop out window`** (secondary Tauri window *always-on-top* opsional via `Ctrl+Shift+T`) atau *sub-titlebar sheet* (`y: 40px`, width `100%` di atas body tanpa sisa `144px` sampah)!

### Rekomendasi Aksi Konkret
1. **`CUT / MERGE` pola drawer `90%` (`06`) ke arsitektur terpadu dengan `13 Tools` & `62–64`:** Hilangkan overlay `x=144, y=0` yang menutup titlebar dan memotong sidebar. Pilih salah satu dari dua pola bersih:
   * **Opsi A (Direkomendasikan):** Integrasikan penuh ke `13 Tools -> Utility Suite` (memakai 1 sidebar saja dengan rail internal yang bisa dilipat) + pintasan `Ctrl+Shift+T` membuka **Detachable Mini/Full Tauri Window** terpisah (tetap ada titlebar sendiri, bisa ditaruh di monitor kedua, dan state persisten tanpa memotong layar utama).
   * **Opsi B (Jika tetap overlay):** Mulai di `y: 40px` (di bawah `App/Titlebar`), pakai lebar `100%` menutupi area body (tanpa sisa `144px` sidebar terpotong), dan jadikan `06` sekadar *active tool route* dari `62`, bukan layar terpisah di Row 2.
2. **Selesaikan konflik shortcut & hapus `State preserved` pill (`4383`):** Ganti `Ctrl+K` di search bar (`25031`) menjadi `/` atau `Ctrl+F`, hapus pill `4383`, dan pastikan `Esc` di dalam Monaco Editor tidak langsung menutup Toolbox.
3. **Sinkronkan jumlah rail dengan badge kategori (`4392`):** Tingkatkan tinggi baris rail ke `30–32px`, tambahkan ikon + accordion collapse agar hitungan `(7)/(9)/(6)` cocok persis dengan jumlah tool atau beri tombol `+3 more` eksplisit.
4. **Perbaiki Code Playground (`4431`–`4488`):** Beri fixed-width right-aligned gutter (`width: 24px`) untuk nomor baris, tambahkan tombol `Stop` + guard timeout eksekusi (`30s`), pemisah tab `stdout` / `stderr`, dan bersihkan `#D9D9D9` pada `4435`.

---

## Screen 07 — `07 Dashboard - Command Palette (Light)`

* **Metadata:** Frame ID `3814` · Dimensi `1440×900` · Mode `Architectural Light` · Row 2 / Wave 1
* **Skor 6 Pilar:**
  1. Visual Craft & Density: **`6.8 / 10.0`**
  2. UX & Cognitive Load: **`6.4 / 10.0`**
  3. Token & Component Hygiene: **`5.6 / 10.0`**
  4. PRD & Flow Alignment: **`6.6 / 10.0`**
  5. Frontend / Tauri Feasibility: **`7.6 / 10.0`**
  6. Edge Cases & Destructive Safety: **`5.8 / 10.0`**
  * **Rata-Rata:** **`6.5 / 10.0`**
* **Verdict Gate:** **`POLISH`**

### Yang Sudah Kuat
* **Dimensi & ritme modal ala Raycast/Linear tepat sasaran:** Modal `600×414px` di `y=148px` (`4490`) berada pada *upper-third visual sweet spot* dengan header pencarian `48px`, pengelompokan hasil yang rapi (`Sites`, `Databases`, `Quick actions`), dan footer petunjuk keyboard lengkap (`4548`).
* **Pemetaan aksi kontekstual sangat relevan:** Memunculkan aksi lintas-entitas (`shop.test`, `Open https://shop.test`, `shop_local` DB snapshots, dan `Open Embedded Terminal in shop.test`) dari satu kata kunci `shop` sesuai ekspektasi power-user.

### Temuan Red-Team & Kelemahan Kritis

#### `[Critical]`
* **Seluruh Hasil Pencarian Mati & Scrim Menutup OS Titlebar (`4489`, `4504`–`4540`):** Tidak satu pun dari 5 baris hasil (`4504`, `4515`, `4524`, `4534`, `4540`) memiliki interaksi klik (padahal `shop.test` seharusnya menuju `10 Site Detail` `5533` dan `Open Embedded Terminal` menuju `05` `2846`). Selain itu `CommandPalette/BackdropScrim` (`4489` — anehnya berjenis `VECTOR`, bukan `RECTANGLE`!) membentang dari `y: 0` hingga `900`, meredupkan dan memblokir `App/Titlebar` beserta tombol kontrol jendela Windows.

#### `[High]`
* **Kontradiksi State Live & Kegagalan Relevansi Query (`Palette Row 4` `4534`, `Query Active Group` `4496`):**
  * Di belakang modal, `Laravel Core` jelas sedang **`Running`** (`• Laravel Core [ON]`, `All core services running`), tetapi `Palette Row 4` (`4534`) menawarkan **`Start group: Laravel Core`**! Command Palette yang tidak sadar status live akan membingungkan pengguna (seharusnya menampilkan `Stop group: Laravel Core` atau `Restart group`).
  * Query yang diketik adalah **`shop`** (`4496`), namun tidak ada *substring match highlighting* pada `shop.test`/`shop_local`, dan `Start group: Laravel Core` sama sekali tidak mengandung substring `shop`!
* **Ikon Rusak & Higiene Komponen Rendah (`4506`, `4526`, `4542`, `4504`):**
  * `Tile MySQL Sm` (`4526`) di baris `shop_local` TIDAK memakai `VendorTile/MySQL` — isinya hanyalah satu **`ELLIPSE` kosong (`DB Cyl Top` `4527`, hardcoded `#00758F`)** yang tampak seperti huruf `O` besar!
  * `Tile Laravel Sm` (`4506`) adalah frame manual dengan hardcoded `#FF2D20` dan kebocoran fill `#D9D9D9` (`4507`); `Icon/TermSm` (`4542`) juga bocor `#D9D9D9` (`4543`).
  * `Palette Row Selected` (`4504`) memakai border penuh 4 sisi (`#0284C7`) dengan `strokesIncluded: true`, menyebabkan jitter horizontal **2px** (`Res 1 Left` `4505` di `x: 14px` vs baris lain di `x: 12px`) dan terasa lebih kaku dibanding highlight pill lembut ala Raycast/Linear.
* **Klaim `Tab Actions` & Integrasi `Command shortcuts` Tidak Terbukti (`4557`, `PRD 4.7`):** Footer menjanjikan **`Tab Actions`** (`4557`), tetapi baris terpilih `shop.test` (`4504`) hanya menampilkan `Open Site Detail [Enter]` tanpa petunjuk jumlah sub-aksi atau preview menu `Tab`. Selain itu `PRD 4.7` menyatakan **`Command shortcuts (6)`** dari halaman Cron muncul di `Ctrl+K`, namun tidak ada grup/indikatornya di sini.

#### `[Medium]`
* **Redundansi Chip `Esc` & Minus Tombol Clear Input (`4499`, `4561`):** Chip `Esc` muncul dua kali — di kanan kolom ketik (`4499`) dan di footer (`4561`: `Esc Close`). Saat query terisi (`shop`), seharusnya slot kanan header berisi tombol `×` clear query atau scope badge, bukan `Esc` ganda. Tidak ada pula spesifikasi *Empty / No results* state.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Command Palette adalah fitur yang menentukan apakah dev-tool terasa secepat Raycast/Linear atau sekadar modal cari biasa. Rangka visualnya sudah 80% benar, tetapi 3 detail langsung membongkar kualitasnya: ikon MySQL yang hanya berupa oval kosong, perintah `Start group` untuk grup yang sudah menyala, dan tidak adanya highlight teks cocok (`shop`).
* **Catatan Produk, Implementasi & QA:** Noah dapat mengimplementasikan modal ini dengan sangat cepat via `cmdk` atau headless combobox, asalkan kontrak desain menetapkan: (1) scrim mulai di `y: 40px` (below titlebar), (2) live state binding untuk semua perintah start/stop, (3) perilaku sub-menu `Tab` (mis. `Open in browser`, `Open in editor`, `Copy URL`, `Share online`, `Restart workers`), dan (4) guard konfirmasi bila aksi destruktif (`Stop all`, `Clear all logs`) dipicu dari `Ctrl+K`.

### Rekomendasi Aksi Konkret
1. **Sinkronkan perintah dengan state live & highlight query (`4501`):** Ganti `4534` dengan perintah yang benar-benar cocok dengan `shop` (mis. `Command shortcut: php artisan cache:clear (shop.test)` dari `PRD 4.7`) atau jika menampilkan grup, ubah menjadi `Restart / Stop group: Laravel Core` dengan badge status `Running`, serta tebalkan/warnai substring **`shop`** di setiap judul hasil.
2. **Perbaiki seluruh ikon & hilangkan jitter 2px (`4504`, `4506`, `4526`, `4542`):** Ganti `Tile Laravel Sm` dan oval kosong `Tile MySQL Sm` (`4527`) dengan instance scaled `VendorTile/Laravel` & `VendorTile/MySQL` tanpa `#D9D9D9`, dan ubah style baris terpilih `4504` menjadi latar tint lembut tanpa border 4 sisi (atau pakai indikator kiri `2px` absolut).
3. **Turunkan `CommandPalette/BackdropScrim` (`4489`) ke `y: 40px` (`height: 860px`)** sebagai `RECTANGLE`, sambungkan interaksi klik ke `10 Site Detail` (`5533`), `05 Terminal` (`2846`), dan `42 Snapshots`, serta ganti chip `Esc` duplikat di header (`4499`) dengan tombol clear query `×`.
4. **Sertakan petunjuk sub-aksi `Tab` pada baris terpilih** (`Open Site Detail [Enter] · Actions [Tab]`) agar fitur `Tab Actions` benar-benar dapat ditemukan pengguna.

---

## Screen 08 — `08 Startup Groups (Light)`

* **Metadata:** Frame ID `4565` · Dimensi `1440×900` · Mode `Architectural Light` · Row 3 / Wave 2
* **Skor 6 Pilar:**
  1. Visual Craft & Density: **`7.4 / 10.0`**
  2. UX & Cognitive Load: **`6.8 / 10.0`**
  3. Token & Component Hygiene: **`6.8 / 10.0`**
  4. PRD & Flow Alignment: **`7.4 / 10.0`**
  5. Frontend / Tauri Feasibility: **`7.8 / 10.0`**
  6. Edge Cases & Destructive Safety: **`5.6 / 10.0`**
  * **Rata-Rata:** **`7.0 / 10.0`**
* **Verdict Gate:** **`POLISH`**

### Yang Sudah Kuat
* **Arsitektur 2-pane Master-Detail sangat jernih:** Daftar kartu grup (`400px` kiri `6017`) berdampingan dengan `Group Builder Panel` (`752px` kanan `6087`) memberikan pemisahan jelas antara pemantauan/eksekusi cepat dan penyuntingan urutan startup.
* **Adopsi `VendorTile/*` Component Instances sudah nyata:** Semua 5 baris urutan (`19248` Nginx, `19251` PHP, `19254` MySQL, `19257` Redis, `19261` Mailpit) menggunakan `INSTANCE` asli, dan `Conflict Detector Strip` (`6123`) merangkum seluruh port secara eksplisit (`:80/443 · :9000 · :3306 · :6379 · :1025/8025`).
* **Peringatan dependensi hilang sudah diantisipasi secara visual:** Kartu `Local AI Lab` (`6068`) menampilkan badge amber `Qdrant not installed` (`6081`) sehingga pengguna segera tahu grup belum lengkap.

### Temuan Red-Team & Kelemahan Kritis

#### `[Critical]`
* **Inkonsistensi Data Lintas-Layar (`Laravel Core` 5 Services vs `6 running` di `4670`):** Di layar ini hanya `Laravel Core` (`5 services`) yang berstatus `Running`, sedangkan `Frontend Docs` dan `Local AI Lab` berstatus `Stopped` — tetapi `Stack Health & Helper Pill` (`4670`) tetap menampilkan `6 running · MCP :7685` tanpa menjelaskan service ke-6 (`PostgreSQL`) yang berjalan di luar grup.
* **Ketiadaan Guard Destruktif pada `Delete` (`6096`), Remove Member (`×`), & `Start group` Bermasalah (`6085`):**
  * Tombol `Delete` (`6096`) pada header builder aktif terbuka begitu saja tepat di sebelah `Duplicate` (`6094`) padahal `Laravel Core` adalah **Default Group** sekaligus sedang **`Running`**! Tidak ada status disable/lock atau petunjuk bahwa menghapus grup aktif membutuhkan penghentian/pengalihan Default Group.
  * Kartu `Local AI Lab` (`6068`) memiliki peringatan `Qdrant not installed` (`6081`), tetapi tombol `Start group` (`6085`) tetap terlihat normal seperti grup siap jalan — seharusnya berubah menjadi `Install Qdrant & start` atau memberi peringatan jelas sebelum eksekusi gagal di tengah jalan.
  * Ikon hapus anggota `×` (`6143`, `6155`, `6167`, `6179`, `6191`) di setiap baris urutan hanyalah karakter teks `10×16px` tanpa wadah tombol (`< 24×24px` target minimum WCAG 2.2 AA) dan tanpa konfirmasi saat menghapus service dari grup yang sedang berjalan.

#### `[High]`
* **Kontradiksi Dirty-State pada `Save group` (`6196`, `6197`):** Footer kanan menampilkan teks **`All changes saved`** (`6196`), tetapi tepat di sebelahnya tombol **`Save group`** (`6197`) menyala biru solid penuh (`#0369A1`), bersaing ketat dengan primary CTA `+ New group` (`6022`) di kolom kiri! Jika tidak ada perubahan kotor (*clean state*), `Save group` wajib non-aktif (*disabled*) atau diganti pola auto-save dengan tombol `Revert`.
* **Drag Handle Menggunakan ASCII `::` & Tidak Memenuhi WCAG 2.5.7 (`6134`–`6182`):** Pegangan drag pada semua 5 baris sequence diketik sebagai string monospace literal **`"::"`** alih-alih ikon vektor `GripVertical` (tanda klasik mock-up buru-buru). Lebih penting lagi, tidak ada alternatif tombol klik tunggal (`↑`/`↓` pada hover/fokus) untuk mengurutkan ulang anggota tanpa drag-and-drop (pelanggaran WCAG 2.2 AA `2.5.7 Dragging Movements`).
* **Kurangnya Pemilih Versi Inline, Dukungan Compose Stack, & State Konflik (`6128`, `6193`):**
  * Baris anggota (`6132`–`6180`) hanya menampilkan teks statis (`PHP 8.4.5`) tanpa dropdown ganti versi spesifik di dalam grup (`PRD 4.4`).
  * Tombol `+ Add service or site` (`6193`) tidak mencantumkan **Compose stack** padahal `PRD 4.5.1 (AC-CTR-02)` mengizinkan Compose stack di-pin ke Startup Group.
  * `Conflict Detector Strip` (`6123`) hanya memperlihatkan state hijau aman; belum ada spesifikasi visual state amber konflik port (mis. dua versi MySQL di `:3306` dalam 1 grup) yang justru menjadi inti fitur `PRD 4.4`.

#### `[Medium]`
* **Ruang Kosong `200px` di Bawah Daftar Urutan (`6098`) & Kebocoran `#D9D9D9` (`6121`):** `Group Builder Body` (`6098`, `666px`) menyisakan ~200px area putih hampa di bawah 5 baris; bisa dimanfaatkan untuk opsi `Startup delay / Health timeout` atau ringkasan anggota yang ter-pin. `Check Mark Path` (`6121`) pada checkbox `Master Power Bind` bocor fill `#D9D9D9`, dan tombol `+ New group` / kartu grup lain belum terhubung interaksi.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Ini layar paling matang dan paling mendekati standar produk jadi di seluruh Klaster 1 — tata letak 2-pane terasa bernapas, hierarki grup-ke-builder langsung dipahami, dan penggunaan `VendorTile/*` asli menunjukkan perbaikan disiplin komponen di Wave 2. Namun detail mikro seperti ASCII `::`, `Save group` biru saat sudah tersimpan, dan target klik `×` `10×16px` masih menurunkannya dari level Linear.
* **Catatan Produk, Implementasi & QA:** Dari sisi produk, fitur Startup Groups adalah pembeda kunci MyEnv dibanding EnvKit. Agar tidak rapuh saat implementasi Tauri, spesifikasi wajib menyertakan: perilaku saat menghapus Default Group yang Running, opsi ganti versi per-anggota, dukungan anggota Compose Stack (`PRD 4.5.1`), serta keyboard/single-click reordering untuk aksesibilitas QA.

### Rekomendasi Aksi Konkret
1. **Terapkan dirty-state sejati pada `Save group` (`6197`):** Jadikan `Save group` berstatus *disabled* (`opacity: 0.45`, surface subtle) saat `All changes saved` (`6196`) agar hanya `+ New group` (`6022`) yang menjadi primary CTA aktif; aktifkan `#0369A1` hanya ketika form berubah.
2. **Perketat keamanan `Delete` (`6096`) & `Local AI Lab` (`6085`):** Kunci/nonaktifkan `Delete` pada Default Group yang sedang `Running` (dengan tooltip *"Stop group or assign another Default group first"*), ubah CTA `Local AI Lab` menjadi `Install missing & start`, dan bungkus setiap tombol hapus `×` (`6143`–`6191`) dalam button `28×28px`.
3. **Ganti ASCII `::` dengan ikon SVG `GripVertical` + kontrol `↑`/`↓`:** Penuhi WCAG 2.2 AA `2.5.7` dengan menampilkan tombol naik/turun saat baris di-hover/fokus, dan tambahkan dropdown inline pemilihan versi pada tiap baris service serta dukungan item `Compose stack` pada `+ Add service, site, or compose` (`6193`).
4. **Sediakan varian spesifikasi Conflict State** untuk `Conflict Detector Strip` (`6123` -> amber + sorotan baris bertabrakan) dan bersihkan fill `#D9D9D9` pada `6121`.

---

## Screen 09 — `09 Sites (Light)`

* **Metadata:** Frame ID `5049` · Dimensi `1440×900` · Mode `Architectural Light` · Row 3 / Wave 2
* **Skor 6 Pilar:**
  1. Visual Craft & Density: **`7.6 / 10.0`**
  2. UX & Cognitive Load: **`7.0 / 10.0`**
  3. Token & Component Hygiene: **`6.8 / 10.0`**
  4. PRD & Flow Alignment: **`7.4 / 10.0`**
  5. Frontend / Tauri Feasibility: **`7.6 / 10.0`**
  6. Edge Cases & Destructive Safety: **`6.4 / 10.0`**
  * **Rata-Rata:** **`7.1 / 10.0`**
* **Verdict Gate:** **`POLISH`**

### Yang Sudah Kuat
* **Skor tertinggi di Klaster 1 — grid 3-kolom cepat dipindai & kaya sinyal teknis:** Setiap kartu menampilkan `VendorTile/*` asli (`19264`, `19266`, `19268`), domain `.test`, runtime/framework ter-pin (`Laravel 12 · PHP 8.4.5 (pinned)`), path monospace, dan chip telemetri live `tabular-nums` (`43 MB · 0.2% CPU · Queue active`).
* **Integrasi `Parked directories` (`6240`) jelas & alur prototipe aktif:** Kartu bawah merangkum dua folder parked lengkap dengan jumlah site terdeteksi, sementara `+ New project` (`6201`) sudah tersambung ke `41 Modal New Project` (`20315`) dan kartu `shop.test` (`6257`) menuju `10 Site Detail` (`5533`).

### Temuan Red-Team & Kelemahan Kritis

#### `[High]`
* **Hilangnya Aksi Cepat `Terminal` & `Open folder` + Filter Produktivitas (`6199`, `6272`):**
  * Footer kartu (`6272`) menyediakan 4 ikon (`Star`, `Copy`, `ExternalLink`, `Code/Editor`) + `...`, tetapi **menghilangkan tombol `Terminal` dan `Open folder`** yang secara eksplisit dijanjikan `DESAIN.md 5.4` & `PRD 4.3` — padahal membuka terminal proyek adalah aksi paling sering kedua setelah membuka editor!
  * `Sites Toolbar` (`6199`) tidak menyediakan filter **Favorites only**, pemilih **Sort** (Favorites / Nama / RAM / Aktif), maupun toggle **Grid / Compact List view** (penting ketika developer punya 30+ site dalam folder parked).
* **Polusi Visual 6 Pill `HTTPS` Identik & Duplikasi Aksi Park Folder (`6238`, `6239`, `6219`, `6240`):**
  * Keenam kartu sama-sama memasang pill hijau besar **`HTTPS`** di pojok kanan atas, ditambah `Sites Meta Strip` (`6233`) di atasnya yang juga menuliskan `• Local CA trusted (HTTPS)`. Ketika semua site bertipe sama, 6 pill berwarna identik berubah menjadi noise visual yang memakan perhatian tanpa memberi informasi pembeda (mis. `Shared Live`, `Disabled`, `SSL Error`).
  * Aksi `Park folder` (`6219`) di toolbar atas menduplikasi fungsi kartu `Parked directories` + `Manage folders` (`6255`) di bawah grid.
* **Copy Ambigu `No background processes` (`portal.test`, `sandbox.test`) & Risiko Misclick di Footer Kartu (`6257`, `6273`):**
  * Label `• No background processes` dengan dot abu-abu membuat pengguna ragu apakah site sedang *Offline/Disabled* atau sebenarnya *Aktif dilayani Nginx tanpa dev server/queue*.
  * Seluruh body kartu `6257` bersifat clickable menuju `10 Site Detail`, sedangkan 5 tombol ikon `28×28px` tanpa label (`6274`–`6286`) berjejer di dalam batas kartu yang sama — meleset 2px langsung memicu navigasi halaman tak diinginkan.
* **Kerentanan Path Panjang & Layout Grid Non-Reflow (`6268`, `6238`, `6239`):**
  * `Path shop.test` (`6268`) berupa teks 1 baris setinggi `15px` tanpa aturan *middle-ellipsis truncation* (`C:\Users\...\shop\public`) untuk path Windows yang panjang.
  * `Sites Grid Row 1` (`6238`) dan `Row 2` (`6239`) disusun sebagai dua baris horizontal terpisah (bukan CSS Grid auto-fill/wrap), dan ke-6 `SiteCard` masih frame copy-paste manual bukan komponen reusable `Card/Site`.

#### `[Medium]`
* **Cacat Higiene Mikro & Cakupan Status:** `VendorTile/Laravel` (`19265`, `19267`) dan `VendorTile/NextJS` (`19270`) bocor fill `#D9D9D9`; tidak satu pun dari 6 kartu menunjukkan contoh state **Public Sharing aktif** (`DESAIN.md 5.4`) atau **Site Disabled**; shortcut `` Ctrl+` `` absen dari frame `5049`.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Screen `09` adalah layar paling kohesif di Klaster 1 — terasa modern, bersih, dan langsung komunikatif bagi developer Laravel maupun Next.js. Satu-satunya kelemahan estetika yang terasa "template" adalah 6 badge `HTTPS` seragam yang menjeritkan informasi yang sama sementara status menarik (seperti apakah sebuah site sedang di-share online via Cloudflare Tunnel atau di-disable) justru absen.
* **Catatan Produk, Implementasi & QA:** Untuk skala nyata pengguna Laragon/Herd (yang lazim memarkir folder berisi 40–100 proyek klien), ketiadaan *List View* dan *Favorites filter* akan cepat menjadi komplain UX pertama. Secara FE, gunakan `grid-template-columns: repeat(auto-fill, minmax(340px, 1fr))` dengan `e.stopPropagation()` ketat pada footer action bar + tooltip aksesibel untuk setiap ikon.

### Rekomendasi Aksi Konkret
1. **Reduksi noise pill `HTTPS` & tampilkan variasi status nyata:** Ganti pill besar `HTTPS` pada site normal menjadi ikon gembok kecil subtle di dekat domain (atau di meta strip saja), dan gunakan pill berwarna khusus untuk status pembeda (`Tunnel live`, `Disabled`, `SSL warning`, `HTTP`).
2. **Tambahkan `Terminal` ke footer kartu & lengkapi kontrol toolbar (`6199`, `6272`):** Sisipkan tombol `Terminal` di sebelah `Open Editor` (`6283`), serta tambahkan toggle `Favorites ★`, `Sort`, dan `Grid | List` view di `Toolbar Right Filters` (`6223`).
3. **Perjelas copy status idle & aturan truncating path:** Ubah `No background processes` menjadi `Nginx active · Idle` (atau sembunyikan chip telemetri saat idle agar kartu aktif lebih kontras), dan definisikan *middle-ellipsis* + hover tooltip untuk path panjang (`6268`).
4. **Komponenisasi `Card/Site` & bersihkan `#D9D9D9`:** Ekstrak `SiteCard` menjadi master component tunggal, bersihkan fill `#D9D9D9` di `VendorTile/Laravel` dan `VendorTile/NextJS`, serta konsolidasikan tombol `Park folder` (`6219`) agar membuka drawer/modal yang sama dengan `Manage folders` (`6255`).

---

## Screen 10 — `10 Site Detail - shop.test (Light)`

* **Metadata:** Frame ID `5533` · Dimensi `1440×900` · Mode `Architectural Light` · Row 3 / Wave 2 (patched Wave 9 `Deploy`)
* **Skor 6 Pilar:**
  1. Visual Craft & Density: **`6.4 / 10.0`**
  2. UX & Cognitive Load: **`5.4 / 10.0`**
  3. Token & Component Hygiene: **`6.2 / 10.0`**
  4. PRD & Flow Alignment: **`6.8 / 10.0`**
  5. Frontend / Tauri Feasibility: **`7.0 / 10.0`**
  6. Edge Cases & Destructive Safety: **`5.8 / 10.0`**
  * **Rata-Rata:** **`6.3 / 10.0`**
* **Verdict Gate:** **`REWORK`**

### Yang Sudah Kuat
* **Breadcrumb di Sticky Page Header bersih & fungsional (`Header Left` `5652`):** `<- Sites / shop.test` sejajar rapi di `App/PageHeader` (tanpa link back melayang di kanvas) dan sudah terhubung klik kembali ke `09 Sites` (`5049`), sementara tombol `Deploy` (`25015`) terhubung ke `58 Projects & Deploy` (`25884`).
* **Struktur sub-navigasi 3 kategori (`Run`, `Develop`, `Settings`) logis secara IA:** Pengelompokan 13 sub-halaman proyek ke dalam 3 kelompok tugas memudahkan pengguna membedakan eksekusi proses, alat debug/kode, dan pengaturan vhost/backup.

### Temuan Red-Team & Kelemahan Kritis

#### `[Critical]`
* **Duplikasi Aksi & Informasi yang Ekstrem dalam 1 Viewport (`Site Hero Card` `6465` + `Site Detail Workspace` `6520`):**
  * **`Open folder` muncul 4 KALI di layar yang sama:** `Btn Hero Folder` (`6489`, ikon folder di kanan atas Hero Card), `Btn Open Folder Strip` (`6507`, tombol teks `"Open folder"` tepat 50px di bawahnya di dalam Hero Card yang sama!), `Btn Open Project Root` (`6627`), dan `Btn Open DocRoot` (`6634`)!
  * **`Terminal` muncul 3 KALI tanpa pembeda perilaku:** `Btn Terminal Drawer` di `App/PageHeader` (`5654`), `Btn Site Terminal` (`6503`) di Hero Lower Strip, dan `SubNav/Terminal` (`6572`) di Inner Nav kiri!
  * **`https://shop.test` + tombol Copy muncul 2 KALI** (`Hero URL` `6477`/`6478` DAN `Row/URL` `6615`/`6619` tepat di bawahnya).
  * **`Laravel 12` + `VendorTile/Laravel` muncul 2 KALI** bertumpuk vertikal (`19317`/`6481` DAN `19319`/`6601`).
  * **`Env` (`6551` & `6641`), `Share online` (`6511` & `6673`), `Workers` (`6536` & `6654`), dan `Backups` (`6592` & `At a glance`) semuanya terduplikasi** antara Hero, Inner Nav, Overview, dan At a glance!
* **4-Column Tunnel Vision & `217px` Stacked Top Chrome (`5567` + `6465` + `6521` + `6596` + `6643`):** Layar `1440px` dipecah menjadi **4 kolom vertikal berjejer** (`App Sidebar 220px` + `Site Inner Nav 188px` + `Overview Card 664px` + `At a glance 288px`) sekaligus ditumpuk **4 lapis header horizontal** (`Titlebar 40px` + `PageHeader 44px` + `Hero Upper 80px` + `Hero Lower Strip 53px` = **`217px` chrome sebelum konten utama dimulai!**). Pada resolusi laptop umum `1366×768` atau `1280×800`, kolom tengah tercekik dan pengguna tenggelam dalam *chrome fatigue*.

#### `[High]`
* **Kesenjangan PRD 4.3 — Pemilih Isolasi Versi Node.js Hilang (`Site Overview Card` `6596`):** `PRD 4.3` secara eksplisit menetapkan bahwa `Overview` menampilkan **isolasi versi PHP/Node** + `Run dev`. Di sini `Site Overview Card` hanya menyediakan dropdown `PHP version` (`6605`), padahal tepat di bawahnya terpasang tombol **`Run dev server (npm run dev)` (`6610`)** yang bergantung pada versi Node.js proyek!
* **Kontrol `Run dev server` & Status `Enabled` Tidak Jelas (`6610`, `6473`, `6515`):**
  * `Btn Run Dev Server` (`6610`) adalah tombol berbingkai biru muda selebar penuh `622px` di tengah daftar properti baca-saja — tampil aneh seperti banner info ketimbang kontrol proses hidup (bagaimana tampilan saat dev server sedang `Running` di `:5173` dengan tombol `Stop` / `Open log`?).
  * `Badge/Enabled` (`6473`) di sebelah `shop.test` terlihat pasif; tidak jelas apakah klik bisa menonaktifkan site atau aksi destruktif (`Disable`, `Restart`, `Delete site`) disembunyikan di balik tombol misteri `...` (`6515`).
* **Inkonsistensi Gaya Active Sub-Nav, Polusi Warna Semantik Git, & Navigasi Mati (`6522`, `6482`, `6521`, `6646`–`6676`):**
  * `SubNav/Overview Active` (`6522`) memakai border penuh 4 sisi `#0284C7` — menyimpang dari konvensi garis tepi kiri `2px` (`Active Edge Bar`) yang dipakai di `Nav/Sidebar` (`290`) maupun `Toolbox Rail` (`25054`).
  * `Badge/GitBranch` (`6482`: `main`) memakai warna hijau `status/running` (`#0D94881A`), mencemari warna semantik status layanan dengan nama branch Git (seharusnya neutral subtle + ikon `GitBranch` + indikator dirty files).
  * Seluruh 12 item `Site Inner Nav` lain, seluruh baris ber-chevron `>` di `At a glance`, serta tombol `Terminal` (`6503`) dan `Share online` (`6511`) tidak memiliki interaksi prototipe. `Titlebar/ThemeToggle` (`5556`) malah menavigasi ke Dark *Dashboard* (`1018`) alih-alih Dark Site Detail.

#### `[Medium]`
* **Ketidakseimbangan Whitespace & Kebocoran `#D9D9D9` (`6596`, `6643`, `19318`, `19320`):** Bagian bawah `Site Overview Card` (`~130px`) dan `At a glance` (`~160px`) sama-sama menyisakan ruang kosong panjang sementara bagian atas padat berdesakan; `VendorTile/Laravel` (`19318`, `19320`) bocor fill `#D9D9D9`; shortcut `` Ctrl+` `` absen.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Screen `10` menderita gejala klasik "desain ditambahkan fitur setiap Wave tanpa pernah memangkas apa yang lama": tombol `Deploy` Wave 9 diselipkan ke kanan atas, folder icon dibiarkan tertinggal tepat di atas tombol `"Open folder"`, dan kartu `Overview` mengulang ulang-alik informasi yang sudah terpampang di `Site Hero Card` dan `At a glance`. Hasilnya 4 kolom vertikal + 2 baris Hero yang melelahkan secara kognitif.
* **Catatan Produk, Implementasi & QA:** Bila `Site Hero Card` diringkas menjadi **1 baris padat (`72px`)** dan elemen duplikat dipangkas habis, ruang vertikal bertambah `+63px` dan beban kognitif turun drastis. QA juga perlu memverifikasi state saat `npm run dev` aktif/error, state site `Disabled`, serta pembeda fungsi yang tegas antara membuka PTY drawer bawah (`Ctrl+\``) vs tab `Terminal` terisolasi per-site (`6572`).

### Rekomendasi Aksi Konkret
1. **Ringkas `Site Hero Card` (`6465`) dari 2 band (`135px`) menjadi 1 band bersih (`~72px`):**
   * Hapus `Hero Lower Strip` (`6496`) sepenuhnya atau lebur aksi utamanya (`Open in editor`, `Share online`, `Deploy`, `Open site`, `...`) ke kanan Hero Upper Band.
   * **Hapus seluruh duplikasi fatal:** Hapus `Btn Hero Folder` (`6489`, cukup tombol folder per-path di `Project root`/`Document root`), hapus `Btn Site Terminal` (`6503`, biarkan tab `SubNav/Terminal` + global drawer), hapus `Row/URL` (`6615`, sudah ada di Hero), dan hapus header `Laravel 12` ganda (`6597`).
2. **Lengkapi `Site Overview Card` (`6596`) sesuai `PRD 4.3`:** Tampilkan 2 kolom kontrol berdampingan untuk **PHP version (`8.4.5`)** dan **Node.js version (`22.14.0`, auto `.nvmrc`/`myenv.json`)**, lalu ubah `Run dev server` (`6610`) menjadi baris proses sejati dengan status (`Stopped` / `Running :5173`), tombol `Start`/`Stop`, dan tautan `View output`.
3. **Pertimbangkan melipat `At a glance` ke dalam Overview atau jadi Horizontal Metric Strip (`47`):** Mengurangi layout dari 4 kolom menjadi **3 kolom lega** (`App Sidebar` + `Inner Nav` + `Workspace` dengan ringkasan status 4-chip di atas Overview) akan membuat tampilan `1440px` maupun `1280px` jauh lebih lapang dan konsisten dengan `47 Site Detail Narrow`.
4. **Samakan gaya visual & semantik:** Ganti border 4-sisi pada `SubNav/Overview Active` (`6522`) menjadi bar kiri `2px` cyan (`Active Edge Bar`), ubah warna `Badge/GitBranch` (`6482`) dari hijau status menjadi chip netral + ikon branch, jadikan `Enabled` (`6473`) toggle/indikator yang jelas, dan bersihkan `#D9D9D9` pada `19318`/`19320`.
