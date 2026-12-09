# UI/UX & Design System Specification — MyEnv

**Versi Dokumen:** 1.5 (Recovery Sprint Frontend & Design Contract Sync)  
**Tanggal:** 9 Desember 2026  
**Referensi Visual & UX:** Estetika precision workstation EnvKit × Power Widgets & orkestrasi FlyEnv v4.21.1  
**Identitas Brand MyEnv:** Architectural Light Mode (default) & Neutral Graphite Dark Mode dengan aksen **Electric Cyan / Calibrated Sky Blue** (`#0284C7` non-text & `#0369A1` CTA/teks Light · `#58A6FF` aksen/teks & `#388BFD` CTA Dark)  
**Sumber Kebenaran Tunggal (SSOT):** [design/tokens.css](../design/tokens.css) (Tailwind CSS v4 `@theme inline` + Light/Dark + `[data-well-theme="dark"]` + RTL BiDi) · [design/MyEnv-UI.figcraft](../design/MyEnv-UI.figcraft) (`01 Tokens & Components` + Pruned v1.0 Desktop UI) · [docs/USER_FLOW.md](USER_FLOW.md) (v1.3) · [design.md](../design.md) (v1.5)

---

## 1. Arah desain & identitas brand MyEnv

### 1.1 Filosofi desain (*Precision Dev-Tool Craft*)
Antarmuka MyEnv dirancang agar terasa seperti *precision engineering workstation* yang tenang, cepat, dan hemat sumber daya, bukan panel kontrol web yang bising:
1. **Ketenangan visual siang hari & malam hari:** Default **Architectural Light Mode** berlatar kanvas es bersih (`#F4F8FC`) dipadukan dengan **Neutral Graphite Dark Mode** (`#0F1217` / `#14171C` / `#191D24`) — seluruh palet Obsidian lama telah dihapus permanen di v1.5. Hierarki dibentuk lewat hairline `1px`, skala radius 4 tingkat, tipografi tabular untuk angka teknis, dan kontras WCAG 2.2 AA yang terverifikasi matematis.
2. **Bebas elemen komersial pihak ketiga:** Seluruh widget donasi/review seperti *"Support EnvKit"* atau *"Review us"* dihilangkan permanen dan diganti dengan indikator operasional nyata milik MyEnv (*Stack Health & Helper Status Pill*).
3. **Kedalaman kontrol yang patuh anggaran NFR (`< 25 MB` installer · `< 120 MB` idle RAM · `< 1.5s` cold start):** Menyisipkan komponen power-user tanpa merusak performa — yaitu **Dual-Mode Config Editor berbasis CodeMirror 6** (Raw + Visual Form dengan lossless CST span-patcher), **Embedded PTY Terminal**, **Classic Native OS Tray Menu** default (plus opsi on-demand `320×480` Modern Tray Popover), **Startup Groups**, **Sidebar Collapsible (`10` destinasi utama)**, dan **Lean 10-Tool Developer Toolbox Drawer** berbasis **Zustand state store** (tanpa `keep-mounted` DOM).

### 1.2 Konsep logo & wordmark MyEnv
* **Simbol Mark ("Stacked Terminal Node"):** Ikon vektor SVG murni (`16×16px` tanpa clipping di koordinat `y=2..14`, `fill="currentColor"` / aksen `#0284C7` Light & `#58A6FF` Dark, ink `#0F1729` Light & `#ECEFF4` Dark) berbentuk bilah tumpukan (*stack layers*) berpadu dengan sudut terminal `>_` yang membentuk monogram **M/E** minimalis. Tersedia varian Light, Dark, Tray Idle, dan Tray Active (titik indikator status statis).
* **Wordmark:** Teks `MyEnv` menggunakan font self-hosted `.woff2` `Geist` (fallback `'Segoe UI', system-ui, sans-serif`) bobot `800`, `letter-spacing: -0.02em`, dengan `My` memakai `--text-primary` (`#0F1729` Light / `#ECEFF4` Dark) dan `Env` memakai `--brand-primary-text` (`#0369A1` Light — lulus AA `5.93:1` / `#58A6FF` Dark — lulus AAA `7.15:1`).

---

## 2. Design tokens 3-layer (`design/tokens.css`, Tailwind v4 & FigCraft Page 01 Parity)

Seluruh token warna, elevasi, tipografi, radius, chrome Tauri v2, dan aturan BiDi/RTL dikunci dalam berkas sumber kebenaran tunggal **[design/tokens.css](../design/tokens.css)** dengan paritas hex 100.00% terhadap `MyEnv Tokens` pada Page `01 Tokens & Components` di [design/MyEnv-UI.figcraft](../design/MyEnv-UI.figcraft).

### 2.1 Primitive tokens (bebas palet Obsidian lama)
```css
:root {
  /* Architectural Light Neutrals */
  --p-ice-50: #F4F8FC;
  --p-ice-100: #EEF3F9;
  --p-ice-200: #E6EEF7;
  --p-ice-border: #DBE4EE;
  --p-slate-50: #F1F5F9;
  --p-slate-200: #E2E8F0;
  --p-slate-300: #CBD5E1;
  --p-slate-400: #94A3B8;
  --p-slate-450: #7A8CA3;
  --p-slate-500: #64748B;
  --p-slate-600: #475569;
  --p-slate-700: #334155;
  --p-ink-900: #0F1729;
  --p-white: #FFFFFF;

  /* Neutral Graphite Dark Neutrals */
  --p-graphite-950: #0B0E13;
  --p-graphite-900: #0F1217;
  --p-graphite-875: #12151A;
  --p-graphite-850: #14171C;
  --p-graphite-800: #191D24;
  --p-graphite-750: #1E232C;
  --p-graphite-700: #21262F;
  --p-graphite-675: #232934;
  --p-graphite-650: #272D38;
  --p-graphite-450: #6B778C;
  --p-graphite-350: #8E96A4;
  --p-graphite-50: #ECEFF4;

  /* Brand Accent — Electric Cyan / Calibrated Sky Blue */
  --p-sky-400: #58A6FF;
  --p-sky-500: #388BFD;
  --p-cyan-600: #0284C7;
  --p-cyan-700: #0369A1;
  --p-cyan-800: #075985;

  /* Semantic Status Colors */
  --p-teal-600: #0D9488;
  --p-teal-700: #0F766E;
  --p-emerald-400: #34D399;
  --p-red-600: #DC2626;
  --p-red-700: #B91C1C;
  --p-coral-400: #F87171;
  --p-amber-400: #FBBF24;
  --p-amber-600: #D97706;
  --p-amber-700: #B45309;
  --p-gold-400: #FACC15;
}
```

