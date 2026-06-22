use crate::db::{get_db_path, Database};
use crate::depreciation::{book_value_as_of, book_value_at_disposal, depreciation_for_year, gain_loss};
use crate::models::*;
use crate::report::compute_rollforward;
use crate::repository::{load_schedule, map_err, save_schedule};
use crate::validation;
use crate::date::year_of;
use chrono::Datelike;
use rusqlite::{params, Connection, OptionalExtension};
use tauri::State;

type Result<T> = std::result::Result<T, String>;

const SETTING_CAP_THRESHOLD: &str = "capitalization_threshold";

// ============ Dashboard ============

#[tauri::command]
pub fn get_dashboard_stats(db: State<Database>, year: Option<i32>) -> Result<DashboardStats> {
    let conn = db.conn.lock().map_err(map_err)?;
    let year = year.unwrap_or_else(|| chrono::Local::now().year());

    let assets = load_all_assets(&conn)?;

    let mut total_assets = 0i64;
    let mut total_cost = Money::ZERO;
    let mut total_book_value = Money::ZERO;
    let mut current_year_depreciation = Money::ZERO;

    for asset in &assets {
        let placed_year = year_of(&asset.date_placed_in_service);
        let disposal_year = asset.disposed_date.as_deref().and_then(year_of);

        // On the books at the end of `year`: placed on/before it and not
        // disposed in or before it.
        let on_books = placed_year.map(|p| p <= year).unwrap_or(false)
            && disposal_year.map(|d| d > year).unwrap_or(true);

        if on_books {
            total_assets += 1;
            total_cost += asset.cost;
            total_book_value += book_value_as_of(asset, year);
        }
        current_year_depreciation += depreciation_for_year(asset, year);
    }

    Ok(DashboardStats {
        year,
        total_assets,
        total_cost,
        total_book_value,
        current_year_depreciation,
    })
}

// ============ Categories ============

#[tauri::command]
pub fn get_categories(db: State<Database>) -> Result<Vec<Category>> {
    let conn = db.conn.lock().map_err(map_err)?;
    let mut stmt = conn
        .prepare(
            "SELECT id, name, default_useful_life, created_at, updated_at
             FROM categories ORDER BY name",
        )
        .map_err(map_err)?;

    let categories = stmt
        .query_map([], |row| {
            Ok(Category {
                id: row.get(0)?,
                name: row.get(1)?,
                default_useful_life: row.get(2)?,
                created_at: row.get(3)?,
                updated_at: row.get(4)?,
            })
        })
        .map_err(map_err)?
        .filter_map(|r| r.ok())
        .collect();

    Ok(categories)
}

#[tauri::command]
pub fn create_category(db: State<Database>, category: Category) -> Result<i64> {
    validation::validate_category(&category).map_err(map_err)?;

    let conn = db.conn.lock().map_err(map_err)?;
    conn.execute(
        "INSERT INTO categories (name, default_useful_life) VALUES (?1, ?2)",
        params![category.name.trim(), category.default_useful_life],
    )
    .map_err(friendly_sql_err)?;

    Ok(conn.last_insert_rowid())
}

#[tauri::command]
pub fn update_category(db: State<Database>, category: Category) -> Result<()> {
    validation::validate_category(&category).map_err(map_err)?;

    let conn = db.conn.lock().map_err(map_err)?;
    let id = category.id.ok_or("Category ID required")?;

    conn.execute(
        "UPDATE categories
         SET name = ?1, default_useful_life = ?2, updated_at = CURRENT_TIMESTAMP
         WHERE id = ?3",
        params![category.name.trim(), category.default_useful_life, id],
    )
    .map_err(friendly_sql_err)?;

    Ok(())
}

#[tauri::command]
pub fn delete_category(db: State<Database>, id: i64) -> Result<()> {
    let conn = db.conn.lock().map_err(map_err)?;

    let asset_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM assets WHERE category_id = ?1",
            [id],
            |row| row.get(0),
        )
        .map_err(map_err)?;

    if asset_count > 0 {
        return Err(format!(
            "Cannot delete category: {} asset(s) are using this category. Please reassign them first.",
            asset_count
        ));
    }

    conn.execute("DELETE FROM categories WHERE id = ?1", [id])
        .map_err(map_err)?;
    Ok(())
}

