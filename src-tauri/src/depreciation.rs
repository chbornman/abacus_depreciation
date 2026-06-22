use crate::date::year_of;
use crate::models::{Asset, DepreciationEntry, Money};

/// The last calendar year for which an asset records depreciation.
///
/// Convention (book / GAAP straight-line, documented for the user):
/// a full year of depreciation is taken in the year the asset is placed in
/// service, and **zero** in the year of disposal (and after). Pairing a full
/// year at acquisition with zero at disposal means exactly one full year is
/// charged across the acquire/dispose boundary, so totals always reconcile.
///
/// Returns `None` when the asset records no depreciation at all (e.g. it was
/// disposed in the same year it was placed in service).
fn last_depreciation_year(asset: &Asset, start_year: i32, end_year: i32) -> Option<i32> {
    let mut last = end_year;
    if let Some(ref disposed) = asset.disposed_date {
        if let Some(disposal_year) = year_of(disposed) {
            // No depreciation in the disposal year or after.
            last = last.min(disposal_year - 1);
        }
    }
    if last < start_year {
        None
    } else {
        Some(last)
    }
}

/// Generate the straight-line depreciation schedule for an asset.
///
/// All arithmetic is in integer cents — no floats, no rounding hacks. The
/// depreciable base is `cost - salvage_value`, distributed evenly across
/// `useful_life_years`. When the asset runs its full life the rounding
/// remainder is absorbed in the final year so the ending book value lands
/// exactly on `salvage_value`. When the asset is disposed early the schedule is
/// truncated at the disposal year (no remainder bump — the remaining book value
/// is settled through gain/loss on disposal instead).
pub fn generate_schedule(asset: &Asset) -> Vec<DepreciationEntry> {
    if asset.useful_life_years < 1 {
        return Vec::new();
    }

    let asset_id = asset.id.unwrap_or(0);

    let start_year = match year_of(&asset.date_placed_in_service) {
        Some(y) => y,
        None => return Vec::new(),
    };
    let end_year = start_year + asset.useful_life_years - 1;

    let last_year = match last_depreciation_year(asset, start_year, end_year) {
        Some(y) => y,
        None => return Vec::new(),
    };

    let years = asset.useful_life_years as i64;
    let depreciable_base = (asset.cost - asset.salvage_value).as_cents().max(0);
    let annual = depreciable_base / years;
    let remainder = depreciable_base - (annual * years);

    let mut schedule = Vec::new();
    let mut accumulated: i64 = 0;
    let mut book_value: i64 = asset.cost.as_cents();

    let mut year = start_year;
    while year <= last_year {
        let beginning = book_value;

        // Only the natural final year of a full life absorbs the remainder.
        // A schedule truncated early by disposal never reaches `end_year`.
        let expense = if year == end_year { annual + remainder } else { annual };

        accumulated += expense;
        book_value -= expense;

        schedule.push(DepreciationEntry {
            id: None,
            asset_id,
            year,
            beginning_book_value: Money::from_cents(beginning),
            depreciation_expense: Money::from_cents(expense),
            accumulated_depreciation: Money::from_cents(accumulated),
            ending_book_value: Money::from_cents(book_value),
        });

        year += 1;
    }

    schedule
}

/// Net book value as of the end of `as_of_year`, derived from the generated
/// schedule so it can never drift from the stored figures. Returns `cost` for
/// years before the asset is placed in service.
pub fn book_value_as_of(asset: &Asset, as_of_year: i32) -> Money {
    let schedule = generate_schedule(asset);
    let mut book = asset.cost;
    for entry in &schedule {
        if entry.year <= as_of_year {
            book = entry.ending_book_value;
        } else {
            break;
        }
    }
    book
}

/// Depreciation expense recorded for a specific year (zero outside the
/// schedule, including the disposal year and after).
pub fn depreciation_for_year(asset: &Asset, year: i32) -> Money {
    generate_schedule(asset)
        .into_iter()
        .find(|e| e.year == year)
        .map(|e| e.depreciation_expense)
        .unwrap_or(Money::ZERO)
}

/// Net book value at the moment of disposal. Because no depreciation is taken
/// in the disposal year, this equals the book value at the end of the prior
/// year. `None` for an active asset.
pub fn book_value_at_disposal(asset: &Asset) -> Option<Money> {
    let disposed = asset.disposed_date.as_ref()?;
    let disposal_year = year_of(disposed)?;
    Some(book_value_as_of(asset, disposal_year - 1))
}

