# Red-Team Visual & Structural Review — AI Hub, Containers, Network, Dark Parity, Recovery & Narrow States (Screens 24–37 & 43–49)

**Reviewer:** Olivia (Senior UI/UX & Design Systems Co-Designer — Red-Team Audit Mode) · Disintesis oleh Atlas  
**Sumber Inspeksi:** [design/MyEnv-UI.figcraft](../../design/MyEnv-UI.figcraft) (`figcraft_figcraft-live`, 100% read-only visual `screenshot` + `get_node` untuk seluruh 21 layar) · Cross-checked terhadap [docs/PRD.md](../PRD.md), [docs/DESAIN.md](../DESAIN.md), [docs/USER_FLOW.md](../USER_FLOW.md), dan [design/README.md](../../design/README.md)  
**Benchmark Kompetitor:** Linear, Raycast, Obsidian, Ollama / LM Studio, OrbStack / Docker Desktop, Warp, VS Code, EnvKit  

---

## Ringkasan Eksekutif & Scorecard (21 Layar: `24`–`37` & `43`–`49`)

* **Skor Rata-Rata Gabungan (21 Layar):** **`5.5 / 10.0`** (Bagian 3A AI Hub & Dark Parity: **`5.7`** · Bagian 3B Containers, Network, States & Narrow: **`5.3`**)
* **Distribusi Verdict Gate:** `0 SHIP` · **`1 POLISH`** (`44`) · **`12 REWORK`** (`24`, `25`, `26`, `31`, `32`, `33`, `34`, `35`, `36`, `43`, `46`, `47`) · **`8 CUT / MERGE`** (`27`, `28`, `29`, `30`, `37`, `45`, `48`, `49`)

| Screen | Frame ID | Vis | UX | DS | PRD | FE | QA | Avg | Verdict | Top Red-Team Issue |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| `24 AI Hub - AI Memory Graph (Light)` | `12785` | 5.5 | 4.5 | 6.5 | 5.5 | 4.5 | 5.0 | **5.3** | `REWORK` | 2D/3D Graph gimmick di atas FTS5 List; kanvas kosong ~65%, bloat RAM 3D, `Rev (3)` hanya tampil 2 baris |
| `25 AI Hub - Local AI Ollama & llama.cpp (Light)` | `13094` | 6.5 | 5.0 | 6.5 | 6.0 | 6.0 | 4.5 | **5.8** | `REWORK` | Nol telemetri GPU VRAM/suhu/ctx & nol kontrol Pause/Cancel/ETA/retry pada download GGUF 4.68 GB |
| `26 MCP Real-Time Tool Approval Modal (Light)` | `13403` | 7.0 | 4.5 | 6.5 | 6.5 | 5.0 | 4.0 | **5.6** | `REWORK` | Anti-pattern keamanan: `Allow & remember` jadi primary CTA biru + nihil eskalasi saat app minimized ke Tray |
| `27 Sites - Graphite Dark` | `14331` | 6.0 | 7.0 | 4.5 | 7.0 | 7.5 | 5.5 | **6.3** | `CUT / MERGE` | Duplikat manual `09 Sites`; ikon `ThemeToggle` masih Moon di Dark Mode, bocor fill `#D9D9D9` pada `VendorTile/Laravel` |
| `28 Services - Graphite Dark` | `14744` | 5.0 | 6.0 | 4.0 | 5.5 | 7.0 | 5.0 | **5.4** | `CUT / MERGE` | Inversi polaritas: kartu disabled `FrankenPHP` (`#1E232C`) lebih terang dari kartu aktif (`#191D24`) + katalog stale pra-Wave 8 |
| `29 Logs - Graphite Dark` | `15144` | 5.5 | 6.5 | 4.5 | 7.0 | 7.5 | 5.5 | **6.1** | `CUT / MERGE` | Stream konsol (`#14171C`) melebur total dengan kanvas (`#14171C`), baris warn keruh kecokelatan, Moon icon & Trash tanpa guard |
| `30 AI & MCP Hub - Graphite Dark` | `15447` | 5.5 | 5.5 | 4.5 | 6.0 | 7.0 | 5.5 | **5.7** | `CUT / MERGE` | Bentrok knob toggle putih vs hitam di 1 layar, Moon icon, ruang mati 127px & pil policy tanpa affordance dropdown |
| `31 Modern System Tray Popover - Graphite Dark (280x440)` | `15756` | 5.5 | 4.5 | 5.0 | 5.5 | 6.5 | 4.5 | **5.3** | `REWORK` | `MiniTile/P` PHP terpotong jadi `P+` (`#D9D9D9` leak), nol toggle per-service, switch Master redundan, `Stop all` vs `Quit` berjarak 4px |
| `32 Containers - Podman & Docker (Light)` | `16138` | 6.5 | 6.0 | 6.5 | 5.5 | 6.0 | 5.0 | **5.9** | `REWORK` | Scope creep vs visi native-first, nol visibilitas RAM `vmmemWSL`/disk, potensi tabrakan `:1433` vs native MSSQL, & tab 4-sisi (`18035`) |
| `33 Network - Tunnels Cloudflared & frpc (Light)` | `16450` | 6.0 | 5.5 | 6.5 | 7.0 | 6.5 | 3.5 | **5.8** | `REWORK` | **Nol peringatan eksposur publik** pada MySQL `:3306` via `frpc` (`:13306`) & `trycloudflare.com`, QR palsu di kartu 362px kosong (`18173`) |
| `34 Network - Hosts & Local DNS (Light)` | `16762` | 6.0 | 5.0 | 6.5 | 6.5 | 5.0 | 4.5 | **5.6** | `REWORK` | `Write hosts` & `Wildcard DNS :53` aktif bersamaan tanpa aturan presedensi, nol `Flush DNS`/UAC feedback, & custom row tanpa Edit/Delete |
| `35 Network - Proxy & Local CA (Light)` | `17074` | 6.5 | 5.5 | 6.5 | 5.0 | 5.5 | 4.5 | **5.6** | `REWORK` | Blind spot trust store (Firefox/Node/PHP cURL tak tercakup Windows Root Store), proxy tanpa auth/scheme, & duplikasi IA dengan `19 Settings` |
| `36 AI Hub - Coding CLIs, Skills & Sessions (Light)` | `17386` | 6.5 | 5.5 | 5.5 | 6.5 | 4.5 | 4.0 | **5.4** | `REWORK` | `Inject MCP to all` tulis Bearer token plaintext tanpa diff/confirm, symlink `CLAUDE.md` gagal tanpa Dev Mode Windows, & sesi IDE fiktif |
| `37 Settings - Appearance, Editor & Sidebar Modules (Light)` | `17703` | 6.0 | 5.0 | 5.5 | 4.5 | 7.0 | 4.5 | **5.4** | `CUT / MERGE` | Split artifisial dari `19 Settings` (tanpa opsi Appearance/Theme), **`Mailpit` OFF tapi tetap tampil di Sidebar**, & **`Servers` #15 hilang** |
| `43 Modal - Add Custom User Module (Light)` | `21115` | 5.5 | 4.5 | 5.5 | 5.0 | 4.5 | 3.0 | **4.7** | `REWORK` | **Risiko eksekusi binary arbitrer** tanpa SHA-256/security warning, absen Working Dir/PID/Port/Browse, & segmented control tanpa pill aktif (`21558`) |
| `44 Service Detail - PHP Config Syntax Error & Rollback (Light)` | `21627` | 7.5 | 7.0 | 7.0 | 8.0 | 7.0 | 5.5 | **7.0** | `POLISH` | `Revert last valid` (`21840`) langsung timpa tanpa diff/konfirmasi, error ditulis bak komentar `; <--` di buffer Monaco (`21897`), & Save `opacity: 0.45` |
| `45 UI States & Feedback Sheet (7-State Matrix)` | `21572` | 6.5 | 5.0 | 4.5 | 5.0 | 5.5 | 5.0 | **5.3** | `CUT / MERGE` | Salah halaman (poster statis di `02 Desktop UI`), **hanya 4 panel bukan 7-State** (minus Zero-Data, Empty, Offline), & kontradiksi `"74% · Verifying SHA-256"` |
| `46 Dashboard - Split-Screen Narrow (960x900)` | `21926` | 4.5 | 4.0 | 3.0 | 4.5 | 5.0 | 4.0 | **4.2** | `REWORK` | **Wireframe detached palsu**: spec note tercetak di Titlebar (`21928`) & kartu (`22017`), bukan `App/Titlebar`, toggle tanpa knob (`22006`), & `8 installed` tapi 6 baris |
| `47 Site Detail - Split-Screen Narrow (960x900)` | `22057` | 4.0 | 3.5 | 2.5 | 4.0 | 4.5 | 3.0 | **3.6** | `REWORK` | **Salah highlight Sidebar (`Rail/Dashboard Active` `22064` bukan `Sites`)**, PageHeader jadi teks polos (`22133`), 6 aksi Hero dihapus, & 65% void kosong |
| `48 Containers - Podman & Docker (Graphite Dark)` | `19488` | 5.0 | 6.5 | 4.0 | 7.0 | 6.5 | 5.5 | **5.8** | `CUT / MERGE` | Bug kotak stroke biru 4 sisi pada tab `Compose (2)` (`strokeSides [1,1,2,1]`), Moon icon, ruang kosong 45%, duplikat `32` |
| `49 Network - Tunnels Cloudflared & frpc (Graphite Dark)` | `19774` | 4.5 | 5.5 | 3.5 | 7.0 | 7.0 | 4.0 | **5.3** | `CUT / MERGE` | QR Code terbalik light-on-dark tanpa white quiet zone (gagal scan!), bug kotak tab 4 sisi, Moon icon, duplikat `33` |

