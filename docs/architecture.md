# StorByte architecture (Phase 1)

```text
Tauri UI (React)
      │ IPC
Rust core
  ├── config / settings
  ├── auth (Google OAuth PKCE + Credential Manager)
  ├── metadata (SQLite)
  ├── filesystem (WinFsp)
  ├── blocks / cache / scheduler / prefetch
  ├── export (.storbytelink)
  └── providers::GoogleDriveProvider
          │
    Google Drive API (direct from PC)