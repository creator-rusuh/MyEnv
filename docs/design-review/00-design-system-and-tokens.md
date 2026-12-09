# Red-Team Audit 00 — Design System, Tokens & Master Components (`01 Tokens & Components`)

**Target Audit:** Page 1 (`01 Tokens & Components`, `page id: 1`) pada [MyEnv-UI.figcraft](file:///D:/Projects/MyEnv/design/MyEnv-UI.figcraft)  
**Dokumen Pembanding:** [docs/DESAIN.md](file:///d:/Projects/MyEnv/docs/DESAIN.md) · [design.md](file:///d:/Projects/MyEnv/design.md) · [design/README.md](file:///d:/Projects/MyEnv/design/README.md)  
**Auditor:** Olivia — Senior UI/UX & Design Systems Co-Designer (COLABS Red-Team Pass)  
**Mode Inspeksi:** Headless `figcraft_figcraft` MCP (Read-Only Forensic Inspection + Visual Screenshot Audit)  
**Tanggal:** 8 Desember 2026

---

## 1. Ringkasan eksekutif, skor 6 pilar & verdict gate

### Verdict Gate: `REWORK` (Blokir handoff ke produksi hingga perbaikan P0 tuntas)

Di atas kertas ([design/README.md](file:///d:/Projects/MyEnv/design/README.md)), Page 1 (`01 Tokens & Components`) diklaim sebagai fondasi design system yang matang: *"44 semantic tokens, 38 Pure-SVG VendorTile masters, Full State Matrix, dan 100.0/100 WCAG 2.2 AA pada Light maupun Neutral Graphite Dark"*. **Inspeksi forensik membuktikan sebaliknya.** Fondasi ini saat ini bekerja lebih seperti **showcase statis sekali pakai** daripada sistem komponen yang benar-benar bisa dikonsumsi lintas 64 layar maupun di-handoff ke tim frontend React 19 + Tailwind CSS.

Lima kegagalan struktural yang langsung menjatuhkan kelayakan produksi:
1. **Klaim `100.0/100` WCAG Dark Mode palsu & kontras non-teks hancur:** `design.audit(preset: "accessibility", Dark)` hanya mencetak **`90.0/100`** dengan **2 kegagalan HIGH (`1.06:1`)** pada `19089` (`SM Title`) dan `19150` (`VT Header`). Lebih parah lagi, **`2,939` frame tidak terukur (`measure-cap`)**, sementara kontrol inti seperti `Toggle/Off` (`1.10:1` track / `1.28:1` border) dan `border/strong` (`1.23:1` Light / `1.35:1` Dark) hancur jauh di bawah batas **WCAG 2.2 SC 1.4.11 (`>= 3.0:1`)**.
2. **`Component State Matrix` (`19088`) adalah komponen mati (0% variable binding, 0% `COMPONENT_SET`, 0% reuse):** Seluruh **18/18 master** di dalam `19088` memakai **hardcoded Light hex 100%**, dibungkus frame putih hardcoded (`#FFFFFF`) yang meledak di Dark Mode, tanpa varian/properti, tanpa text style, `Focus ring` terpotong `clip: true`, `Toast/Error` hilang walau dijanjikan di judul, dan **0% di-instansiasi di area konten 64 layar**.
3. **Logo brand utama rusak terpotong di seluruh aplikasi:** Master `App/Titlebar` (`32`) memuat `Logo/StackedTerminalNode` (`34`, `16×16px`, `clip: true`) dengan `Stack Bar Mid` (`36`, `y: 15`) terpotong 80% dan `Stack Bar Bot` (`37`, `y: 23`) **100% hilang keluar frame**. Logo cacat ini terpropagasi ke seluruh layar desktop.
4. **100% tipografi dokumen berjalan pada font fallback:** `text.missingFonts` mengonfirmasi **kedua font utama (`Geist` pada `4,246` layer & `JetBrains Mono` pada `1,745` layer — total `5,991` layer)** tidak terpasang secara lokal. Seluruh verifikasi lebar teks, truncation, dan screenshot sebelumnya diukur di atas metrik font yang salah.
5. **Plague `#D9D9D9` pada 25+ vektor & 12 token `vendor/*` mati:** Sedikitnya **25 layer vektor stroked** pada `VendorTile/*`, `App/PageHeader`, dan `Button/SidebarToggle` masih menyisakan fill solid bawaan `#D9D9D9` (merusak ikon Laravel, DNS, Codex, Caddy, Reload, Terminal, Toolbox), **`VendorTile/PHP` (`19160`) ternyata layer `TEXT` bukan Pure-SVG**, dan **12 dari 14 token `vendor/*` (`VariableID:30..41`) tidak dipakai oleh satu pun `VendorTile/*` master**.

### Skor 6 pilar design system

| Pilar evaluasi | Skor (`0.0–10.0`) | Status | Ringkasan justifikasi forensik |
| :--- | :---: | :---: | :--- |
| **1. Token architecture & semantic integrity** | **4.5** | Rework | 44 variabel warna Light/Dark rapi di lapisan permukaan Graphite, tetapi 1-layer flat (bukan 3-layer), 0 token non-warna, 0 `codeSyntax`, drift parah Obsidian vs Graphite di docs, `border/strong` (`1.23:1`) lebih pudar dari `border/subtle` (`1.28:1`), dan 12 token `vendor/*` yatim piatu. |
| **2. Component architecture, reuse & variant maturity** | **2.5** | Kritis | Hanya 3 `COMPONENT_SET` tanpa property/variant memadai; 18/18 komponen di `19088` hardcoded & non-variant; 0% reuse kontrol UI di area konten; absen master Modal, Drawer, Table, Tabs, Select, Tooltip, Alert, Empty State, Card. |
| **3. Typography system & font fidelity** | **4.0** | Rework | Pairing `Geist` + `JetBrains Mono` tepat secara konsep, tetapi 100% font (`5,991` layer) missing lokal; hanya 6 text style vs 7+ ukuran bebas; `S:1` (`20px`) bentrok dengan `App/PageHeader` (`16px`); `S:5` tanpa `tnum`/`liga:false`; `11px` mono berisiko buram di Windows 100% DPI. |
| **4. Accessibility & WCAG 2.2 AA compliance** | **3.5** | Kritis | Dark audit `90/100` (2 HIGH `1.06:1`); `2,939` frame unmeasured; `Toggle/Off` (`1.10:1`), `border/strong` (`1.23:1`/`1.35:1`), `IconRail` divider (`1.15:1`) gagal SC 1.4.11; focus ring terpotong; nested interactive control di `Btn Master Stack`; target `24×24px` langgar Fitts's Law. |
| **5. Visual craft, iconography & brand fidelity** | **4.0** | Rework | Logo brand `34` terpotong permanen; 25+ vektor tercemar fill `#D9D9D9`; `VendorTile/PHP` bukan SVG murni; `Globe Icon` `45` hanya lingkaran kosong tanpa chevron; `Sites`/`Settings`/`Tools` glyph tidak standar; legibilitas 32×32 lemah & 7+ vendor gagal kontras di Dark. |
| **6. Lint hygiene, handoff & governance** | **2.5** | Kritis | `recommended` `0.0/100` (`502` temuan), `strict` `674` temuan (`48` warna aksen di Page 1); `design/README.md` mengklaim `100/100` yang salah; `Component State Matrix` & `VendorTile` hancur saat mode Dark aktif; 0 Code Connect / CSS variable parity. |
| **Rata-rata komposit (Avg)** | **3.50 / 10.0** | **`REWORK`** | **Tidak layak handoff ke engineering sebelum fondasi token, aksesibilitas non-teks, master komponen, dan aset SVG dibenahi.** |

---

## 2. Audit token architecture (`MyEnv Tokens` — 44 semantic variables)

### 2.1 Inventaris penuh 44 semantic variables aktual di FigCraft (`VariableCollectionId:1`)

Seluruh 44 variabel di-dump langsung via `variable.list` dan dikonversi eksak dari nilai RGB float ke hex/RGBA. **Temuan awal:** 100% dari 44 variabel bertipe `color`; **tidak ada satu pun variabel `number`, `string`, atau `boolean`**, dan **tidak ada struktur alias 3-layer (`primitive -> semantic -> component`)** sebagaimana diklaim [docs/DESAIN.md](file:///d:/Projects/MyEnv/docs/DESAIN.md#L25-L68).

| ID | Nama variabel FigCraft | Nilai Light (`mode1`) | Nilai Dark (`mode2`) | Status pemakaian & cacat forensik |
| :--- | :--- | :--- | :--- | :--- |
| `1` | `surface/canvas` | `#F4F8FC` | `#14171C` | Valid. Nama CSS docs: `--bg-canvas` (tidak sinkron). |
| `2` | `surface/rail` | `#EEF3F9` | `#111317` | Valid. Nama CSS docs: `--bg-sidebar`. |
| `3` | `surface/card` | `#FFFFFF` | `#191D24` | Valid. Nama CSS docs: `--bg-surface`. |
| `4` | `surface/elevated` | `#FFFFFF` | `#21262F` | Valid. Di Light identik dengan `surface/card` (elevasi bergantung shadow yang tidak punya Effect Style). |
| `5` | `surface/subtle` | `#F1F5F9` | `#1E232C` | Valid untuk chip/inset; **gagal total** dipakai sebagai track `Toggle/Off` (`1.10:1` vs `#FFFFFF`). |
| `6` | `surface/hover` | `#E6EEF7` | `#272D38` | Valid. |
| `7` | `border/subtle` | `#DBE4EE` | `#FFFFFF12` (`7%`) | Valid untuk hairline non-interaktif; **gagal total** jika dipakai di `IconRail` divider atas `#EEF3F9` (`1.15:1`) atau border kontrol. |
| `8` | `border/strong` | `#0F17291A` (`10%`) | `#FFFFFF1A` (`10%`) | **KRITIS (P0):** Drift vs docs (`#C2D0E0` Light / `0.14` Dark). Pada `#FFFFFF`, `#0F17291A` terkomposit jadi `#E7E7E9` (**`1.23:1`** — **lebih pudar dari `border/subtle` `#DBE4EE` `1.28:1`**!). Di Dark hanya **`1.35:1`**. Gagal WCAG 1.4.11 (`>= 3.0:1`). |
| `9` | `text/primary` | `#0F1729` | `#ECEFF4` | Valid (`17.86:1` Light / `14.71:1` Dark). Drift vs `DESAIN.md` Sec 1.2/2.1/2.3 (`#EAF0F6`). |
| `10` | `text/muted` | `#526071` | `#8E96A4` | Valid (`6.43:1` Light / `5.68:1` Dark). Drift vs `DESAIN.md` Sec 2.1/2.3 (`#8B98A5`). |
| `11` | `brand/accent` | `#0284C7` | `#58A6FF` | Valid untuk non-text (`4.10:1` Light / `6.69:1` Dark). Drift vs `DESAIN.md` & `design.md` Sec 8 (`#38BDF8`). |
| `12` | `brand/primaryText` | `#0369A1` | `#58A6FF` | Valid (`5.93:1` Light). **Tidak terdokumentasi** di tabel `DESAIN.md` Sec 2.2. |
| `13` | `brand/ctaFill` | `#0369A1` | `#58A6FF` | Valid (`5.93:1` Light / `7.49:1` Dark). **Tidak di-bind** ke `Button/Primary/*` di `19088`! |
| `14` | `brand/ctaInk` | `#FFFFFF` | `#0D1117` | Valid. Drift vs `DESAIN.md` Sec 2.1/2.3 & `design.md` Sec 8 (`#07131A`). **Tidak di-bind** di `19088`! |
| `15` | `brand/wash` | `#0284C714` (`8%`) | `#58A6FF1A` (`10%`) | Drift minor Light alpha (`0.08` vs `0.09` di docs). |
| `16` | `status/runningDot` | `#0D9488` | `#34D399` | Valid (`3.74:1` Light / `8.79:1` Dark). Drift vs `DESAIN.md` Sec 2.1 (`#2DD4AA`). |
| `17` | `status/runningText` | `#0F766E` | `#34D399` | Valid (`5.47:1` Light). |
| `18` | `status/runningBg` | `#0D94881A` (`10%`) | `#34D3991F` (`12%`) | Valid. |
| `19` | `status/errorText` | `#DC2626` | `#F87171` | Valid (`4.83:1` Light / `6.11:1` Dark). |
| `20` | `status/errorBorder` | `#DC26262E` (`18%`) | `#F8717140` (`25%`) | Drift vs `design.md` Sec 8 (`0.30` / `0.35`). Di Light `18%` border atas `#FFFFFF` hanya `1.29:1` (lemah). |
| `21` | `status/errorBg` | `#DC262612` (`7%`) | `#F871711A` (`10%`) | Drift vs `design.md` Sec 8 (`0.10`) & Sec 9 (`0.08`). |
| `22` | `status/warningText` | `#B45309` | `#FBBF24` | Valid (`5.02:1` Light / `10.12:1` Dark). |
| `23` | `status/infoText` | `#2563EB` | `#58A6FF` | Valid (`5.17:1` Light). Drift vs `DESAIN.md` Sec 2.1 & `design.md` Sec 3.4 (`#60A5FA`). |
| `24` | `topology/dot` | `#0F172914` (`8%`) | `#FFFFFF0F` (`6%`) | Valid untuk dot-grid topologi. |
| `25` | `vendor/glyphInk` | `#FFFFFF` | `#FFFFFF` | Konstan `#FFFFFF` di kedua mode (bukan token adaptif; tidak terdokumentasi di `DESAIN.md`). |
| `26` | `status/warningDot` | `#D97706` | `#FBBF24` | Valid (`3.19:1` Light). |
| `27` | `status/warningBg` | `#D9770614` (`8%`) | `#FBBF241A` (`10%`) | Drift vs `design.md` Sec 8/9 (`0.10`). |
| `28` | `status/warningBorder` | `#D9770640` (`25%`) | `#FBBF2438` (`22%`) | Drift vs `design.md` Sec 8 (`0.30`). |
| `29` | `overlay/scrim` | `#0F172959` (`35%`) | `#00000080` (`50%`) | **Melanggar aturan sendiri:** `design.md` Sec 3 melarang `#000000` (*"Pure black is never used"*); `DESAIN.md` Sec 5.7.3 mengklaim `opacity: 0.52`. |
| `30` | `vendor/emeraldBg` | `#ECFDF5` | `#10B98124` (`14%`) | **DEAD TOKEN:** 0% terpakai oleh `VendorTile Master Library` (`19149`). |
| `31` | `vendor/emeraldInk` | `#047857` | `#6EE7B7` | **DEAD TOKEN:** 0% terpakai oleh `VendorTile Master Library`. |
| `32` | `vendor/indigoBg` | `#EEF2FF` | `#6366F126` (`15%`) | **DEAD TOKEN:** 0% terpakai oleh `VendorTile Master Library`. |
| `33` | `vendor/indigoInk` | `#4338CA` | `#A5B4FC` | **DEAD TOKEN:** 0% terpakai oleh `VendorTile Master Library`. |
| `34` | `vendor/crimsonBg` | `#FEF2F2` | `#EF444424` (`14%`) | **DEAD TOKEN:** 0% terpakai oleh `VendorTile Master Library`. |
| `35` | `vendor/crimsonInk` | `#B91C1C` | `#FCA5A5` | **DEAD TOKEN:** 0% terpakai oleh `VendorTile Master Library`. |
| `36` | `vendor/skyBg` | `#EFF6FF` | `#38BDF824` (`14%`) | **DEAD TOKEN:** 0% terpakai oleh `VendorTile Master Library`. |
| `37` | `vendor/skyInk` | `#0369A1` | `#7DD3FC` | **DEAD TOKEN:** 0% terpakai oleh `VendorTile Master Library`. |
| `38` | `vendor/violetBg` | `#F5F3FF` | `#8B5CF626` (`15%`) | **DEAD TOKEN:** 0% terpakai oleh `VendorTile Master Library`. |
| `39` | `vendor/violetInk` | `#6D28D9` | `#C4B5FD` | **DEAD TOKEN:** 0% terpakai oleh `VendorTile Master Library`. |
| `40` | `vendor/amberBg` | `#FFFBEB` | `#F59E0B24` (`14%`) | **DEAD TOKEN:** 0% terpakai oleh `VendorTile Master Library`. |
| `41` | `vendor/amberInk` | `#B45309` | `#FCD34D` | **DEAD TOKEN:** 0% terpakai oleh `VendorTile Master Library`. |
| `42` | `vendor/monoBg` | `#0F1729` | `#2B3240` | Hanya terpakai di 2 tile (`VendorTile/NextJS` `19186` & `VendorTile/Cursor` `19226`). |
| `43` | `vendor/monoInk` | `#FFFFFF` | `#F1F5F9` | Hanya terpakai di 2 tile (`19187` & `19227`). |
| `44` | `control/knobOff` | `#FFFFFF` | `#8E96A4` | **TIDAK DI-BIND** di `Toggle/Off` (`19107`) maupun `Toggle/Disabled` (`19109`), dan `#FFFFFF` di atas `#F1F5F9` tetap gagal kontras (`1.10:1`). |

### 2.2 Tabel drift aktual: FigCraft vs `docs/DESAIN.md` vs `design.md` (skizofrenia Obsidian vs Neutral Graphite)

Baik [docs/DESAIN.md](file:///d:/Projects/MyEnv/docs/DESAIN.md) maupun [design.md](file:///d:/Projects/MyEnv/design.md) mengalami migrasi setengah matang dari palet lama **Obsidian Matte** (`#070A0C` / `#0D1317` / `#38BDF8` / `#2DD4AA`) ke **Neutral Graphite Dark** (`#111317` / `#14171C` / `#191D24` / `#58A6FF` / `#34D399`). Jika developer membaca salah satu file dokumen saja, implementasi kode akan langsung menyimpang dari file FigCraft.

| Peran / Token | Aktual FigCraft (`MyEnv-UI.figcraft`) | `docs/DESAIN.md` | `design.md` | Dampak drift |
| :--- | :--- | :--- | :--- | :--- |
| **Dark Neutral Palette** | Neutral Graphite: `#111317`, `#14171C`, `#191D24`, `#21262F`, `#1E232C`, `#272D38` | Sec 2.2 = Neutral Graphite, **TETAPI** Sec 1.1, Sec 2.1 (`--p-obsidian-950..700`: `#070A0C..#162028`), Sec 2.3 (WCAG table), Sec 2.4 (Elevation) **masih Obsidian mati**! | Sec 3.2/3.3 = Neutral Graphite, **TETAPI** Sec 3.4 (`#070B0D`, `#0D1317`), Sec 8 (`#0F161B`, `#131C22`, `#162028`), Sec 11 (`#0D1317`) **masih Obsidian mati**! | 2 sistem warna gelap bertabrakan di dalam dokumen yang sama. |
| **Dark Brand Accent / CTA** | `#58A6FF` + Ink `#0D1117` | Sec 2.2 = `#58A6FF`/`#0D1117`, **TETAPI** Sec 1.2, 2.1, 2.3, 5.1 = `#38BDF8` / `#07131A` | Sec 3.3/3.4 = `#58A6FF`/`#0D1117`, **TETAPI** Sec 8 (`Buttons`) & Sec 9.2 (`focus-visible`) = `#38BDF8` / `#07131A` | Tombol primary dan focus ring Dark Mode berisiko salah warna. |
| **Dark Running Status** | `#34D399` | Sec 2.2 = `#34D399`, Sec 2.1 = `#2DD4AA` | Sec 3.2/3.3 = `#34D399`, Sec 8 = `#2DD4AA` | Inkonsistensi hijau emerald vs teal-mint. |
| **Dark Text Primary & Muted** | `#ECEFF4` / `#8E96A4` | Sec 2.2 = `#ECEFF4`/`#8E96A4`, Sec 1.2/2.1/2.3 = `#EAF0F6`/`#8B98A5` | Sec 3.3 = `#ECEFF4`/`#8E96A4`, Sec 3.4/4/8 = `#EAF0F6` | Minor hex drift, tapi mengacaukan snapshot test CSS. |
| **`border/strong` (Light & Dark)** | Light: **`#0F17291A`** (`rgba 10%`) · Dark: `#FFFFFF1A` (`10%`) | Light: **`#C2D0E0`** · Dark: `rgba(255,255,255,0.10)` | Sec 3.1: **`#C2D0E0`** · Sec 3.3: `0.10` · **Sec 5.2: `0.14`** | **Drift paling berbahaya:** FigCraft tidak pernah memakai `#C2D0E0`, justru memakai alpha `10%` yang kontrasnya hanya `1.23:1`! |
| **Light Primary CTA WCAG Claim** | `#FFFFFF` on `#0369A1` (`5.93:1`) | Sec 2.3 mengklaim `#FFFFFF` on `#0284C7` = **`~4.6:1 (Lulus AA)` — SALAH SECARA MATEMATIS (`4.09:1` FAIL!)** | Sec 3.4 benar (`4.09:1` fail normal text, pakai `#0369A1` `5.93:1`) | `DESAIN.md` menyebarkan data WCAG palsu. |
| **Titlebar Height** | `40px` (`32`) | `40px` | Sec 3.1 line 53 = **`38px`** vs Sec 3.3/7 = `40px` | Drift dimensi app chrome. |
| **Page Title Typography** | Style `S:1` = `20px/28px`; actual `App/PageHeader` = `16px/24px` | `20px/28px`, tracking `-0.015em` | `16px/24px`, tracking `-0.01em` | Style `S:1` dan `DESAIN.md` tidak cocok dengan header aktual. |
| **Toggle Off Track** | `#F1F5F9` + border `#DBE4EE` (`1.10:1` / `1.28:1`) | Tidak disebutkan | Sec 8: `#C2D0E0` (`1.57:1` — juga tetap GAGAL `3.0:1`!) | Kedua versi gagal WCAG 2.2 SC 1.4.11. |

### 2.3 Gap arsitektur token non-warna & cacat visual `Token Matrix` (`18808` / `18948`)

1. **Absen total token struktural (non-warna):**
   - **0 Spacing variables** (`4, 8, 12, 16, 20, 24, 32px`) -> memicu **`27` pelanggaran `spacing.off-grid`** termasuk di Page 1 sendiri (`gap: 10` pada `18808`/`18948`, `gap: 6` & `paddingLeft: 10` pada `18633`/`18798`, `padding: 2` pada `18636`/`18801`, `gap: 10` pada `19093`/`19111`/`19142`, `gap: 28` pada `19126`, `padding: 14` pada `19094`–`19100`/`19143`/`19146`).
   - **0 Radius variables** (`6, 8, 12, 9999px`) -> menyebabkan `kbd` chip memakai `cornerRadius: 4` (melanggar skala `6px` di `design.md` Sec 5.2) dan tombol toolbar memakai `6px` sementara tombol master memakai `8px`.
   - **0 Effect Styles (Elevation/Shadows):** `design.md` Sec 5.3 menetapkan whisper shadow (`0 1px 2px rgba(15,23,41,0.05)`) dan overlay lift (`0 12px 32px rgba(15,23,41,0.12)`), namun `style.list` mengonfirmasi **0 effect style** di dokumen. Akibatnya `Toast/Success`, `Toast/Undo`, dan kartu Light tidak punya token elevasi yang konsisten.
   - **0 Semantic Color Tokens yang wajib ada:** Tidak ada `brand/accentHover` (`#075985` / `#79B8FF`), `brand/border` (`40%`), `status/runningBorder`, `status/infoBg`, `status/infoBorder`, `status/favorite` (`#FACC15`), `control/trackOff`, `control/borderInteractive`, `focus/ring`, maupun `text/disabled`.
   - **0 `codeSyntax` mapping:** Tidak ada pemetaan ke CSS Custom Properties (`--bg-canvas`, dll.) atau Tailwind v4 `@theme` — ekspor token otomatis (`variable.export`) akan menghasilkan nama yang tidak cocok dengan kontrak `DESAIN.md`.
2. **Audit visual `Token Matrix Light` (`18808`) & `Token Matrix Dark` (`18948`):**
   - **Nol nilai teknis:** Dari screenshot `18808` & `18948`, tidak satu pun dari 44 chip menampilkan **kode Hex, nilai Alpha, rasio kontras WCAG, atau nama variabel penuh**. Semuanya hanya label singkatan (`bdr/sub`, `v/emBg`, `v/moInk`) — tidak berguna sebagai referensi handoff developer.
   - **Off-grid layout:** Kedua frame memakai `gap: 10.0` (melanggar grid 4px; terdeteksi langsung oleh linter).
   - **Keterbacaan buruk di `18948` (Dark):** Swatch permukaan (`canvas`, `rail`, `card`, `elevated`, `subtle`, `hover`, `bdr/sub`, `bdr/str`, `topoDot`, `scrim`) tampak hampir identik secara visual dan dibatasi outline abu terang yang menipu persepsi nilai alpha border.

### 2.4 Kegagalan matematis WCAG 2.2 SC 1.4.11 (Non-Text Contrast `>= 3.0:1`)

| Elemen kontrol (Node ID) | Mode | Warna elemen vs latar | Rasio kontras aktual | Ambang WCAG 1.4.11 | Status |
| :--- | :--- | :--- | :---: | :---: | :---: |
| `Toggle/Off` (`19107`) — Track vs Surface | Light | `#F1F5F9` on `#FFFFFF` | **`1.10 : 1`** | `>= 3.0 : 1` | **GAGAL FATAL** |
| `Toggle/Off` (`19107`) — Border vs Surface | Light | `#DBE4EE` on `#FFFFFF` | **`1.28 : 1`** | `>= 3.0 : 1` | **GAGAL FATAL** |
| `Toggle/Off` (`19107`) — Knob vs Track | Light | `#FFFFFF` on `#F1F5F9` | **`1.10 : 1`** | `>= 3.0 : 1` | **GAGAL FATAL** |
| `Toggle/Disabled` (`19109`) — `opacity: 0.45` | Light | `~#F9FBFD` on `#FFFFFF` | **`1.04 : 1`** | Exempt*, namun **tak terlihat mata** | **CACAT UX** |
| `border/strong` (`VariableID:8`) — Input & Button Outline | Light | `#0F17291A` (`#E7E7E9`) on `#FFFFFF` | **`1.23 : 1`** | `>= 3.0 : 1` | **GAGAL FATAL** |
| `border/strong` (`VariableID:8`) — Input & Button Outline | Dark | `#FFFFFF1A` (`#30343A`) on `#191D24` | **`1.35 : 1`** | `>= 3.0 : 1` | **GAGAL FATAL** |
| `design.md` spec `#C2D0E0` (jika diadopsi pun!) | Light | `#C2D0E0` on `#FFFFFF` | **`1.57 : 1`** | `>= 3.0 : 1` | **TETAP GAGAL** |
| `Nav/Sidebar` IconRail dividers (`1453/1490/1523`) | Light | `#DBE4EE` on `#EEF3F9` | **`1.15 : 1`** | Visual separator | **NYARIS TAK TERLIHAT** |

---

## 3. Audit typography scale & font fidelity

### 3.1 Bencana font lokal: 100% tipografi dokumen missing (`5,991` layer)

Eksekusi `text.missingFonts` mengungkap fakta fatal:
```json
{
  "families": [
    {"family": "Geist", "layers": 4246, "source": "Google Fonts"},
    {"family": "JetBrains Mono", "layers": 1745, "source": "Google Fonts"}
  ]
}
```
**Baik `Geist` (`4,246` layer) maupun `JetBrains Mono` (`1,745` layer) tidak terpasang secara lokal.** Seluruh 64 layar dan Page 1 dirender menggunakan fallback sistem (Arial/Segoe UI/Consolas). Implikasinya serius:
- Seluruh auto-layout `widthAndHeight` pada button, badge, tab, breadcrumb, dan table cell memiliki lebar piksel aktual yang meleset dari target font produksi.
- Verifikasi truncation, wrapping, dan line-height saat ini **tidak valid secara metrik**.

### 3.2 Audit 6 Text Styles (`S:1`–`S:6`) vs realitas penggunaan & drift spesifikasi

| Style ID | Nama style | Definisi FigCraft aktual | Drift vs `design.md` / realitas kanvas |
| :--- | :--- | :--- | :--- |
| `S:1` | `Title/Page` | `Geist` SemiBold `20px / 28px`, tracking `0px` | **BENTROK:** `design.md` Sec 4 & `App/PageHeader` (`57`/`80`) memakai **`16px / 24px`** (tracking `-0.01em`), sedangkan `DESAIN.md` menulis `20px / 28px` (`-0.015em`). `S:1` tidak memiliki negative tracking. |
| `S:2` | `Title/Section` | `Geist` SemiBold `15px / 22px`, tracking `0px` | `design.md` menetapkan tracking `-0.01em`; di kanvas judul section seperti `SM Title` (`19089`) & `VT Header` (`19150`) justru hardcoded **`16px`** (bukan `15px`!). |
| `S:3` | `Body/Control` | `Geist` Medium `13px / 20px` | Tidak di-apply ke tombol di `Component State Matrix` (`19095..19101`) maupun `App/PageHeader` (yang memakai `12px` Medium!). |
| `S:4` | `Body/Regular` | `Geist` Regular `13px / 20px` | `design.md` Sec 4 meminta `14px / 22px` untuk body prose, namun tidak ada style `14px`. |
| `S:5` | `Mono/Meta` | `JetBrains Mono` Medium `12px / 18px` | **CACAT TEKNIS:** Tidak memiliki OpenType features `tnum: true` dan `liga: false` tertanam di level style (terpaksa diset manual per layer, rawan lupa). |
| `S:6` | `Label/Eyebrow` | `Geist` SemiBold `11px / 16px`, tracking `+0.3px` | Valid mendekati `+0.03em` (`0.33px`), tetapi `11px` sering disalahgunakan untuk error text (`19137` `I3 Err` `11px` Regular) yang terlalu kecil untuk pesan error kritikal! |

### 3.3 Kekacauan 7 ukuran font & risiko keterbacaan `11px` monospace

Linter `type.sizes` melaporkan **7 ukuran font beredar bebas (`11, 12, 13, 14, 15, 16, 20`)** sementara Text Style hanya mencakup 5 ukuran (`11, 12, 13, 15, 20`):
- **Ukuran yatim tanpa Text Style:** **`16px`** (dipakai `App/PageHeader`, `SM Title`, `VT Header`), **`14px`** (dipakai `TM Light/Dark Title` `18809`), dan **`12px` UI Sans** (dipakai di hampir seluruh toolbar button, `Badge/*`, `Toast/*`, `Daemon Label`, `Language Switcher` — **salah satu ukuran paling sering dipakai di seluruh aplikasi, tetapi tidak punya Text Style!**).
- **Risiko keterbacaan `11px` Monospace:** `Widget/StackHealthPill` (`30`: `6 running · MCP :7685`), `Version Pill` (`43`: `v1.0.0`), dan `kbd` chips (`75`, `79`: `Ctrl+\``, `Ctrl+Shift+T`) memakai **`JetBrains Mono 11px`** (`lineHeight: 14–16px`). Pada monitor Windows 1080p dengan scaling `100%` (ClearType sub-pixel rendering), huruf monospace `11px` mengalami hint-distortion dan kelelahan baca — sekaligus melanggar `DESAIN.md` & `design.md` yang mematok `Mono/Meta` minimum **`12px / 18px`**.
- **Error validation text `11px`:** Pesan error `Port 80 is held by httpd.exe` (`19137`) memakai `11px Regular` merah — di bawah standar keterbacaan pesan error desktop (`>= 12px` Medium).

---

## 4. Audit `Component State Matrix` (`19088`) & missing master components

### 4.1 Bedah forensik `Component State Matrix` (`19088`)

Inspeksi `get_node(id: 19088, depth: 5)` dan screenshot visual membongkar bahwa `Component State Matrix` dibangun secara tergesa-gesa tanpa mematuhi satu pun prinsip sistem komponen:

| Sub-grup & Node ID | Temuan brutal (verified via JSON + screenshot) |
| :--- | :--- |
| **Container & Wrapper (`19088`, `19089`, `19090`, `19091`, `19102`, `19111`, `19126`, `19127`, `19140`)** | `19088` terikat `surface/card`, **TETAPI** `19089` (`SM Title`) hardcoded `#0F1729` (menjadi **`1.06:1` tak terbaca di Dark Mode** — 1 dari 2 error HIGH linter Dark!). Lebih parah, **seluruh 7 sub-frame band/kolom (`19090`..`19140`) memiliki hardcoded `fills: ["#FFFFFF"]`**. Jika Page 1 di-switch ke Dark Mode, seluruh isi matrix berubah jadi balok-balok putih menyilaukan di dalam kartu gelap. Selain itu, sisi kanan frame `1440px` menyisakan ~300px ruang putih kosong mati. |
| **Buttons (`19094`, `19096`, `19098`, `19100`)** | 4 `COMPONENT` terpisah (bukan `COMPONENT_SET`), **0 boundVariables**, **0 text styles**, **0 `Label` property**. Tinggi `34px`, padding horizontal `14px` (off-grid 4px!). **`Button/Primary/Focus` (`19098`) GAGAL VISUAL:** memakai `strokeAlign: "outside", strokeWeight: 2, color: #0284C7` dengan `0px` offset, lalu **terpotong atas-bawah oleh `clip: true` pada parent `19093` (`height: 34px`, `padding: 0`)** — di screenshot tampak identik dengan `Default`! Hanya ada varian `Primary CTA`; tidak ada state Hover/Focus/Disabled untuk `Secondary Outline`, `Destructive`, `Ghost`, maupun `Icon-only`. |
| **Toggle Switches (`19105`, `19107`, `19109`)** | 3 `COMPONENT` terpisah, **0 boundVariables** (bahkan `control/knobOff` `VariableID:44` tidak di-bind!). `Toggle/Off` (`19107`) memakai `#F1F5F9` + `#DBE4EE` + knob `#FFFFFF` -> **hantu putih-di-atas-putih (`1.10:1` / `1.28:1`, gagal WCAG 1.4.11)**. `Toggle/Disabled` (`19109`, `opacity: 0.45`) **nyaris hilang total dari layar**. Tidak ada state `Focus` untuk keyboard navigation. |
| **Status Badges (`19114`, `19117`, `19120`, `19122`, `19124`)** | **0 boundVariables**, **0 `Label` property**, **duplikasi liar**: `Badge/Running State` (`19114`, `77×24`, `gap: 6`, unbound) menduplikasi `Badge/Running` (`6`, `81×24`, `gap: 8`, bound) di bagian atas kanvas! Inkonsistensi border: `Warning` & `Error` punya border `1px`, tetapi `Running` & `Info` tidak punya border (melanggar `design.md` Sec 8 yang mewajibkan border `rgba(13,148,136,0.28)` pada Running pill). |
| **Text Inputs (`19130`, `19132`, `19134`, `19138`)** | **0 boundVariables**, **0 `COMPONENT_SET`**, **0 `<label>` di atas input** (melanggar langsung `design.md` Sec 8: *"Visible `<label>` positioned `6px` above the field, never placeholder-only"*). `Input/Default` (`19130`) memakai border `#0F1729` `10%` (`1.23:1` gagal SC 1.4.11). `Input/Focus` (`19132`) mengetik karakter pipe `|` hardcoded di teks `billing.test|` dan memakai inside stroke `2px` tanpa focus halo. `Input/Error` (`19134`) menghilangkan alert icon di samping teks error `11px` (`19137`). `Input/Disabled` (`19138`) memakai `opacity: 0.55` mentah. |
| **Toasts (`19143`, `19146`)** | **KONTRAK PALSU:** Header `19141` bertuliskan **`Toasts & Actionable Feedback (Success · Undo 5s · Error)`**, tetapi **`Toast/Error` TIDAK ADA!** Hanya ada 2 komponen (`Toast/Success` & `Toast/Undo`), keduanya **0 boundVariables**, tanpa tombol close (`×`), tanpa elevasi shadow, dan padding horizontal `14px` (off-grid). |

### 4.2 Fakta 0% component reuse di konten & jurang masif Missing Master Components vs 64 layar

Berdasarkan audit lintas halaman (termasuk temuan Cluster 2A), **0% komponen kontrol UI dari `Component State Matrix` (`19088`) benar-benar di-instansiasi di dalam area konten 64 layar (`02 Desktop UI`)**. Seluruh tombol, input, toggle, badge, dan toast di 64 layar digambar ulang secara manual sebagai frame lepas — itulah penyebab ledakan `token.hardcoded-color: 179`, `color.border-opacity: 285`, dan `layout.no-auto-layout: 171`.

Selain itu, untuk aplikasi workstation sekompleks 64 layar (15 destinasi, multi-DB clustering, Remote SSH/SFTP, 32-tool Toolbox, MCP Hub), Page 1 **sama sekali tidak memiliki master komponen** untuk 15 pola UI kritikal berikut:

| Kategori komponen hilang | Dipakai di layar (contoh) | Risiko jika tidak punya master di Page 1 |
| :--- | :--- | :--- |
| **1. Modal Dialog + Scrim + Footer Actions** | `26`, `41`, `42`, `43`, `53`, `60` | Lebar, radius, padding, scrim opacity (`0.35` vs `0.50` vs `0.52`), dan urutan tombol Cancel/CTA menyimpang antar modal. |
| **2. Slide-Over / Bottom Drawer Chrome** | `05`, `06`, `46`, `62`–`64` | Header drawer, close/fold trigger, dan z-elevation tidak seragam. |
| **3. Data Table (Header, Row, Selected, Hover, Action Cell)** | `01`, `12`, `17`, `18`, `50`–`52`, `56`, `58`, `59` | Tinggi baris, padding horizontal rail, dan ukuran icon button (`28×28`) drifting antar layar. |
| **4. Underline Tabs & Segmented Switch** | `12`, `14`, `15`, `17`, `18`, `22`, `24`, `32`–`36`, `56`–`59` | Indikator aktif `2px`, spacing antar tab, dan recessed track dark well tidak terstandarisasi. |
| **5. Select / Dropdown & Search Input** | `09`, `11`, `12`, `14`, `15`, `24`, `62` | Tidak ada chevron spec, menu popover elevation, atau clear button (`×`) untuk search bar. |
| **6. Inline Alert / Conflict / Safety Guard Banner** | `04`, `44`, `45`, `50`, `56`, `59` | Banner amber (Port Conflict), crimson (Production Guard / Error), dan info (SSH Anti-Lockout) digambar ad-hoc. |
| **7. Empty State & Filtered-Empty Card** | `04`, `16`, `45` | Tidak ada template tunggal untuk 7-State Matrix (First-Run vs Empty vs Filtered-Empty). |
| **8. Zero-CLS Skeleton Shimmer Primitives** | `45` | Tidak ada token warna shimmer (`#E6EEF7` / `#1E232C`) maupun blok standar row/card. |
| **9. Hybrid Dark Code Well Wrapper** | `05`, `06`, `14`, `15`, `22`, `26`, `33`, `34`, `57`, `60`, `64` | Pola unggulan di 12 layar tidak punya 1 pun master frame (header `#111317` + well `#14171C` + line numbers). |
| **10. Card Container (`Default`, `Selected`, `Interactive`, `Sub-rail`)** | Seluruh 64 layar | Border, radius (`12px` vs `8px`), header band `44px`, dan shadow Light Mode tidak terkunci di master. |
| **11. Button Variants lengkap (`Size=sm|md`, `Secondary`, `Ghost`, `IconOnly`)** | Seluruh 64 layar | Saat ini beredar **3 tinggi tombol berbeda (`28px` di PageHeader, `34px` di State Matrix, `38px` di `Button/Outline` `11`)** dan **2 radius (`6px` vs `8px`)** tanpa skala ukuran. |
| **12. Checkbox, Radio Card & Slider** | `19`, `20`, `21`, `37`, `38`–`40`, `53`, `63` | Onboarding radio-cards dan slider kualitas Image Studio (`63`) tidak punya master. |
| **13. Tooltip & Keyboard Shortcut (`Kbd`) Master** | `02`, `46`, `App/PageHeader`, `Nav/Sidebar` | `IconRail` wajib tooltip aksesibel, tetapi belum ada komponen Tooltip sama sekali. |
| **14. Breadcrumb Trail (`<- Parent / Child`)** | `10`, `22`, `44`, `47` | Tidak ada varian breadcrumb di `App/PageHeader`. |
| **15. Context / Overflow Menu Popover** | `01`, `09`, `12`, `17` | Tidak ada spesifikasi item height, divider, dan destructive menu item. |

---

## 5. Audit App Shell masters & atomic masters (`32`, `104`, `215`, `24`, `25`, `3`, `6`–`13`)

Setiap master diinspeksi langsung melalui `screenshot(maxSize: 1024)` dan `get_node`.

### 5.1 `App/Titlebar` (`32`, `1440×40px`, `COMPONENT`)
- **DEFECT KRITIS P0 — Logo brand terpotong permanen (`Logo/StackedTerminalNode` `34`):** Frame `34` berukuran `16×16px` dengan `clip: true`. Di dalamnya: `Stack Bar Top` (`35`) berada di `y: 2, h: 14`; `Stack Bar Mid` (`36`) di **`y: 15, h: 5`** (80% terpotong keluar batas bawah `y=16`); dan `Stack Bar Bot` (`37`) di **`y: 23, h: 5`** (**100% terpotong dan tak terlihat sama sekali**!). Secara visual di screenshot `32`, logo MyEnv tampil cacat sebagai belah ketupat biru dengan dua titik garis terputus di bawahnya.
- **Drift Wordmark (`38`–`40`):** `Wordmark My` (`39`) & `Wordmark Env` (`40`) memakai `fontWeight: 600` (SemiBold) dan `letterSpacing: 0%`, melanggar `DESAIN.md` & `design.md` (`fontWeight: 800` ExtraBold, `-0.02em`). *(Catatan positif: `Wordmark Env` memakai `VariableID:12` `#0369A1` yang lolos AA, lebih baik dari spesifikasi `#0284C7` yang gagal AA).*
- **Ikon & affordance cacat pada `Language Switcher` (`44`):** `Globe Icon` (`45`) secara harfiah hanya sebuah `ELLIPSE` kosong `12×12px` tanpa garis meridian/ekuator (terlihat seperti huruf `O` di screenshot), dan **tidak ada chevron dropdown** di kanan teks `English` (bertentangan dengan `design.md` Sec 7).
- **Pelanggaran Fitts's Law pada Windows Caption Controls (`50`–`56`):** `Win Minimize` (`51`), `Win Maximize` (`53`), dan `Win Close` (`55`) hanya berukuran **`24×24px`** dengan `paddingRight: 16px` pada `App/Titlebar`. Standar desktop Windows 11 menuntut tombol caption menempel penuh ke tepi kanan atas (`46×32px` atau `46×40px`, `paddingRight: 0`) agar kursor bisa dilempar ke sudut kanan atas layar untuk menutup jendela. `Titlebar/ThemeToggle` (`47`) juga terlalu kecil (`24×24px`).
- **0 `componentPropertyDefinitions` & 0 varian:** Tidak ada varian untuk `Portable` badge, state `Dark` (`Sun` icon vs `Moon` icon `48`), maupun narrow viewport (`< 1080px`).

### 5.2 `App/PageHeader` (`104`, `COMPONENT_SET`: `Sidebar=Expanded` `57` & `Sidebar=Collapsed` `80`)
- **DEFECT UX & A11Y P0 — Nested interactive control pada `Btn Master Stack` (`18633`):** `18633` adalah tombol `28px` dengan interaksi prototype `onClick -> navigate(4565)` (`08 Startup Groups`), tetapi di dalamnya bersarang `Master Switch On` (`18636`, toggle ON/OFF `24×14px`). Secara HTML/WCAG, meletakkan switch interaktif di dalam tombol navigasi adalah **anti-pattern ilegal (`<button>` di dalam `<button>`)** dan membingungkan pengguna: apakah mengklik area pill menyalakan/mematikan stack atau berpindah halaman? Selain itu, switch mini `24×14px` ini digambar ad-hoc (tidak memakai master `Toggle/*` `36×20px`).
- **Off-grid spacing & off-scale radius:**
  - `18633` (`Btn Master Stack`, dan kembarannya `18798` di varian Collapsed): `gap: 6.0`, `paddingLeft: 10.0` (off-grid 4px).
  - `18636` (`Master Switch On`, dan `18801`): `padding: [0, 2, 0, 2]` (off-grid 4px).
  - `74` & `78` (`Kbd Chip Terminal` & `Toolbox`): **`cornerRadius: 4.0`** (melanggar skala `6px` di `design.md` Sec 5.2) dengan teks **`JetBrains Mono 11px`** (`lineHeight: 14`).
- **Plague `#D9D9D9` di ikon toolbar:** `Icon/Reload` (`1702`, `1703`), `Icon/Terminal` (`1717`), dan `Icon/Toolbox` (`1727`) seluruhnya menyisakan `fills: [{"color": "#D9D9D9"}]` di balik stroke!
- **Keterbatasan arsitektur komponen:** Hanya memiliki 2 varian fixed-width (`1220px` dan `1376px`). **Tidak ada varian** untuk:
  1. `Breadcrumb` drill-down (`<- Sites / shop.test`, `<- Services / PHP`),
  2. `Stack=Blocked` (amber OFF state untuk layar `04`),
  3. `Viewport=Narrow` (`< 1024px`: sembunyikan `kbd` chips & collapse `Reload` ke icon-only),
  4. **0 `componentPropertyDefinitions`** (bahkan `Title` bukan text property!).
- **Tinggi tombol inkonsisten:** Tombol toolbar `28px` + `cornerRadius: 6px`, berbeda dari `Button/Outline` (`11`, `38px` + `8px`) dan `Button/Primary/*` (`34px` + `8px`).

### 5.3 `Nav/Sidebar` (`215`, `COMPONENT_SET`: `State=Expanded` `105` & `State=IconRail` `189`)
- **Ikon navigasi menyimpang dari Lucide & ambigu secara visual (terlihat jelas di screenshot `215`):**
  - `Sites` (`121`/`1439`): hanya lingkaran dengan 1 garis horizontal tengah (terlihat seperti tanda dilarang masuk / minus, bukan Globe).
  - `Settings` (bottom pinned): hanya titik di dalam lingkaran (`⊙`, target/bullseye), **bukan ikon Gear/Cog** — padahal `Icon/Reapply` (`1680`) di `App/PageHeader` justru memakai ikon Gear! Pengguna akan mengira tombol `Re-apply` adalah Settings!
  - `Tools` (`142`/`1481`): tampak seperti pensil/stik diagonal, bukan Wrench.
  - `Dumps` (`152`/`1501`): ikon heartbeat/Activity (konotasi monitoring/uptime, bukan debug payload inspector).
- **Garis pemisah grup tak terlihat & auto-named di `IconRail` (`189`):** `Line 1` (`1453`), `Line 2` (`1490`), dan `Line 3` (`1523`) memicu temuan linter `naming.auto` dan menggunakan `#DBE4EE` di atas `#EEF3F9` (**kontras `1.15:1` — praktis hilang di screenshot**).
- **Optical off-center pada item aktif `IconRail` (`191` `Rail/Dashboard Active`):** Garis vertikal aksen `2px` (`192`) ditaruh di dalam auto-layout horizontal (`gap: 4`, `mainAlign: center`), sehingga mendorong ikon Dashboard ke kanan dan membuat ikon terlihat tidak simetris di dalam tile `36×36px`.
- **Collapsed `StackHealthPill` (`208`) terlalu kriptik:** Hanya menampilkan kotak putih kosong dengan 1 titik hijau di tengah tanpa count badge atau indikator hover/tooltip.
- **0 `componentPropertyDefinitions` & rigiditas:** Tidak ada properti `ActiveDestination` (memaksa setiap layar melakukan override manual pada active state), fixed `height: 860px`, dan tidak ada varian `< 768px` slide-over sheet.

### 5.4 `Button/SidebarToggle` (`24`), `Widget/StackHealthPill` (`25`), `Library Header` (`3`) & Atomic Masters (`6`, `9`, `11`, `13`)
- **`Button/SidebarToggle` (`24`):** Pada `State=Expand` (`19`), vektor `Panel Open Chevron` (`1643`) memiliki **fill liar `#D9D9D9`** yang terlihat sebagai segitiga abu-abu cacat di dalam tanda `>` pada screenshot `[6,9,11,13,24,25]`. Tidak ada state Hover/Focus, ukuran `28×28px`, `cornerRadius: 5` pada wrapper `COMPONENT_SET`.
- **`Widget/StackHealthPill` (`25`):** `Meta Line` (`30`) memakai `JetBrains Mono 11px` (terlalu kecil); `Daemon Label` (`29`) memakai `Geist 12px` tanpa Text Style; **0 varian** untuk kondisi kritis operasional (`UAC On-Demand`, `Helper Disconnected` degraded banner/pill, `MCP Off`, `0 running`) dan **0 `componentPropertyDefinitions`**.
- **`Library Header` (`3`):** Lebar `1280px` (tidak sejajar dengan `1440px` di bawahnya); subtitle (`5`) memuat **3 klaim yang terbukti salah** (*"4px grid · 38 SVG VendorTile Masters · Full State Matrix"*).
- **`Badge/Running` (`6`), `Chip/Mono` (`9`), `Button/Outline` (`11`), `Button/Destructive` (`13`):**
  - `6` terduplikasi oleh `19114` dan tanpa `Label` property serta tanpa border teal `28%`.
  - `11` (`Button/Outline`) terikat `border/strong` (`#0F17291A` = **`1.23:1` gagal WCAG 1.4.11**) dan tingginya `38px` (tidak konsisten dengan `34px` Primary CTA dan `28px` Header button).
  - `13` (`Button/Destructive`) terikat `status/errorBorder` (`#DC26262E`, `18%` = `1.29:1` lemah) dan hanya punya 1 state Default (tanpa Hover/Focus/Disabled).

---

## 6. Audit `VendorTile Master Library` (`19149` — 38 masters)

Inspeksi visual (`screenshot`) dan struktur node (`get_node(id: 19149, depth: 3)`) mengungkap bahwa perpustakaan 38 ikon vendor ini adalah **sumber terbesar utang maintenance dan polusi linter** di seluruh dokumen:

1. **Klaim "38 Pure-SVG Brand Masters (tanpa monogram teks)" PALSU:**
   - **`VendorTile/PHP` (`19158`)** berisi node `19160` (`Row PHP Mark`) bertipe **`TEXT`** (`characters: "php"`, `Geist SemiBold 11px`) di dalam ellipse `#4F5B93`. Karena font `Geist` missing, teks `php` terlihat sempit dan terdistorsi di ukuran `32×32px`.
2. **Plague fill `#D9D9D9` pada ~20 dari 38 VendorTile:**
   - Vektor stroked yang lupa dikosongkan fill-nya (menyisakan solid `#D9D9D9`) ditemukan pada: `Laravel` (`19181`), `WordPress` (`19184`), `NextJS` (`19187`), `Apache` (`19193`), `Caddy` (`19195`), `FrankenPHP` (`19200`), `Meilisearch` (`19202`), `Podman` (`19205`), `Frpc` (`19209`), **`DNS` (`19211`, `19212` — bola dunia terisi abu-abu pekat di screenshot!)**, `Proxy` (`19214`), `LocalCA` (`19217`), `Composer` (`19220`), `Claude` (`19222`), `Antigravity` (`19224`), `Cursor` (`19227`), **`Codex` (`19229` — heksagon terisi abu-abu pekat di screenshot!)**, `OpenCode` (`19234`), `LlamaCpp` (`19241`), dan `CLIProxy` (`19244`). Di Dark Mode (`#1E232C`), poligon `#D9D9D9` ini langsung merusak estetika ikon secara brutal.
3. **Kegagalan legibilitas visual di `32×32px` (hasil inspeksi screenshot `19149`):**
   - **Nyaris tak dikenali sebagai merek resminya:** `MySQL` (`19161`: hanya lingkaran biru + 1 busur oranye, tidak mirip lumba-lumba), `PostgreSQL` (`19164`: lingkaran biru + lekukan seperti angka `9`/`?`, tidak mirip gajah Slonik), `NodeJS` (`19174`: heksagon hijau dengan 1 garis vertikal putih `|`, tampak seperti tombol power/angka 1), `Composer` (`19218`: kotak kubus oranye generik), `Podman` (`19203`: kubus ungu generik), `Caddy` (`19194`: gembok biru generik), `FrankenPHP` (`19198`: heksagon abu + petir), `Mailpit` (`19171`: amplop biru generik), `SQLServer` (`22167`: silinder DB merah generik).
   - **Cukup terbaca:** `Nginx`, `Redis`, `MongoDB`, `Laravel` (setelah `#D9D9D9` dibuang), `WordPress`, `NextJS`, `Vite`, `ClickHouse`, `Neo4j`, `Qdrant`, `Claude`, `Gemini`.
4. **Hardcoded brand colors menghancurkan kontras Dark Mode & meledakkan linter (`48` warna aksen):**
   - Seluruh 38 tile mengikat container ke `surface/subtle` (`#F1F5F9` Light / **`#1E232C` Dark**) + `border/subtle`, **BUKAN** ke 12 token `vendor/*Bg` / `vendor/*Ink` (`VariableID:30..41`).
   - Akibatnya, di Dark Mode (`#1E232C`, `L = 0.017`), minimal **8 brand tile GAGAL kontras grafis `3.0:1`**: `Podman` (`#892CA0`, **`2.19:1`**), `Gemini` (`#6D28D9`, **`2.21:1`**), `PHP` (`#4F5B93`, **`2.43:1`**), `OpenCode` & `CLIProxy` (`#4F46E5`, **`2.49:1`**), `PostgreSQL` (`#336791`, **`2.60:1`**), `MariaDB` (`#007680`, **`2.91:1`**), dan `MySQL` (`#00758F`, **`2.94:1`**).
   - `design.audit(strict)` mencatat **`48` warna aksen** di Page 1 hampir seluruhnya berasal dari 30+ hex hardcoded di `VendorTile/*` ditambah warna unbound di `Component State Matrix`.
5. **Kerusakan Dark Mode & buruknya tata letak dokumentasi di `19149`:**
   - `VT Header` (`19150`) hardcoded `#0F1729` -> **`1.06:1` tak terlihat di Dark Mode** (error HIGH kedua linter Dark!).
   - Row 1–4 (`19151`–`19154`) hardcoded `fills: ["#FFFFFF"]`, sementara Row 5 (`22163`) transparan -> menghasilkan **4 pita putih menyilaukan** di dalam kartu gelap saat Dark Mode.
   - **Nol label nama** pada ke-38 tile, baris tidak rata (8, 8, 7, 9, 6), 70% ruang kanan terbuang kosong, dan **tidak ada preview Dark Mode** untuk memverifikasi kontras ikon di atas `#1E232C`.
6. **Maintenance liability di produksi:** Menggambar ulang 38 logo merek pihak ketiga secara manual dengan primitive vector di FigCraft (dengan hasil separuhnya generik/salah) adalah beban pemeliharaan tinggi. Untuk produksi React/Tauri, tim frontend wajib menggunakan SVG resmi terkurasi (`simple-icons` / resmi brand kit yang di-audit kontras Dark Mode-nya, disatukan dalam `<VendorIcon name="..." size={32|40} />`), bukan mengekspor vektor rusak dari `19149`.

---

## 7. Bedah jujur automated linter (`design.audit`) & blind spot

Perbandingan jujur antara klaim [design/README.md](file:///d:/Projects/MyEnv/design/README.md#L32) vs bukti aktual `design.audit` lintas 4 preset:

| Preset & mode | Skor aktual | Temuan | Kebenaran di balik angka (Red-Team breakdown) |
| :--- | :---: | :---: | :--- |
| **`accessibility` (Light, `document`)** | `100.0` *(Palsu aman!)* | `0` *(12,284 nodes)* | **BLIND SPOT MASIF:** **`framesUnmeasured: 2,939`** (`reason: "measure-cap"`, `rule: "layout.clipped"`). Hampir 3.000 frame — termasuk logo `34` yang terpotong dan `Focus ring` `19098` yang terpotong — lolos tak terukur! Selain itu, linter a11y hanya memeriksa kontras **teks** (`SC 1.4.3`), **tidak menangkap kegagalan kontras non-teks (`SC 1.4.11`)** seperti `Toggle/Off` (`1.10:1`) dan `border/strong` (`1.23:1`). |
| **`accessibility` (Dark, `document`)** | **`90.0`** | **2 HIGH** | **MEMBANTAH `design/README.md` (`100.0/100`)!** Kedua temuan HIGH (`1.06:1`, `#0F1729` on `#191D24`) berada persis di Page 1: `19089` (`Component State Matrix / SM Title`) dan `19150` (`VendorTile Master Library / VT Header`). Keduanya akibat lupa bind `text/primary` (`VariableID:9`). *(Catatan: jika seluruh sub-frame putih `#FFFFFF` di `19088` dan `19151–19154` dihapus, banyak teks gelap unbound di dalam `19088` seperti `B Lbl`, `T Lbl`, `TT1`, `TT2` akan ikut meledak gagal kontras Dark!)* |
| **`recommended` (`document`)** | **`0.0`** | **502** (`28` med, `474` low) | Skor nol mutlak karena akumulasi utang sistemik: **`color.border-opacity: 285`** (penggunaan border alpha super-tipis / `border/strong` 10%), **`token.hardcoded-color: 179`** (18/18 komponen di `19088`, `#D9D9D9` fills, hex VendorTile, konten 64 layar), **`spacing.off-grid: 27`** (`18633`/`18798` `gap: 6, paddingLeft: 10`, `18636`/`18801` `padding: 2`, `18808`/`18948` `gap: 10`, plus `gap: 10/28` & `padding: 14` di `19088`), **`naming.auto: 5`** (termasuk `Line 1/2/3` pada `1453/1490/1523` di `Nav/Sidebar`), **`radius.off-scale: 3`** (`cornerRadius: 5` bawaan wrapper `COMPONENT_SET` pada `24`, `104`, `215` — *false-positive minor dari wrapper FigCraft, bukan produk*), **`icon.emoji: 2`**, dan **`type.sizes: 1`** (7 ukuran: `11, 12, 13, 14, 15, 16, 20`). |
| **`strict` (`document`)** | **`0.0`** | **674** (`29` med, `645` low) | Menambahkan **`layout.no-auto-layout: 171`** (frame/ikon tanpa auto-layout) dan **`color.accents: 1` (`48` warna aksen di Page 1)** akibat 30+ warna brand hardcoded di `VendorTile/*` + hex unbound di `19088`. |

**Kesimpulan audit linter:** Menjalankan `design.assert(preset: "accessibility", minScore: 100)` hanya pada Light Mode lalu mengklaim "100/100 Light & Dark" adalah **verification theater**. Gate kualitas yang valid wajib: (1) berjalan pada Light **dan** Dark, (2) menetapkan `allowSkipped: false` dengan scope per-page / `limit` tinggi agar `framesUnmeasured == 0`, (3) memverifikasi WCAG 1.4.11 non-text contrast secara manual/otomatis, dan (4) membereskan `recommended` minimal `>= 85/100` (0 medium findings).

---

## 8. Rekomendasi aksi konkret berprioritas (`P0` / `P1` / `P2`)

### Prioritas `P0` — Blocker wajib selesai sebelum handoff engineering

1. **Perbaiki seluruh kegagalan WCAG 2.2 AA & SC 1.4.11 (Text & Non-Text Contrast):**
   - Bind `VariableID:9` (`text/primary`) pada `19089` (`SM Title`) & `19150` (`VT Header`), lalu hapus seluruh hardcoded `fills: ["#FFFFFF"]` pada wrapper `19090`, `19091`, `19102`, `19111`, `19126`, `19127`, `19140`, dan `19151`–`19154`.
   - Rombak **`border/strong` (`VariableID:8`)** agar benar-benar lebih tegas dari `border/subtle` dan lulus **SC 1.4.11 (`>= 3.0:1`)** pada kontrol interaktif: gunakan **`#8A99AD`** di Light (`2.85:1`–`3.0:1`, atau **`#7B8B9E` = `3.46:1`**) dan **`#525D6F`** (`rgba(255,255,255,0.28)` = **`3.08:1`** atas `#191D24`) di Dark.
   - Tambah token **`control/trackOff`**: Light **`#8C9BAE`** (`2.8:1` + border `#64748B` `4.76:1`) atau solid **`#7B8B9E`** (`3.46:1` atas `#FFFFFF`) dengan knob `#FFFFFF` (`3.46:1` atas track!), dan Dark **`#3A4352`** + border `#64748B` (`3.2:1`) dengan `control/knobOff` `#CBD5E1`. Perbarui `Toggle/Off` (`19107`) & `Toggle/Disabled` (`19109`).
   - Perbaiki `Button/Primary/Focus` (`19098`): hilangkan `clip: true` pada `19093` (atau tambah padding `4px`), dan buat focus ring dengan **`2px` offset** nyata (double ring / drop-shadow `0 0 0 2px #FFFFFF, 0 0 0 4px #0284C7` di Light; `#191D24` + `#58A6FF` di Dark).
2. **Perbaiki logo brand cacat (`34`) & bersihkan plague `#D9D9D9` pada 25+ vektor:**
   - Perbaiki koordinat Y `Logo/StackedTerminalNode` (`34`) agar `Stack Bar Top` (`35`), `Mid` (`36`), dan `Bot` (`37`) seluruhnya muat simetris di dalam `16×16px` (`y=2..14`).
   - Hapus `fills: ["#D9D9D9"]` dari **semua ~25 vektor stroked** (`1643`, `1702`, `1703`, `1717`, `1727`, dan 20 layer di `VendorTile/*`: `19181`..`19244`).
   - Ganti `VendorTile/PHP` (`19160`) dari node `TEXT` menjadi kurva SVG vektor murni (atau gunakan official SVG mark).
3. **Pisahkan nested interactive control di `App/PageHeader` (`18633` / `18798`):**
   - Pisahkan `Btn Master Stack` menjadi **split control** sejajar: tombol kiri (`● Laravel Core` -> membuka `08 Startup Groups` / popover pilih grup) + tombol kanan terpisah (`<button role="switch">` ON/OFF dengan ukuran hit target minimal `28px` tinggi dan `Toggle` terstandarisasi).
4. **Instal font `Geist` & `JetBrains Mono` secara lokal + rescan (`text.rescanFonts`):**
   - Wajib terpasang sebelum audit layout/truncation berikutnya dijalankan agar seluruh `5,991` layer diukur dengan metrik font asli, bukan fallback.
5. **Rekonsiliasi Single Source of Truth dokumentasi (`docs/DESAIN.md`, `design.md`, `design/README.md`):**
   - Bersihkan 100% sisa hex Obsidian (`#070A0C`, `#0D1317`, `#0F161B`, `#162028`, `#38BDF8`, `#2DD4AA`, `#EAF0F6`, `#8B98A5`, `#07131A`) dari `docs/DESAIN.md` dan `design.md`.
   - Koreksi klaim WCAG salah (`#FFFFFF` on `#0284C7` = `4.09:1` FAIL, bukan `4.6:1`) di `docs/DESAIN.md` Sec 2.3.
   - Koreksi klaim `100.0/100` di `design/README.md` hingga gate Dark Mode & zero-unmeasured-frames benar-benar terverifikasi.

### Prioritas `P1` — Rekonstruksi arsitektur komponen & token (wajib sebelum scale ke kode)

1. **Konversi `Component State Matrix` (`19088`) menjadi `COMPONENT_SET` nyata terikat variabel 100%:**
   - Gabungkan menjadi `COMPONENT_SET`: `Button` (`Variant=Primary|Secondary|Destructive|Ghost|Icon`, `Size=sm(28)|md(34)`, `State=Default|Hover|Focus|Disabled`), `Toggle` (`State=On|Off|Focus|Disabled`), `Badge` (`Tone=Running|Warning|Error|Info|Neutral`, hapus duplikasi `6` vs `19114`), `Input` (`State=Default|Focus|Error|Disabled`, wajib ada `<label>` `6px` di atas & alert icon di pesan error `12px`), dan `Toast` (`Tone=Success|Undo|Error`, tambah **`Toast/Error`** yang hilang + tombol close `×` + Effect Style elevasi).
   - Bind 100% warna ke `MyEnv Tokens` dan tambahkan `componentPropertyDefinitions` (`Label`, `ShowIcon`, `ErrorText`, dll.).
2. **Lengkapi token non-warna, token warna hilang, & `codeSyntax`:**
   - Tambahkan variabel `number` untuk Spacing (`4, 8, 12, 16, 20, 24, 32`) & Radius (`6, 8, 12, 9999`), Effect Styles (`Shadow/CardLight`, `Shadow/OverlayLight`), dan token warna hilang (`brand/accentHover`, `brand/border`, `status/runningBorder`, `status/infoBg`, `status/favorite`, `focus/ring`, `control/trackOff`).
   - Putuskan nasib **12 dead `vendor/*` tokens (`VariableID:30..41`)**: hapus jika VendorTile tetap multi-color di atas `surface/subtle` (lalu buat varian warna adaptif Light/Dark untuk 8 vendor yang gagal kontras `3.0:1` di Dark Mode), **ATAU** benar-benar bind ke `VendorTile/*` agar bebas dari 48 warna aksen liar.
   - Tambahkan `codeSyntax.WEB` (CSS custom properties `--bg-*` / Tailwind v4 `@theme`) pada seluruh variabel.
3. **Lengkapi skala Text Styles & eliminasi `11px` mono:**
   - Tambahkan Text Style yang hilang: `Title/Header` (`16px/24px` SemiBold `-0.01em`), `Body/Prose` (`14px/22px`), `Label/ControlSm` (`12px/16px` Medium), dan tanamkan `tnum: true, liga: false` pada `S:5 Mono/Meta`.
   - Naikkan `Meta Line` (`30`), `Version Pill` (`43`), dan `kbd` chips (`75`/`79`) dari `11px` ke `12px` (atau tetapkan pengecualian terdokumentasi khusus `kbd` chip `11px` saja, bukan status operasional `StackHealthPill`).
4. **Upgrade App Shell Masters (`32`, `104`, `215`, `25`):**
   - `App/Titlebar` (`32`): perbaiki `Globe Icon` (`45`) dengan meridian + tambah chevron dropdown; ubah window controls (`50`) ke `40×40px` flush kanan (`paddingRight: 0`); naikkan `ThemeToggle` (`47`) ke `28×28px`; tambah varian `Theme=Light|Dark` & `Portable=True|False`.
   - `App/PageHeader` (`104`): tambah varian `Mode=Title|Breadcrumb`, `Stack=Running|Blocked`, `Density=Default|Narrow(<1024px)`; perbaiki `gap: 6` -> `8`, `paddingLeft: 10` -> `8/12`, `kbd` radius `4` -> `6`.
   - `Nav/Sidebar` (`215`): ganti ikon `Sites` (Globe asli), `Settings` (Gear asli), `Tools` (Wrench asli); ganti nama `Line 1/2/3` (`1453/1490/1523`) menjadi `Divider/Stack|Debug|Automation` dan naikkan kontrasnya (`border/strong`); perbaiki centering ikon di `Rail/Dashboard Active` (`191`) dengan menempelkan bar aksen `2px` secara `absolute` di tepi kiri `x=0`.
   - `Widget/StackHealthPill` (`25`): tambah varian `Helper=DaemonActive|UACMode|Degraded` & `MCP=On|Off`.
5. **Bangun 10 Master Komponen inti yang hilang untuk 64 layar:**
   - Prioritas utama: `Modal/Dialog`, `Drawer/SlideOver`, `Table/Row`, `Tabs/Underline`, `Tabs/Segmented`, `Banner/Alert` (`Warning|Error|Info`), `Card/Surface`, `CodeWell/Dark`, `State/Empty`, dan `Tooltip`.

### Prioritas `P2` — Polish, governance & dokumentasi kanvas Page 1

1. **Rombak visual `Token Matrix` (`18808`/`18948`) & `VendorTile Master Library` (`19149`):**
   - Tampilkan **nama token penuh, nilai Hex/RGBA, dan rasio kontras WCAG** pada tiap baris swatch; ubah `gap: 10` -> `8` atau `12`.
   - Beri label nama di bawah tiap `VendorTile/*`, rapikan dalam grid seragam (mis. 8 kolom), dan tambahkan blok **Dark Mode Preview** berdampingan untuk memvalidasi legibilitas 38 ikon secara visual.
   - Samakan lebar `Library Header` (`3`) dari `1280px` menjadi `1440px` agar sejajar grid kanvas Page 1.
2. **Ganti 38 vektor manual dengan pipeline SVG resmi untuk produksi:**
   - Ganti glyph generik/salah (`MySQL`, `PostgreSQL`, `NodeJS`, `PHP`, `Composer`, `Podman`, `Caddy`, `SQLServer`) dengan aset SVG resmi (`simple-icons` / official brand SVG) yang telah diaudit kontrasnya pada Light (`#F1F5F9`) & Dark (`#1E232C`).
3. **Tetapkan CI Quality Gate non-palsu:**
   - Jalankan `design.assert(preset: "accessibility", modes: {"MyEnv Tokens": "Light"}, failOn: "high", minScore: 100)` **dan** mode `"Dark"` per halaman (sehingga `framesUnmeasured == 0`), plus `design.audit(preset: "recommended")` dengan target **0 medium findings** dan **`token.hardcoded-color == 0`** pada Page 1.