---

## Ringkasan Pola Kerusakan Sistemik Lintas 21 Layar

1. **Sprawl 6 Duplikat Manual Dark Mode (`27`, `28`, `29`, `30`, `48`, `49` -> `CUT / MERGE`):** Keenam layar penuh `1440×900` ini adalah klon manual 1:1 dari master Light yang sudah terbukti memicu drift konten (katalog Services tertinggal di 32 item, copy backdrop `26` kontradiktif), semuanya membawa bug **Moon icon** di Dark Mode, `#D9D9D9` vector fill leaks, inversi polaritas (`28`), code-well rata dengan kanvas (`29`), knob hitam vs putih bentrok (`30`), dan **QR Code terbalik tak terbaca kamera** (`49`).
2. **Bug Border Tab Aktif 4-Sisi (`32`, `33`, `34`, `35`, `36`, `48`, `49`):** Tujuh layar Wave 6 memakai `strokeSides: [1, 1, 2, 1]` yang menggambar kotak biru mengambang di sekitar tab aktif, merusak pola underline `2px` (`[0, 0, 2, 0]`) milik `18`/`24`/`25`/`44`.
3. **Blind Spot Keamanan & Realitas Windows (`26`, `33`, `34`, `35`, `36`, `43`):** `Allow & remember` jadi primary CTA (`26`), eksposur internet MySQL `:3306` tanpa peringatan (`33`/`49`), dual-mode Hosts + DNS `:53` tanpa presedensi (`34`), blind spot CA trust Firefox/Node/PHP (`35`), blind plaintext token write + symlink Windows non-admin (`36`), dan eksekusi `.exe` arbitrer tanpa guard (`43`).
4. **Runtuhnya Disiplin Komponen pada Narrow (`46`, `47`) & Poster Spec Sheet (`45`):** `46` & `47` adalah wireframe detached yang mencetak spec notes langsung di Titlebar (`47` bahkan salah highlight Sidebar ke `Dashboard`!), sementara `45` mengklaim 7-State Matrix di halaman `02 Desktop UI` padahal hanya punya 4 panel.

---

# Bagian A — AI Hub Extension & Graphite Dark Parity Showcase (`24`–`31`, `48`–`49`)

## Screen 24 — `24 AI Hub - AI Memory Graph (Light)`

* **Frame ID:** `12785` · **Dimensi:** `1440×900` · **Mode:** Architectural Light (`mode1`) · **Row / Wave:** Row 8 / Wave 5
* **Skor 6 Pilar:** Visual `5.5` · UX `4.5` · DS `6.5` · PRD `5.5` · FE `4.5` · QA `5.0` · **Rata-Rata: `5.3 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Kontrol scope `Global | Project: shop.test` (`14093`), filter kategori (`14098`), dan input pencarian FTS5 (`14102`) terkumpul rapi dalam satu toolbar.
* Panel inspektor kanan (`14157`) memisahkan metadata agen pembuat (`Saved via Claude Code · rev 3`) dari isi Markdown (`14168`) dan menandai tag `Pinned`.
* Kepatuhan pada warna token Light Mode bersih dan selaras dengan chrome aplikasi.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] 2D/3D Knowledge Graph Adalah Gimmick Visual ("AI-Slop") di Atas FTS5:** Kanvas graf (`14126`, `742×604px`) hanya menampilkan 5 kartu statis (`14136..14153`) di tengah ~65% hamparan putih kosong. Tidak ada mekanisme mencegah "hairball" pada 200–1.000 entri memori, dan tombol **`3D`** (`16111`) memaksakan WebGL/Three.js ke aplikasi Tauri yang menargetkan **RAM idle `< 120 MB` & installer `< 25 MB`**.
* **[Critical] Relasi Graf Tidak Masuk Akal & Default Bukan List View:** Edge `supersedes` (`14134`) menghubungkan *"Shop uses PHP 8.4.5 + Redis sessions"* (`14144`) dengan *"Sentence case UI copy policy"* (`14153`) — dua domain yang tidak saling menggantikan. Developer butuh **FTS5 List View** bergaya Raycast/Linear sebagai tampilan default, bukan mencubit-cubit node 2D.
* **[High] Kontradiksi Data Inspektor (`Revision history (3)` Hanya Tampil 2 Baris) + Ruang Mati `240px`:** Heading `14172` menulis `Revision history (3)`, tapi `14171` hanya merender 2 baris (`Rev 3`, `Rev 2`) tanpa `Rev 1`, tanpa `Diff` / `Restore`, lalu menyisakan ruang kosong ~240px.
* **[High] Kontrol Kanvas Graf Cacat Interaksi:** `14121 Zoom Pill` (`100%`) tanpa tombol `-` / `+`; `14125 RedMot Label` (`Reduce motion`) hanyalah teks statis tanpa checkbox/switch.
* **[Medium] Drift Nama Layer & Fitur PRD Hilang:** Layer `12943` salah nama `AITab/MCP Active`; fitur *Import JSON* & guard konfirmasi hapus (`14182`) absen.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Rasio data-ke-piksel sangat buruk: `1.172×646px` hanya sanggup memperlihatkan 5 judul pendek.
* **Catatan Produk / Implementasi / QA:** Membuang 2–3 sprint untuk library graf 3D + masalah WCAG keyboard pada 300 node adalah pemborosan besar. Fokus v1.0 pada **FTS5 List + Split Markdown Diff Inspector**.

### Rekomendasi Aksi Konkret
1. **Buang tombol `3D` (`16111`)** dan jadikan **`List`** (FTS5 list + relevance snippet + split Markdown diff) sebagai tampilan default.
2. Jika 2D Graph dipertahankan sebagai mode sekunder, ubah menjadi **1-hop Ego Graph** (maks 12 tetangga), lengkapi kontrol `- / 100% / +`, dan jadikan `14125 Reduce motion` switch asli.
3. Perbaiki `14171 Revisions List` (tampilkan `Rev 3/2/1` + `Compare diff` + `Restore`), tambahkan blok `Linked memories`, perbaiki edge `14134`, dan tambah `Import JSON`.

---

## Screen 25 — `25 AI Hub - Local AI Ollama & llama.cpp (Light)`

* **Frame ID:** `13094` · **Dimensi:** `1440×900` · **Mode:** Architectural Light (`mode1`) · **Row / Wave:** Row 8 / Wave 5–6
* **Skor 6 Pilar:** Visual `6.5` · UX `5.0` · DS `6.5` · PRD `6.0` · FE `6.0` · QA `4.5` · **Rata-Rata: `5.8 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Pembagian 3 tanggung jawab (`14184 Ollama`, `14223 llama.cpp`, `16113 CLIProxyAPI`) memberi gambaran lengkap ekosistem AI lokal.
* Pemisahan *Installed GGUF models* vs *Hugging Face GGUF browser* (`14235`) + badge `SHA-256 verified` (`AC-AI-03`) dan postur keamanan lokal (`127.0.0.1:11434`, API key `:8081`) cukup rapi.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Nol Telemetri Perangkat Keras GPU/VRAM & Parameter Inference:** Badge `14229` hanya menulis `CUDA detected (NVIDIA GPU)` tanpa nama GPU, **VRAM terpakai/kapasitas** (`5.2 / 12.0 GB`), suhu GPU, kecocokan VRAM untuk GGUF `4.68 GB`, maupun pengaturan `--ctx-size`, `--n-gpu-layers`, `threads`, atau `tok/s`.
* **[Critical] Download GGUF 4.68 GB Tanpa Pause, Cancel, Kecepatan, ETA, maupun Recovery Error:** `14260` menulis `Downloading 62% · Verifying SHA-256 before activation` (teknis keliru di 62%!) tanpa tombol **Pause/Cancel**, tanpa MB/s & ETA, tanpa sisa disk, dan tanpa state error SHA-256 mismatch (`AC-AI-03`).
* **[High] Model Ollama Tidak Membedakan *Loaded in VRAM* vs *On Disk*:** `14203` & `14213` hanya berlabel `Ready` tanpa status `Loaded (VRAM)` dan tombol **`Unload`** (kritis mencegah `CUDA_ERROR_OUT_OF_MEMORY` saat pindah ke `llama-server`).
* **[High] Inkonsistensi Tombol `Stop` di Layar Sama & `CLIProxyAPI` Terhimpit:** `14195 Btn Stop Ollama` memakai fill merah lembut, sedangkan `16127 Btn CP Stop` memakai fill putih berborder merah; kartu `16113` (`102px`) tidak punya tombol `Edit routes` / `Copy API key`.
* **[Medium] Celah PRD & Layer Hygiene:** GGUF terpasang (`14238`, `14245`) tanpa tombol `Delete` / `Reveal`; tanpa pemilih backend (`CUDA/Vulkan/CPU`); `Qdrant` & `n8n` absen; layer `13252` salah nama `AITab/MCP Active`.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Kalah jauh dari LM Studio—tiga kartu vertikal menumpuk rapat ke tepi `900px` tanpa telemetri GPU nyata atau manajemen download gigabyte.

