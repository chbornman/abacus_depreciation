use crate::db::Database;
use crate::depreciation::{book_value_as_of, gain_loss};
use crate::models::*;
use crate::report::compute_rollforward;
use crate::repository::{map_err, save_schedule};
use crate::validation;
use calamine::{open_workbook, Data, DataType, Reader, Xlsx};
use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};
use rust_xlsxwriter::{Format, Workbook};
use std::path::Path;
use tauri::State;

type Result<T> = std::result::Result<T, String>;

// Import column order (0-based).
const COL_NAME: usize = 0;
const COL_DESCRIPTION: usize = 1;
const COL_CATEGORY: usize = 2;
const COL_DATE: usize = 3;
const COL_COST: usize = 4;
const COL_SALVAGE: usize = 5;
const COL_LIFE: usize = 6;
const COL_DONATED: usize = 7;
const COL_NOTES: usize = 8;

#[tauri::command]
pub fn import_assets_from_excel(db: State<Database>, file_path: String) -> Result<ImportResult> {
    let path = Path::new(&file_path);
    let mut workbook: Xlsx<_> = open_workbook(path).map_err(map_err)?;

    let sheet_name = workbook
        .sheet_names()
        .first()
        .cloned()
        .ok_or("No sheets found")?;

    let range = workbook.worksheet_range(&sheet_name).map_err(map_err)?;

    let mut imported = 0;
    let mut errors = Vec::new();

    // Skip header row
    for (row_idx, row) in range.rows().enumerate().skip(1) {
        if row.is_empty() || row.iter().all(|c| c.is_empty()) {
            continue;
        }

        let row_num = row_idx + 1;
        match parse_asset_row(row) {
            Ok(asset_import) => {
                if let Err(e) = validation::validate_asset_import(&asset_import, row_num) {
                    errors.push(e.to_string());
                    continue;
                }
                match insert_imported_asset(&db, asset_import) {
                    Ok(_) => imported += 1,
                    Err(e) => errors.push(format!("Row {}: {}", row_num, e)),
                }
            }
            Err(e) => errors.push(format!("Row {}: {}", row_num, e)),
        }
    }

    Ok(ImportResult { imported, errors })
}

fn parse_asset_row(row: &[Data]) -> Result<AssetImport> {
    let get_string = |idx: usize| -> Option<String> {
        row.get(idx).and_then(|c| match c {
            Data::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
            Data::Int(i) => Some(i.to_string()),
            Data::Float(f) => Some(f.to_string()),
            _ => None,
        })
    };

    let get_money = |idx: usize| -> Option<Money> {
        row.get(idx).and_then(|c| match c {
            Data::Float(f) => Money::from_dollars(*f).ok(),
            Data::Int(i) => Money::from_dollars(*i as f64).ok(),
            Data::String(s) => parse_money_str(s),
            _ => None,
        })
    };

    let get_int = |idx: usize| -> Option<i32> {
        row.get(idx).and_then(|c| match c {
            Data::Int(i) => Some(*i as i32),
            Data::Float(f) => Some(*f as i32),
            Data::String(s) => s.trim().parse().ok(),
            _ => None,
        })
    };

    let get_bool = |idx: usize| -> bool {
        match row.get(idx) {
            Some(Data::Bool(b)) => *b,
            Some(Data::Int(i)) => *i != 0,
            Some(Data::Float(f)) => *f != 0.0,
            Some(Data::String(s)) => matches!(
                s.trim().to_ascii_lowercase().as_str(),
                "yes" | "y" | "true" | "1" | "donated" | "x"
            ),
            _ => false,
        }
    };

    let name = get_string(COL_NAME).ok_or("Asset Name is required")?;
    let description = get_string(COL_DESCRIPTION);
    let category = get_string(COL_CATEGORY);

    let date_raw = row.get(COL_DATE).ok_or("Date Placed in Service is required")?;
    let date_placed_in_service = parse_date_cell(date_raw)?;

    let cost = get_money(COL_COST)
        .ok_or("Cost is required and must be a number (e.g. 1500 or $1,500.00)")?;
    let salvage_value = get_money(COL_SALVAGE);
    let useful_life_years = get_int(COL_LIFE).ok_or("Useful Life is required")?;
    let is_donated = get_bool(COL_DONATED);
    let notes = get_string(COL_NOTES);

    Ok(AssetImport {
        name,
        description,
        category,
        date_placed_in_service,
        cost,
        salvage_value,
        useful_life_years,
        is_donated,
        notes,
    })
}

