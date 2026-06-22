use crate::date::year_of;
use crate::depreciation::{book_value_as_of, book_value_at_disposal, depreciation_for_year};
use crate::models::{Asset, Money, RollForwardReport, RollForwardRow};
use std::collections::BTreeMap;

/// Build a fixed-asset roll-forward for `year`, grouped by category, plus the
/// Form 990 Part X (line 10a/10b/10c) gross-cost / accumulated-depreciation /
/// net columns for assets held at year end.
///
/// The roll-forward reconciles by construction under the disposal convention
/// (zero depreciation in the disposal year):
///   ending = beginning + additions − depreciation − disposals.
///
/// Each asset is paired with the display name of its category ("Uncategorized"
/// when it has none).
pub fn compute_rollforward(assets: &[(Asset, String)], year: i32) -> RollForwardReport {
    let mut by_category: BTreeMap<String, RollForwardRow> = BTreeMap::new();
    let mut gain_loss_on_disposals = Money::ZERO;

    for (asset, category) in assets {
        let placed_year = match year_of(&asset.date_placed_in_service) {
            Some(y) => y,
            None => continue, // unparseable service date — skip rather than mislead
        };
        let disposal_year = asset.disposed_date.as_deref().and_then(year_of);

        // Membership: on the books at the start of `year` (i.e. end of year-1)
        // means placed on/before year-1 and not disposed before `year`.
        let on_books_start =
            placed_year < year && disposal_year.map(|d| d >= year).unwrap_or(true);
        // On the books at the end of `year` means placed on/before `year` and
        // not disposed in or before `year`.
        let on_books_end =
            placed_year <= year && disposal_year.map(|d| d > year).unwrap_or(true);

        let is_addition = placed_year == year;
        let disposed_this_year = disposal_year == Some(year);

        let row = by_category
            .entry(category.clone())
            .or_insert_with(|| RollForwardRow::empty(category.clone()));

        if on_books_start {
            row.beginning_book_value += book_value_as_of(asset, year - 1);
        }
        if is_addition {
            row.additions += asset.cost;
        }
        row.depreciation += depreciation_for_year(asset, year);
        if disposed_this_year {
            let bv = book_value_at_disposal(asset).unwrap_or(asset.cost);
            row.disposals += bv;
            let proceeds = asset.disposed_value.unwrap_or(Money::ZERO);
            gain_loss_on_disposals += proceeds - bv;
        }
        if on_books_end {
            let nbv = book_value_as_of(asset, year);
            row.ending_book_value += nbv;
            row.gross_cost += asset.cost;
            row.accumulated_depreciation += asset.cost - nbv;
            row.net_book_value += nbv;
        }
    }

    let mut totals = RollForwardRow::empty("Total".to_string());
    for row in by_category.values() {
        totals.add(row);
    }

    RollForwardReport {
        year,
        rows: by_category.into_values().collect(),
        totals,
        gain_loss_on_disposals,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str, placed: &str, cost: f64, life: i32, disposed: Option<&str>, proceeds: Option<f64>) -> Asset {
        Asset {
            id: Some(1),
            name: name.to_string(),
            description: None,
            category_id: None,
            date_placed_in_service: placed.to_string(),
            cost: Money::from_dollars(cost).unwrap(),
            salvage_value: Money::ZERO,
            useful_life_years: life,
            is_donated: false,
            notes: None,
            disposed_date: disposed.map(|s| s.to_string()),
            disposed_value: proceeds.map(|p| Money::from_dollars(p).unwrap()),
            created_at: None,
            updated_at: None,
        }
    }

    #[test]
    fn rollforward_reconciles_with_addition_and_continuing_asset() {
        // A: placed 2022, $1000/4yr, continuing.   B: placed 2024 (addition), $400/4yr.
        let assets = vec![
            (asset("A", "2022-03-01", 1000.0, 4, None, None), "Equipment".to_string()),
            (asset("B", "2024-05-01", 400.0, 4, None, None), "Equipment".to_string()),
        ];
        let r = compute_rollforward(&assets, 2024);
        let t = &r.totals;
        // ending == beginning + additions − depreciation − disposals
        assert_eq!(
            t.ending_book_value.as_cents(),
            t.beginning_book_value.as_cents() + t.additions.as_cents()
                - t.depreciation.as_cents()
                - t.disposals.as_cents()
        );
        // A: beginning = 1000 - 2*250 = 500. B is addition (not in beginning).
        assert_eq!(t.beginning_book_value.as_cents(), 50_000);
        assert_eq!(t.additions.as_cents(), 40_000);
        // depreciation 2024: A 250 + B 100 = 350.
        assert_eq!(t.depreciation.as_cents(), 35_000);
        // net book value at year end = gross - accumulated.
        assert_eq!(
            t.net_book_value.as_cents(),
            t.gross_cost.as_cents() - t.accumulated_depreciation.as_cents()
        );
    }

    #[test]
    fn rollforward_handles_disposal_year() {
        // Placed 2022, $1000/4yr, disposed 2024 for $700.
        // No depreciation in 2024; NBV at disposal = book value end of 2023 = 500.
        let assets = vec![(
            asset("A", "2022-01-01", 1000.0, 4, Some("2024-06-01"), Some(700.0)),
            "Equipment".to_string(),
        )];
        let r = compute_rollforward(&assets, 2024);
        let t = &r.totals;
        assert_eq!(t.beginning_book_value.as_cents(), 50_000); // end of 2023
        assert_eq!(t.depreciation.as_cents(), 0); // none in disposal year
        assert_eq!(t.disposals.as_cents(), 50_000); // NBV removed
        assert_eq!(t.ending_book_value.as_cents(), 0); // off the books
        assert_eq!(t.gross_cost.as_cents(), 0);
        // Gain = proceeds 700 − NBV 500 = 200.
        assert_eq!(r.gain_loss_on_disposals.as_cents(), 20_000);
        assert_eq!(
            t.ending_book_value.as_cents(),
            t.beginning_book_value.as_cents() + t.additions.as_cents()
                - t.depreciation.as_cents()
                - t.disposals.as_cents()
        );
    }

    #[test]
    fn rollforward_groups_by_category() {
        let assets = vec![
            (asset("A", "2024-01-01", 1000.0, 5, None, None), "Equipment".to_string()),
            (asset("B", "2024-01-01", 500.0, 5, None, None), "Furniture".to_string()),
        ];
        let r = compute_rollforward(&assets, 2024);
        assert_eq!(r.rows.len(), 2);
        assert_eq!(r.totals.additions.as_cents(), 150_000);
    }
}