### Rekomendasi Aksi Konkret
1. **Tambahkan Hardware & VRAM Strip persisten** (nama GPU, bar VRAM, RAM, suhu, selector `CUDA / Vulkan / CPU`).
2. **Perombakan `14260 HF Download Row`:** Speed + ETA, tombol `Pause` & `Cancel`, badge `Fits in VRAM`, dan pisahkan fase `Downloading 62%` dari `Verifying SHA-256` (di 100%).
3. **Tambahkan status `Loaded + Unload`** pada Ollama (`14203`), kontrol `--ctx-size`/GPU layers pada `llama.cpp`, `Delete` GGUF, dan seragamkan tombol `Stop` (`14195` vs `16127`).

---

## Screen 26 — `26 MCP Real-Time Tool Approval Modal (Light)`

* **Frame ID:** `13403` · **Dimensi:** `1440×900` (Modal `14274`: `540×516`) · **Mode:** Light + Hybrid Dark JSON Well (`14298`) · **Row / Wave:** Row 8 / Wave 5
* **Skor 6 Pilar:** Visual `7.0` · UX `4.5` · DS `6.5` · PRD `6.5` · FE `5.0` · QA `4.0` · **Rata-Rata: `5.6 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Pemisahan visual antara ringkasan dampak (`14295`) dan payload JSON berlatar gelap (`14298`) dengan highlight kuning `1 field masked` (`14301`) mudah dipindai.
* Metadata sumber (`Client: Claude Code`, `Tool: create_site`, `Policy: Confirm required`, `Request mcp_req_09f4c2 · Timeout auto-denies`) transparan untuk audit.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Anti-Pattern Keamanan — `Allow & remember` Menjadi Primary Filled CTA Biru:** `14329 Btn Allow Remember` memakai fill solid biru primer (`#0369A1`), sementara pilihan aman `14327 Btn Allow Once` diredupkan jadi tombol sekunder putih! Di bawah tekanan countdown `Expires in 48s`, user refleks mengklik tombol biru dan **tanpa sadar mem-whitelist permanen tool mutasi**, apalagi label `"Allow & remember"` tidak menyebut cakupan (sesi / klien / proyek / permanen).
* **[Critical] Celah Fatal Saat MyEnv Minimized ke System Tray:** Developer mengetik prompt di VS Code/Terminal saat MyEnv tertutup di Tray—modal `14274` terjebak di jendela utama tanpa spesifikasi **Windows Interactive Toast / Always-on-Top mini approval window** maupun **indikator antrean (`1 of 3 pending requests`)**, sehingga request diam-diam timeout (`auto-denies`).
* **[High] Blast Radius Dangkal & Tanpa Tiering `Destructive`:** `14295` hanya prosa generik alih-alih daftar artefak terverifikasi (`+ nginx/sites/billing.conf`, `~ hosts`, `✓ Allowed-Roots OK`); belum ada varian merah yang memblokir `Allow & remember` untuk tool `Destructive` (`delete_site`, `drop_db`).
* **[High] JSON Tidak Valid & Tanpa Kontrol Utilitas:** `14318` berisi `"********"  // masked` (bukan JSON valid); absen tombol `Copy JSON`, tombol `+30s` untuk memperpanjang waktu baca, dan shrinking progress bar pada `14282`.
* **[Medium] Double-Border & Drift Copy Latar:** `14275` & `14323` memakai `strokeSides: [1,1,1,1]` di dalam frame berborder 4 sisi; latar belakang (`13559`) kontradiktif soal status `Cursor IDE`.

### Opini Jujur Panel (Red-Team Critique)
* **UI/UX & Visual Craft:** Hierarki tombol footer terbalik secara fundamental untuk *security permission gate* (bandingkan 1Password / macOS TCC).

### Rekomendasi Aksi Konkret
1. **Balik hierarki footer (`14323`):** Jadikan **`Allow once`** primary biru, **`Always allow for Claude Code (this session)`** sekunder/split dropdown, dan matikan opsi *Always allow* pada tool `Destructive` (header merah).
2. **Rancang alur Minimized-to-Tray & Multi-Request Queue:** Spesifikasi floating always-on-top approval popup / Windows Toast + badge `Request 1 of 3`.
3. **Ubah `14295` menjadi Blast-Radius Checklist**, perbaiki JSON `14318`, tambah `Copy JSON` + `+30s` + shrinking progress bar, dan rapikan `strokeSides` header/footer modal.

---

## Screen 27 — `27 Sites - Graphite Dark`

* **Frame ID:** `14331` · **Dimensi:** `1440×900` · **Mode:** Neutral Graphite Dark (`mode2`, duplikat `09 Sites` `5049`) · **Row / Wave:** Row 9 / Wave 5
* **Skor 6 Pilar:** Visual `6.0` · UX `7.0` · DS `4.5` · PRD `7.0` · FE `7.5` · QA `5.5` · **Rata-Rata: `6.3 / 10.0`**
* **Verdict Gate:** `CUT / MERGE`

### Yang Sudah Kuat
* Tata letak 3-kolom kartu site (`14527`, `14627`), pil telemetri monospace, dan kartu `Parked directories` (`14727`) lega dan mudah dipindai dengan kontras teks utama baik.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Duplikat Manual Redundan dari `09 Sites` (`5049`):** 100% identik secara struktur (`14487` vs `5205`), tidak mendokumentasikan state baru, dan memicu beban maintenance/drift.
* **[Critical] Bug `Titlebar/ThemeToggle` (`14354`) Menampilkan Ikon Bulan (`14355`) di Dark Mode.**
* **[High] Bocor Fill `#D9D9D9` pada `VendorTile/Laravel` (`19350`) & Ikon `App/PageHeader`:** Pita merah Laravel terisi gumpalan abu-abu; `VendorTile/NextJS` (`19353`) tenggelam `#2B3240` di `#1E232C`; 12 token `vendor/*` diabaikan.
* **[Medium] Elevasi Terlalu Datar (`#14171C` vs `#191D24`):** Selisih 5 unit RGB membuat kartu nyaris rata di monitor standar; absen indikator `Share online` / quick `Terminal` di footer kartu (`14544`).

### Opini Jujur Panel (Red-Team Critique)
* Layar Dark terbersih secara layout, namun bug `#D9D9D9`, Moon icon, dan elevasi datar menunjukkan kelemahan token global. Hapus duplikat setelah memperbaiki master `09` & Design System.