/// Parse a money cell value that arrived as text, tolerating `$`, thousands
/// separators, surrounding whitespace, and accounting-style parenthesized
/// negatives, e.g. "$1,234.56" or "(500.00)".
fn parse_money_str(s: &str) -> Option<Money> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let negative = t.starts_with('(') && t.ends_with(')');
    let cleaned: String = t
        .chars()
        .filter(|c| !matches!(c, '$' | ',' | '(' | ')' | ' '))
        .collect();
    if cleaned.is_empty() {
        return None;
    }
    let mut value: f64 = cleaned.parse().ok()?;
    if negative {
        value = -value;
    }
    Money::from_dollars(value).ok()
}

/// Convert any supported date cell into a canonical `YYYY-MM-DD` string.
fn parse_date_cell(cell: &Data) -> Result<String> {
    match cell {
        Data::DateTime(dt) => excel_serial_to_date(dt.as_f64()),
        Data::DateTimeIso(s) => Ok(s.split('T').next().unwrap_or(s).to_string()),
        Data::Float(f) => excel_serial_to_date(*f),
        Data::Int(i) => excel_serial_to_date(*i as f64),
        Data::String(s) => parse_date_string(s),
        _ => Err("Date Placed in Service is missing or not a valid date".to_string()),
    }
}

/// Convert an Excel serial day number to a `YYYY-MM-DD` string. Excel's epoch is
/// 1899-12-30 (which compensates for its fictitious 1900-02-29 leap day).
fn excel_serial_to_date(serial: f64) -> Result<String> {
    let days = serial.trunc() as i64;
    NaiveDate::from_ymd_opt(1899, 12, 30)
        .and_then(|base| base.checked_add_signed(Duration::days(days)))
        .map(|d| d.format("%Y-%m-%d").to_string())
        .ok_or_else(|| format!("Invalid date serial number: {}", serial))
}

/// Parse a textual date. Accepts ISO `YYYY-MM-DD` and US `MM/DD/YYYY` (or
/// 2-digit year). Strict — impossible dates like 13/45/2024 are rejected rather
/// than silently coerced.
fn parse_date_string(s: &str) -> Result<String> {
    let t = s.trim();
    if let Ok(d) = NaiveDate::parse_from_str(t, "%Y-%m-%d") {
        return Ok(d.format("%Y-%m-%d").to_string());
    }
    for fmt in ["%m/%d/%Y", "%m/%d/%y"] {
        if let Ok(d) = NaiveDate::parse_from_str(t, fmt) {
            return Ok(d.format("%Y-%m-%d").to_string());
        }
    }
    Err(format!(
        "Invalid date '{}' (use YYYY-MM-DD or MM/DD/YYYY)",
        t
    ))
}

