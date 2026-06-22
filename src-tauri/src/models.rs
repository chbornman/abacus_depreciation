use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, Value, ValueRef};
use rusqlite::ToSql;
use serde::{Deserialize, Serialize};

/// Monetary amount stored as integer cents (i64).
///
/// All money math happens in integer cents to avoid floating-point drift.
/// On the wire (JSON) and at the Excel boundary we convert to/from dollars as
/// f64, but internal arithmetic is always exact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Money(i64);

#[derive(Debug, thiserror::Error)]
pub enum MoneyError {
    #[error("money value must be a finite number")]
    NotFinite,
    #[error("money value out of range: {0}")]
    OutOfRange(f64),
}

impl Money {
    pub const ZERO: Money = Money(0);

    /// Construct from an integer cents value.
    pub const fn from_cents(cents: i64) -> Self {
        Money(cents)
    }

    /// Construct from a dollars-and-cents f64 value. Rounds to the nearest
    /// cent to absorb float imprecision from JSON / Excel parsing.
    pub fn from_dollars(dollars: f64) -> Result<Self, MoneyError> {
        if !dollars.is_finite() {
            return Err(MoneyError::NotFinite);
        }
        // Clamp to i64 range to avoid overflow on absurd inputs.
        if dollars.abs() > 9_223_372_036_854_775.0 {
            return Err(MoneyError::OutOfRange(dollars));
        }
        let cents = (dollars * 100.0).round() as i64;
        Ok(Money(cents))
    }

    /// Return the underlying integer cents.
    pub const fn as_cents(self) -> i64 {
        self.0
    }

    /// Return as dollars (f64). Lossless for any realistic amount since
    /// 2-decimal values are exactly representable in f64 up to ~15 digits.
    pub fn to_dollars(self) -> f64 {
        self.0 as f64 / 100.0
    }
}

impl std::fmt::Display for Money {
    /// Format as dollars with 2 decimal places, e.g. "1234.56".
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let dollars = self.0 / 100;
        let cents = self.0.rem_euclid(100);
        let sign = if self.0 < 0 { "-" } else { "" };
        write!(f, "{}{}.{:02}", sign, dollars.unsigned_abs(), cents)
    }
}

// ---------- Serialization (JSON: dollars as f64) ----------

impl Serialize for Money {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f64(self.to_dollars())
    }
}

impl<'de> Deserialize<'de> for Money {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let dollars = f64::deserialize(deserializer)?;
        Money::from_dollars(dollars).map_err(serde::de::Error::custom)
    }
}

// ---------- SQLite (INTEGER cents) ----------

impl ToSql for Money {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::Owned(Value::Integer(self.0)))
    }
}

impl FromSql for Money {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        match value {
            ValueRef::Integer(cents) => Ok(Money::from_cents(cents)),
            // Tolerate a REAL that happens to be a whole number of cents. The
            // schema only ever stores INTEGER cents, so this is belt-and-braces
            // for hand-edited databases — the value is treated as cents, never
            // re-scaled.
            ValueRef::Real(cents) => Ok(Money::from_cents(cents.round() as i64)),
            _ => Err(FromSqlError::InvalidType),
        }
    }
}

// ---------- Arithmetic ----------

impl std::ops::Add for Money {
    type Output = Money;
    fn add(self, rhs: Self) -> Self {
        Money(self.0 + rhs.0)
    }
}

impl std::ops::Sub for Money {
    type Output = Money;
    fn sub(self, rhs: Self) -> Self {
        Money(self.0 - rhs.0)
    }
}

impl std::ops::AddAssign for Money {
    fn add_assign(&mut self, rhs: Self) {
        self.0 += rhs.0;
    }
}

impl std::ops::SubAssign for Money {
    fn sub_assign(&mut self, rhs: Self) {
        self.0 -= rhs.0;
    }
}

impl std::iter::Sum for Money {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Money::ZERO, |a, b| a + b)
    }
}