### Rekomendasi Aksi Konkret
1. **`CUT / MERGE` frame `14331`** (verifikasi Dark via FigCraft Variable Mode langsung di master `09 Sites`).
2. Tambah varian `App/Titlebar (Theme=Dark)` dengan ikon `Sun`, bersihkan seluruh fill `#D9D9D9` pada vektor stroke-only, turunkan `--bg-canvas` Dark ke `#0F1217` (atau perjelas border kartu), dan ikat `VendorTile/*` ke token `vendor/*`.

---

## Screen 28 — `28 Services - Graphite Dark`

* **Frame ID:** `14744` · **Dimensi:** `1440×900` · **Mode:** Neutral Graphite Dark (`mode2`, duplikat `11 Services` `6697`) · **Row / Wave:** Row 9 / Wave 5
* **Skor 6 Pilar:** Visual `5.0` · UX `6.0` · DS `4.0` · PRD `5.5` · FE `7.0` · QA `5.0` · **Rata-Rata: `5.4 / 10.0`**
* **Verdict Gate:** `CUT / MERGE`

### Yang Sudah Kuat
* Struktur katalog 2-pane (`14901` + `14953`) dan transparansi catatan `FrankenPHP: WSL only` tetap terjaga.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Inversi Polaritas Dark Mode pada Kartu Disabled (`15011 SvcCard/FrankenPHP`):** Memakai `surface/subtle` (`#1E232C`) yang di Dark Mode **LEBIH TERANG** daripada kartu aktif `#191D24`—akibatnya layanan *Unavailable* menyala paling menonjol di tengah layar! Plus `19377 FK Bolt` bocor `#D9D9D9`.
* **[Critical] Drift Katalog Stale Pra-Wave 8 + Duplikat Manual `11 Services`:** Masih menampilkan `32` item (hilang MariaDB, SQL Server, Qdrant, ClickHouse, Neo4j).
* **[High] Moon Icon (`14767`), Ketidakseragaman Tombol `Stop`, & Pola Inner Rail Beda-Beda:** Tombol `Stop` netral abu-abu di sini bertabrakan dengan tombol `Stop` merah di `25`/`31`/`48`/`49`; rail `14901` flush `#14171C` berbeda dari floating card rail di `29`/`48`.
* **[Medium] Hanya PHP Punya Tombol `Config` & State Downloading/Conflict Absen.**

### Opini Jujur Panel (Red-Team Critique)
* Textbook contoh bahaya *blind variable mode swap* tanpa audit visual Dark Mode.

### Rekomendasi Aksi Konkret
1. **`CUT / MERGE` frame `14744`** dan pusatkan perbaikan pada master `11 Services` + `01 Tokens & Components`.
2. **Buat token `surface/disabled`** (Dark `#12151A` / Light `#F1F5F9` recessed), bersihkan `#D9D9D9`, sinkronkan katalog, seragamkan `Button/DangerSubtle`, dan standarkan Inner Rail.

---

## Screen 29 — `29 Logs - Graphite Dark`

* **Frame ID:** `15144` · **Dimensi:** `1440×900` · **Mode:** Neutral Graphite Dark (`mode2`, duplikat `14 Logs` `8641`) · **Row / Wave:** Row 9 / Wave 5
* **Skor 6 Pilar:** Visual `5.5` · UX `6.5` · DS `4.5` · PRD `7.0` · FE `7.5` · QA `5.5` · **Rata-Rata: `6.1 / 10.0`**
* **Verdict Gate:** `CUT / MERGE`

### Yang Sudah Kuat
* Layout split `Logs Tree Card` (`15301`) + console (`15342`), filter severity, dan metadata baris lengkap.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Hilangnya Kedalaman "Code Well" di Graphite Dark:** `15380 Dark Log Stream Canvas` memakai `#14171C` — **100% identik dengan kanvas luar `#14171C`**! Area konsol tampak seperti lubang datar tembus background.
* **[High] Baris `[warn]` Menjadi Lumpur Cokelat-Zaitun (`#2B271D`) & Filter Tenggelam:** Fill `#FBBF241A` di atas `#14171C` terlihat keruh.
* **[High] Tombol `Clear File` (Trash `15360`) Tersamar Netral Berdempetan dengan `Wrap`:** Risiko misclick hapus log tanpa konfirmasi/guard Windows file lock.
* **[High] Moon Icon (`15167`) & Duplikat Manual `14 Logs`.**
* **[Medium] Tanpa Tombol `Pause live tail`, Toggle `Auto-scroll`, maupun `Regex`/`Aa`.**

### Opini Jujur Panel (Red-Team Critique)
* Berbagi hex `#14171C` antara `bg-canvas` dan `code-well` menghancurkan konsep *Hybrid Dark Code Well* begitu user menyalakan Dark Mode.

### Rekomendasi Aksi Konkret
1. **`CUT / MERGE` frame `15144`** setelah menerapkan perbaikan ke master `14 Logs`.
2. **Tambah token khusus `surface/codeWell`** (Dark `#0B0E13`, Light `#14171C`), ubah sorotan `[warn]`/`[error]` ke `2px` border-left + tint bersih `8%`, pisahkan tombol `Clear File`, dan buat `● Live (Pause)` interaktif.

---

## Screen 30 — `30 AI & MCP Hub - Graphite Dark`

* **Frame ID:** `15447` · **Dimensi:** `1440×900` · **Mode:** Neutral Graphite Dark (`mode2`, duplikat `18 AI & MCP` `11000`) · **Row / Wave:** Row 9 / Wave 5
* **Skor 6 Pilar:** Visual `5.5` · UX `5.5` · DS `4.5` · PRD `6.0` · FE `7.0` · QA `5.5` · **Rata-Rata: `5.7 / 10.0`**
* **Verdict Gate:** `CUT / MERGE`

### Yang Sudah Kuat
* Hero status server (`15613`), keamanan lokal, dan tab underline `strokeSides: [0, 0, 2, 0]` (`15605`) sudah tepat.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Bentrok Switch Knob Putih vs Hitam di Satu Layar:** `App/PageHeader` (`18767`) memakai knob **PUTIH `#FFFFFF`**, sedangkan tepat di bawahnya `Switch/MCP On` (`15617`) memakai knob **HITAM `#0D1117`**!
* **[Critical] Tabel `Tool policies · 26 built-in tools` (`15644`) Cacat Interaksi & 127px Ruang Mati:** Tanpa search, tanpa kolom toggle `Enabled` (wajib `DESAIN.md` §5.12), pil policy tanpa chevron `▾`, dan `127px` lubang gelap di bawah 6 baris tanpa indikator scroll.
* **[High] Moon Icon (`15470`), Bocor `#D9D9D9` di Header (`15580`/`15590`/`15598`), & Duplikat Manual `18`.**
* **[High] Endpoint Chip Tanpa `Copy` (`15633`), Token Chip `794px` Tanpa `Reveal` (`15636`), & `Rotate token` Tanpa Confirm (`15641`).**
* **[Medium] Filter `Destructive` Hilang & Mode `stdio bridge` Tanpa Preview Path.**

### Opini Jujur Panel (Red-Team Critique)
* Bentrok knob hitam vs putih di layar sama membuktikan kontrol masih dibuat manual ad-hoc, bukan dari satu master `Control/Switch`.

### Rekomendasi Aksi Konkret
1. **`CUT / MERGE` frame `15447`** setelah menyatukan seluruh perbaikan ke master `18` + `01 Tokens & Components`.
2. Wajibkan satu master `Control/Switch` (knob putih konsisten), tambah Search + kolom `Enabled` + chevron `▾` + filter `Destructive`, dan lengkapi `Copy`/`Reveal`/`Rotate confirm`.

---

## Screen 31 — `31 Modern System Tray Popover - Graphite Dark (280x440)`