fn insert_imported_asset(db: &State<Database>, import: AssetImport) -> Result<i64> {
    let mut conn = db.conn.lock().map_err(map_err)?;
    let tx = conn.transaction().map_err(map_err)?;

    let category_id: Option<i64> = match import.category.as_deref().map(str::trim) {
        Some(cat_name) if !cat_name.is_empty() => {
            let existing: Option<i64> = tx
                .query_row(
                    "SELECT id FROM categories WHERE name = ?1",
                    [cat_name],
                    |row| row.get(0),
                )
                .optional()
                .map_err(map_err)?;
            match existing {
                Some(id) => Some(id),
                None => {
                    tx.execute("INSERT INTO categories (name) VALUES (?1)", [cat_name])
                        .map_err(map_err)?;
                    Some(tx.last_insert_rowid())
                }
            }
        }
        _ => None,
    };

    tx.execute(
        "INSERT INTO assets
         (name, description, category_id, date_placed_in_service, cost, salvage_value,
          useful_life_years, is_donated, notes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            import.name.trim(),
            import.description,
            category_id,
            import.date_placed_in_service,
            import.cost,
            import.salvage_value.unwrap_or(Money::ZERO),
            import.useful_life_years,
            import.is_donated,
            import.notes,
        ],
    )
    .map_err(map_err)?;

    let id = tx.last_insert_rowid();

    let asset = Asset {
        id: Some(id),
        name: import.name,
        description: import.description,
        category_id,
        date_placed_in_service: import.date_placed_in_service,
        cost: import.cost,
        salvage_value: import.salvage_value.unwrap_or(Money::ZERO),
        useful_life_years: import.useful_life_years,
        is_donated: import.is_donated,
        notes: import.notes,
        disposed_date: None,
        disposed_value: None,
        created_at: None,
        updated_at: None,
    };

    save_schedule(&tx, &asset)?;
    tx.commit().map_err(map_err)?;
    Ok(id)
}

#[tauri::command]
pub fn export_template(file_path: String) -> Result<()> {
    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet();

    let header_format = Format::new().set_bold();

    let headers = [
        "Asset Name",
        "Description",
        "Category",
        "Date Placed in Service",
        "Cost",
        "Salvage Value",
        "Useful Life (Years)",
        "Donated (Yes/No)",
        "Notes",
    ];

    for (col, header) in headers.iter().enumerate() {
        worksheet
            .write_string_with_format(0, col as u16, *header, &header_format)
            .map_err(map_err)?;
    }

    worksheet.write_string(1, 0, "Example Computer").map_err(map_err)?;
    worksheet.write_string(1, 1, "Front desk workstation").map_err(map_err)?;
    worksheet.write_string(1, 2, "Equipment").map_err(map_err)?;
    worksheet.write_string(1, 3, "2024-01-15").map_err(map_err)?;
    worksheet.write_number(1, 4, 2000.0).map_err(map_err)?;
    worksheet.write_number(1, 5, 200.0).map_err(map_err)?;
    worksheet.write_number(1, 6, 5.0).map_err(map_err)?;
    worksheet.write_string(1, 7, "No").map_err(map_err)?;
    worksheet.write_string(1, 8, "Main office").map_err(map_err)?;

    let widths = [25u16, 30, 20, 22, 15, 15, 20, 16, 35];
    for (col, w) in widths.iter().enumerate() {
        worksheet.set_column_width(col as u16, *w).map_err(map_err)?;
    }

    workbook.save(&file_path).map_err(map_err)?;
    Ok(())
}