#[tauri::command]
pub fn move_assets_and_delete_category(
    db: State<Database>,
    from_category_id: i64,
    to_category_id: i64,
) -> Result<()> {
    let mut conn = db.conn.lock().map_err(map_err)?;
    let tx = conn.transaction().map_err(map_err)?;

    let target_exists: bool = tx
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM categories WHERE id = ?1)",
            [to_category_id],
            |row| row.get(0),
        )
        .map_err(map_err)?;

    if !target_exists {
        return Err("Target category does not exist".to_string());
    }

    tx.execute(
        "UPDATE assets SET category_id = ?1, updated_at = CURRENT_TIMESTAMP
         WHERE category_id = ?2",
        params![to_category_id, from_category_id],
    )
    .map_err(map_err)?;

    tx.execute("DELETE FROM categories WHERE id = ?1", [from_category_id])
        .map_err(map_err)?;

    tx.commit().map_err(map_err)?;
    Ok(())
}

#[tauri::command]
pub fn get_categories_with_counts(db: State<Database>) -> Result<Vec<CategoryWithCount>> {
    let conn = db.conn.lock().map_err(map_err)?;
    let mut stmt = conn
        .prepare(
            "SELECT c.id, c.name, c.default_useful_life, c.created_at, c.updated_at,
                    COUNT(a.id) AS asset_count
             FROM categories c
             LEFT JOIN assets a ON c.id = a.category_id
             GROUP BY c.id
             ORDER BY c.name",
        )
        .map_err(map_err)?;

    let categories = stmt
        .query_map([], |row| {
            Ok(CategoryWithCount {
                id: row.get(0)?,
                name: row.get(1)?,
                default_useful_life: row.get(2)?,
                created_at: row.get(3)?,
                updated_at: row.get(4)?,
                asset_count: row.get(5)?,
            })
        })
        .map_err(map_err)?
        .filter_map(|r| r.ok())
        .collect();

    Ok(categories)
}

// ============ Assets ============

#[tauri::command]
pub fn get_assets(db: State<Database>) -> Result<Vec<AssetWithSchedule>> {
    let conn = db.conn.lock().map_err(map_err)?;

    let mut stmt = conn
        .prepare(
            "SELECT a.id, a.name, a.description, a.category_id, a.date_placed_in_service,
                    a.cost, a.salvage_value, a.useful_life_years, a.is_donated, a.notes,
                    a.disposed_date, a.disposed_value, a.created_at, a.updated_at,
                    c.name AS category_name
             FROM assets a
             LEFT JOIN categories c ON a.category_id = c.id
             ORDER BY a.updated_at DESC",
        )
        .map_err(map_err)?;

    let rows: Vec<(Asset, Option<String>)> = stmt
        .query_map([], |row| {
            Ok((row_to_asset(row)?, row.get::<_, Option<String>>("category_name")?))
        })
        .map_err(map_err)?
        .filter_map(|r| r.ok())
        .collect();

    let mut result = Vec::with_capacity(rows.len());
    for (asset, category_name) in rows {
        result.push(build_asset_with_schedule(&conn, asset, category_name)?);
    }

    Ok(result)
}

#[tauri::command]
pub fn get_asset(db: State<Database>, id: i64) -> Result<AssetWithSchedule> {
    let conn = db.conn.lock().map_err(map_err)?;

    let (asset, category_name) = conn
        .query_row(
            "SELECT a.id, a.name, a.description, a.category_id, a.date_placed_in_service,
                    a.cost, a.salvage_value, a.useful_life_years, a.is_donated, a.notes,
                    a.disposed_date, a.disposed_value, a.created_at, a.updated_at,
                    c.name AS category_name
             FROM assets a
             LEFT JOIN categories c ON a.category_id = c.id
             WHERE a.id = ?1",
            [id],
            |row| Ok((row_to_asset(row)?, row.get::<_, Option<String>>("category_name")?)),
        )
        .map_err(map_err)?;

    build_asset_with_schedule(&conn, asset, category_name)
}

