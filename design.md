# Design System: MyEnv

**Version:** 1.5 (Recovery Sprint Frontend & Design Contract Sync)  
**Date:** December 9, 2026  
**Product:** MyEnv, a native local full-stack and AI development environment for Windows 10/11 x64 (Tauri v2, Rust, React 19, TypeScript, Tailwind CSS v4), architected for macOS and Linux parity.  
**Single Source of Truth:** [design/tokens.css](design/tokens.css) (Tailwind CSS v4 `@theme inline` + Light/Dark + `[data-well-theme="dark"]` + RTL BiDi) | [design/MyEnv-UI.figcraft](design/MyEnv-UI.figcraft) (`01 Tokens & Components` + Pruned v1.0 Desktop UI)  
**Companion Specifications:** [docs/DESAIN.md](docs/DESAIN.md) (v1.5) | [docs/USER_FLOW.md](docs/USER_FLOW.md) (v1.3) | [docs/PRD.md](docs/PRD.md)

---

## 1. Design Read, Dials & Brand Identity

- **Design Read:** Precision engineering workstation for local web, database, and local LLM development. It pairs calm visual clarity, crisp 1px architectural hairlines, and master-detail readability with NFR-disciplined power workflows (Startup Groups, CodeMirror 6 Dual-Mode Config Editor, Embedded PTY Terminal, Hardened MCP Hub, Lean 10-Tool Developer Toolbox, and Classic Native OS Tray Menu with optional on-demand Modern Tray Popover).
- **Declared Dials:** `Dial: ENERGY 1 / RHYTHM 2 / MOTION 1`
  - **ENERGY 1 (Calm):** Utilitarian clarity, restrained Architectural Light and Neutral Graphite Dark surfaces (legacy Obsidian palette permanently purged in v1.5), crisp 1px borders, mathematically verified WCAG 2.2 AA contrast, zero marketing noise.
  - **RHYTHM 2 (Balanced):** Consistent outer desktop shell paired with purposeful per-screen interior layouts shaped by each screen's job (topology diagram + resizable master-detail on Dashboard, virtualized 3-column grid on Sites, 3-pane workspace on Site Detail, 2-pane console on Debug Logs, builder split on Startup Groups, centered single column on Onboarding).
  - **MOTION 1 (Restrained):** Functional hover, tab underline, drawer slide, and accordion transitions at `150ms` to `200ms` using `cubic-bezier(0.16, 1, 0.3, 1)`. Zero decorative bounce, zero floating elements, and zero endless pulsing status dots.
- **Identity Motif:** The "Stacked Terminal Node" geometric emblem paired with crisp `1px` architectural hairlines, calibrated Electric Cyan / Sky Blue interactive accents (`#0284C7` non-text & `#0369A1` CTA/text Light; `#58A6FF` accent/text & `#388BFD` CTA Dark), and **Hybrid Contrast Neutral Graphite Dark Code Wells (`#14171C` in Light Mode / `#0B0E13` in Dark Mode)** powered by `[data-well-theme="dark"]`.
- **Logo & Wordmark:**
  - **Symbol Mark ("Stacked Terminal Node"):** Pure geometric vector SVG (`16x16px`, symmetrical `y=2..14`, zero clipping, `fill="currentColor"`) combining horizontal stack bars with a terminal `>_` chevron corner forming a minimalist M/E monogram. Ships in Light, Dark, Tray Idle (monochrome), and Tray Active (static teal status dot) variants.
  - **Wordmark:** `MyEnv` rendered in self-hosted `.woff2` `Geist` ExtraBold (`800`), tight tracking (`-0.02em`). `My` uses `--text-primary` (`#0F1729` Light / `#ECEFF4` Dark) and `Env` uses `--brand-primary-text` (`#0369A1` Light at `5.93:1` AA / `#58A6FF` Dark at `7.15:1` AAA).
- **Commercial Chrome Removal:** All third-party crowdfunding, review, and voting widgets are removed permanently. The sidebar footer displays a real operational **Stack Health & Helper Pill** card, and the sticky header holds quick toggles for **Terminal PTY** and **Developer Toolbox**.

---

## 2. Visual Theme & Atmosphere

MyEnv defaults to a crisp, daylight **Architectural Light Mode** designed for multi-hour daytime development on Windows and macOS displays, paired with a full **Neutral Graphite Dark Mode** accessible from the titlebar theme toggle.

In Light Mode, a cool Ice Canvas (`#F4F8FC`) frames the main workspace, flanked by a recessed Cool Mist (`#EEF3F9`) titlebar and left sidebar. Primary content containers sit as Paper White (`#FFFFFF`) cards bounded by `1px` Hairline Mist borders (`#DBE4EE`) and a whisper shadow (`0 1px 2px rgba(15, 23, 41, 0.05)`). Interactive control edges use `--border-strong` (`#7A8CA3`, `3.43:1` PASS SC 1.4.11). Primary filled CTAs and small accent links use Deep Cyan (`#0369A1`, `5.93:1` PASS AA), reserving Electric Cyan (`#0284C7`, `4.09:1`) strictly for non-text icons, active edges, borders, and focus rings.