#[tauri::command]
pub fn export_depreciation_report(
    db: State<Database>,
    file_path: String,
    year: Option<i32>,
) -> Result<()> {
    let conn = db.conn.lock().map_err(map_err)?;
    let report_year = year.unwrap_or_else(|| chrono::Local::now().year());
    let mut workbook = Workbook::new();

    let header_format = Format::new().set_bold();
    let money_format = Format::new().set_num_format("$#,##0.00");
    let total_format = Format::new().set_bold().set_num_format("$#,##0.00");
    let bold_format = Format::new().set_bold();

    let assets = load_assets_for_export(&conn)?;

    // Sheet 1: Asset List (as of the report year)
    {
        let worksheet = workbook.add_worksheet();
        worksheet.set_name("Assets").map_err(map_err)?;

        let headers = [
            "Asset Name",
            "Category",
            "Cost",
            "Salvage Value",
            "Life (Yrs)",
            "Service Date",
            "Accumulated Depreciation",
            "Book Value",
            "Donated",
            "Status",
            "Disposed Date",
            "Proceeds",
            "Gain/Loss",
        ];
        for (col, header) in headers.iter().enumerate() {
            worksheet
                .write_string_with_format(0, col as u16, *header, &header_format)
                .map_err(map_err)?;
        }

        for (row_idx, (asset, cat_name)) in assets.iter().enumerate() {
            let row = (row_idx + 1) as u32;
            let book_value = book_value_as_of(asset, report_year);
            let accumulated = asset.cost - book_value;

            worksheet.write_string(row, 0, &asset.name).map_err(map_err)?;
            worksheet
                .write_string(row, 1, cat_name.as_deref().unwrap_or(""))
                .map_err(map_err)?;
            worksheet
                .write_number_with_format(row, 2, asset.cost.to_dollars(), &money_format)
                .map_err(map_err)?;
            worksheet
                .write_number_with_format(row, 3, asset.salvage_value.to_dollars(), &money_format)
                .map_err(map_err)?;
            worksheet
                .write_number(row, 4, asset.useful_life_years as f64)
                .map_err(map_err)?;
            worksheet
                .write_string(row, 5, &asset.date_placed_in_service)
                .map_err(map_err)?;
            worksheet
                .write_number_with_format(row, 6, accumulated.to_dollars(), &money_format)
                .map_err(map_err)?;
            worksheet
                .write_number_with_format(row, 7, book_value.to_dollars(), &money_format)
                .map_err(map_err)?;
            worksheet
                .write_string(row, 8, if asset.is_donated { "Yes" } else { "No" })
                .map_err(map_err)?;
            worksheet
                .write_string(row, 9, if asset.disposed_date.is_some() { "Disposed" } else { "Active" })
                .map_err(map_err)?;
            worksheet
                .write_string(row, 10, asset.disposed_date.as_deref().unwrap_or(""))
                .map_err(map_err)?;
            if let Some(proceeds) = asset.disposed_value {
                worksheet
                    .write_number_with_format(row, 11, proceeds.to_dollars(), &money_format)
                    .map_err(map_err)?;
            }
            if let Some(gl) = gain_loss(asset) {
                worksheet
                    .write_number_with_format(row, 12, gl.to_dollars(), &money_format)
                    .map_err(map_err)?;
            }
        }

        let widths = [30u16, 18, 14, 14, 10, 14, 22, 14, 10, 12, 14, 14, 14];
        for (col, w) in widths.iter().enumerate() {
            worksheet.set_column_width(col as u16, *w).map_err(map_err)?;
        }
    }

    // Sheet 2: Depreciation Schedule (stored, already truncated at disposal)
    {
        let worksheet = workbook.add_worksheet();
        worksheet.set_name("Depreciation Schedule").map_err(map_err)?;

        let headers = [
            "Asset Name",
            "Year",
            "Beginning Value",
            "Depreciation",
            "Accumulated",
            "Ending Value",
        ];
        for (col, header) in headers.iter().enumerate() {
            worksheet
                .write_string_with_format(0, col as u16, *header, &header_format)
                .map_err(map_err)?;
        }

        let mut stmt = conn
            .prepare(
                "SELECT a.name, ds.year, ds.beginning_book_value, ds.depreciation_expense,
                        ds.accumulated_depreciation, ds.ending_book_value
                 FROM depreciation_schedule ds
                 JOIN assets a ON ds.asset_id = a.id
                 ORDER BY a.name, ds.year",
            )
            .map_err(map_err)?;

        let rows: Vec<(String, i32, Money, Money, Money, Money)> = stmt
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            })
            .map_err(map_err)?
            .filter_map(|r| r.ok())
            .collect();

        for (row_idx, (name, year_val, begin, expense, accum, end)) in rows.iter().enumerate() {
            let row = (row_idx + 1) as u32;
            worksheet.write_string(row, 0, name).map_err(map_err)?;
            worksheet.write_number(row, 1, *year_val as f64).map_err(map_err)?;
            worksheet
                .write_number_with_format(row, 2, begin.to_dollars(), &money_format)
                .map_err(map_err)?;
            worksheet
                .write_number_with_format(row, 3, expense.to_dollars(), &money_format)
                .map_err(map_err)?;
            worksheet
                .write_number_with_format(row, 4, accum.to_dollars(), &money_format)
                .map_err(map_err)?;
            worksheet
                .write_number_with_format(row, 5, end.to_dollars(), &money_format)
                .map_err(map_err)?;
        }

        let widths = [30u16, 10, 18, 15, 15, 15];
        for (col, w) in widths.iter().enumerate() {
            worksheet.set_column_width(col as u16, *w).map_err(map_err)?;
        }
    }

    // Sheet 3: Annual Summary
    {
        let worksheet = workbook.add_worksheet();
        worksheet.set_name("Annual Summary").map_err(map_err)?;

        let headers = ["Year", "Total Depreciation", "Asset Count"];
        for (col, header) in headers.iter().enumerate() {
            worksheet
                .write_string_with_format(0, col as u16, *header, &header_format)
                .map_err(map_err)?;
        }

        let mut stmt = conn
            .prepare(
                "SELECT year, SUM(depreciation_expense), COUNT(DISTINCT asset_id)
                 FROM depreciation_schedule
                 GROUP BY year
                 ORDER BY year",
            )
            .map_err(map_err)?;

        let rows: Vec<(i32, Money, i64)> = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .map_err(map_err)?
            .filter_map(|r| r.ok())
            .collect();

        for (row_idx, (year_val, total, count)) in rows.iter().enumerate() {
            let row = (row_idx + 1) as u32;
            worksheet.write_number(row, 0, *year_val as f64).map_err(map_err)?;
            worksheet
                .write_number_with_format(row, 1, total.to_dollars(), &money_format)
                .map_err(map_err)?;
            worksheet.write_number(row, 2, *count as f64).map_err(map_err)?;
        }

        let widths = [10u16, 20, 15];
        for (col, w) in widths.iter().enumerate() {
            worksheet.set_column_width(col as u16, *w).map_err(map_err)?;
        }
    }

    // Sheet 4: Fixed-Asset Roll-Forward (for the report year) — the CPA / Form
    // 990 Part X view.
    {
        let worksheet = workbook.add_worksheet();
        worksheet
            .set_name(format!("Roll-Forward {}", report_year))
            .map_err(map_err)?;

        let rollforward_assets: Vec<(Asset, String)> = assets
            .iter()
            .map(|(a, c)| (a.clone(), c.clone().unwrap_or_else(|| "Uncategorized".to_string())))
            .collect();
        let report = compute_rollforward(&rollforward_assets, report_year);

        worksheet
            .write_string_with_format(
                0,
                0,
                format!("Fixed-Asset Roll-Forward — Fiscal Year {}", report_year),
                &bold_format,
            )
            .map_err(map_err)?;

        let header_row = 2u32;
        let headers = [
            "Category",
            "Beginning NBV",
            "Additions",
            "Depreciation",
            "Disposals",
            "Ending NBV",
            "Gross Cost (990 10a)",
            "Accum. Deprec. (990 10b)",
            "Net Book Value (990 10c)",
        ];
        for (col, header) in headers.iter().enumerate() {
            worksheet
                .write_string_with_format(header_row, col as u16, *header, &header_format)
                .map_err(map_err)?;
        }

        let write_rf_row = |ws: &mut rust_xlsxwriter::Worksheet,
                            row: u32,
                            r: &RollForwardRow,
                            fmt: &Format|
         -> Result<()> {
            ws.write_string(row, 0, &r.category_name).map_err(map_err)?;
            let vals = [
                r.beginning_book_value,
                r.additions,
                r.depreciation,
                r.disposals,
                r.ending_book_value,
                r.gross_cost,
                r.accumulated_depreciation,
                r.net_book_value,
            ];
            for (i, v) in vals.iter().enumerate() {
                ws.write_number_with_format(row, (i + 1) as u16, v.to_dollars(), fmt)
                    .map_err(map_err)?;
            }
            Ok(())
        };

        let mut row = header_row + 1;
        for r in &report.rows {
            write_rf_row(worksheet, row, r, &money_format)?;
            row += 1;
        }
        write_rf_row(worksheet, row, &report.totals, &total_format)?;
        row += 2;

        worksheet
            .write_string(row, 0, "Gain/(Loss) on disposals this year")
            .map_err(map_err)?;
        worksheet
            .write_number_with_format(row, 1, report.gain_loss_on_disposals.to_dollars(), &money_format)
            .map_err(map_err)?;

        let widths = [22u16, 16, 14, 14, 14, 16, 20, 24, 24];
        for (col, w) in widths.iter().enumerate() {
            worksheet.set_column_width(col as u16, *w).map_err(map_err)?;
        }
    }

    workbook.save(&file_path).map_err(map_err)?;
    Ok(())
}