* **Frame ID:** `15756` · **Dimensi:** `280×440` · **Mode:** Neutral Graphite Dark (`mode2`, pasangan `23 Tray Light`) · **Row / Wave:** Row 9 / Wave 5
* **Skor 6 Pilar:** Visual `5.5` · UX `4.5` · DS `5.0` · PRD `5.5` · FE `6.5` · QA `4.5` · **Rata-Rata: `5.3 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* **Wajib dipertahankan** (berbeda dari 6 duplikat layar penuh) karena Taskbar Windows 11 default bertema gelap; pemakaian `control/knobOff` (`#8E96A4`) pada `15783`/`15789` terbaca baik.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Ikon `PHP 8.4.5` (`15805 MiniTile/P`) Rusak & Terpotong Menjadi `P+`:** Memakai frame manual dengan bocor `#D9D9D9` (`19487`) yang memotong huruf `php` jadi artefak **`P+`**.
* **[Critical] Nol Kontrol Start/Stop Per-Service (Melanggar `DESAIN.md` §5.14):** `15795..15819` hanya menampilkan teks port + titik statis tanpa aksi Restart/Stop.
* **[High] Ambiguitas Redundan `MasterPower` (`15763`) vs `Laravel Core [Default]` (`15777`)** + knob ON hitam `#0D1117` (`15764`) yang tampak seperti lubang di atas biru `#58A6FF`.
* **[High] Jebakan Misclick Destruktif `Stop all` vs `Quit` (`4px` Gap, `24px` Tinggi):** Risiko fatal menutup seluruh MyEnv + MCP server karena slip 4 pixel.
* **[Medium] Kontradiksi Jumlah (`View all (8) >` vs `6 running`), Absen Status `MCP :7685`, & Nol Scroll Spec >4 Services.**

### Opini Jujur Panel (Red-Team Critique)
* Permukaan yang paling sering disentuh (10–20×/hari) masih terlalu sempit, ikon PHP-nya rusak, dan tidak bisa me-restart service satuan.

### Rekomendasi Aksi Konkret
1. Perlebar ke **`320×480`** (konsisten dengan `23`), ganti `MiniTile/*` dengan master `VendorTile/* Size=20` bebas `#D9D9D9`, dan seragamkan knob ON putih `#FFFFFF`.
2. Tambah aksi inline **`Restart` & `Stop`** per service, sinkronkan `View all (6) >`, perjelas peran Master Switch, pisahkan `Stop all` vs `Quit` (`28px` tinggi, gap `>= 12px` + guard jika deploy/MCP aktif), dan tambah badge `MCP :7685`.

---

## Screen 48 — `48 Containers - Podman & Docker (Graphite Dark)`

* **Frame ID:** `19488` · **Dimensi:** `1440×900` · **Mode:** Neutral Graphite Dark (`mode2`, duplikat `32 Containers` `16138`) · **Row / Wave:** Row 14 / Wave 7C
* **Skor 6 Pilar:** Visual `5.0` · UX `6.5` · DS `4.0` · PRD `7.0` · FE `6.5` · QA `5.5` · **Rata-Rata: `5.8 / 10.0`**
* **Verdict Gate:** `CUT / MERGE`

### Yang Sudah Kuat
* Pembedaan mental model `Podman (WSL2)` managed vs `Docker Engine` pasif + integrasi `Startup Group: Laravel Core` pada Compose stack cukup jelas.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Bug Kotak Stroke Biru 4 Sisi pada Tab Aktif `Compose (2)` (`19705`):** `strokeSides: [1.0, 1.0, 2.0, 1.0]` di dalam `19702` (`[1,1,1,1]`) menghasilkan bingkai biru amatir mengelilingi tab.
* **[Critical] Duplikat Manual Redundan (`32 Containers`) + Moon Icon (`19511`).**
* **[High] 45% Ruang Mati Bawah (`~320px`) & Permukaan Datar** (`MachineCard/GPU Idle` & `EngineCard/Docker` rata dengan background luar).
* **[High] Aksi Destruktif VM-Level vs Stack-Level Identik:** Tombol `Stop` pada `podman-machine-default` (mematikan seluruh VM WSL2) identik dengan `Stop` pada stack Compose; tidak ada expand `vector-rag-lab` atau deteksi konflik `:1433`.
* **[Medium] Inkonsistensi Inner Rail (`248px` vs `212px`/`260px`) & `VendorTile/Podman` Unbound.**

### Rekomendasi Aksi Konkret
1. **`CUT / MERGE` frame `19488`** setelah memperbaiki bug asal di `32 Containers` (`strokeSides: [0,0,2,0]`, tombol `Stop VM` dengan konfirmasi, konflik port `:1433`, Moon icon).

---

## Screen 49 — `49 Network - Tunnels Cloudflared & frpc (Graphite Dark)`

* **Frame ID:** `19774` · **Dimensi:** `1440×900` · **Mode:** Neutral Graphite Dark (`mode2`, duplikat `33 Network` `16450`) · **Row / Wave:** Row 14 / Wave 7C
* **Skor 6 Pilar:** Visual `4.5` · UX `5.5` · DS `3.5` · PRD `7.0` · FE `7.0` · QA `4.0` · **Rata-Rata: `5.3 / 10.0`**
* **Verdict Gate:** `CUT / MERGE`

### Yang Sudah Kuat
* Penyatuan `Cloudflare Quick Tunnel`, `Named Tunnel`, dan `frpc (TCP)` dalam satu tabel aktif dengan janji `Auto-cleanup on quit`.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] QR Code Terbalik Light-on-Dark Tanpa White Quiet Zone (Gagal Scan Kamera!):** `20010 QR Code Box` (`#1E232C`) + `20011` (`#ECEFF4`) meng-invert QR menjadi putih-di-atas-gelap tanpa margin putih ISO/IEC 18004, dan hanya berukuran `72×72px` palsu di tengah kartu kosong raksasa `440×362px` (~80% dead void)!
* **[Critical] Bug Kotak Stroke Biru 4 Sisi pada Tab Aktif (`19941`):** `strokeSides: [1,1,2,1]` di dalam `19940` (`[1,1,1,1]`).
* **[High] Eksposur Publik MySQL `:3306` (`19993`) Tanpa Peringatan Keamanan.**
* **[High] QR Card Terkunci pada `shop.test` & Stream Well `#14171C` Rata dengan Kanvas Tanpa Kontrol `Pause/Copy/Clear`.**
* **[High] Duplikat Manual Redundan (`33 Network`) + Moon Icon (`19797`).**

### Opini Jujur Panel (Red-Team Critique)
* Layar Dark Mode dengan cacat visual terparah di klaster ini—bukti nyata bahaya mengikat objek optik/mesin-baca (QR Code) ke semantic dark variables.

### Rekomendasi Aksi Konkret
1. **`CUT / MERGE` frame `19774`** setelah memperbaiki master `33 Network`: **kunci QR Code ke `#0F1729` di atas `#FFFFFF` + quiet zone `12px` (`128×128px`)** di kedua tema, perbaiki `strokeSides`, pakai `surface/codeWell` (`#0B0E13`), dan pasang badge `Public TCP · DB port`.

---

# Bagian B — Containers, Network Hub, Coding CLIs, Settings, Recovery, 7-State & Split-Screen Narrow (`32`–`37`, `43`–`47`)

## Screen 32 — `32 Containers - Podman & Docker (Light)`