#[tauri::command]
pub fn create_asset(db: State<Database>, asset: Asset) -> Result<i64> {
    validation::validate_asset(&asset).map_err(map_err)?;

    let mut conn = db.conn.lock().map_err(map_err)?;
    let tx = conn.transaction().map_err(map_err)?;

    tx.execute(
        "INSERT INTO assets
         (name, description, category_id, date_placed_in_service, cost, salvage_value,
          useful_life_years, is_donated, notes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            asset.name.trim(),
            asset.description.as_ref().map(|s| s.trim()),
            asset.category_id,
            asset.date_placed_in_service.trim(),
            asset.cost,
            asset.salvage_value,
            asset.useful_life_years,
            asset.is_donated,
            asset.notes.as_ref().map(|s| s.trim()),
        ],
    )
    .map_err(map_err)?;

    let id = tx.last_insert_rowid();

    let mut asset_with_id = asset;
    asset_with_id.id = Some(id);
    save_schedule(&tx, &asset_with_id)?;

    tx.commit().map_err(map_err)?;
    Ok(id)
}

#[tauri::command]
pub fn update_asset(db: State<Database>, asset: Asset) -> Result<()> {
    validation::validate_asset(&asset).map_err(map_err)?;

    let mut conn = db.conn.lock().map_err(map_err)?;
    let id = asset.id.ok_or("Asset ID required")?;
    let tx = conn.transaction().map_err(map_err)?;

    tx.execute(
        "UPDATE assets SET
            name = ?1, description = ?2, category_id = ?3, date_placed_in_service = ?4,
            cost = ?5, salvage_value = ?6, useful_life_years = ?7, is_donated = ?8,
            notes = ?9, disposed_date = ?10, disposed_value = ?11, updated_at = CURRENT_TIMESTAMP
         WHERE id = ?12",
        params![
            asset.name.trim(),
            asset.description.as_ref().map(|s| s.trim()),
            asset.category_id,
            asset.date_placed_in_service.trim(),
            asset.cost,
            asset.salvage_value,
            asset.useful_life_years,
            asset.is_donated,
            asset.notes.as_ref().map(|s| s.trim()),
            asset.disposed_date,
            asset.disposed_value,
            id,
        ],
    )
    .map_err(map_err)?;

    save_schedule(&tx, &asset)?;
    tx.commit().map_err(map_err)?;
    Ok(())
}

#[tauri::command]
pub fn delete_asset(db: State<Database>, id: i64) -> Result<()> {
    let conn = db.conn.lock().map_err(map_err)?;
    // The schedule rows are removed automatically via ON DELETE CASCADE
    // (foreign_keys = ON is set at connection open).
    conn.execute("DELETE FROM assets WHERE id = ?1", [id])
        .map_err(map_err)?;
    Ok(())
}

#[tauri::command]
pub fn dispose_asset(
    db: State<Database>,
    id: i64,
    disposed_date: String,
    disposed_value: Option<Money>,
) -> Result<()> {
    let mut conn = db.conn.lock().map_err(map_err)?;
    let tx = conn.transaction().map_err(map_err)?;

    let mut asset = load_asset(&tx, id).map_err(|_| "Asset not found".to_string())?;

    validation::validate_disposal(&disposed_date, disposed_value, &asset.date_placed_in_service)
        .map_err(map_err)?;

    tx.execute(
        "UPDATE assets SET disposed_date = ?1, disposed_value = ?2,
                           updated_at = CURRENT_TIMESTAMP
         WHERE id = ?3",
        params![disposed_date, disposed_value, id],
    )
    .map_err(map_err)?;

    // Regenerate the schedule so it reflects the disposal (truncated at the
    // disposal year). Keeps the stored schedule consistent with every report.
    asset.disposed_date = Some(disposed_date);
    asset.disposed_value = disposed_value;
    save_schedule(&tx, &asset)?;

    tx.commit().map_err(map_err)?;
    Ok(())
}