/// Gain (+) or loss (-) on disposal = proceeds - book value at disposal.
/// `None` for an active asset or one disposed with no recorded proceeds.
pub fn gain_loss(asset: &Asset) -> Option<Money> {
    let proceeds = asset.disposed_value?;
    let book = book_value_at_disposal(asset)?;
    Some(proceeds - book)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_asset() -> Asset {
        Asset {
            id: Some(1),
            name: "Test Computer".to_string(),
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
    fn test_generate_schedule() {
        let asset = test_asset();
        let schedule = generate_schedule(&asset);

        assert_eq!(schedule.len(), 5);
        assert_eq!(schedule[0].year, 2024);
        assert_eq!(schedule[0].beginning_book_value.as_cents(), 200_000);
        assert_eq!(schedule[0].depreciation_expense.as_cents(), 36_000);
        assert_eq!(schedule[4].ending_book_value.as_cents(), 20_000);
    }

    #[test]
    fn test_schedule_totals_reconcile_to_salvage() {
        // Base = $1,000 / 3 years = $333.33/yr with $0.01 remainder.
        let asset = Asset {
            cost: Money::from_dollars(1000.0).unwrap(),
            salvage_value: Money::ZERO,
            useful_life_years: 3,
            ..test_asset()
        };
        let schedule = generate_schedule(&asset);

        let total: i64 = schedule.iter().map(|e| e.depreciation_expense.as_cents()).sum();
        assert_eq!(total, 100_000, "depreciation must sum back to cost");
        assert_eq!(
            schedule.last().unwrap().ending_book_value.as_cents(),
            0,
            "ending book value must hit salvage exactly"
        );
        // Remainder absorbed in final year: 33333 + 1 = 33334.
        assert_eq!(schedule[2].depreciation_expense.as_cents(), 33_334);
        assert_eq!(schedule[0].depreciation_expense.as_cents(), 33_333);
    }

    #[test]
    fn test_book_value_matches_schedule_in_final_year() {
        // Regression: current_book_value used to recompute without the
        // final-year remainder, landing a cent off the stored schedule.
        let asset = Asset {
            cost: Money::from_dollars(1000.0).unwrap(),
            salvage_value: Money::ZERO,
            useful_life_years: 3,
            ..test_asset()
        };
        let schedule = generate_schedule(&asset);
        let final_year = schedule.last().unwrap().year;
        assert_eq!(
            book_value_as_of(&asset, final_year).as_cents(),
            schedule.last().unwrap().ending_book_value.as_cents(),
        );
        assert_eq!(book_value_as_of(&asset, final_year).as_cents(), 0);
    }

    #[test]
    fn test_current_book_value_mid_life() {
        let asset = test_asset();
        // After 2 years of $360 depreciation: 2000 - 720 = 1280.
        let bv = book_value_as_of(&asset, 2025);
        assert_eq!(bv.as_cents(), 128_000);
    }

    #[test]
    fn test_current_book_value_after_full_life() {
        let asset = test_asset();
        // Past end of life → clamped to salvage.
        let bv = book_value_as_of(&asset, 2035);
        assert_eq!(bv.as_cents(), 20_000);
    }

    #[test]
    fn test_current_book_value_before_service() {
        let asset = test_asset();
        assert_eq!(book_value_as_of(&asset, 2020).as_cents(), 200_000);
    }

    #[test]
    fn test_depreciation_for_year_outside_life() {
        let asset = test_asset();
        assert_eq!(depreciation_for_year(&asset, 2023).as_cents(), 0);
        assert_eq!(depreciation_for_year(&asset, 2030).as_cents(), 0);
    }

    #[test]
    fn test_disposal_truncates_schedule_and_zeroes_disposal_year() {
        // 5-year asset (2024-2028) disposed mid-2026 records depreciation only
        // for 2024 and 2025; the disposal year (2026) and later get nothing.
        let mut asset = test_asset();
        asset.disposed_date = Some("2026-06-01".to_string());
        let schedule = generate_schedule(&asset);

        assert_eq!(schedule.len(), 2);
        assert_eq!(schedule[0].year, 2024);
        assert_eq!(schedule[1].year, 2025);
        assert_eq!(depreciation_for_year(&asset, 2026).as_cents(), 0);
        assert_eq!(depreciation_for_year(&asset, 2025).as_cents(), 36_000);
    }

    #[test]
    fn test_disposed_in_service_year_records_no_depreciation() {
        let mut asset = test_asset();
        asset.disposed_date = Some("2024-09-01".to_string());
        assert!(generate_schedule(&asset).is_empty());
        // Book value at disposal is full cost — nothing was depreciated.
        assert_eq!(book_value_at_disposal(&asset).unwrap().as_cents(), 200_000);
    }

    #[test]
    fn test_book_value_at_disposal_and_gain_loss() {
        let mut asset = test_asset();
        asset.disposed_date = Some("2026-06-01".to_string());
        // Book value at end of 2025 (no depreciation in 2026): 2000 - 720 = 1280.
        assert_eq!(book_value_at_disposal(&asset).unwrap().as_cents(), 128_000);

        // Sold for $1,500 → gain of $220.
        asset.disposed_value = Some(Money::from_dollars(1500.0).unwrap());
        assert_eq!(gain_loss(&asset).unwrap().as_cents(), 22_000);

        // Sold for $1,000 → loss of $280.
        asset.disposed_value = Some(Money::from_dollars(1000.0).unwrap());
        assert_eq!(gain_loss(&asset).unwrap().as_cents(), -28_000);
    }

    #[test]
    fn test_gain_loss_none_without_proceeds() {
        let mut asset = test_asset();
        asset.disposed_date = Some("2026-06-01".to_string());
        asset.disposed_value = None;
        assert!(gain_loss(&asset).is_none());
    }

    #[test]
    fn test_disposal_after_end_of_life_keeps_full_schedule() {
        let mut asset = test_asset();
        asset.disposed_date = Some("2030-01-01".to_string());
        let schedule = generate_schedule(&asset);
        assert_eq!(schedule.len(), 5);
        assert_eq!(schedule[4].ending_book_value.as_cents(), 20_000);
    }

    #[test]
    fn test_zero_useful_life_returns_empty() {
        let mut asset = test_asset();
        asset.useful_life_years = 0;
        assert!(generate_schedule(&asset).is_empty());
    }

    #[test]
    fn test_invalid_date_returns_empty() {
        let mut asset = test_asset();
        asset.date_placed_in_service = "not-a-date".to_string();
        assert!(generate_schedule(&asset).is_empty());
    }
}