fn load_assets_for_export(conn: &Connection) -> Result<Vec<(Asset, Option<String>)>> {
    let mut stmt = conn
        .prepare(
            "SELECT a.id, a.name, a.description, a.category_id, a.date_placed_in_service,
                    a.cost, a.salvage_value, a.useful_life_years, a.is_donated, a.notes,
                    a.disposed_date, a.disposed_value, a.created_at, a.updated_at,
                    c.name AS category_name
             FROM assets a
             LEFT JOIN categories c ON a.category_id = c.id
             ORDER BY a.name",
        )
        .map_err(map_err)?;

    let rows = stmt
        .query_map([], |row| {
            Ok((
                Asset {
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
                },
                row.get::<_, Option<String>>("category_name")?,
            ))
        })
        .map_err(map_err)?
        .filter_map(|r| r.ok())
        .collect();

    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_money_str_tolerates_formatting() {
        assert_eq!(parse_money_str("$1,234.56").unwrap().as_cents(), 123_456);
        assert_eq!(parse_money_str("1,000").unwrap().as_cents(), 100_000);
        assert_eq!(parse_money_str("(500.00)").unwrap().as_cents(), -50_000);
        assert_eq!(parse_money_str("  42 ").unwrap().as_cents(), 4_200);
        assert!(parse_money_str("N/A").is_none());
        assert!(parse_money_str("").is_none());
    }

    #[test]
    fn parse_date_string_is_strict() {
        assert_eq!(parse_date_string("2024-01-15").unwrap(), "2024-01-15");
        assert_eq!(parse_date_string("01/15/2024").unwrap(), "2024-01-15");
        assert_eq!(parse_date_string("1/5/2024").unwrap(), "2024-01-05");
        // Impossible dates are rejected, not silently coerced.
        assert!(parse_date_string("13/45/2024").is_err());
        assert!(parse_date_string("not-a-date").is_err());
    }

    #[test]
    fn excel_serial_dates_convert() {
        // 45292 is 2024-01-01 in Excel's 1900 date system.
        assert_eq!(excel_serial_to_date(45292.0).unwrap(), "2024-01-01");
    }

    #[test]
    fn seed_file_parses_and_validates() {
        // Exercises the real seed_assets.xlsx end-to-end through the import
        // parser + validator (the path the prior audit found untested).
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../seed_assets.xlsx");
        let mut workbook: Xlsx<_> = open_workbook(path).expect("open seed_assets.xlsx");
        let sheet = workbook.sheet_names().first().cloned().expect("a sheet");
        let range = workbook.worksheet_range(&sheet).expect("worksheet range");

        let mut count = 0;
        for (row_idx, row) in range.rows().enumerate().skip(1) {
            if row.is_empty() || row.iter().all(|c| c.is_empty()) {
                continue;
            }
            let row_num = row_idx + 1;
            let parsed = parse_asset_row(row)
                .unwrap_or_else(|e| panic!("seed row {row_num} failed to parse: {e}"));
            validation::validate_asset_import(&parsed, row_num)
                .unwrap_or_else(|e| panic!("seed row {row_num} failed validation: {e}"));
            count += 1;
        }
        assert!(count > 0, "seed file should contain at least one data row");
    }
}