#[tauri::command]
pub fn reactivate_asset(db: State<Database>, id: i64) -> Result<()> {
    let mut conn = db.conn.lock().map_err(map_err)?;
    let tx = conn.transaction().map_err(map_err)?;

    let mut asset = load_asset(&tx, id).map_err(|_| "Asset not found".to_string())?;

    tx.execute(
        "UPDATE assets SET disposed_date = NULL, disposed_value = NULL,
                           updated_at = CURRENT_TIMESTAMP
         WHERE id = ?1",
        [id],
    )
    .map_err(map_err)?;

    asset.disposed_date = None;
    asset.disposed_value = None;
    save_schedule(&tx, &asset)?;

    tx.commit().map_err(map_err)?;
    Ok(())
}

// ============ Reports ============

#[tauri::command]
pub fn get_annual_summary(db: State<Database>) -> Result<Vec<AnnualSummary>> {
    let conn = db.conn.lock().map_err(map_err)?;

    // The stored schedule is already truncated at disposal, so a plain sum is
    // correct and matches the Excel export exactly.
    let mut stmt = conn
        .prepare(
            "SELECT year,
                    SUM(depreciation_expense) AS total,
                    COUNT(DISTINCT asset_id) AS count
             FROM depreciation_schedule
             GROUP BY year
             ORDER BY year",
        )
        .map_err(map_err)?;

    let summaries = stmt
        .query_map([], |row| {
            Ok(AnnualSummary {
                year: row.get(0)?,
                total_depreciation: row.get(1)?,
                asset_count: row.get(2)?,
            })
        })
        .map_err(map_err)?
        .filter_map(|r| r.ok())
        .collect();

    Ok(summaries)
}

#[tauri::command]
pub fn get_rollforward(db: State<Database>, year: Option<i32>) -> Result<RollForwardReport> {
    let conn = db.conn.lock().map_err(map_err)?;
    let year = year.unwrap_or_else(|| chrono::Local::now().year());
    let assets = load_assets_with_category_name(&conn)?;
    Ok(compute_rollforward(&assets, year))
}

// ============ Settings ============

#[tauri::command]
pub fn get_settings(db: State<Database>) -> Result<AppSettings> {
    let conn = db.conn.lock().map_err(map_err)?;
    read_settings(&conn)
}

#[tauri::command]
pub fn set_settings(db: State<Database>, settings: AppSettings) -> Result<()> {
    let conn = db.conn.lock().map_err(map_err)?;
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![
            SETTING_CAP_THRESHOLD,
            settings.capitalization_threshold.as_cents().to_string()
        ],
    )
    .map_err(map_err)?;
    Ok(())
}

// ============ Data management ============

#[tauri::command]
pub fn get_database_path() -> Result<String> {
    Ok(get_db_path().to_string_lossy().to_string())
}

/// Write a byte-faithful copy of the live database to `dest_path` using
/// SQLite's online backup API (safe while the app is running).
#[tauri::command]
pub fn backup_database(db: State<Database>, dest_path: String) -> Result<()> {
    let conn = db.conn.lock().map_err(map_err)?;
    conn.backup(rusqlite::MAIN_DB, &dest_path, None)
        .map_err(map_err)?;
    Ok(())
}

/// Replace the live database with the contents of a previously-saved backup.
/// The current data is first copied to a `.pre-restore.bak` safety file next to
/// the database, then the backup is validated and restored into place.
#[tauri::command]
pub fn restore_database(db: State<Database>, src_path: String) -> Result<()> {
    // Validate the source looks like an Abacus database before touching anything.
    {
        let src = Connection::open(&src_path)
            .map_err(|_| "Could not open the selected file as a database".to_string())?;
        let version: i64 = src
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(|_| "The selected file is not a valid SQLite database".to_string())?;
        if version == 0 || version > crate::db::LATEST_SCHEMA_VERSION {
            return Err(
                "The selected file is not a compatible Abacus backup (unexpected schema version)."
                    .to_string(),
            );
        }
        let has_assets: i64 = src
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='assets'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if has_assets == 0 {
            return Err("The selected file is not an Abacus backup.".to_string());
        }
    }

    let mut conn = db.conn.lock().map_err(map_err)?;

    // Safety copy of the current database before overwriting it.
    let safety = get_db_path().with_extension("pre-restore.bak");
    conn.backup(rusqlite::MAIN_DB, &safety, None)
        .map_err(map_err)?;

    conn.restore(
        rusqlite::MAIN_DB,
        &src_path,
        None::<fn(rusqlite::backup::Progress)>,
    )
    .map_err(map_err)?;

    Ok(())
}

