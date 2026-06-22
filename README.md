# Abacus Depreciation

A simple desktop app for tracking **straight-line book depreciation** of fixed assets. Built with Tauri, React, and SQLite.

It is designed for a small organization — for example a nonprofit — whose bookkeeper needs clean fixed-asset records to hand to an accountant at year end. It produces **GAAP book** depreciation (the kind reported on financial statements and on IRS **Form 990**), not business income-tax / MACRS depreciation.

## Who this is for

- A bookkeeper or treasurer at a small nonprofit or small business.
- Someone who tracks a few dozen fixed assets and hands the numbers to a CPA.
- Anyone who wants a clean, offline, single-file record of asset costs, accumulated depreciation, and net book value.

If you need accelerated methods, multiple tax books (book vs. federal vs. state), or MACRS recovery tables, this is intentionally *not* that tool — those are for-profit income-tax features.

## How depreciation works here

Straight-line spreads an asset's cost (less salvage value) evenly over its useful life:

```
Annual Depreciation = (Cost − Salvage Value) / Useful Life (years)
```

**Convention (important):** a **full year** of depreciation is recorded in the year an asset is **placed in service**, and **none** in the year it is **disposed**. Pairing a full year at acquisition with zero at disposal means exactly one year of depreciation is charged across the acquire/dispose boundary, so totals always reconcile to the depreciable base. This is a recognized simplifying convention that is appropriate for an immaterial set of small-organization assets. It is applied consistently to every asset.

All money is stored internally as **integer cents**, so schedules never drift by rounding. The final year of a full-life schedule absorbs any rounding remainder so the ending book value lands exactly on salvage value.

**Key terms**

- **Cost** — what was paid (or, for a donated asset, fair value at receipt).
- **Salvage Value** — estimated value at the end of useful life (often $0).
- **Useful Life** — number of years in service.
- **Book Value** — Cost − Accumulated Depreciation.
- **Donated / In-kind** — an optional flag; donated assets are recorded at fair value and depreciate the same way.

## What you can do

- Add, edit, dispose, and reactivate assets; group them into categories.
- See a per-asset year-by-year depreciation schedule.
- Dispose an asset with a sale value and see the **gain/(loss)** immediately.
- View a **fixed-asset roll-forward** for any fiscal year (beginning, additions, depreciation, disposals, ending) with gross cost / accumulated depreciation / net book value columns that map to **Form 990 Part X lines 10a/10b/10c**.
- Set a **capitalization threshold** so the app reminds you when a cheap purchase should probably be expensed instead of capitalized.
- **Back up** and **restore** your data to a single file, and reveal where it lives on disk.
- Import assets from Excel and export reports (and the roll-forward) to Excel.

## Data Schema (SQLite)

Money columns are **INTEGER cents** (e.g. `$12.34` is stored as `1234`).

```sql
CREATE TABLE categories (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE,
    default_useful_life INTEGER,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE assets (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    description TEXT,
    category_id INTEGER REFERENCES categories(id),
    date_placed_in_service DATE NOT NULL,
    cost INTEGER NOT NULL,            -- cents
    salvage_value INTEGER NOT NULL DEFAULT 0,
    useful_life_years INTEGER NOT NULL,
    is_donated INTEGER NOT NULL DEFAULT 0,
    notes TEXT,
    disposed_date DATE,
    disposed_value INTEGER,           -- cents (sale proceeds)
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE depreciation_schedule (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    asset_id INTEGER NOT NULL REFERENCES assets(id) ON DELETE CASCADE,
    year INTEGER NOT NULL,
    beginning_book_value INTEGER NOT NULL,
    depreciation_expense INTEGER NOT NULL,
    accumulated_depreciation INTEGER NOT NULL,
    ending_book_value INTEGER NOT NULL,
    UNIQUE(asset_id, year)
);

CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL               -- e.g. capitalization_threshold (cents)
);
```

The schedule is pre-computed and stored whenever an asset's cost / life / salvage / disposal changes, inside a transaction so the asset and its schedule always commit together. The schema version is tracked with `PRAGMA user_version`; the database lives in a platform-specific app-data directory (shown under **Settings → Data & Backup**).

## Excel Import Format

Columns (in order):

| Column | Required | Notes |
|--------|----------|-------|
| Asset Name | Yes | |
| Description | No | |
| Category | No | Created automatically if new |
| Date Placed in Service | Yes | `YYYY-MM-DD` or `MM/DD/YYYY`; Excel date cells also work |
| Cost | Yes | Plain number or `$1,234.56` |
| Salvage Value | No | Defaults to 0 |
| Useful Life (Years) | Yes | |
| Donated (Yes/No) | No | Defaults to No |
| Notes | No | |

Use **Download Template** (Reports view or sidebar) to get a correctly-formatted file. Each row imports atomically; a bad row is reported and skipped without leaving partial data.

### Export

The Excel export contains: an **Assets** sheet (cost, accumulated depreciation, book value, disposal, gain/loss), a per-asset **Depreciation Schedule**, an **Annual Summary**, and a **Roll-Forward** sheet for the selected fiscal year.

## Backups

Your data is a single SQLite file. From **Settings → Data & Backup** you can:

- **Back Up Now** — save a complete copy (keep it on a USB drive or cloud folder).
- **Restore from Backup** — replace current data with a backup (a safety copy of the current data is made first).
- **Show Data Folder** — open the folder containing the live database.

Excel exports are reports, not backups — use the backup feature to protect your data.

## Tech Stack

- **Frontend**: React 19 + TypeScript, Tailwind CSS
- **Desktop**: Tauri v2 (Rust backend)
- **Database**: SQLite via `rusqlite` (integer-cents money)
- **Excel**: `calamine` (read) + `rust_xlsxwriter` (write)

## Development

```bash
bun install
bun run tauri dev        # run the full app (frontend + Rust backend)
bun run build            # typecheck + build the frontend
bun test                 # frontend tests

cd src-tauri
cargo test               # Rust tests (depreciation, validation, DB round-trip, roll-forward)
cargo clippy             # lints
```

## Releases & Versioning

Pre-built installers are published on the [Releases](../../releases) page (macOS `.dmg`, Windows `.msi`/`.exe`, Linux `.AppImage`/`.deb`/`.rpm`). The project uses [Semantic Versioning](https://semver.org/). To cut a release: bump the version in `src-tauri/tauri.conf.json` and `package.json`, commit, tag `vx.y.z`, and push — GitHub Actions builds and publishes.

## License

MIT

## References

- [IRS Form 990 Instructions](https://www.irs.gov/instructions/i990) — Part IX line 22 (depreciation expense); Part X lines 10a/10b/10c (cost, accumulated depreciation, net)
- [FASB ASC 360 — Property, Plant, and Equipment](https://www.fasb.org/) — book depreciation
- [Straight-Line Depreciation — Corporate Finance Institute](https://corporatefinanceinstitute.com/resources/accounting/straight-line-depreciation/)
