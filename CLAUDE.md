# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

Abacus Depreciation is a Tauri v2 desktop application for tracking fixed asset depreciation using straight-line depreciation calculations. It has a React/TypeScript frontend and a Rust backend with SQLite storage. It targets **GAAP book depreciation** for a small nonprofit/business (the kind reported on financial statements and Form 990), not business income-tax / MACRS depreciation.

The JS package manager is **bun** (`bun.lock`); money is stored as **integer cents** (`Money` type in `models.rs`).

## Commands

### Development
```bash
bun run tauri dev          # Run the full Tauri app in dev mode (frontend + backend)
bun run dev                # Run only the Vite dev server (frontend only)
```

### Build
```bash
bun run tauri build        # Build production release
bun run build              # Build frontend only (tsc && vite build)
bun test                   # Run frontend (validation) tests
```

### Rust Backend
```bash
cd src-tauri
cargo build                # Build Rust backend
cargo test                 # Rust tests (depreciation, validation, DB round-trip, roll-forward)
cargo clippy               # Lint Rust code
```

## Architecture

### Frontend (React/TypeScript)
- Single-page app in `src/App.tsx` with view-based navigation (`dashboard`, `assets`, `asset-detail`, `asset-form`)
- Uses `@tauri-apps/api/core` `invoke()` to call Rust backend commands
- Uses `@tauri-apps/plugin-dialog` for file open/save dialogs
- Type definitions in `src/types.ts` mirror Rust models

### Backend (Rust/Tauri)
- **`src-tauri/src/lib.rs`**: Application entry point, registers all Tauri commands
- **`src-tauri/src/db.rs`**: SQLite wrapper, schema, and the migration framework (`migrate()`)
- **`src-tauri/src/models.rs`**: Shared data structures incl. the integer-cents `Money` type
- **`src-tauri/src/depreciation.rs`**: Straight-line schedule + book-value/gain-loss logic (honors disposal)
- **`src-tauri/src/report.rs`**: Pure fixed-asset roll-forward computation (Form 990 Part X shape)
- **`src-tauri/src/repository.rs`**: Schedule persistence (`save_schedule`/`load_schedule`)
- **`src-tauri/src/commands.rs`**: Tauri command handlers (CRUD, settings, backup/restore, roll-forward)
- **`src-tauri/src/excel.rs`**: Excel import/export using calamine (read) and rust_xlsxwriter (write)
- **`src-tauri/src/validation.rs`**: Asset/category/import/disposal validation

### Data Flow
1. Frontend calls `invoke("command_name", { params })`
2. Tauri routes to command handler in `commands.rs` or `excel.rs`
3. Commands access SQLite via `State<Database>` (mutex-protected connection)
4. Depreciation schedules are pre-computed and stored in `depreciation_schedule` table when assets are created/updated

### Database
- SQLite database stored in platform-specific app data directory (`directories::ProjectDirs`)
- Money columns are INTEGER cents; tables: `categories`, `assets`, `depreciation_schedule`, `settings`
- Schema version tracked via `PRAGMA user_version`; migrations run inside a transaction in `db::migrate`
- Schedules are regenerated (inside a transaction) whenever asset cost/life/salvage/disposal change
- Disposal convention: full year of depreciation in the service year, **zero** in the disposal year

### Excel Import Format
Expected columns: Asset Name, Description, Category, Date Placed in Service, Cost, Salvage Value, Useful Life (Years), Donated (Yes/No), Notes