* **Frame ID:** `16138` · **Dimensi:** `1440×900` · **Mode:** Architectural Light · **Row / Wave:** Row 10 / Wave 6
* **Skor 6 Pilar:** Visual `6.5` · UX `6.0` · DS `6.5` · PRD `5.5` · FE `6.0` · QA `5.0` · **Rata-Rata: `5.9 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Struktur 2-pane (`17985` `248px` + `18013`), catatan filosofi *"Native services remain default"* (`18011`), dan integrasi badge `Startup Group: Laravel Core` (`18042`) rapi.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Konflik Port Native-vs-Container & Dual WSL2 VM Tidak Terdeteksi (`18070`, `18005`):** `podman-machine-default` dan `Docker Engine` keduanya aktif bersamaan sementara `mssql-2022-dev` mengikat `:1433` (bentrok dengan native SQL Server Wave 8) tanpa collision badge!
* **[High] Nol Visibilitas Host `vmmemWSL` & Disk `.vhdx` (`18014`):** Hanya menampilkan RAM internal kontainer (`1.2 / 4.0 GB`), tanpa konsumsi nyata `vmmemWSL` atau tombol *Reclaim RAM / Trim `.vhdx`*.
* **[High] Ketiadaan Aksi Per-Kontainer (`Logs`/`Restart`/`Stop`) & Cascade Stop Guard (`18025`):** Mematikan Podman VM tidak memperingatkan dampak ke `Startup Group: Laravel Core`.
* **[High] Tab Aktif 4-Sisi (`18035`) & 3 Tab Mati (`Overview`, `Containers (5)`, `Images (8)`).**
* **[Medium] 35–45% Ruang Kosong & Duplicate `ThemeToggle` (`16161` bentrok `1018` vs `19488`).**

### Opini Jujur Panel (Red-Team Critique)
* Secara produk, menjadikan `Containers` menu utama permanen menabrak visi *native-first tanpa Docker/WSL*; kosongnya empty state saat Podman/Docker belum terinstal (`AC-CTR-01`) dan absennya kontrol per-kontainer membuat layar ini setengah matang dibanding OrbStack.

### Rekomendasi Aksi Konkret
1. Default hidden pada preset PHP/Node (atau DEFER-V2), rancang empty state opsional, tambahkan telemetri `vmmemWSL`/`.vhdx` + port-collision guard `:1433`, lengkapi aksi `Logs`/`Restart` per kontainer + konfirmasi `Stop VM`, dan perbaiki stroke tab `18035` + duplicate `16161`.

---

## Screen 33 — `33 Network - Tunnels Cloudflared & frpc (Light)`

* **Frame ID:** `16450` · **Dimensi:** `1440×900` · **Mode:** Architectural Light · **Row / Wave:** Row 10 / Wave 6
* **Skor 6 Pilar:** Visual `6.0` · UX `5.5` · DS `6.5` · PRD `7.0` · FE `6.5` · QA `3.5` · **Rata-Rata: `5.8 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Konsolidasi `Cloudflare Quick Tunnel`, `Named Tunnel`, dan `frpc v0.61 (TCP)` dalam satu tabel aktif dengan `Auto-cleanup on quit` (`18126`) dan Hybrid Dark Stream Well (`18180`).

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Nol Peringatan Eksposur Internet Publik pada MySQL `:3306` & Laravel Debug (`18127`, `18157`):** Mengekspos `127.0.0.1:3306` ke `vps.myteam.io:13306` dan `shop.test` ke `trycloudflare.com` publik tanpa banner **"PUBLICLY EXPOSED TO INTERNET"**, tanpa warning `APP_DEBUG=true`, tanpa proteksi Basic Auth/expiry timer, dan tanpa tombol darurat **`Stop all tunnels`**.
* **[High] Kartu QR Terbuang 70% Ruang Kosong (`18173`, `362px`) & QR Palsu `72×72px` (`18174`)** terkunci pada `shop.test` tanpa pemilih tunnel.
* **[High] Baris `frpc` (`18157`) Tanpa `Copy endpoint` & Stream Well (`18180`) 75% Kosong Tanpa Toolbar `Filter/Pause/Copy/Clear`.**
* **[Medium] Tab Aktif 4-Sisi (`18105`) & Duplicate `ThemeToggle` (`16473`).**

### Rekomendasi Aksi Konkret
1. Pasang **Security Exposure Banner + `Stop all` Kill-Switch** + warning otomatis untuk port DB & `APP_DEBUG=true` + auto-expire timer.
2. Ubah baris bawah (`18172`) menjadi **Selected Tunnel Inspector + QR `128×128px` nyata (terkunci hitam-di-putih)** + tombol `Copy endpoint` pada `frpc` + toolbar stream well + fix stroke `18105` & `16473`.

---

## Screen 34 — `34 Network - Hosts & Local DNS (Light)`

* **Frame ID:** `16762` · **Dimensi:** `1440×900` · **Mode:** Architectural Light · **Row / Wave:** Row 10 / Wave 6
* **Skor 6 Pilar:** Visual `6.0` · UX `5.0` · DS `6.5` · PRD `6.5` · FE `5.0` · QA `4.5` · **Rata-Rata: `5.6 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Pemisahan tegas `MYENV MANAGED BLOCK` (`18224`) vs `CUSTOM USER ENTRIES` (`18254`, sesuai `AC-NET-01`), dukungan `Hosts profiles`, dan Hybrid Dark DNS Query Well (`18286`).

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Konflik Dual-Mode `Write hosts` ON + `Wildcard DNS :53` ON Tanpa Aturan Presedensi (`18200`, `18275`):** Keduanya aktif bersamaan tanpa status NIC adaptor Windows (`127.0.0.1`), aturan presedensi (`hosts` menimpa DNS), jaminan *auto-restore NIC on exit* (mencegah internet mati total bila crash!), maupun degraded state bila `:53` dikunci VPN/WSL/AdGuard.
* **[Critical] Nol Feedback On-Demand UAC & Absen Tombol `Flush DNS Cache` (`18195`, `18274`):** Mengasumsikan Helper Daemon padahal mode On-Demand UAC akan memicu badai UAC per klik toggle jika tidak ada pola **Pending changes -> Apply (UAC)**; absen tombol `ipconfig /flushdns`.
* **[High] Baris Palsu `HostRow 3 MoreSites` (`18248`) & Custom Entry Tanpa Edit/Delete (`18256`, `18265`):** Empat site dilebur ke 1 teks statis tanpa toggle; entri custom tidak bisa diedit/dihapus dan tanpa deteksi duplikat hostname.
* **[High] Kontras Toggle OFF Gagal WCAG 1.4.11 (`18265`) & 45–75% Ruang Kosong.**
* **[Medium] Duplikasi IA dengan `19/37 Settings`, Tab 4-Sisi (`18191`), & `ThemeToggle` (`16785`).**

### Rekomendasi Aksi Konkret
1. Tampilkan **Presedensi + Windows NIC DNS & Port `:53` Health** (+ jaminan auto-restore on exit) + tombol **`Flush DNS cache`** + batch **Apply with UAC** untuk mode On-Demand.
2. Urai `18248` jadi daftar scrollable, tambah `Edit`/`Delete`/conflict check pada custom rows, perbaiki kontras toggle OFF (`>= 3.0:1`), dan hapus duplikat di Settings.

---

## Screen 35 — `35 Network - Proxy & Local CA (Light)`

* **Frame ID:** `17074` · **Dimensi:** `1440×900` · **Mode:** Architectural Light · **Row / Wave:** Row 10 / Wave 6
* **Skor 6 Pilar:** Visual `6.5` · UX `5.5` · DS `6.5` · PRD `5.0` · FE `5.5` · QA `4.5` · **Rata-Rata: `5.6 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Kartu Proxy dengan `Copy PowerShell env` (`18328`), metadata Root CA transparan (`ECDSA P-256 · Expires Dec 2036`, `18334`), dan daftar leaf cert SAN `.pem` (`18349`–`18367`).

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Blind Spot Trust Store Lintas Runtime/Browser (`18333`):** Windows Root Store hanya mencakup Chrome/Edge — **Firefox (NSS)**, **Node.js (`NODE_EXTRA_CA_CERTS`)**, **PHP cURL (`curl.cainfo`)**, **Python**, dan **WSL2/Podman** akan tetap gagal SSL tanpa **Multi-Runtime Trust Matrix**!
* **[Critical] Duplikasi IA Split-Brain dengan `19/37 Settings` (`17903`)** (sekaligus menghilangkan opsi `mkcert` dari PRD §4.10).
* **[High] Form Proxy Sempit (`18314`, `18328`):** Tanpa pemisah protokol `HTTP` vs `SOCKS5`, tanpa auth Username/Password (DPAPI) untuk corporate proxy, dan snippet PowerShell berasumsi mixed-port Clash `:7890`!
* **[High] Ambiguitas `Use proxy` vs `Apply proxy` & Hasil `Test latency` Hilang (`18310`, `18323`).**
* **[Medium] Hanya 3 dari 6 Site Certs Tampil, 35% Ruang Kosong, Tab 4-Sisi (`18300`), & `ThemeToggle` (`17097`).**

### Rekomendasi Aksi Konkret
1. Tambah **Multi-Runtime CA Trust Matrix** (`Windows Root`, `Firefox Policy`, `PHP cURL`, `Node.js`, fallback `mkcert`).
2. Pisahkan `HTTP` & `SOCKS5` proxy + toggle Auth (DPAPI) + output inline `Test latency`, hapus duplikat `HTTPS & CA` dari Settings, tambah `Renew all`, dan fix stroke `18300`.

---

## Screen 36 — `36 AI Hub - Coding CLIs, Skills & Sessions (Light)`

