# MyEnv

Aplikasi desktop Windows untuk mengelola _local development environment_ — pengganti Laragon/XAMPP/Herd — dibangun dengan Tauri v2 (Rust, satu multi-call binary `myenv.exe` + React 19 + TypeScript + Vite).

Status: **Phase 0–4 sudah diimplementasikan**. Phase 0 (bootstrap), Phase 1 (privileged helper, port registry, supervisor, multi-runtime CA), Phase 2 (service engine, PTY, CodeMirror 6), Phase 3 (sites, startup groups, `.myenv`, 6 portable DB) dan Phase 4 (custom modules non-shell, network tunnels, embedded DNS/FTP/HTTP, proxy secrets, QR) berada di branch `phase-4`. Phase 5–9 belum dikerjakan — lihat [docs/IMPLEMENTATION_PLAN.md](docs/IMPLEMENTATION_PLAN.md).

## Persyaratan

- Windows 10/11 x64 (aplikasi memakai API Windows: Job Objects, DPAPI, ACL, named pipe)
- [Bun](https://bun.sh) 1.3.14 untuk tooling frontend
- Rust stable (MSVC toolchain) — versi dipatok di `rust-toolchain.toml`
- WebView2 Runtime (sudah tersedia di Windows 11)

## Mulai cepat

```bash
bun install --frozen-lockfile   # dependensi frontend
bun run tauri dev               # jalankan aplikasi desktop (build Rust + Vite dev server)
```

Untuk mengerjakan UI saja tanpa Rust:

```bash
bun run dev                     # Vite dev server
bun run typecheck               # tsc --noEmit
bun run test                    # vitest run
bun run build                   # vite build
```

Perintah Rust:

```bash
cargo test --workspace          # seluruh test workspace
cargo fmt --all -- --check      # cek format
cargo run -p myenv-app --bin myenv -- --help
```

## Struktur repository

| Path                      | Isi                                                                                                                                       |
| ------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/myenv-core/`      | Config, `.myenv`, hosts, NIC DNS, SSL/CA, proxy secrets, QR, SQLite                                                                       |
| `crates/myenv-services/`  | Service engine, port registry, supervisor, sites, startup groups, database manager, custom modules, tunnel manager, embedded DNS/FTP/HTTP |
| `crates/myenv-helper/`    | Helper privileged (named pipe, executor, ACL)                                                                                             |
| `crates/myenv-mcp-stdio/` | Server MCP stdio                                                                                                                          |
| `src-tauri/`              | Binary `myenv.exe`: Tauri v2, tray, PTY manager, command IPC                                                                              |
| `src/`                    | Frontend React 19: `features/`, `components/`, `stores/`, `lib/ipc.ts`                                                                    |
| `design/`                 | Token desain (`tokens.css`) dan berkas Figcraft                                                                                           |
| `docs/`                   | PRD, arsitektur, rencana implementasi, manifest layanan, user flow                                                                        |
| `resources/`              | Manifest layanan dan template konfigurasi                                                                                                 |

## Pengujian dan CI

`.github/workflows/ci.yml` menjalankan dua job di `windows-latest`:

1. **Frontend** — `bun install --frozen-lockfile`, `bun run typecheck`, `bun run test`, `bun run build`
2. **Rust** — `cargo fmt --all -- --check`, `cargo test --workspace --no-fail-fast`

Test Rust menyentuh API Windows sungguhan. Beberapa test mengubah NTFS DACL (`SetNamedSecurityInfoW`) dan menyimpan rahasia lewat DPAPI, sehingga test tersebut **gagal bila dijalankan dari sesi yang tidak berhak mengubah ACL** (mis. sandbox terbatas): gejalanya `Win32 error 5`. Jalankan dari sesi Windows biasa pada mesin lokal atau dari runner CI.

## Line ending

`.gitattributes` menormalkan seluruh kode ke LF (`* text=auto`, `*.rs`/`*.ts`/`*.tsx` dengan `eol=lf`), kecuali skrip Windows (`*.bat`, `*.cmd`, `*.ps1`) yang tetap CRLF.

## Dokumentasi

- [docs/PRD.md](docs/PRD.md) — ruang lingkup produk dan NFR
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) — arsitektur 3 layer dan model keamanan
- [docs/IMPLEMENTATION_PLAN.md](docs/IMPLEMENTATION_PLAN.md) — roadmap per fase
- [docs/SERVICE_MANIFEST.md](docs/SERVICE_MANIFEST.md) — manifest 33 modul built-in
- [docs/USER_FLOW.md](docs/USER_FLOW.md) — alur pengguna
