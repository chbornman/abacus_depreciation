use crate::depreciation::generate_schedule;
use crate::models::{Asset, DepreciationEntry};
use rusqlite::{params, Connection};
use std::result::Result as StdResult;

type DbResult<T> = StdResult<T, String>;

/// Regenerate and persist an asset's depreciation schedule, replacing any
/// existing rows. Single source of truth — used by create, update, and
/// Excel import paths.
pub fn save_schedule(conn: &Connection, asset: &Asset) -> DbResult<()> {
    let id = asset.id.ok_or("Asset ID required")?;

    conn.execute(
        "DELETE FROM depreciation_schedule WHERE asset_id = ?1",
        [id],
    )
    .map_err(map_err)?;

    let schedule = generate_schedule(asset);
    for entry in schedule {
        conn.execute(
            "INSERT INTO depreciation_schedule
             (asset_id, year, beginning_book_value, depreciation_expense,
              accumulated_depreciation, ending_book_value)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id,
                entry.year,
                entry.beginning_book_value,
                entry.depreciation_expense,
                entry.accumulated_depreciation,
                entry.ending_book_value,
            ],
        )
        .map_err(map_err)?;
    }

    Ok(())
}

/// Read an asset's depreciation schedule, ordered by year.
pub fn load_schedule(conn: &Connection, asset_id: i64) -> DbResult<Vec<DepreciationEntry>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, asset_id, year, beginning_book_value, depreciation_expense,
                    accumulated_depreciation, ending_book_value
             FROM depreciation_schedule
             WHERE asset_id = ?1
             ORDER BY year",
        )
        .map_err(map_err)?;

    let entries = stmt
        .query_map([asset_id], |row| {
            Ok(DepreciationEntry {
                id: row.get(0)?,
                asset_id: row.get(1)?,
                year: row.get(2)?,
                beginning_book_value: row.get(3)?,
                depreciation_expense: row.get(4)?,
                accumulated_depreciation: row.get(5)?,
                ending_book_value: row.get(6)?,
            })
        })
        .map_err(map_err)?
        .filter_map(|r| r.ok())
        .collect();

    Ok(entries)
}

pub fn map_err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::depreciation::generate_schedule;
    use crate::models::Money;
    use rusqlite::params;

    fn insert_asset(conn: &Connection, asset: &Asset) -> i64 {
        conn.execute(
            "INSERT INTO assets
             (name, description, category_id, date_placed_in_service, cost, salvage_value,
              useful_life_years, is_donated, notes, disposed_date, disposed_value)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                asset.name,
                asset.description,
                asset.category_id,
                asset.date_placed_in_service,
                asset.cost,
                asset.salvage_value,
                asset.useful_life_years,
                asset.is_donated,
                asset.notes,
                asset.disposed_date,
                asset.disposed_value,
            ],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    fn sample(id: i64) -> Asset {
        Asset {
            id: Some(id),
            name: "Mirror".to_string(),
            description: None,
            category_id: None,
            date_placed_in_service: "2024-01-15".to_string(),
            cost: Money::from_dollars(2000.0).unwrap(),
            salvage_value: Money::from_dollars(200.0).unwrap(),
            useful_life_years: 5,
            is_donated: false,
            notes: None,
            disposed_date: None,
            disposed_value: None,
            created_at: None,
            updated_at: None,
        }
    }

    #[test]
    fn save_and_load_roundtrip_matches_generated_schedule() {
        let conn = open_in_memory();
        let mut asset = sample(0);
        let id = insert_asset(&conn, &asset);
        asset.id = Some(id);

        save_schedule(&conn, &asset).unwrap();
        let loaded = load_schedule(&conn, id).unwrap();
        let expected = generate_schedule(&asset);

        assert_eq!(loaded.len(), expected.len());
        for (a, b) in loaded.iter().zip(expected.iter()) {
            assert_eq!(a.year, b.year);
            assert_eq!(a.beginning_book_value, b.beginning_book_value);
            assert_eq!(a.depreciation_expense, b.depreciation_expense);
            assert_eq!(a.accumulated_depreciation, b.accumulated_depreciation);
            assert_eq!(a.ending_book_value, b.ending_book_value);
        }
        // Money survived the INTEGER-cents round-trip exactly.
        assert_eq!(loaded[0].beginning_book_value.as_cents(), 200_000);
        assert_eq!(loaded[4].ending_book_value.as_cents(), 20_000);
    }

    #[test]
    fn save_schedule_replaces_previous_rows_and_honors_disposal() {
        let conn = open_in_memory();
        let mut asset = sample(0);
        let id = insert_asset(&conn, &asset);
        asset.id = Some(id);

        save_schedule(&conn, &asset).unwrap();
        assert_eq!(load_schedule(&conn, id).unwrap().len(), 5);

        // Dispose mid-2026 and regenerate: schedule truncates to 2024-2025.
        asset.disposed_date = Some("2026-06-01".to_string());
        save_schedule(&conn, &asset).unwrap();
        let after = load_schedule(&conn, id).unwrap();
        assert_eq!(after.len(), 2);
        assert_eq!(after.last().unwrap().year, 2025);
    }

    #[test]
    fn deleting_asset_cascades_to_schedule() {
        let conn = open_in_memory();
        let mut asset = sample(0);
        let id = insert_asset(&conn, &asset);
        asset.id = Some(id);
        save_schedule(&conn, &asset).unwrap();

        conn.execute("DELETE FROM assets WHERE id = ?1", [id]).unwrap();
        // ON DELETE CASCADE (foreign_keys = ON) removes the schedule rows.
        assert_eq!(load_schedule(&conn, id).unwrap().len(), 0);
    }
}