* **Frame ID:** `17386` · **Dimensi:** `1440×900` · **Mode:** Architectural Light · **Row / Wave:** Row 11 / Wave 6
* **Skor 6 Pilar:** Visual `6.5` · UX `5.5` · DS `5.5` · PRD `6.5` · FE `4.5` · QA `4.0` · **Rata-Rata: `5.4 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Grid 3×2 agen AI (`18386`, `18435`) membedakan `Connected` vs `Ready`, berdampingan dengan `Shared skills` (`18482`) dan `Recent sessions` (`18525`).

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] `Inject MCP to all` (`18381`) Mutasi 6 Config Eksternal + Plaintext Bearer Token Tanpa Guard:** Tanpa Diff Preview, tanpa auto-backup `.bak`, tanpa opsi env-var reference, dan tanpa tombol `Disconnect / Revoke` per klien!
* **[Critical] Asumsi Teknis Windows & MCP Tidak Realistis (`18498`, `18525`):**
  1. `Symlinked to AGENTS.md` (`18498`) gagal (`ERROR_PRIVILEGE_NOT_HELD`) di Windows non-admin bila Developer Mode OFF — tidak ada fallback *Hardlink / Managed Sync Copy*.
  2. `Recent Sessions` (`18525`) menampilkan judul chat proprietary IDE eksternal (*Antigravity*, *Cursor*) yang **tidak pernah terlihat oleh MCP Server** (MCP hanya melihat JSON-RPC tool calls!).
* **[High] Scope Proyek Hardcode (`shop.test` Tanpa Dropdown `18483`), Aksi Kartu Timpang, & 6 Klien PRD Lain Tanpa `+ Manual JSON Snippet`.**
* **[High] Pelanggaran DS & Hygiene:** `VendorTile/Antigravity` (`19434`) memakai huruf monogram polos **`A`**; `17552` salah nama `Active`; `17556` stroke 4-sisi; `17554` & `17558` punya **2 duplicate `onClick`**!
* **[Medium] 30% Ruang Kosong Bawah.**

### Rekomendasi Aksi Konkret
1. Ganti blind `Inject MCP to all` dengan **Diff + `.bak` Backup Modal** + tombol `Disconnect / Revoke` per klien.
2. Ubah `18525` menjadi **`Recent MCP activity & PTY sessions`** (berbasis data JSON-RPC riil), tampilkan metode sinkronisasi Windows aktual (`Hardlink` / `Auto-sync copy`), tambah dropdown scope proyek pada `18483`, ganti monogram `A` (`19434`) ke SVG geometris, dan bersihkan duplicate `onClick` + stroke `17556`.

---

## Screen 37 — `37 Settings - Appearance, Editor & Sidebar Modules (Light)`

* **Frame ID:** `17703` · **Dimensi:** `1440×900` · **Mode:** Architectural Light · **Row / Wave:** Row 11 / Wave 6
* **Skor 6 Pilar:** Visual `6.0` · UX `5.0` · DS `5.5` · PRD `4.5` · FE `7.0` · QA `4.5` · **Rata-Rata: `5.4 / 10.0`**
* **Verdict Gate:** `CUT / MERGE`

### Yang Sudah Kuat
* Konsep toggle visibilitas modul opsional (`18583`) dengan mengunci `Dashboard`, `Sites`, dan `Settings` agar user tidak mengunci diri sendiri.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Kontradiksi Visual Langsung:** Kartu `ModCard Mailpit Off` (`18614`) disetel **OFF**, namun di Sidebar sebelah kiri layar yang SAMA (`17737`), **`Mailpit` tetap tampil** (plus salah kategori di `Stack modules`, seharusnya `Debug`)!
* **[Critical] Destinasi Sidebar #15 (`Servers`) Hilang Total dari Grid (`18590`/`18618`)** (melanggar `PRD §4.5.3`) dan `Logs & Dumps` dipaksa jadi 1 toggle meski 2 menu terpisah.
* **[Critical] Split Artifisial dari `19 Settings`:** Judul menyebut **`Appearance`**, namun semua pengaturan Theme/Reduce Motion ada di `19`, menyisakan ~30% void bawah + 9/11 sub-menu mati + 2 duplikat Network (`17903`, `17907`).
* **[High] UX Font Picker Cacat (Tanpa Chevron/Stepper/Live Preview) & Nol Guard Modul Berjalan (`AC-SET-01`):** Tidak menampilkan `6 running` maupun dialog konfirmasi saat menyembunyikan modul aktif.
* **[High] Toggle OFF Gagal WCAG 1.4.11 (`18616`), Layer `17872` Salah Nama `Active`, Border 4-Sisi (`17888`), & `ThemeToggle` (`17726`).**

### Rekomendasi Aksi Konkret
1. **`CUT / MERGE` dengan `19 Settings`:** Satukan Theme + Reduce Motion + Typography/Monaco + Sidebar Visibility dalam satu tab **`Appearance & Workspace`** utuh; tambah `Servers`, pindahkan `Mailpit` ke `Debug` (sinkronkan sidebar), tambah live font preview, running-module guard `AC-SET-01`, dan perbaiki kontras toggle OFF.

---

## Screen 43 — `43 Modal - Add Custom User Module (Light)`

* **Frame ID:** `21115` · **Dimensi:** `1440×900` · **Mode:** Light Modal Overlay · **Row / Wave:** Row 13 / Wave 7B
* **Skor 6 Pilar:** Visual `5.5` · UX `4.5` · DS `5.5` · PRD `5.0` · FE `4.5` · QA `3.0` · **Rata-Rata: `4.7 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Fokus scrim klikabel (`21546`), contoh riil `PocketBase Local`, dan penyebutan eksplisit `PID + Job Object tracked` (`21559`).

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Risiko Keamanan Eksekusi Binary Arbitrer Tanpa Guard (`21561`–`21563`):** Mengizinkan registrasi `.exe`/`.bat`/`.ps1` ke Startup Groups/Tray dengan **nol peringatan keamanan** (*unprivileged user SID*), **nol opsi SHA-256 pinning**, dan **nol `Test run / Dry-run`**.
* **[Critical] Input Gabungan `Executable & arguments` Rawan Quoting Bug Windows & 4 Field Wajib PRD Hilang:** Path & args digabung 1 string mentah (`21563`) melanggar *Space-safe path handling*; **hilang `Working directory`, `PID file`, `Declared Port + conflict check`, `Healthcheck probe`, dan `Env vars`**; `Field Paths 43` (`21564`) tampil abu-abu seperti read-only tanpa tombol `Browse...`.
* **[High] Segmented Control Tanpa Pill Aktif (`21558`) & Label Salah (`Sidebar category` `21555` berisi kategori Services `Databases & cache`).**
* **[Medium] Off-Center Vertikal 69px (`y: 148`), Mismatch 1px (`67px` vs `66px`), & Background Services Stale (`32` items).**

### Rekomendasi Aksi Konkret
1. Pisahkan field dengan standar label-di-atas + `Browse...`: `Display name`, `Service category`, `Executable path` (+ opsional SHA-256), `Arguments`, `Working directory`, `Declared port` (live collision check), `Healthcheck`, repeatable `Config/Log files`, security banner *unprivileged*, dan `Test run`.
2. Tambah pill aktif putih pada `21558`, pusatkan vertikal modal (`21547`), dan samakan tinggi field.

---

## Screen 44 — `44 Service Detail - PHP Config Syntax Error & Rollback (Light)`

* **Frame ID:** `21627` · **Dimensi:** `1440×900` · **Mode:** Architectural Light + Hybrid Dark Monaco · **Row / Wave:** Row 13 / Wave 7B
* **Skor 6 Pilar:** Visual `7.5` · UX `7.0` · DS `7.0` · PRD `8.0` · FE `7.0` · QA `5.5` · **Rata-Rata: `7.0 / 10.0`**
* **Verdict Gate:** `POLISH`

### Yang Sudah Kuat
* **Layar terbaik di Bagian 3B:** Sinkronisasi dua arah error `L07` antara form (`21851`) dan Monaco (`21894`), tab underline cyan 2px benar (`21815`), dan pemblokiran `Save`/`Auto-restart` melindungi 4 site aktif (`AC-SVC-02`).

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] `Revert last valid` (`21840`) Instan Tanpa Diff/Konfirmasi:** 1 klik langsung membuang seluruh edit valid lain user tanpa pratinjau diff, timestamp snapshot, atau `Undo (5s)`.
* **[High] Error Diagnostic Monaco Ditulis Seperti Komentar `.ini` (`21897`):** `512MB  ; <-- Parse error: invalid byte unit` menyerupai teks file asli—seharusnya memakai **red squiggly underline + gutter `×` + non-code peek widget + tombol `Quick Fix: 512M`**.
* **[High] Kontras Tombol `Save` Disabled Lemah (`opacity: 0.45` -> ~`2.15:1`, `21842`) & Absen Dirty Dot `• Unsaved`** sementara tombol `Restart` (`21806`) tetap aktif.
* **[Medium] Absen Mode `Raw only` (`21823`), Detail Teknis PHP (`512MB` butuh custom INI schema linter, bukan hanya `php -l`), & `ThemeToggle` (`21650`).**

