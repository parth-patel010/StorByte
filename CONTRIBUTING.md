# Contributing to StorByte

Thanks for helping make StorByte better. This project is free and open source — small, focused PRs are welcome.

## Ways to contribute

- Fix bugs / improve reliability (mount, OAuth, delete/rename, streaming, `.storbytelink` resolution)
- Improve docs (setup, OAuth screenshots, troubleshooting)
- UX polish and unit/component tests in the desktop UI (`apps/desktop/src`)
- Tests for Rust metadata, block cache, export, scheduler, and prefetch logic (`apps/desktop/src-tauri`)
- Go control-plane API endpoints and tests (`services/api`)
- Ideas via GitHub Issues (search first to avoid duplicates)

## Roadmap

### Phase 1 (Current)
- **Desktop Virtual Drive (`apps/desktop`):** WinFsp drive mounting, multi-account Google Drive OAuth PKCE with Windows Credential Manager token storage, SQLite metadata index, ChaCha20-sealed RAM block cache, adaptive prefetch, and zero-bit `.storbytelink` export.
- **Control Plane (`services/api`):** Go 1.22 + PostgreSQL scaffold with `/health` endpoint and SQL migrations.
- **Benchmarks (`tools/bench`):** Windows harness for directory listing and first-byte read latency.

### Phase 2 (Planned / Open for Contributors)
- **CI & Automation:** GitHub Actions workflows for frontend lint/build, `go test`, and `cargo fmt` / `cargo test`.
- **Testing Coverage:** Frontend unit/component tests, plus Rust unit tests for `export`, `config`, `prefetch`, `scheduler`, and `stream_seal`.
- **Reliability & Security:** `.storbytelink` `remote_id` fallback & path validation, eliminating SQLite mutex `.unwrap()` panics, and reducing `BlockCache` lock contention.
- **Control Plane API:** Implement `/auth/*`, `/user`, `/devices*`, and `/license*` endpoints in `services/api` (keeping file bytes strictly **PC ↔ Google Drive**).

## Issue Labels & Workflow

1. **Check open issues first** and comment on an issue before starting so contributors do not duplicate work.
2. Common labels: `area: desktop`, `area: rust`, `area: frontend`, `area: api`, `area: docs`, `area: ci`, `good first issue`, `help wanted`, `swoc`.
3. **Recommended order for newcomers:**
   - Docs / templates / cleanup PRs (no WinFsp or Rust build required)
   - Frontend UI / lint / tests (`apps/desktop`, requires Node.js 20+)
   - Go API tests & handlers (`services/api`, requires Go 1.22+)
   - Rust core / WinFsp / cache / metadata (`apps/desktop/src-tauri`, requires Windows + WinFsp + MSVC Rust)

## Development setup

Follow the root [README](README.md) and [docs/setup-windows.md](docs/setup-windows.md).

Minimum path (desktop):

```powershell
cd apps\desktop
copy .env.example .env   # add your Google OAuth Desktop client
npm install
npm run tauri dev
```

You need WinFsp + MSVC Rust (`stable-x86_64-pc-windows-msvc`) for full desktop builds.

### Local Verification

Run the checks relevant to the area you changed before opening a PR:

```powershell
# Frontend (apps/desktop)
npm run lint
npm run build

# Rust core (apps/desktop/src-tauri)
cargo fmt --check
cargo test

# Go API (services/api)
go test ./...
go vet ./...
```

## Pull request guidelines

1. Fork the repo and create a branch: `fix/short-description`, `feat/short-description`, or `docs/short-description`
2. Keep changes focused — one concern per PR when possible
3. Do not commit `.env`, secrets, `node_modules`, or local `target/` / `dist/` binaries
4. Link the related issue in the PR body (e.g., `Closes #12`) and describe **what** and **why**; include repro steps for bugfixes
5. If you touch streaming/cache behavior, note any expected performance tradeoffs

## Security reminders

- Never commit `.env` or Google OAuth client secrets.
- Desktop OAuth client secrets are embedded at build time by design — treat release binaries carefully.
- `docker-compose.yml` uses weak local Postgres credentials for **development only** — never reuse them in production.

## Code of Conduct & Security

- Please read and follow our [Code of Conduct](CODE_OF_CONDUCT.md) when participating in this project.
- To report security vulnerabilities privately, please review our [Security Policy](SECURITY.md).

## License

By contributing, you agree your contributions are licensed under the MIT License.