// ============ Helpers ============

fn read_settings(conn: &Connection) -> Result<AppSettings> {
    let cents: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [SETTING_CAP_THRESHOLD],
            |row| row.get(0),
        )
        .optional()
        .map_err(map_err)?;
    let cents = cents.and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
    Ok(AppSettings {
        capitalization_threshold: Money::from_cents(cents),
    })
}

fn build_asset_with_schedule(
    conn: &Connection,
    asset: Asset,
    category_name: Option<String>,
) -> Result<AssetWithSchedule> {
    let schedule = load_schedule(conn, asset.id.unwrap())?;
    let book_value_at_disposal = book_value_at_disposal(&asset);
    let gain_loss = gain_loss(&asset);
    Ok(AssetWithSchedule {
        asset,
        schedule,
        category_name,
        book_value_at_disposal,
        gain_loss,
    })
}

const ASSET_COLUMNS: &str = "id, name, description, category_id, date_placed_in_service,
    cost, salvage_value, useful_life_years, is_donated, notes,
    disposed_date, disposed_value, created_at, updated_at";

fn load_asset(conn: &Connection, id: i64) -> rusqlite::Result<Asset> {
    conn.query_row(
        &format!("SELECT {ASSET_COLUMNS} FROM assets WHERE id = ?1"),
        [id],
        row_to_asset,
    )
}

fn load_all_assets(conn: &Connection) -> Result<Vec<Asset>> {
    let mut stmt = conn
        .prepare(&format!("SELECT {ASSET_COLUMNS} FROM assets"))
        .map_err(map_err)?;
    let assets = stmt
        .query_map([], row_to_asset)
        .map_err(map_err)?
        .filter_map(|r| r.ok())
        .collect();
    Ok(assets)
}

fn load_assets_with_category_name(conn: &Connection) -> Result<Vec<(Asset, String)>> {
    let mut stmt = conn
        .prepare(
            "SELECT a.id, a.name, a.description, a.category_id, a.date_placed_in_service,
                    a.cost, a.salvage_value, a.useful_life_years, a.is_donated, a.notes,
                    a.disposed_date, a.disposed_value, a.created_at, a.updated_at,
                    COALESCE(c.name, 'Uncategorized') AS category_name
             FROM assets a
             LEFT JOIN categories c ON a.category_id = c.id",
        )
        .map_err(map_err)?;
    let rows = stmt
        .query_map([], |row| {
            Ok((row_to_asset(row)?, row.get::<_, String>("category_name")?))
        })
        .map_err(map_err)?
        .filter_map(|r| r.ok())
        .collect();
    Ok(rows)
}

/// Translate the most common SQLite constraint errors into friendly messages.
fn friendly_sql_err(e: rusqlite::Error) -> String {
    let msg = e.to_string();
    if msg.contains("UNIQUE") && msg.contains("categories.name") {
        "A category with that name already exists.".to_string()
    } else {
        msg
    }
}

/// Decode an asset row by column name (robust to column ordering / JOINs).
fn row_to_asset(row: &rusqlite::Row<'_>) -> rusqlite::Result<Asset> {
    Ok(Asset {
        id: row.get("id")?,
        name: row.get("name")?,
        description: row.get("description")?,
        category_id: row.get("category_id")?,
        date_placed_in_service: row.get("date_placed_in_service")?,
        cost: row.get("cost")?,
        salvage_value: row.get("salvage_value")?,
        useful_life_years: row.get("useful_life_years")?,
        is_donated: row.get("is_donated")?,
        notes: row.get("notes")?,
        disposed_date: row.get("disposed_date")?,
        disposed_value: row.get("disposed_value")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}