### Rekomendasi Aksi Konkret
1. Tambah guard confirm/diff (atau `Undo 5s`) pada `Revert last valid` (`21840`), ganti fake comment error dengan Monaco squiggly + `Quick Fix -> 512M`, tambah opsi `Raw (Monaco)` + `• Unsaved` dot, dan ganti `opacity: 0.45` pada `Save` dengan token disabled `#E2E8F0`/`#64748B` (`4.6:1`).

---

## Screen 45 — `45 UI States & Feedback Sheet (7-State Matrix)`

* **Frame ID:** `21572` · **Dimensi:** `1440×900` · **Mode:** Light Spec Sheet · **Row / Wave:** Row 13 / Wave 7B
* **Skor 6 Pilar:** Visual `6.5` · UX `5.0` · DS `4.5` · PRD `5.0` · FE `5.5` · QA `5.0` · **Rata-Rata: `5.3 / 10.0`**
* **Verdict Gate:** `CUT / MERGE`

### Yang Sudah Kuat
* Pola `Undo (5s)` (`21584`), Error Toast tertaut baris log (`21590`), `Filtered-Empty` (`21608`), dan `Degraded Helper Banner` (`21619`, `ERR_PIPE_TIMEOUT` + 2 recovery paths) memiliki microcopy operasional yang kuat.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Klaim "7-State Matrix" Palsu — 3 dari 7 State Wajib Hilang (`21574`):** Hanya memuat **4 panel**; hilang **First-Run / Zero-Data**, **Empty (User Cleared)**, **Offline / Stale Cache**, dan **Full-Card Error Boundary + Retry**!
* **[Critical] Salah Lokasi Halaman (`02 Desktop UI`):** Poster sticker sheet statis tanpa chrome ini menggelembungkan hitungan layar interaktif dan seharusnya tinggal di Page **`01 Tokens & Components`**.
* **[High] Kontradiksi Kriptografis `74% · Verifying SHA-256` (`21587`)** (tanpa progress bar visual) & **Skeleton Baris (`21593`) Tidak Sesuai Grid 3-Kolom Sites** (justru memicu CLS!).
* **[Medium] 50–55% Ruang Kosong & Absen Spesifikasi Stacking/ARIA Toast (`aria-live`).**

### Rekomendasi Aksi Konkret
1. **`CUT / MERGE` (Pindahkan ke Page `01 Tokens & Components`)** dan lengkapi penuh menjadi **7+1 panel** (termasuk Zero-Data, Empty, Offline/Stale Cache, Skeleton 3-col Card, Error Boundary, & Toast `aria-live` spec), serta pisahkan fase `Downloading 74%` dari `Verifying SHA-256`.

---

## Screen 46 — `46 Dashboard - Split-Screen Narrow (960x900)`

* **Frame ID:** `21926` · **Dimensi:** `960×900` · **Mode:** Light Narrow · **Row / Wave:** Row 14 / Wave 7B
* **Skor 6 Pilar:** Visual `4.5` · UX `4.0` · DS `3.0` · PRD `4.5` · FE `5.0` · QA `4.0` · **Rata-Rata: `4.2 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Menguji breakpoint split-screen `960×900` (half-screen 1080p Windows Snap) dengan auto-collapse `IconRail 64px` (`21931`) dan `VendorTile/*` instances (`22038`–`22054`).

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Wireframe Detached Palsu dengan Spec Note Tercetak di UI (`21927`–`21929`, `22000`–`22019`):** `Titlebar Narrow 46` (`21927`) **bukan `App/Titlebar`** — mencetak catatan developer `"MyEnv · Narrow 960px (< 1080px auto Icon Rail)"` dan teks ASCII `"v1.0.0 · EN · - □ ×"`; spec note tercetak di `Top46 Foot` (`22017`) & `Tbl46 H` (`22019`); `MS46 Sw` (`22006`) cuma kotak biru **tanpa knob switch**; tombol memakai teks ASCII `"↻"` & `">_ Terminal"`.
* **[Critical] Amputasi Fitur Inti Dashboard & User Terjebak di Icon Rail:** Topology Card + Inline Global PHP Switcher (`AC-DASH-01`), `Re-apply`, tombol `PanelLeft` (tidak bisa expand sidebar!), dan tombol `Start/Stop` per service seluruhnya dibuang!
* **[High] Kontradiksi Jumlah Data (`8 installed` vs 6 Baris) & ~300px Void Putih Kosong (`22018`).**
* **[Medium] Tidak Ada Pratinjau Slide-Over Inspector & Nol Interaksi Keyboard.**

### Rekomendasi Aksi Konkret
1. Bangun varian resmi **`Width=Narrow (960)`** pada master `App/Titlebar` (dengan logo, `PanelLeft`, Theme, Window Controls SVG) dan `App/PageHeader` (switch berkepala knob + Lucide icons + overflow `⋯` untuk `Re-apply`), adaptasi Topology + Global PHP + semua 8 baris dengan `Start/Stop`, dan pindahkan semua spec note keluar frame.

---

## Screen 47 — `47 Site Detail - Split-Screen Narrow (960x900)`

* **Frame ID:** `22057` · **Dimensi:** `960×900` · **Mode:** Light Narrow · **Row / Wave:** Row 14 / Wave 7B
* **Skor 6 Pilar:** Visual `4.0` · UX `3.5` · DS `2.5` · PRD `4.0` · FE `4.5` · QA `3.0` · **Rata-Rata: `3.6 / 10.0`**
* **Verdict Gate:** `REWORK`

### Yang Sudah Kuat
* Gagasan melipat `At a glance` menjadi strip horizontal 4-chip (`22140`) secara konseptual brilian untuk membebaskan layar dari 4-column tunnel vision; breadcrumb `← Sites / shop.test` (`22132`) tetap klikabel.

### Temuan Red-Team & Kelemahan Kritis
* **[Critical] Bug Navigasi Memalukan — Salah Highlight Sidebar (`22064` vs `22074`):** Menyorot **`Rail/Dashboard Active` (`22064`)** alih-alih **`Rail/Sites` (`22074`)** padahal ini layar `Site Detail`; 11/14 ikon rail mati.
* **[Critical] Keruntuhan Total PageHeader & Titlebar (`22058`–`22060`, `22131`–`22133`):** Seluruh sisi kanan PageHeader dilebur jadi **1 string teks abu polos** `H47 Right` (`22133`: `"● Laravel Core | >_ Terminal · Toolbox"`)—bahkan tak konsisten dengan saudara `46`! Titlebar detached mencetak spec note & ASCII `- □ ×`.
* **[Critical] Amputasi 6 Aksi Utama Hero & Mutasi IA Navigasi (`22135`, `22146`):** Menghapus `Enabled`, `Open in editor`, `Terminal`, `Open folder`, `Share online`, dan `Deploy` tanpa overflow `⋯`; memutasi IA 13-item (`Run/Develop/Settings`) menjadi 8 teks datar tanpa header grup.
* **[High] 65% Void Putih Kosong (`~420px`) & Tombol `Run dev` Melar `622px` (`22155`, `22160`)** tanpa pemilih PHP/Node atau kontrol `.myenv`.
* **[Medium] `Folded At-A-Glance Strip` (`22140`) Tanpa `wrap: true` (Overflow Saat i18n ID/800px) & Tanpa Ellipsis Branch.**

### Opini Jujur Panel (Red-Team Critique)
* **Skor terendah di seluruh Cluster 3B (`3.6/10`)**—ide bagus yang dihancurkan oleh eksekusi wireframe instan. Tidak layak diserahkan ke Noah sebelum dibangun ulang memakai komponen master responsif.

### Rekomendasi Aksi Konkret
1. Perbaiki active state Sidebar ke `Rail/Sites` (`22074`), pasang instance `App/Titlebar (Narrow)` & `App/PageHeader (Narrow)` yang identik dengan `46`, kembalikan aksi Hero (`Editor`, `Deploy`, `Open site`, `⋯`) + paritas IA 13-item, isi `Overview Card 47` dengan kontrol PHP/Node nyata (hilangkan void 65% & tombol melar `622px`), serta aktifkan `flex-wrap` + `truncate` untuk i18n.