### 2.2 Semantic tokens — kontrak kanonis Light & Neutral Graphite Dark (100% parity)

| CSS Custom Property | Variabel FigCraft Page 01 | Architectural Light (`:root`) | Neutral Graphite Dark (`.dark`) | Penggunaan utama & verifikasi kontras |
| :--- | :--- | :--- | :--- | :--- |
| `--bg-canvas` | `surface/canvas` | `#F4F8FC` | `#0F1217` | Latar belakang kanvas konten utama. |
| `--bg-sidebar` | `surface/rail` | `#EEF3F9` | `#14171C` | Latar panel navigasi kiri & custom titlebar `40px`. |
| `--bg-surface` | `surface/card` | `#FFFFFF` | `#191D24` | Kartu utama, tabel, panel detail, form. |
| `--bg-elevated` | `surface/elevated` | `#FFFFFF` | `#21262F` | Modal, dropdown, drawer, tombol interaktif, item nav aktif, Stack Health pill. |
| `--bg-subtle` | `surface/subtle` | `#F1F5F9` | `#1E232C` | Chip port/versi, `kbd` shortcuts, container `VendorTile`, permukaan inset. |
| `--bg-hover` | `surface/hover` | `#E6EEF7` | `#272D38` | Hover baris tabel & item sidebar non-aktif. |
| `--bg-code-well` | `surface/codeWell` | `#14171C` | `#0B0E13` | Kanvas Hybrid Dark Code Well (terbenam rapi di Light & lebih dalam di Dark). |
| `--bg-disabled` | `surface/disabled` | `#F1F5F9` | `#12151A` | Latar kartu/input saat disabled (menggantikan opacity mentah yang hilang kontras). |
| `--border-subtle` | `border/subtle` | `#DBE4EE` | `#FFFFFF1A` | Pemisah hairline `1px` non-interaktif antar panel, kartu, dan baris tabel. |
| `--border-strong` | `border/strong` | **`#7A8CA3`** | **`#6B778C`** | Batas kontrol interaktif (input, select, outlined button): **`3.43:1` Light** / **`3.71:1` Dark** — **LULUS WCAG 2.2 SC 1.4.11 (`>= 3.0:1`)**. |
| `--text-primary` | `text/primary` | `#0F1729` | `#ECEFF4` | Judul halaman, nilai utama, teks aktif (`17.86:1` Light / `14.71:1` Dark — AAA). |
| `--text-muted` | `text/muted` | `#475569` | `#94A3B8` | Label metadata, path, deskripsi sekunder (`7.58:1` Light — AAA / `6.68:1` Dark — AA). |
| `--brand-accent` | `brand/accent` | `#0284C7` | `#58A6FF` | **Hanya non-text di Light:** ikon aksen, active nav/tab edge, border terpilih, dan focus ring (`4.09:1 >= 3.0:1`). Dilarang untuk teks tombol/link kecil Light! |
| `--brand-primary-text` | `brand/primaryText` | `#0369A1` | `#58A6FF` | Link inline, teks aksen kecil, bagian `Env` pada wordmark (**`5.93:1` Light AA / `7.15:1` Dark AAA**). |
| `--brand-cta-fill` | `brand/ctaFill` | `#0369A1` | `#388BFD` | Latar tombol Primary CTA filled (**`5.93:1` w/ `#FFFFFF` Light / `5.44:1` w/ `#0B0E13` Dark — LULUS AA**; hover `#075985` / `#58A6FF`). |
| `--brand-cta-ink` | `brand/ctaInk` | `#FFFFFF` | `#0B0E13` | Teks di atas tombol filled `--brand-cta-fill`. |
| `--brand-wash` | `brand/wash` | `#0284C714` | `#58A6FF1A` | Latar wash halus untuk item sidebar/baris tabel terpilih & pill aktif. |
| `--control-knob-on` | `control/knobOn` | `#FFFFFF` | `#FFFFFF` | Thumb switch saat ON (putih seragam pada kedua tema). |
| `--control-knob-off` | `control/knobOff` | `#FFFFFF` | `#CBD5E1` | Thumb switch saat OFF. |
| `--control-track-off` | `control/trackOff` | `#94A3B8` *(+ border `#64748B` `4.76:1`)* | `#334155` *(+ border `#6B778C` `3.71:1`)* | Track toggle switch saat OFF — **LULUS WCAG 2.2 SC 1.4.11 (`>= 3.0:1`)**. |
| `--control-disabled-bg` | `control/disabledBg` | `#E2E8F0` | `#232934` | Latar tombol/kontrol disabled agar tetap terbaca jelas tanpa ghosting. |
| `--control-disabled-text` | `control/disabledText` | `#475569` | `#8E96A4` | Teks kontrol disabled. |
| `--status-running-dot` / `text` / `bg` | `status/runningDot`, `runningText`, `runningBg` | `#0D9488` / `#0F766E` / `#0D94881A` | `#34D399` / `#34D399` / `#34D3991A` | Indikator *Running*, *Ready*, *Live*, *Enabled*, *OK* (border pill `28%` alpha). |
| `--status-error-text` / `border` / `bg` | `status/errorText`, `errorBorder`, `errorBg` | `#B91C1C` / `#DC26264D` / `#DC262614` | `#F87171` / `#F871714D` / `#F871711A` | Tombol *Stop*/*Delete*, `[error]`, N+1, syntax error, gagal (`6.47:1` Light / `6.11:1` Dark). |
| `--status-warning-dot` / `text` / `border` / `bg` | `status/warningDot`, `warningText`, `warningBorder`, `warningBg` | `#D97706` / `#B45309` / `#D977064D` / `#D9770614` | `#FBBF24` / `#FBBF24` / `#FBBF244D` / `#FBBF241A` | Baris `[warn]`, port conflict, mode UAC on-demand, slow query. |
| `--status-info-text` | `status/infoText` | `#0369A1` | `#58A6FF` | Badge `Recommended`, `[notice]`, informasi teknis (`5.93:1` Light / `7.15:1` Dark). |
| `--overlay-scrim` | `overlay/scrim` | `#0F172959` | `#00000080` | Backdrop scrim modal & drawer (`top: 40px` di bawah Titlebar; hitam solid `#000000` tetap dilarang pada permukaan UI). |

#### Kontrak Tailwind CSS v4 Hybrid Dark Code Well (`[data-well-theme="dark"]`)
Untuk menjaga keterbacaan sintaks dan stream berdensitas tinggi di dalam Light Mode tanpa memaksa seluruh aplikasi gelap, `design/tokens.css` mengunci directive Tailwind v4 berikut:
```css
@custom-variant dark (&:where(.dark, .dark *, [data-well-theme="dark"], [data-well-theme="dark"] *));
```
Seluruh token semantik dipetakan melalui `@theme inline` sehingga setiap permukaan dengan atribut `data-well-theme="dark"` otomatis beralih ke variabel Neutral Graphite Dark (`#14171C` di Light Mode, mendalam ke `#0B0E13` di Full Dark Mode). Digunakan pada 8 permukaan v1.0: **Live Log Console Viewer**, **CodeMirror 6 Raw Config / VHost Editor**, **Embedded PTY Terminal Drawer**, **Dumps JSON/SQL Payload Inspector**, **MCP Approval JSON Preview**, **Toolbox Code Playground**, **Network Tunnel Stream Well**, dan **Live DNS Query Log Well**.

### 2.3 Verifikasi kontras WCAG 2.2 AA & SC 1.4.11 (terkoreksi matematis)

| Pasangan elemen (Foreground di atas Background) | Mode | Rasio aktual | Status WCAG 2.2 |
| :--- | :--- | :---: | :--- |
| Teks utama (`#0F1729` di atas `#FFFFFF`) | Light | `17.86 : 1` | **LULUS AAA** (`>= 7:1`) |
| Teks muted (`#475569` di atas `#FFFFFF`) | Light | `7.58 : 1` | **LULUS AAA** (`>= 7:1`) |
| Tombol Primary & link teks (`#FFFFFF` / `#0369A1` pada `#0369A1` / `#FFFFFF`) | Light | **`5.93 : 1`** | **LULUS AA** (`>= 4.5:1`) — **WAJIB** untuk normal text & Primary CTA! |
| Aksen non-teks (`#FFFFFF` di atas `#0284C7`) | Light | **`4.09 : 1`** | **GAGAL AA normal text (`< 4.5:1`)!** Cadangkan `#0284C7` khusus untuk ikon, border, active edge & focus ring (LULUS SC 1.4.11 `>= 3.0:1`). |
| Border kontrol `--border-strong` (`#7A8CA3` di atas `#FFFFFF`) | Light | **`3.43 : 1`** | **LULUS SC 1.4.11** (`>= 3.0:1`) |
| Border Toggle OFF (`#64748B` di atas `#FFFFFF`, track `#94A3B8`) | Light | **`4.76 : 1`** | **LULUS SC 1.4.11** (`>= 3.0:1`) |
| Teks status Running / Error / Warning (`#0F766E` / `#B91C1C` / `#B45309` di atas `#FFFFFF`) | Light | `5.47` / `6.47` / `5.02 : 1` | **LULUS AA** (`>= 4.5:1`) |
| Teks utama (`#ECEFF4` di atas `#191D24`) | Graphite Dark | `14.71 : 1` | **LULUS AAA** (`>= 7:1`) |
| Teks muted (`#94A3B8` di atas `#191D24`) | Graphite Dark | `6.68 : 1` | **LULUS AA** (`>= 4.5:1`) |
| Tombol Primary CTA (`#0B0E13` di atas `#388BFD`) | Graphite Dark | **`5.44 : 1`** | **LULUS AA** (`>= 4.5:1`) |
| Link / Accent text (`#58A6FF` di atas `#14171C` / `#0F1217`) | Graphite Dark | **`7.15 : 1`** | **LULUS AAA** (`>= 7:1`) |
| Border kontrol `--border-strong` & Toggle OFF border (`#6B778C` di atas `#191D24`) | Graphite Dark | **`3.71 : 1`** | **LULUS SC 1.4.11** (`>= 3.0:1`) |
| Teks Code Well (`#ECEFF4` di atas `#14171C` / `#0B0E13`) | Code Well | `15.6` / `16.77 : 1` | **LULUS AAA** |
| **QR Code Invariant** (`#0F1729` di atas `#FFFFFF`, `12px` quiet zone) | **Light & Dark** | **`17.86 : 1`** | **TERKUNCI** — dilarang membalik warna QR di Dark Mode! |

### 2.4 Component tokens & elevasi
* **Border Radius (4 tingkat ketat):** Card, panel utama, modal, drawer & code well `12px` (`--radius-card`); input, button, inner card, vendor tile & active nav `8px` (`--radius-control`); chip teknis (port, versi, `kbd`, branch Git) `6px` (`--radius-chip`); status pill & toggle switch saja `9999px` (`--radius-pill`).
* **Padding & Spacing:** Skala ketat kelipatan `4px` (`4, 8, 12, 16, 20, 24, 32px`). Dilarang memakai nilai off-grid seperti `6px`, `10px`, `14px`, atau `28px` pada padding/gap layout master.
* **Elevation:** Di Neutral Graphite Dark Mode tanpa drop-shadow berat pada kartu — hierarki dibentuk dari tangga luminance grafit (`#0F1217` kanvas -> `#14171C` rail -> `#191D24` card -> `#21262F` elevated + border `1px` `#FFFFFF1A`). Light Mode memakai bayangan tipis `0 1px 2px rgba(15, 23, 41, 0.05)` pada kartu dan `0 12px 32px rgba(15, 23, 41, 0.12)` pada modal/overlay.

---

## 3. Tipografi, ikonografi, motion & kontrak stack frontend NFR-safe

### 3.1 Skala tipografi & self-hosted `.woff2` (ClearType Windows)
* **Self-Hosted Fonts (Wajib):** `Geist` dan `JetBrains Mono` di-bundle lokal sebagai **subsetted `.woff2`** (Latin & Latin-Ext, variabel bobot inti saja) agar bebas *missing font drift* dan tampil tajam pada Windows ClearType 100% maupun 150% DPI.
* **Minimum Operational Monospace = `12px`:** Ukuran `11px` monospace dihapus total dari elemen operasional (`Widget/StackHealthPill`, `Version Pill`, `kbd` chips, port, RAM/CPU, timestamp, log). Seluruh angka teknis wajib memakai `font-mono-ops` (`font-size: max(0.75rem, 12px); font-variant-numeric: tabular-nums; font-variant-ligatures: none;`).

| Peran | Ukuran & line-height | Weight | Tracking & catatan |
| :--- | :--- | :---: | :--- |
| **Onboarding Hero Title** | `24px–28px` / `1.25` | `600` | `-0.02em`, khusus kanvas Onboarding. |
| **Page Title (`App/PageHeader`)** | `16px` / `24px` | `600` | `-0.01em`, Sentence case, sejajar `App/PageHeader` `44px`. |
| **Card / Section Header** | `15px` / `22px` | `600` | `-0.01em`, warna `--text-primary`. |
| **Body Prose** | `14px` / `22px` | `400` | Paragraf penjelas & onboarding (`max-width: 65ch`). |
| **Body & Control** | `13px` / `20px` | `400` / `500` | Kontrol desktop utama, tabel, form input. |
| **Control Small & Error Text** | `12px` / `16px` | `500` | Tombol toolbar, badge, pesan validasi error (minimal `12px` + ikon alert, dilarang `11px`). |
| **Section Eyebrow (Sidebar)** | `11px` / `16px` | `600` | `--text-muted`, `+0.03em`, Sentence case. |
| **Monospace Meta / Log / `kbd`** | **`12px` / `18px`** *(min)* | `400` / `500` | `JetBrains Mono`, `tabular-nums`, ligatur OFF. |

### 3.2 Ikonografi & Vendor SVG
* **UI Controls:** **Lucide Icons** (`lucide-react`) dengan `strokeWidth={1.5}` seragam (`16px` tombol/input/tabel, `18px` sidebar, `20px` empty state). Nol fill solid `#D9D9D9` pada vektor stroke; setiap ikon direksional (panah kembali, chevron, breadcrumb) wajib memakai komponen SVG dengan **`rtl:rotate-180`** (dilarang hardcode ASCII `<-` atau `>`).
* **Service & Framework Badges:** Pipeline SVG merek resmi terkurasi (`<VendorIcon name="..." size={32|40} />`, tanpa monogram teks) di dalam tile `32×32px` / `40×40px` (`--bg-subtle` + `--border-subtle`) dengan kontras grafis terverifikasi `>= 3.0:1` baik di atas `#F1F5F9` (Light) maupun `#1E232C` (Dark).

### 3.3 Motion & reduced motion
* Transisi hover, tab indicator, dan pembukaan drawer/accordion berdurasi `150ms–200ms cubic-bezier(0.16, 1, 0.3, 1)` hanya pada properti composite (`transform`, `opacity`, `color`).
* Menghormati `@media (prefers-reduced-motion: reduce)` dan `[data-reduce-motion="true"]` (Settings -> Reduce motion).

### 3.4 Kontrak arsitektur frontend NFR-safe (wajib untuk Fase 2)
Agar rilis v1.0 lulus ketat target **installer `< 25 MB`**, **idle RAM `< 120 MB`**, dan **cold start `< 1.5s`**:

| Subsistem | Kontrak Arsitektur v1.5 (Terkunci) | Menggantikan / Alasan NFR |
| :--- | :--- | :--- |
| **Code & Config Editor** | **CodeMirror 6 (`@codemirror/*`)** + **lossless CST span-patcher** (`php.ini`) + **Structured Key-Value Masked Editor** (`.env`) | Menggantikan Monaco Editor (`~200 KB` gzipped & `~15–30 MB` RAM vs `3.5–7.5 MB` & `60–130 MB` Monaco); mencegah komentar `php.ini` rusak & password `.env` tertimpa `••••••••`. |
| **System Tray** | **Classic Native OS Tray Menu** (default v1.0); **`320×480` Modern System Tray Popover** opsional on-demand di Settings | Menghemat **`45–75 MB` idle WebView2 RAM** agar idle tetap `< 120 MB`. Pada Modern Popover, jarak `Stop all` vs `Quit` wajib `>= 12px` & tinggi `>= 28–32px`. |
| **Drawer & Tab Persistence** | **Zustand State Store** (unmount DOM tidak aktif, simpan state form/output di store) | Menggantikan `keep-mounted` DOM pada Toolbox Drawer & tab tidak aktif — hemat **`120–300 MB` RAM**. |
| **Streaming & Daftar Besar** | **Rust Ring Buffer + Tauri v2 `Channel` batching (`32–50ms`) + `@tanstack/react-virtual`** | Menangani flood `50k` baris log/detik, `10k` dump loop, `150+` sites, dan audit log tanpa jank UI / lonjakan CPU. |
| **Developer Toolbox v1.0** | **10-Tool Lean Toolbox Drawer** (utilitas dev/teks ringan + Code Playground) | Menunda 32-Tool Suite, Rust Image Studio (`ravif`/`libwebp`/`mozjpeg`), dan Custom Webviews ke **v2.0** (hemat `4.5–8.5 MB` binary & ratusan MB RAM). |
| **Sidecar & Binary Packaging** | **1 multi-call Rust binary** (dispatch subcommand untuk app, helper daemon & MCP `stdio` bridge) | Menghilangkan duplikasi `std`/`tokio` dari 3 executable terpisah (hemat `4–7 MB` compressed NSIS). |

---

## 4. Arsitektur App Chrome Tauri v2, DPI 150% & matriks responsive

```mermaid
flowchart LR
    subgraph Chrome["MyEnv v1.5 App Shell (z-50 Titlebar Always On Top)"]
        TB["App/Titlebar 40px (z-50 · Win 46x40 Flush Right · macOS ps-78px)"]
        SB["Collapsible Sidebar (220px / 64px · 10 Main Nav + flex-1 overflow-y-auto)"]
        HDR["Sticky Page Header 44px (Title/SVG Breadcrumb + Split Master Stack Control)"]
        BODY["Resizable Workspace (react-resizable-panels · Max 3 Panes <= 1366px)"]
        DRAWER["Overlays & Drawers (top: 40px Below Titlebar · Zustand State)"]
    end
    TB --> SB
    TB --> HDR
    SB --> BODY
    HDR --> BODY
    BODY -.->|"top: 40px Scrim / Drawer"| DRAWER
```

### 4.1 Kontrak Native Chrome Win32 Tauri v2 & macOS
1. **`App/Titlebar` (`40px` tinggi, `z-50` permanen):**
   * **Selalu di atas seluruh overlay:** Semua modal backdrop scrim (`--overlay-scrim`), Command Palette (`07`), dan slide-over Developer Toolbox Drawer (`06`) **WAJIB dimulai pada `top: 40px`** (`height: calc(100dvh - 40px)`), sehingga user selalu dapat menggeser, minimize, atau menutup jendela kapan saja.
   * **Windows 10/11 Caption Controls (Fitts's Law & Snap Layouts):** Tombol `Minimize`, `Maximize/Restore`, dan `Close to tray` berukuran **`46×40px` rata penuh tepi kanan (`paddingRight: 0` / `padding-inline-end: 0`)** dengan handler Win32 **`WM_NCHITTEST` -> `HTMAXBUTTON`** pada tombol Maximize agar **Windows 11 Snap Layouts** berjalan native.
   * **Onboarding Wizard wajib punya Native Window Controls:** Seluruh layar Onboarding (`20`, `38`–`40`, `21`) wajib memasang bar atas `40px` dengan kontrol jendela native (`46×40px` di Windows, `ps-[78px]` di macOS) agar user tidak terjebak di jendela frameless.
   * **Paritas macOS:** Memberi ruang aman **`ps-[78px]`** di sisi awal titlebar untuk traffic-light buttons macOS.
   * **Kontrol Kiri & Kanan:** Kiri memuat logo `MyEnv` (`220px` slot) + tombol `PanelLeft` (`28×28px`, terkunci di koordinat horizontal konstan). Kanan memuat `Version Pill` (`12px` mono), `Language Switcher` (ikon Globe ber-meridian + chevron), `Theme Toggle` (`28×28px`), dan native window controls.
2. **Collapsible Left Sidebar (`220px` expanded / `64px` Icon Rail):**
   * **10 destinasi utama** di area tengah (ditambah pinned footer `Stack Health & Helper Pill` + `Settings`), dapat dikustomisasi di `Settings -> Editor & sidebar modules`:
     * **Utama:** `Dashboard`, `Startup Groups`, `Sites` (badge jumlah site aktif).
     * **Stack:** `Services`, `Databases`, `Network`, `Tools` (Stack & Environment: `.myenv` CLI, PATH, Composer/PIE, Importer, Defender exclusions).
     * **Debug & Otomasi:** `Debug` (3 tab terpadu: `Logs | Dumps | Mailpit`), `Cron`, `AI & MCP`.
   * **Anti-Clipping Windows 150% DPI (`<= 580px`):** Area navigasi tengah wajib memakai **`flex-1 overflow-y-auto min-h-0`**. Dengan 10 destinasi utama, tinggi penuh sidebar (`~558px` expanded / `~535px` Icon Rail) **muat sepenuhnya `<= 580px`** di layar `1280×672` (`1920×1080 @ 150%` DPI default laptop 14" Windows 11) tanpa memotong `Stack Health` maupun `Settings`.
   * Pada `64px` Icon Rail, garis pemisah grup menggunakan `--border-strong` dan bar aksen `2px` pada item aktif diposisikan `absolute` di tepi awal (`start-0`) agar ikon tetap simetris tepat di tengah tile `36×36px`.
3. **Sticky Page Header (`44px` tinggi):**
   * Kiri: Judul halaman (`16px` SemiBold) atau clickable breadcrumb berbasis ikon SVG (`ArrowLeft` + `ChevronRight` dengan `rtl:rotate-180`), bukan teks ASCII `<-`.
   * Kanan: **Split Master Stack Control** — dipisah tegas menjadi 2 kontrol sejajar (**tombol grup** `● Laravel Core` membuka `Startup Groups` + **sibling `<button role="switch">`** terpisah untuk ON/OFF; dilarang keras menaruh switch di dalam `<button>`!), diikuti `Re-apply`, `Reload`, serta tombol cepat **Terminal** (`` Ctrl+` ``) dan **Toolbox** (`Ctrl+Shift+T`) dengan chip `kbd` `12px` mono ber-radius `6px`.

### 4.2 Matriks responsive Windows 150% DPI (`1280×672`) & `960px` Split-Screen

| Viewport CSS px | Konteks perangkat | Sidebar | Batas pane simultan & perilaku split pane | Header & kontrol |
| :--- | :--- | :--- | :--- | :--- |
| **`>= 1367px`** | Monitor desktop `1440×900` / `1920×1080 @ 100%` | Expanded `220px` | Hingga 3 pane dengan **`react-resizable-panels`** (drag handle `>= 4px` visual / `8px` hit area + keyboard resize) | Semua tombol & chip `kbd` `12px` tampil penuh. |
| **`1080px–1366px`** | **Laptop 14" Windows 11 (`1920×1080 @ 150%` = `1280×672`)** | Expanded `220px` (center `flex-1 overflow-y-auto min-h-0`, fits `<= 580px`) | **Maksimal 3 pane simultan**; panel 4 (mis. `At a glance` di Site Detail) melipat ke strip ringkas atas; **`react-resizable-panels`** aktif. | Kontrol lengkap tanpa horizontal overflow; tinggi minimum konten tetap lega. |
| **`960px–1079px`** | **Split-screen setengah layar (`960×900`)** | Auto-collapse ke **`64px` Icon Rail** + accessible tooltip | Maksimal 2 pane utama; Grid 3-kolom melipat ke 2 kolom; Inspector kanan membuka sebagai slide-over drawer. | `< 1024px`: sembunyikan chip `kbd`, `Reload` menjadi `28×28px` icon-only. |
| **`< 768px`** | Jendela kompak sempit | Slide-over navigation sheet (`Esc` dismiss + focus restore) | Single-column stack, zero horizontal overflow. | Target sentuh/kompak `>= 44×44px`. |

---

## 5. Unified 7-State Matrix, cakupan modul v1.0 & arsip v2.0

### 5.1 Unified 7-State Screen Matrix (100% selaras `USER_FLOW.md v1.3`)
Seluruh layar berbasis data di MyEnv v1.0 wajib menerapkan **7 state tunggal yang konsisten** (tidak ada lagi definisi ganda antar dokumen):
1. **First-Run / Zero-Data:** Kartu panduan awal dengan nilai jelas dan 1 CTA utama (mis. `Tambah site` / `Pasang stack`).
2. **Empty (User Cleared):** Ringkasan tenang saat user mengosongkan data secara sengaja (mis. semua service stopped atau setelah `Clear all`), dengan aksi pemulihan jelas.
3. **Filtered-Empty (No Match):** Dibedakan tegas dari Zero-Data — menampilkan query/filter aktif serta tombol `Reset filter` untuk memulihkan daftar penuh.
4. **Loading / Skeleton (Zero-CLS):** Blok shimmer (`--skeleton-shimmer`: `#E6EEF7` Light / `#1E232C` Dark) berdimensi identik dengan kartu/baris target dan menyebut apa yang sedang dimuat (tanpa spinner telanjang).
5. **Partial / Degraded:** Banner amber inline (mis. konflik Port 80/443 pada `04` termasuk deteksi khusus **`PID 4` / `HTTP.sys`**, Helper Daemon terputus dengan fallback UAC, atau layanan tidak didukung Windows seperti FrankenPHP dengan `--control-disabled-bg` & label eksplisit).
6. **Error / Retry:** Banner crimson inline (`--status-error-bg` / `--status-error-border` / `--status-error-text`) lengkap dengan kode error, penyebab singkat, dan aksi 1-klik (`Retry`, `Open log`, atau `Revert last valid` pada syntax error `php.ini` `44`).
7. **Offline / Stale Cache:** Stack lokal tetap 100% operasional offline; katalog versi upstream, tunnel publik, dan unduhan menampilkan badge eksplisit `Offline (cached)` + tombol `Retry`.

### 5.2 Inventaris modul inti v1.0 (Pruned & NFR-Compliant)
1. **Onboarding Wizard Ramping (2–3 Langkah Non-Blocking):** Menyertakan **native window controls**, *Just-in-Time* UAC/Helper priming (hapus paradoks Portable Mode), **Guided Importer Laragon/XAMPP/Herd dengan Conflict Preview & Selective Import**, serta verifikasi SHA-256 non-blocking (tombol `Continue` terkunci sampai unduhan & hash selesai).
2. **Dashboard & Port-Conflict Diagnosis (`01`, `02`, `04`, `46`):** Interactive Stack Topology Card (dot-grid terbatas hanya pada kartu ini) + Master-Detail Services Table & Inspector (resizable via `react-resizable-panels`) + modal diagnosis konflik port yang mengenali **`PID 4` (`HTTP.sys`)** secara aman.
3. **Startup Groups (`08`):** Orkestrasi grup layanan & proyek dengan *drag-to-reorder*, Default Group marker, *Failure policy*, dan Conflict Detector Strip.
4. **Sites Grid & Site Detail (`09`, `10`, `41`, `47`):** Grid kartu site virtualized (`@tanstack/react-virtual`) dengan live RAM/CPU tabular + Site Detail 3-pane (melipat ke 2-pane + strip `At a glance` di `<= 1366px`/`960px`) mencakup `Overview`, `Scripts`, `Workers/Queue/Reverb`, `Scheduled tasks`, **Structured `.env` Masked Editor** & `myenv.json`, `Git`, `Logs`, `Terminal`, `.myenv` CLI auto-switch allowlist, `VHost Template` (CodeMirror 6), `Rewrites`, dan `Backups`.
5. **Services Catalog & Detail (`11`, `22`, `43`, `44`):** Katalog layanan native Windows, **Dual-Mode Config Editor (CodeMirror 6 + lossless CST Visual Form)** dengan validasi syntax & rollback `Revert last valid`, **Windows PHP `.dll` Extension Catalog (TS/NTS)**, dan `43 Add Custom User Module` (memisah `Executable` file picker + `Args[]` array + `WorkingDir` + `Port`, tanpa shell injection).
6. **Databases v1.0 (`12`, `42a`, `42b`):** Fokus pada engine lokal standalone v1.0 (`MySQL`, **`MariaDB` mandiri paralel `:3307`**, `PostgreSQL`, `SQLite`, `MongoDB`, `Qdrant`), Hybrid Smart Admin Launcher (`DbGate` / `Adminer` / `phpMyAdmin` / External client), serta modal terpisah **`42a Snapshots`** (dengan dialog konfirmasi Restore + auto pre-restore snapshot & peringatan `0 snapshots`) dan **`42b Delete Database`** (typed-confirm nama DB + DataDir/snapshot tetap aman).
7. **Network Hub (`33`, `34`, `35`):** 3 tab (`Tunnels Cloudflared & frpc` dengan peringatan `APP_DEBUG=true`/DB publik + **Mobile QR terkunci `#0F1729` on `#FFFFFF` + `12px` quiet zone**, `Hosts & Local DNS :53` dengan `MyEnv Managed Block` vs Custom entries, serta `Proxy & Local CA rcgen`).
8. **Tools — Stack & Environment (`13`):** `.myenv` CLI Auto-Switch Manager (PowerShell `ExecutionPolicy` & Git Bash allowlist), `Windows PATH Visual Editor`, `Composer & PIE`, `Git & gh CLI`, `Guided Importer Laragon/XAMPP/Herd`, serta panduan `Windows Defender & Firewall Exclusions`.
9. **Unified Debug (`14`, `15`, `16` digabung 3 tab):** `Logs` (Rust Ring Buffer + Tauri `Channel` batching `32–50ms` + `@tanstack/react-virtual` + konfirmasi `Clear all logs`), `Dumps` (JSON/SQL N+1 & slow query inspector), dan `Mailpit` (SMTP `:1025` / Web `:8025`).
10. **Cron & Command Shortcuts (`17`):** Editor jadwal cron, riwayat eksekusi (`cron_runs`), template framework, dan Command Shortcuts yang terhubung ke Command Palette.
11. **AI & MCP Hub (`18`, `24`, `25`, `26`, `36`):**
    * `MCP Server & Policies` (`18`) + **`26 Global Approval Modal`** (default fokus & tombol utama pada **`Allow once`**; **`Deny`** menjadi default untuk tool Destructive; `Allow & remember` diblokir pada Destructive; countdown **`30s`** selaras spek + OS Toast saat minimized + antrean `1 of N`).
    * `AI Memory (FTS5)` (`24`): FTS5 List + Markdown Editor + 2D Graph ringan (*3D Graph dipotong permanen*).
    * `AI Coding CLIs & Skills` (`36`): Diff preview + `.myenv.bak` + JSONC-safe injection sebelum `Inject MCP` + `Revoke & Rotate`.
    * `Local AI` (`25`): `Ollama`, `llama.cpp` (GGUF browser dengan Pause/Cancel/Range-Resume + SHA-256 halt), **GPU VRAM Monitor**, dan manajemen **`n8n`**.
12. **Lean 10-Tool Developer Toolbox Drawer (`06`):** Drawer `top: 40px` berbasis **Zustand state store** dengan pencarian **`/`** (bukan `Ctrl+K`) berisi 10 utilitas inti ringan: Code Playground (CodeMirror 6), JSON/YAML Formatter, JWT Decoder, Base64/URL Codec, Hash/HMAC Generator, UUID v7 & `APP_KEY` Generator, Regex Tester, Timestamp Parser, QR Generator (locked light frame), dan Chmod Calculator.
13. **Settings (`19`, `37`) & System Tray (`23`, `31`):** Settings 2-pane (tanpa duplikasi `HTTPS/CA` & `Hosts` dari Network Hub) mencakup General, Paths, Startup, Privilege/Helper, Editor & Sidebar Modules, **Updates (Portable vs NSIS graceful stop)**, **Config Backup/Restore**, dan **3-Tier Reset & Clean Uninstall** (menjaga DataDir & membersihkan Local CA/Helper secara bersih). Default Tray = **Classic Native OS Tray Menu**; opsional **`320×480` Modern Tray Popover** on-demand (`Stop all` vs `Quit` terpisah `>= 12px`, tinggi `>= 28–32px`).

### 5.3 Arsip scope `v2.0` (resmi di luar rilis v1.0)
Untuk melindungi kualitas rilis v1.0 dan anggaran NFR, layar/subsistem berikut **diarsipkan secara eksplisit ke `v2.0` (atau dihapus permanen)**:

| Subsistem / Layar | Status v1.5 | Alasan Arsitektur & NFR |
| :--- | :---: | :--- |
| **Wave 8: Multi-Node DB Clusters & Exotic DBs (`50`–`55`)** *(MySQL GTID/GR, MariaDB Cluster, PG WAL, MongoDB RS, ClickHouse, Neo4j, SQL Server)* | **`v2.0` Archive** | Sesuai `SERVICE_MANIFEST.md §5` (*v2.0 Open Plugin Market*). Di v1.0 cukup standalone multi-engine + MariaDB paralel `:3307` & SQLite. |
| **Wave 9: Remote Servers BYO Linux SSH/SFTP/Deploy/UFW/Certbot (`56`–`61`)** | **`v2.0` Archive** | Produk terpisah berisiko outage produksi tinggi; bila masuk v2.0 wajib Dedicated Port Bands (`13300+`/`23300+`/`33300+`), `Modal/ProdTypedConfirm`, UFW 60s Dead-Man's Switch, dan Structured `.env` Editor. |
| **Wave 9: 32-Tool Toolbox Suite, Rust Image Studio (`63`) & Custom Webviews (`62`)** | **`v2.0` Archive** | Mengancam batas `< 25 MB` installer (`+4.5–8.5 MB` codec gambar) dan stabilitas HWND/IPC. Diganti 10-tool lean Toolbox di v1.0. |
| **Containers — Podman & Docker (`32`, `48`)** | **`v2.0` Archive** | Menjaga visi inti v1.0 native ringan tanpa ketergantungan WSL2/Docker wajib. |
| **AI Memory 3D Graph (`24` 3D) & `CLIProxyAPI` Router (`25`)** | **3D: CUT · CLIProxy: `v1.5`/`v2.0`** | 3D WebGL menambah `80–180 MB` RAM tanpa manfaat fungsional; `CLIProxyAPI` ditunda pasca-v1.0. |
| **Duplikat Layar Dark Manual (`27`–`30`, `48`–`49`, `55`, `61`)** | **CUT (Variable Mode)** | Diganti native FigCraft Variable Mode Light/Dark switching (cukup 1–2 referensi QA parity seperti `03 Dashboard Dark`). |

---

## 6. Aksesibilitas (WCAG 2.2 AA), Keyboard Shortcut Precedence & i18n/RTL

### 6.1 Matriks presedensi keyboard shortcuts (zero keyboard traps)

| Pintasan | Aksi utama | Aturan presedensi & anti-trap (wajib di frontend) | Alias / fallback aman |
| :--- | :--- | :--- | :--- |
| **`Ctrl + K`** | Membuka **Command Palette (`07`)** | **Menyerah (*yields*)** ketika fokus berada di dalam **`xterm.js` (PTY Terminal)** atau **CodeMirror 6**. Dilarang dipakai oleh Toolbox Search! | **`Ctrl + Shift + P`** (global conflict-free) |
| **`/`** *(atau `Ctrl + F`)* | Fokus **Toolbox Search** di dalam Developer Toolbox Drawer (`06`) | Aktif hanya ketika fokus berada di dalam Toolbox Drawer dan bukan di dalam text input/editor. | **`Ctrl + F`** |
| **`Ctrl + B`** | Toggle **Left Sidebar** (`220px` <-> `64px` Icon Rail) | **Menyerah (*yields*)** ketika fokus berada di dalam **`xterm.js`** agar prefix **`tmux` (`Ctrl+B`)** tetap bekerja utuh. | **`Ctrl + Alt + B`** |
| **`` Ctrl + ` ``** | Toggle **Embedded PTY Terminal Drawer (`05`)** | Tangkap melalui **`event.code === 'Backquote'`** agar lintas layout keyboard internasional. | **`Ctrl + J`** |
| **`Esc`** | Menutup **Modal Dialog, Popover, Command Palette, atau Toolbox Drawer** | Mengembalikan fokus ke elemen pemicu. **`Esc` TIDAK PERNAH menutup Embedded PTY Terminal Drawer (`05`)** agar aman untuk Vim/Neovim/less/CLI! | Tutup PTY lewat `` Ctrl+` `` / `Ctrl+J` atau tombol close |
| **`Ctrl + S`** | Simpan editor **CodeMirror 6** (Config / VHost / `.env`) + auto-restart opsional | Dibatasi ketat pada kontainer editor aktif; tidak meneruskan XOFF freeze ke sesi terminal. | Tombol `Save` di toolbar editor |
| **`Tab` / `Shift + Tab`** | Navigasi fokus sekuensial (**WCAG SC 2.4.3**) | Di dalam **`07 Command Palette`**, `Tab`/`Shift+Tab` **strictly navigasi fokus** — dilarang dibajak menjadi menu sub-aksi! | Sub-aksi palette memakai **`Alt + Enter`** atau **`→`** (`←` di RTL) |
| **`Ctrl + Shift + T`** | Toggle **Developer Toolbox Drawer (`06`)** | Membuka drawer pada `top: 40px` di bawah Titlebar dengan state dipulihkan dari Zustand store. | Tombol `Toolbox` di Page Header |
| **`Ctrl + Z`** | Memicu **Undo** pada Actionable Undo Toast aktif (atau undo standar editor) | Bekerja selama durasi Undo Toast (`>= 8s` + pause-on-hover/focus). | Tombol `Undo` di toast |

### 6.2 Standar WCAG 2.2 AA, Toast Timing (`SC 2.2.1`), QR Lock & BiDi/RTL
* **Focus Visible & Zero Clipping:** Seluruh kontrol interaktif memiliki cincin fokus `outline: 2px solid var(--brand-accent); outline-offset: 2px;` yang tidak pernah terpotong `overflow: hidden`, dengan dukungan `@media (forced-colors: active)`.
* **WCAG SC 2.2.1 (Timing Adjustable) — Actionable Undo Toast:** Setiap aksi reversibel memakai durasi **minimal `8 detik` (`>= 8000ms`)**, **wajib berhenti otomatis saat hover atau focus (`pause-on-hover/focus`)**, menyertakan tombol tutup `×`, dan mendukung `Ctrl+Z`.
* **QR Code Dark Mode Invariant:** Semua komponen QR Code wajib dibungkus `.myenv-qr-frame` (`#0F1729` foreground di atas `#FFFFFF` background solid + `12px` quiet zone) baik di Light Mode maupun Neutral Graphite Dark Mode.
* **Kebijakan Casing UI:** Seluruh judul halaman, label form, tooltip, alert, empty state, dan seluruh salinan UI Bahasa Indonesia menggunakan **Sentence case** (kecuali kata benda khusus seperti `MyEnv`, `Nginx`, `PHP`, `Laravel`, `Windows`). Dilarang menetapkan lebar tombol fixed-pixel yang memotong terjemahan Bahasa Indonesia (`+30%` lebih panjang dari Inggris).
* **i18n JSON Drop-In & Aturan BiDi/RTL:**
  * Terjemahan dimuat dari bundle (`en.json`, `id.json`) dan dapat ditimpa user di `<DataDir>\lang\<code>.json`.
  * Seluruh layout Tailwind wajib memakai **CSS logical properties** (`ms-*`, `me-*`, `ps-*`, `pe-*`, `start-0`, `end-0`, `text-start`).
  * **Isolasi BiDi Wajib:** Seluruh path Windows/POSIX (`C:\Users\dev\Sites\shop`), port (`:3306`), URL (`https://shop.test`), flag CLI, dan token kode wajib dibungkus **`<bdi dir="ltr">`** (`unicode-bidi: isolate` di `design/tokens.css`) agar tidak rusak saat `dir="rtl"` aktif.
  * **Ikon Direksional RTL:** Gunakan ikon SVG dengan `rtl:rotate-180` (`.rtl-mirror`) untuk breadcrumb, tombol kembali, dan tautan lanjutan — dilarang keras menulis panah ASCII `<-`, `->`, atau `>` di teks antarmuka.