To preserve high legibility for dense code, raw configuration, live logs, network streams, and terminal output without forcing the entire app dark, MyEnv uses **Hybrid Contrast Neutral Graphite Dark Code Wells** scoped via `[data-well-theme="dark"]` (`#14171C` inside Light Mode, deepening to `#0B0E13` inside Full Dark Mode) in v1.0 technical contexts:
1. Live Log Console Viewer (`14 Debug -> Logs`)
2. CodeMirror 6 Raw Config & VHost Editor (`22 Service Detail`, `10 Site Detail`)
3. Embedded PTY Terminal Drawer (`05 Terminal Drawer`, `` Ctrl+` ``)
4. Dumps JSON/SQL Payload Inspector (`15 Debug -> Dumps`)
5. MCP Approval JSON Arguments Preview (`26 MCP Real-Time Tool Approval Modal`)
6. Lean Toolbox Code Playground Editor & Stdout/Stderr Output (`06 Developer Toolbox Drawer`)
7. Live Tunnel Stream & Embedded DNS Query Log Wells (`33` & `34 Network Hub`)

---

## 3. Color Palette & Semantic Roles (100% Parity with `design/tokens.css` & FigCraft Page 01)

The active palette is strictly capped at cool slate/graphite neutrals, one primary brand accent (Electric Cyan / Calibrated Sky Blue), and four non-overlapping semantic status hues. Opaque pure black (`#000000`) is never used on surfaces or typography; translucent `#00000080` (50% alpha) is reserved strictly for `--overlay-scrim` modal backdrops in Dark Mode. All legacy Obsidian hex values have been purged.

### 3.1 Canonical Semantic Token Table (Light & Neutral Graphite Dark)

| CSS Token (`design/tokens.css`) | FigCraft Page 01 Variable | Architectural Light (`:root`) | Neutral Graphite Dark (`.dark`) | Functional Role & SC 1.4.11 Notes |
| :--- | :--- | :--- | :--- | :--- |
| `--bg-canvas` | `surface/canvas` | `#F4F8FC` | `#0F1217` | Main content viewport canvas. |
| `--bg-sidebar` | `surface/rail` | `#EEF3F9` | `#14171C` | Left navigation sidebar and `40px` custom titlebar. |
| `--bg-surface` | `surface/card` | `#FFFFFF` | `#191D24` | Primary cards, tables, detail panels, and forms. |
| `--bg-elevated` | `surface/elevated` | `#FFFFFF` | `#21262F` | Modals, dropdowns, drawers, interactive buttons, active nav, Stack Health pill. |
| `--bg-subtle` | `surface/subtle` | `#F1F5F9` | `#1E232C` | Inset chips, port/version pills, `kbd` badges, VendorTile containers. |
| `--bg-hover` | `surface/hover` | `#E6EEF7` | `#272D38` | Hover fill for table rows, inactive nav items, and ghost buttons. |
| `--bg-code-well` | `surface/codeWell` | `#14171C` | `#0B0E13` | Hybrid Dark Code Well canvas (recessed deeper in Full Dark Mode). |
| `--bg-disabled` | `surface/disabled` | `#F1F5F9` | `#12151A` | Disabled surface container background. |
| `--border-subtle` | `border/subtle` | `#DBE4EE` | `#FFFFFF1A` | `1px` non-interactive structural dividers across panels, cards, and table rows. |
| `--border-strong` | `border/strong` | `#7A8CA3` | `#6B778C` | Interactive control border (`3.43:1` Light / `3.71:1` Dark: PASS SC 1.4.11). |
| `--text-primary` | `text/primary` | `#0F1729` | `#ECEFF4` | Page headings, primary values, domain titles, active nav labels. |
| `--text-muted` | `text/muted` | `#475569` | `#94A3B8` | Metadata, file paths, helper text, eyebrows (`7.58:1` Light / `6.68:1` Dark). |
| `--brand-accent` | `brand/accent` | `#0284C7` | `#58A6FF` | Non-text accents in Light: focus rings, active edges, icons, toggles (`>= 3:1`). |
| `--brand-primary-text` | `brand/primaryText` | `#0369A1` | `#58A6FF` | Inline accent links & small brand text (`5.93:1` Light AA / `7.15:1` Dark AAA). |
| `--brand-cta-fill` | `brand/ctaFill` | `#0369A1` | `#388BFD` | Filled Primary CTA background (`5.93:1` Light / `5.44:1` Dark; hover `#075985` / `#58A6FF`). |
| `--brand-cta-ink` | `brand/ctaInk` | `#FFFFFF` | `#0B0E13` | Label ink on `--brand-cta-fill`. |
| `--brand-wash` | `brand/wash` | `#0284C714` | `#58A6FF1A` | Subtle wash for selected sidebar rows, table rows, and active pills. |
| `--control-knob-on` | `control/knobOn` | `#FFFFFF` | `#FFFFFF` | Unified white switch thumb when ON. |
| `--control-knob-off` | `control/knobOff` | `#FFFFFF` | `#CBD5E1` | Switch thumb when OFF. |
| `--control-track-off` | `control/trackOff` | `#94A3B8` (`#64748B` border `4.76:1`) | `#334155` (`#6B778C` border `3.71:1`) | Inactive toggle switch track (PASS SC 1.4.11 `>= 3.0:1`). |
| `--control-disabled-bg` | `control/disabledBg` | `#E2E8F0` | `#232934` | Disabled control fill (replaces illegible `opacity: 0.45` ghosts). |
| `--control-disabled-text` | `control/disabledText` | `#475569` | `#8E96A4` | Disabled control foreground label ink. |
| `--status-running-dot` / `text` / `bg` | `status/runningDot`, `runningText`, `runningBg` | `#0D9488` / `#0F766E` / `#0D94881A` | `#34D399` / `#34D399` / `#34D3991A` | Running, Ready, Live, Enabled, and OK indicators (`28%` border alpha on pills). |
| `--status-error-text` / `border` / `bg` | `status/errorText`, `errorBorder`, `errorBg` | `#B91C1C` / `#DC26264D` / `#DC262614` | `#F87171` / `#F871714D` / `#F871711A` | Stop/Delete actions, `[error]`, N+1 tags, syntax errors, failure alerts. |
| `--status-warning-dot` / `text` / `border` / `bg` | `status/warningDot`, `warningText`, `warningBorder`, `warningBg` | `#D97706` / `#B45309` / `#D977064D` / `#D9770614` | `#FBBF24` / `#FBBF24` / `#FBBF244D` / `#FBBF241A` | Port conflicts, `[warn]` log lines, UAC on-demand notices, slow query flags. |
| `--status-info-text` | `status/infoText` | `#0369A1` | `#58A6FF` | Recommended starter badges, `[notice]` tags, informational callouts. |
| `--overlay-scrim` | `overlay/scrim` | `#0F172959` | `#00000080` | Modal and drawer backdrop scrim (`top: 40px` strictly below Titlebar). |

### 3.2 Tailwind CSS v4 Hybrid Dark Code Well Mechanism

`design/tokens.css` defines a Tailwind v4 custom variant and scoped `[data-well-theme="dark"]` token override block alongside `@theme inline` semantic mappings:

```css
@custom-variant dark (&:where(.dark, .dark *, [data-well-theme="dark"], [data-well-theme="dark"] *));
```

Because semantic utilities inline `var(--*)` via `@theme inline`, placing `data-well-theme="dark"` on any code editor, terminal, or log container inside Light Mode automatically switches every descendant surface, border, text color, and `dark:*` utility to Neutral Graphite Dark (`#14171C` well canvas; `#0B0E13` when nested inside Full Dark Mode) with zero CSS overrides or specificity hacks.

### 3.3 Verified WCAG 2.2 AA & SC 1.4.11 Contrast Matrix

All pairings below are mathematically verified (`>= 4.5:1` for normal text per SC 1.4.3; `>= 3.0:1` for non-text UI boundaries, icons, and focus indicators per SC 1.4.11).

| Pairing (Foreground on Background) | Mode | Computed Ratio | WCAG 2.2 Status |
| :--- | :--- | :---: | :--- |
| `#0F1729` on `#FFFFFF` | Light | `17.86 : 1` | Pass AAA (Normal & Large) |
| `#0F1729` on `#F4F8FC` | Light | `16.73 : 1` | Pass AAA (Normal & Large) |
| `#0F1729` on `#EEF3F9` | Light | `16.01 : 1` | Pass AAA (Normal & Large) |
| `#475569` on `#FFFFFF` | Light | `7.58 : 1` | Pass AAA (Muted Text) |
| `#FFFFFF` on `#0369A1` | Light | `5.93 : 1` | Pass AA (Mandatory Light Primary CTA Fill) |
| `#0369A1` on `#FFFFFF` | Light | `5.93 : 1` | Pass AA (Inline Links & Info Text) |
| `#FFFFFF` on `#0284C7` | Light | `4.09 : 1` | FAIL AA Normal Text (Reserve `#0284C7` strictly for icons, borders, active edges & focus rings: Pass SC 1.4.11) |
| `#7A8CA3` on `#FFFFFF` | Light | `3.43 : 1` | Pass SC 1.4.11 (`--border-strong` Inputs & Outlined Buttons) |
| `#64748B` on `#FFFFFF` | Light | `4.76 : 1` | Pass SC 1.4.11 (`--control-track-off-border` around `#94A3B8` Track) |
| `#0F766E` on `#FFFFFF` | Light | `5.47 : 1` | Pass AA (Running/Ready Pill Text) |
| `#0D9488` on `#FFFFFF` | Light | `3.74 : 1` | Pass SC 1.4.11 (Running Dots & Icons) |
| `#B91C1C` on `#FFFFFF` | Light | `6.47 : 1` | Pass AA (Error & Destructive Text) |
| `#B45309` on `#FFFFFF` | Light | `5.02 : 1` | Pass AA (Warning Pill Text) |
| `#D97706` on `#FFFFFF` | Light | `3.19 : 1` | Pass SC 1.4.11 (Warning Dots & Icons) |
| `#ECEFF4` on `#191D24` | Graphite Dark | `14.71 : 1` | Pass AAA (Normal & Large) |
| `#94A3B8` on `#191D24` | Graphite Dark | `6.68 : 1` | Pass AA (Muted Text) |
| `#0B0E13` on `#388BFD` | Graphite Dark | `5.44 : 1` | Pass AA (Mandatory Dark Primary CTA Fill) |
| `#58A6FF` on `#14171C` | Graphite Dark | `7.15 : 1` | Pass AAA (Links, Accents & Info Text) |
| `#6B778C` on `#191D24` | Graphite Dark | `3.71 : 1` | Pass SC 1.4.11 (`--border-strong` & `--control-track-off-border`) |
| `#34D399` on `#191D24` | Graphite Dark | `8.79 : 1` | Pass AAA (Running/Live) |
| `#F87171` on `#191D24` | Graphite Dark | `6.11 : 1` | Pass AA (Errors) |
| `#FBBF24` on `#191D24` | Graphite Dark | `10.12 : 1` | Pass AAA (Warnings) |
| `#ECEFF4` on `#14171C` / `#0B0E13` | Code Well | `15.6` / `16.77 : 1` | Pass AAA (Logs / Terminal / CodeMirror 6) |
| `#0F1729` on `#FFFFFF` (`12px` quiet zone) | QR Invariant (Light & Dark) | `17.86 : 1` | Locked Light QR Frame (Never inverted in Dark Mode) |

---

## 4. Typography Rules, Self-Hosted Fonts & Copy Policy

- **Self-Hosted Subsetted Fonts:** Both `Geist` (UI Sans) and `JetBrains Mono` (Developer Monospace) are self-hosted as subsetted Latin/Latin-Ext `.woff2` bundles (`/fonts/Geist-Variable.woff2`, `/fonts/JetBrainsMono-Variable.woff2`) tuned for Windows ClearType rendering. Never rely on unbundled OS font fallbacks. Serif fonts are never used.
- **Minimum Operational Monospace = `12px`:** All operational monospace surfaces (`Widget/StackHealthPill`, `Version Pill`, `kbd` shortcut chips, port numbers, RAM/CPU telemetry, timestamps, byte sizes, cron expressions, and code/log panes) enforce a strict **`12px` (`0.75rem`) minimum** (`line-height: 18px`) with `font-variant-numeric: tabular-nums` and `font-variant-ligatures: none`. Blurry `11px` ClearType monospace is banned.

| Role | Size (px / rem) | Line Height | Weight | Tracking | Notes |
| :--- | :--- | :--- | :---: | :--- | :--- |
| Onboarding Hero Title | `clamp(24px, 2.2vw, 28px)` (`1.5rem-1.75rem`) | `1.25` | `600` | `-0.02em` | Centered only inside onboarding wizard. |
| Page Title (`App/PageHeader`) | `16px` (`1rem`) | `24px` (`1.5`) | `600` | `-0.01em` | Compact `44px` sticky header H1, Sentence case. |
| Card / Section Header | `15px` (`0.9375rem`) | `22px` (`1.46`) | `600` | `-0.01em` | Primary Ink (`--text-primary`). |
| Body Prose | `14px` (`0.875rem`) | `22px` (`1.57`) | `400` | `0` | Explanatory paragraphs (`max-width: 65ch`). |
| Body & Controls | `13px` (`0.8125rem`) | `20px` (`1.54`) | `400` / `500` | `0` | Desktop inputs, table rows, primary buttons. |
| Control Small & Validation Errors | `12px` (`0.75rem`) | `16px` (`1.33`) | `500` | `0` | Compact toolbar controls, badges, and inline error messages (minimum `12px`, never `11px`). |
| Sidebar Group Eyebrow | `11px` (`0.6875rem`) | `16px` (`1.45`) | `600` | `+0.03em` | Muted Ink (`--text-muted`), Sentence case. |
| Monospace Meta / Log / `kbd` | `12px` (`0.75rem`) min | `18px` (`1.5`) | `400` / `500` | `0` | `JetBrains Mono`, `tabular-nums`, ligatures off. |

- **UI Copy Policy:**
  - **Casing:** Default to **Sentence case** for all page titles, card headers, navigation items, buttons, form labels, badges, tooltips, alerts, empty states, and Bahasa Indonesia UI copy. Reserve Title Case strictly for proper nouns and official product names (`MyEnv`, `Nginx`, `PHP`, `Laravel`, `Next.js`, `React`, `Vite`, `WordPress`, `Windows`, `MySQL`, `MariaDB`, `PostgreSQL`, `Redis`, `Mailpit`, `MongoDB`, `Qdrant`, `Ollama`, `GitHub`, `Claude Code`, `Cursor`, `VS Code`, `Gemini CLI`).
  - **Direct Technical Tone:** Every CTA states the concrete action (`Create hello.test`, `Open DbGate`, `Start group`, `Diagnose & fix`, `Allow once`). Zero marketing hype, zero em dash characters (U+2014), zero emojis, and zero fixed-width translated buttons (allow `+30%` Bahasa Indonesia expansion).

---

## 5. Spacing, DPI Responsive Matrix, Borders, Radius & Elevation

### 5.1 Spacing, Windows 150% DPI (`1280x672`) & Responsive Collapse Matrix
- **Base Scale:** Strict `4px` (`0.25rem`) spatial scale (`4, 8, 12, 16, 20, 24, 32px`). Zero off-grid spacing literals (`6px`, `10px`, `14px`, `28px`) in master layouts.
- **Resizable Split Panes:** All multi-pane desktop views (Dashboard master-detail, Site Detail split, Services Dual-Mode Config Editor, Debug Logs tree + console, Dumps list + payload inspector, Toolbox Code Playground) MUST use **`react-resizable-panels`** with keyboard-resizable drag handles (`>= 4px` visual hairline / `8px` hit target).
- **Breakpoint & DPI Matrix:**
  - **`>= 1367px` (`1440x900`, `1920x1080 @ 100%`):** Expanded `220px` sidebar + up to 3 simultaneous resizable panes.
  - **`1080px-1366px` (Windows 11 14" Laptop `1920x1080 @ 150%` DPI = `1280x672` CSS px):** Expanded `220px` sidebar with `flex-1 overflow-y-auto min-h-0` center nav (10 main destinations fit `<= 580px` with zero clipping of pinned Stack Health or Settings); **maximum 3 simultaneous panes** (Site Detail folds 4th `At a glance` panel into a top summary strip).
  - **`960px-1079px` (Split-Screen Narrow `960x900`):** Sidebar auto-collapses to `64px` Icon Rail with tooltips and `absolute start-0` `2px` active indicator; 3-column grids fold to 2 columns; Dashboard Inspector opens as a slide-over drawer.
  - **`< 1024px`:** Sticky Page Header hides `kbd` chips and collapses `Reload` to a `28x28px` icon-only button while retaining the split Master Stack Control.
  - **`< 768px`:** Single-column vertical stack with zero horizontal overflow; sidebar becomes a slide-over navigation sheet (`Esc` dismiss + focus restore); minimum `44x44px` hit targets.

### 5.2 Border System & Radius Hierarchy
- **1px Architectural Hairlines:** Subtle structural lines (`--border-subtle`: `#DBE4EE` Light / `#FFFFFF1A` Dark) divide chrome, cards, and table rows; interactive control borders (`--border-strong`: `#7A8CA3` Light / `#6B778C` Dark) guarantee `>= 3.0:1` WCAG SC 1.4.11 contrast on inputs, selects, and outlined buttons.
- **4-Tier Radius Scale:**
  - **Main Cards, Panels, Modals, Drawers & Code Wells:** `12px` (`--radius-card`).
  - **Inputs, Buttons, Inner Cards, Vendor Tiles & Active Nav Rows:** `8px` (`--radius-control`).
  - **Technical Metadata Chips (Ports, Versions, `kbd` Shortcuts, Git Branch Chips):** `6px` (`--radius-chip`).
  - **Status Pills & Toggle Switches Only:** `9999px` (`--radius-pill`).

### 5.3 Elevation & Depth
- **Light Mode:** Grounded cards on Ice Canvas (`#F4F8FC`) with `1px` `--border-subtle` and whisper shadow (`0 1px 2px rgba(15, 23, 41, 0.05)`). Overlays use architectural lift (`0 12px 32px rgba(15, 23, 41, 0.12)`) above `--overlay-scrim` (`#0F172959`) starting at `top: 40px`.
- **Dark Mode:** Zero heavy card drop shadows. Hierarchy comes from stepped Neutral Graphite luminance (`#0F1217` canvas -> `#14171C` rail -> `#191D24` card -> `#21262F` elevated) plus `1px` `#FFFFFF1A` hairlines.

---

## 6. Iconography & Service Vendor Badges

- **UI Control Icons:** `Lucide Icons` (`lucide-react`) rendered uniformly at `strokeWidth={1.5}` (`16px` buttons/inputs/tables, `18px` sidebar, `20px` empty states). Zero stray `#D9D9D9` fills on stroked vector icons. Directional icons (back arrows, chevrons, breadcrumb separators) MUST use SVG components with `rtl:rotate-180` (never hardcoded ASCII `<-`, `->`, or `>`).
- **Vendor & Framework Badges:** Official curated SVG marks rendered through `<VendorIcon name="..." size={32|40} />` (zero text-layer monograms) inside `32x32px` or `40x40px` rounded tiles (`8px` radius, `--bg-subtle` fill, `1px` `--border-subtle`), contrast-audited `>= 3.0:1` on both `#F1F5F9` (Light) and `#1E232C` (Dark).

---

## 7. Shared App Chrome Architecture (Tauri v2 Win32 & macOS Contract)

Every desktop screen inherits this persistent 3-region App Shell:

1. **Slim Custom Titlebar (`40px` height, `z-50` ALWAYS above modals and drawers, `--bg-sidebar`, `1px` `--border-subtle` bottom border):**
   - **Overlay Safe-Area Rule:** Every modal backdrop scrim, Command Palette, and Toolbox Drawer MUST start at **`top: 40px`** (`height: calc(100dvh - 40px)`), leaving `App/Titlebar` draggable and clickable at all times.
   - **Windows 10/11 Native Caption Controls:** `Minimize`, `Maximize/Restore`, and `Close to tray` are **`46x40px` flush right (`padding-inline-end: 0`)** for Fitts's Law corner throws, wired to Win32 **`WM_NCHITTEST`** returning **`HTMAXBUTTON`** on Maximize to enable native **Windows 11 Snap Layouts**.
   - **macOS Parity:** Applies **`ps-[78px]`** traffic-light clearance on the start side of `App/Titlebar`.
   - **Onboarding Native Chrome Rule:** All Onboarding Wizard screens MUST render the `40px` native window controls bar (`46x40px` flush right on Windows; `ps-[78px]` on macOS) so users are never trapped inside a frameless window.
   - **Left & Right Controls:** Left holds `MyEnv` logo + wordmark (`220px` slot) and persistent `28x28px` `PanelLeft` toggle button locked at a constant horizontal coordinate (`data-tauri-drag-region="false"`). Right holds `12px` mono version chip, language selector (meridian Globe SVG + chevron), `28x28px` theme toggle (`Moon`/`Sun`), and native window controls.
2. **Collapsible Left Sidebar (`220px` expanded <-> `64px` Icon Rail collapsed; never hidden to `0px` on desktop):**
   - **10 Main Destinations (v1.0 Pruned IA) inside `flex-1 overflow-y-auto min-h-0` Scroll Center (fits `<= 580px` at 150% DPI without clipping):**
     - *Primary:* `Dashboard`, `Startup Groups`, `Sites` (static teal dot + site count pill).
     - *Stack:* `Services`, `Databases`, `Network`, `Tools` (`.myenv` CLI shims, Windows PATH Editor, Composer/PIE, Laragon/XAMPP/Herd Importer, Defender exclusions).
     - *Debug & Automation:* `Debug` (unified 3-tab module: `Logs | Dumps | Mailpit`), `Cron`, `AI & MCP`.
   - **Active Nav State:** `--bg-elevated` row (`8px` radius), `1px` `--border-subtle`, `2px` `--brand-accent` start-edge vertical bar (`absolute start-0` in Icon Rail so the icon stays optically centered inside `36x36px`), `600` ink. Group dividers in Icon Rail use `--border-strong` for clear visual contrast.
   - **Pinned Bottom Area (Never Clipped):** `Widget/StackHealthPill` (`12px` mono telemetry `6 running · MCP :7685`, helper state variants `Daemon active | UAC mode | Degraded`) + pinned `Settings` row.
3. **Sticky Page Header (`44px` height, `1px` `--border-subtle` bottom border):**
   - **Left:** `16px` SemiBold Page Title or clickable breadcrumb trail using SVG `ArrowLeft` / `ChevronRight` (`rtl:rotate-180`), aligned vertically with `PanelLeft` above.
   - **Right:** **Split Master Stack Control** (two adjacent sibling controls: left `<button>` showing `● Laravel Core` / `● Stack blocked` opening Startup Groups + separate right `<button role="switch">` toggling ON/OFF; nested `<button>` inside `<button>` is strictly banned), followed by `Re-apply`, `Reload`, a `1px x 16px` divider, and drawer triggers for **Terminal** (`` Ctrl+` ``) and **Toolbox** (`Ctrl+Shift+T`) with `12px` mono `6px`-radius `kbd` chips.

---

## 8. NFR-Safe Frontend Stack & Core Component Stylings

### 8.1 NFR-Safe Frontend Architecture Contract (`< 25 MB` Installer · `< 120 MB` Idle RAM · `< 1.5s` Cold Start)
- **CodeMirror 6 (`@codemirror/*`)** replaces Monaco Editor for all raw config/VHost/playground editing (`~200 KB` gzipped, `~15-30 MB` RAM). `php.ini` Dual-Mode sync uses a **lossless CST span-patcher** (locking Visual Form on syntax error to preserve user comments), and `.env` editing uses a **Structured Key-Value Masked Editor** (preventing masked placeholder overwrite corruption).
- **Classic Native OS Tray Menu** is the v1.0 default (saving `45-75 MB` persistent idle WebView2 RAM). The **`320x480` Modern System Tray Popover** is an optional on-demand mode in Settings with `>= 12px` separation and `>= 28-32px` height between `Stop all` and `Quit`.
- **Zustand State Store** replaces `keep-mounted` DOM subtrees for the Developer Toolbox Drawer and inactive tabs (saving `120-300 MB` RAM while preserving draft state cleanly).
- **Rust Ring Buffer + Tauri v2 `Channel` Batching (`32-50ms`) + `@tanstack/react-virtual`** are mandatory for Logs, Dumps, Sites Grid, Cron run history, and MCP Audit Log.
- **10-Tool Lean Developer Toolbox v1.0** replaces the 32-tool suite (deferring Rust Image Studio codecs and Custom Webviews to v2.0).
- **1 Multi-Call Rust Binary** unifies the main executable, helper daemon subcommand, and MCP `stdio` bridge subcommand (saving `4-7 MB` compressed NSIS installer size).

### 8.2 Core Component Stylings
- **Buttons:**
  - *Primary Action:* `--brand-cta-fill` (`#0369A1` Light / `#388BFD` Dark) with `--brand-cta-ink` (`#FFFFFF` Light / `#0B0E13` Dark), hover `--brand-cta-hover` (`#075985` / `#58A6FF`), `600` weight, `8px` radius, `28px` (`sm`) or `34px` (`md`) desktop height, `12px` or `16px` horizontal padding, zero neon outer glow.
  - *Secondary Outlined:* `--bg-elevated` fill, `1px solid var(--border-strong)` (`#7A8CA3` Light / `#6B778C` Dark: PASS SC 1.4.11), `--text-primary` ink, `8px` radius, hover `--bg-hover`.
  - *Destructive Secondary:* `--bg-elevated` fill, `1px solid var(--status-error-border)`, `--status-error-text` ink (`#B91C1C` Light / `#F87171` Dark), hover `--status-error-bg`.
  - *Disabled State:* Explicit `--control-disabled-bg` (`#E2E8F0` / `#232934`) and `--control-disabled-text` (`#475569` / `#8E96A4`) with `cursor: not-allowed` (no raw `opacity: 0.45` ghosts).
- **Inputs, Selects & Search Bars:** Visible `<label>` positioned `8px` above the field (`12px` Medium `--text-primary`), never placeholder-only. Field fill `--bg-surface`, `1px solid var(--border-strong)`, `8px` radius, `36px` height, `13px` text; focus ring `2px solid var(--brand-accent)` with `2px` offset; validation error below in `12px` Medium `--status-error-text` paired with an alert icon.
- **Toggle Switches:** `36x20px` pill track (`--brand-accent` or `--status-running-dot` when ON; `--control-track-off` `#94A3B8` + `#64748B` border Light / `#334155` + `#6B778C` border Dark when OFF, passing SC 1.4.11) with unified `#FFFFFF` `--control-knob-on` and `#FFFFFF`/`#CBD5E1` `--control-knob-off`.
- **Status Pills & Badges:** Capsule (`9999px`) pairing hue, icon/dot, and text: Running (`--status-running-bg` + `28%` border + dot + text), Warning (`--status-warning-bg` + `--status-warning-border` + dot + text), Error (`--status-error-bg` + `--status-error-border` + text), Info (`--status-info-bg` + `--status-info-border` + `--status-info-text`), Neutral (`--bg-subtle` + `--border-subtle` + `--text-muted`).
- **Toasts (`Success`, `Undo >= 8s`, `Error`):** Elevated `--bg-elevated` card with `--shadow-overlay`, `1px` semantic border, close `x` button, and for Undo toasts: minimum `8000ms` timer, mandatory `pause-on-hover` and `pause-on-focus`, plus `Ctrl+Z` shortcut (`WCAG SC 2.2.1`).
- **Dashboard Stack Topology Canvas (Functional Dot-Grid Exception):** Only the upper Interactive Stack Topology card on Dashboard uses a `16px` dot-grid (`--topology-dot`: `#0F172914` Light / `#FFFFFF0F` Dark) as a spatial coordinate plane for Bezier routing edges. No other screen uses a dot-grid background.

---

## 9. Unified 7-State Screen Matrix, Keyboard Precedence, Accessibility & i18n/RTL

### 9.1 Unified 7-State Screen Matrix (100% Aligned with `docs/USER_FLOW.md` v1.3)
Every data-driven v1.0 screen implements this exact canonical 7-state matrix:
1. **First-Run / Zero-Data:** Guided starter card naming the capability and offering one primary CTA.
2. **Empty (User Cleared):** Calm cleared summary distinct from First-Run (e.g., all services stopped or logs cleared) with clear recovery action.
3. **Filtered-Empty (No Match):** Displays active search/filter chips and a 1-click `Clear filters` button to restore all items.
4. **Loading / Skeleton (Zero-CLS):** Dimension-matched shimmer blocks (`--skeleton-shimmer`: `#E6EEF7` Light / `#1E232C` Dark) naming what is loading; never a bare unlabeled spinner.
5. **Partial / Degraded:** Inline amber warning banner (e.g., `04` Port 80/443 conflict including `PID 4 HTTP.sys` safe detection, Helper Daemon unreachable with UAC fallback, or Windows-unsupported disabled feature with explicit reason label).
6. **Error / Retry:** Inline crimson alert banner (`--status-error-bg` / `--status-error-border` / `--status-error-text`) naming error code, plain-language cause, and 1-click remediation (`Retry`, `Open log`, or `44` `Revert last valid`).
7. **Offline / Stale Cache:** Local stack remains 100% functional offline; upstream version catalogs, downloads, and public tunnels show explicit `Offline (cached)` status and `Retry`.

### 9.2 Keyboard Shortcut Precedence Matrix (Zero Keyboard Traps)

| Shortcut | Action | Precedence & Focus Scope Contract | Conflict-Free Alias / Fallback |
| :--- | :--- | :--- | :--- |
| `Ctrl+K` | Open **Command Palette (`07`)** | **Yields** to `xterm.js` (PTY Terminal) and CodeMirror 6 when focused. Never used for Toolbox Search. | `Ctrl+Shift+P` (global) |
| `/` (or `Ctrl+F`) | Focus **Toolbox Search** (`06`) | Active inside Toolbox Drawer when focus is outside text inputs/editors. | `Ctrl+F` |
| `Ctrl+B` | Toggle **Left Sidebar** (`220px` / `64px`) | **Yields** to `xterm.js` so `tmux` prefix `Ctrl+B` works uninterrupted. | `Ctrl+Alt+B` |
| `` Ctrl+` `` | Toggle **Embedded PTY Terminal Drawer (`05`)** | Matched via `event.code === 'Backquote'` across international keyboard layouts. | `Ctrl+J` |
| `Esc` | Dismiss Modal, Popover, Command Palette, or Toolbox Drawer | Restores focus to originating trigger. **`Esc` NEVER closes Embedded PTY Terminal Drawer (`05`)** (Vim/Neovim-safe). | `` Ctrl+` `` / `Ctrl+J` or Close button |
| `Ctrl+S` | Save active **CodeMirror 6** editor | Scoped strictly to active editor container; never emits XOFF freeze into terminal PTY. | Editor toolbar `Save` button |
| `Tab` / `Shift+Tab` | Sequential focus traversal (`WCAG SC 2.4.3`) | Inside `07 Command Palette`, strictly WCAG focus navigation (never hijacked for sub-actions). | Palette sub-actions: `Alt+Enter` or `ArrowRight` (`ArrowLeft` in RTL) |
| `Ctrl+Shift+T` | Toggle **Developer Toolbox Drawer (`06`)** | Opens below `App/Titlebar` (`top: 40px`) restoring Zustand state. | Header `Toolbox` trigger |
| `Ctrl+Z` | Trigger active **Undo Toast** (or editor undo) | Active throughout `>= 8s` pause-on-hover/focus Undo window (`SC 2.2.1`). | Toast `Undo` button |

### 9.3 Accessibility, Destructive Safety & i18n/RTL Contracts
- **Focus & Semantics:** Native `<button>` / `<a href>` semantics, zero nested interactive controls, unclipped `2px solid var(--brand-accent)` `:focus-visible` ring with `2px` offset, and `@media (forced-colors: active)` fallback.
- **Destructive & MCP Guards:** `26 MCP Approval` defaults to `Allow once` (`Deny` for destructive tools; `Allow & remember` never Primary CTA and blocked for destructive calls; `30s` countdown + OS toast + queue counter); `42` split into `42a Snapshots` (Restore confirmation + auto pre-restore backup) and `42b Delete Typed-Confirm`.
- **QR Code Invariant:** Every QR Code renders inside `.myenv-qr-frame` (`#0F1729` on `#FFFFFF` + `12px` quiet zone) in both Light and Dark modes.
- **RTL & BiDi Architecture:** English default (`en.json`), full Bahasa Indonesia (`id.json`), and user drop-in locales at `<DataDir>\lang\<code>.json`. All layout spacing uses CSS logical properties (`ms-*`, `me-*`, `ps-*`, `pe-*`, `start-0`, `end-0`, `text-start`). Every file path, port number, URL, CLI flag, and code token MUST be wrapped in `<bdi dir="ltr">` (`unicode-bidi: isolate`), and directional SVG icons MUST apply `rtl:rotate-180`.

---

## 10. Scope Boundary: Pruned v1.0 Workspace vs v2.0 Archive

### 10.1 Canonical Local Dev Fixture Workspace (v1.0 Core)
- **Sites (6):** `shop.test` (Laravel · PHP 8.4.5, `C:\Users\dev\Sites\shop`, `43 MB · 0.2% CPU`, branch `main`, starred), `api.test` (Laravel · PHP 8.4.5), `docs.test` (Next.js · Node 22.14 · dev `:3001`), `storefront.test` (React · Vite · dev `:5173`), `portal.test` (WordPress · PHP 8.3.16), `sandbox.test` (Plain PHP · PHP 8.4.5).
- **Services & Standalone Databases (v1.0):** `Nginx 1.27.4` (`:80`, `SSL :443`), `PHP 8.4.5` (`:9000` + Windows `.dll` Extension Catalog), `Node.js 22.14.0`, `MySQL 8.4.3` (`:3306`), `MariaDB 11.4.4 LTS` (parallel `:3307`), `PostgreSQL 17.2` (`:5432`), `SQLite`, `MongoDB 8.0`, `Qdrant`, `Redis 7.4.2` (`:6379`), `Mailpit 1.22` (`:1025` / `:8025`), `FrankenPHP` (Windows disabled: `Linux/macOS/WSL only`).
- **Network Hub (v1.0):** Cloudflare Quick/Named Tunnels & `frpc` (with locked Light Mobile QR card & `APP_DEBUG=true` guard), Visual Windows Hosts (`Local Dev` / `Staging Override`), Embedded Wildcard DNS (`:53`), Network Proxy, and Local Root CA (`rcgen`).
- **Startup Groups (3):** `Laravel Core` (Default), `Frontend Docs`, `Local AI Lab`.
- **Debug (`Logs | Dumps | Mailpit`), Tools (`.myenv` CLI, PATH, Composer/PIE, Laragon/XAMPP/Herd Importer, Defender Exclusions), Cron, AI & MCP (`18`, `24` List/2D, `25` Ollama/`llama.cpp` + VRAM + n8n, `26`, `36`), Lean 10-Tool Toolbox (`06`), Settings (incl. Updates, Backup/Restore, 3-Tier Reset) & Classic Native OS Tray (default) + Optional `320x480` Modern Tray Popover.**

### 10.2 Explicitly Archived to `v2.0` (Out of v1.0 Scope)
- **Wave 8 Multi-Node DB Clusters & Exotic DBs (`50`-`55`):** MySQL GTID/Group Replication, MariaDB Cluster, PostgreSQL WAL Streaming, MongoDB Replica Set, ClickHouse, Neo4j, and SQL Server -> **`v2.0` Archive**.
- **Wave 9 Remote Servers (`56`-`61`):** Vendor-Neutral BYO Linux SSH, Synced SFTP, Dual-Mode Deploy, `systemd`, Certbot, and UFW Firewall -> **`v2.0` Archive**.
- **Wave 9 32-Tool Toolbox Expansion, Rust Image Studio (`63`) & Custom Webviews (`62`)** -> **`v2.0` Archive** (10-tool lean Toolbox ships in v1.0).
- **Containers: Podman & Docker (`32`, `48`)** -> **`v2.0` Archive** (preserves native-first zero-Docker/WSL v1.0 vision).
- **AI Memory 3D Graph & `CLIProxyAPI` Router:** 3D Graph permanently cut; `CLIProxyAPI` deferred to `v1.5`/`v2.0`.
- **Manual Dark Mode Duplicate Screens:** Replaced by native FigCraft Variable Mode Light/Dark switching.

---

## 11. Explicit Banned Anti-Patterns (`NEVER DO`)

Any screen, component, stylesheet, or copy violating these rules is rejected:

1. **Zero legacy Obsidian hexes or unverified WCAG claims:** Never reintroduce purged legacy dark hexes or place white normal-size text on `#0284C7` (`4.09:1` FAIL); always use `#0369A1` (`5.93:1`) for Light Primary CTA fills and inline accent links.
2. **Zero buried Titlebars or frameless traps:** Never start modal scrims or drawers at `y=0` covering `App/Titlebar`, never omit native window controls on Onboarding, and never shrink Windows caption controls below `46x40px` flush right.
3. **Zero nested interactive controls or keyboard traps:** Never place a `<button role="switch">` inside another `<button>`, never let `Esc` close the Embedded PTY Terminal Drawer, never hijack `Tab` in Command Palette, and never let `Ctrl+K` or `Ctrl+B` override focused `xterm.js` / CodeMirror 6.
4. **Zero inverted Dark Mode QR codes or sub-12px operational monospace:** Keep QR frames locked `#0F1729` on `#FFFFFF` with `12px` quiet zone, and enforce `>= 12px` tabular monospace on all operational telemetry and `kbd` chips.
5. **Zero ASCII directional arrows or unisolated RTL technical strings:** Never hardcode `<-`, `->`, or `>` in UI labels/breadcrumbs (use SVG + `rtl:rotate-180`), and wrap all paths, ports, URLs, and CLI strings in `<bdi dir="ltr">`.
6. **Zero commercial promo chrome, em dashes (U+2014), emojis, or fake SaaS telemetry:** Keep every label factual, Sentence case, and directly tied to real local developer workstation state.
7. **Zero opaque `#000000` surfaces, neon glows, page-wide glassmorphism, or endless pulsing status dots:** Keep surfaces within locked Architectural Light and Neutral Graphite Dark tokens.
8. **Zero uniform pill radius everywhere or off-grid spacing:** Reserve `9999px` strictly for status pills and toggle switches; follow the strict `4px` spatial scale.
9. **Zero NFR-breaking eager dependencies in v1.0:** Do not reintroduce Monaco Editor, `keep-mounted` hidden DOM trees, `three.js` 3D graphs, eager second WebView2 tray windows, or multi-binary Rust sidecars.
10. **Zero decorative dot grids outside Dashboard Topology:** Keep all other screen canvases clean and solid (`--bg-canvas` / `--bg-surface`).
