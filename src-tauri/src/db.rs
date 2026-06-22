use rusqlite::{Connection, Result};
use std::path::PathBuf;
use std::sync::Mutex;

/// Latest schema version this binary knows how to produce. Bump this and add a
/// matching `if version < N { ... }` block in `run_migrations` for each change.
pub const LATEST_SCHEMA_VERSION: i64 = 1;

pub struct Database {
    pub conn: Mutex<Connection>,
}

impl Database {
    pub fn new() -> Result<Self> {
        let db_path = get_db_path();

        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).ok();
        }

        let mut conn = Connection::open(&db_path)?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        migrate(&mut conn)?;
        Ok(Database {
            conn: Mutex::new(conn),
        })
    }
}

/// Apply schema migrations in order, each guarded by a single
/// `PRAGMA user_version` read taken up front. Every migration runs inside a
/// transaction together with its version bump, so it is all-or-nothing: a crash
/// mid-migration rolls back and the version is never advanced past work that did
/// not commit. Re-running on an up-to-date database is a no-op.
///
/// Money columns are INTEGER cents from the very first version — there is no
/// legacy float-dollar schema to convert, so no in-place money rewrite ever runs
/// against real data.
pub fn migrate(conn: &mut Connection) -> Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;

    if version > LATEST_SCHEMA_VERSION {
        // The database was created by a newer build than this one. Refuse to
        // operate against a schema we don't understand rather than risk
        // corrupting it.
        return Err(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_ERROR),
            Some(format!(
                "This database (schema v{version}) was created by a newer version of \
                 Abacus than this one (v{LATEST_SCHEMA_VERSION}). Please update the app."
            )),
        ));
    }

    if version < 1 {
        let tx = conn.transaction()?;
        tx.execute_batch(SCHEMA_V1)?;
        tx.pragma_update(None, "user_version", 1)?;
        tx.commit()?;
    }

    Ok(())
}

/// v1 schema. Money is stored as INTEGER cents throughout.
const SCHEMA_V1: &str = "
    CREATE TABLE IF NOT EXISTS categories (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL UNIQUE,
        default_useful_life INTEGER,
        created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
        updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
    );

    CREATE TABLE IF NOT EXISTS assets (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL,
        description TEXT,
        category_id INTEGER REFERENCES categories(id),
        date_placed_in_service DATE NOT NULL,
        cost INTEGER NOT NULL,
        salvage_value INTEGER NOT NULL DEFAULT 0,
        useful_life_years INTEGER NOT NULL,
        is_donated INTEGER NOT NULL DEFAULT 0,
        notes TEXT,
        disposed_date DATE,
        disposed_value INTEGER,
        created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
        updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
    );

    CREATE TABLE IF NOT EXISTS depreciation_schedule (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        asset_id INTEGER NOT NULL REFERENCES assets(id) ON DELETE CASCADE,
        year INTEGER NOT NULL,
        beginning_book_value INTEGER NOT NULL,
        depreciation_expense INTEGER NOT NULL,
        accumulated_depreciation INTEGER NOT NULL,
        ending_book_value INTEGER NOT NULL,
        UNIQUE(asset_id, year)
    );

    CREATE TABLE IF NOT EXISTS settings (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );

    CREATE INDEX IF NOT EXISTS idx_assets_category ON assets(category_id);
    CREATE INDEX IF NOT EXISTS idx_assets_date ON assets(date_placed_in_service);
    CREATE INDEX IF NOT EXISTS idx_schedule_year ON depreciation_schedule(year);
";

pub fn get_db_path() -> PathBuf {
    if let Some(proj_dirs) = directories::ProjectDirs::from("com", "caleb", "abacus-depreciation") {
        proj_dirs.data_dir().join("depreciation.db")
    } else {
        PathBuf::from("depreciation.db")
    }
}

/// Open a fully-migrated in-memory database for tests.
#[cfg(test)]
pub fn open_in_memory() -> Connection {
    let mut conn = Connection::open_in_memory().expect("open in-memory db");
    conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
    migrate(&mut conn).expect("migrate in-memory db");
    conn
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrate_creates_schema_and_sets_version() {
        let conn = open_in_memory();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, LATEST_SCHEMA_VERSION);

        for table in ["categories", "assets", "depreciation_schedule", "settings"] {
            let exists: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                    [table],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(exists, 1, "table {table} should exist");
        }
    }

    #[test]
    fn money_columns_are_integer_affinity() {
        // The whole point of dropping the legacy float schema: cost is INTEGER,
        // never REAL, on a freshly-migrated database.
        let conn = open_in_memory();
        let ty: String = conn
            .query_row(
                "SELECT type FROM pragma_table_info('assets') WHERE name='cost'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(ty.to_uppercase(), "INTEGER");
    }

    #[test]
    fn migrate_is_idempotent() {
        let mut conn = open_in_memory();
        // Running again must not change the version or error.
        migrate(&mut conn).unwrap();
        migrate(&mut conn).unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, LATEST_SCHEMA_VERSION);
    }

    #[test]
    fn migrate_refuses_newer_schema() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", LATEST_SCHEMA_VERSION + 1)
            .unwrap();
        assert!(migrate(&mut conn).is_err());
    }
}