// ---------- Domain models ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub id: Option<i64>,
    pub name: String,
    pub default_useful_life: Option<i32>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryWithCount {
    pub id: i64,
    pub name: String,
    pub default_useful_life: Option<i32>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub asset_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Asset {
    pub id: Option<i64>,
    pub name: String,
    pub description: Option<String>,
    pub category_id: Option<i64>,
    pub date_placed_in_service: String, // YYYY-MM-DD
    pub cost: Money,
    pub salvage_value: Money,
    pub useful_life_years: i32,
    /// Whether the asset was donated / contributed (recorded at fair value at
    /// receipt). Pure annotation — the depreciation math is identical.
    #[serde(default)]
    pub is_donated: bool,
    pub notes: Option<String>,
    pub disposed_date: Option<String>,
    pub disposed_value: Option<Money>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DepreciationEntry {
    pub id: Option<i64>,
    pub asset_id: i64,
    pub year: i32,
    pub beginning_book_value: Money,
    pub depreciation_expense: Money,
    pub accumulated_depreciation: Money,
    pub ending_book_value: Money,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetWithSchedule {
    pub asset: Asset,
    pub schedule: Vec<DepreciationEntry>,
    pub category_name: Option<String>,
    /// Net book value at the disposal date (None if the asset is active).
    pub book_value_at_disposal: Option<Money>,
    /// Gain (+) or loss (-) on disposal = proceeds - book value at disposal.
    /// None if the asset is active or was disposed with no recorded proceeds.
    pub gain_loss: Option<Money>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardStats {
    pub year: i32,
    pub total_assets: i64,
    pub total_cost: Money,
    pub total_book_value: Money,
    pub current_year_depreciation: Money,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnnualSummary {
    pub year: i32,
    pub total_depreciation: Money,
    pub asset_count: i64,
}

/// Application-level settings, persisted in the `settings` key/value table.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    /// Assets costing less than this should generally be expensed rather than
    /// capitalized. `0` disables the warning.
    pub capitalization_threshold: Money,
}

impl Default for AppSettings {
    fn default() -> Self {
        AppSettings {
            capitalization_threshold: Money::ZERO,
        }
    }
}

/// One category's line in a fixed-asset roll-forward, plus the Form 990
/// Part X (line 10a/10b/10c) cost / accumulated-depreciation / net columns.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollForwardRow {
    pub category_name: String,
    pub beginning_book_value: Money,
    pub additions: Money,
    pub depreciation: Money,
    pub disposals: Money,
    pub ending_book_value: Money,
    pub gross_cost: Money,
    pub accumulated_depreciation: Money,
    pub net_book_value: Money,
}

impl RollForwardRow {
    pub fn empty(category_name: String) -> Self {
        RollForwardRow {
            category_name,
            beginning_book_value: Money::ZERO,
            additions: Money::ZERO,
            depreciation: Money::ZERO,
            disposals: Money::ZERO,
            ending_book_value: Money::ZERO,
            gross_cost: Money::ZERO,
            accumulated_depreciation: Money::ZERO,
            net_book_value: Money::ZERO,
        }
    }

    pub fn add(&mut self, other: &RollForwardRow) {
        self.beginning_book_value += other.beginning_book_value;
        self.additions += other.additions;
        self.depreciation += other.depreciation;
        self.disposals += other.disposals;
        self.ending_book_value += other.ending_book_value;
        self.gross_cost += other.gross_cost;
        self.accumulated_depreciation += other.accumulated_depreciation;
        self.net_book_value += other.net_book_value;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollForwardReport {
    pub year: i32,
    pub rows: Vec<RollForwardRow>,
    pub totals: RollForwardRow,
    pub gain_loss_on_disposals: Money,
}

// For Excel import
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetImport {
    pub name: String,
    pub description: Option<String>,
    pub category: Option<String>,
    pub date_placed_in_service: String,
    pub cost: Money,
    pub salvage_value: Option<Money>,
    pub useful_life_years: i32,
    pub is_donated: bool,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportResult {
    pub imported: i32,
    pub errors: Vec<String>,
}
