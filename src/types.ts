export interface Category {
  id?: number;
  name: string;
  default_useful_life?: number;
  created_at?: string;
  updated_at?: string;
}

export interface CategoryWithCount {
  id: number;
  name: string;
  default_useful_life?: number;
  created_at?: string;
  updated_at?: string;
  asset_count: number;
}

export interface Asset {
  id?: number;
  name: string;
  description?: string;
  category_id?: number;
  date_placed_in_service: string;
  cost: number;
  salvage_value: number;
  useful_life_years: number;
  is_donated: boolean;
  notes?: string;
  disposed_date?: string;
  disposed_value?: number;
  created_at?: string;
  updated_at?: string;
}

export interface DepreciationEntry {
  id?: number;
  asset_id: number;
  year: number;
  beginning_book_value: number;
  depreciation_expense: number;
  accumulated_depreciation: number;
  ending_book_value: number;
}

export interface AssetWithSchedule {
  asset: Asset;
  schedule: DepreciationEntry[];
  category_name?: string;
  /** Net book value at disposal (null while the asset is active). */
  book_value_at_disposal?: number | null;
  /** Gain (+) / loss (-) on disposal (null if active or no proceeds recorded). */
  gain_loss?: number | null;
}

export interface DashboardStats {
  year: number;
  total_assets: number;
  total_cost: number;
  total_book_value: number;
  current_year_depreciation: number;
}

export interface AnnualSummary {
  year: number;
  total_depreciation: number;
  asset_count: number;
}

export interface AppSettings {
  /** Assets below this cost should generally be expensed, not capitalized. 0 disables the hint. */
  capitalization_threshold: number;
}

export interface RollForwardRow {
  category_name: string;
  beginning_book_value: number;
  additions: number;
  depreciation: number;
  disposals: number;
  ending_book_value: number;
  gross_cost: number;
  accumulated_depreciation: number;
  net_book_value: number;
}

export interface RollForwardReport {
  year: number;
  rows: RollForwardRow[];
  totals: RollForwardRow;
  gain_loss_on_disposals: number;
}

export interface ImportResult {
  imported: number;
  errors: string[];
}

export interface AssetFilters {
  search: string;
  category: string | null;
  status: "all" | "active" | "disposed";
}

export const defaultAssetFilters: AssetFilters = {
  search: "",
  category: null,
  status: "all",
};
