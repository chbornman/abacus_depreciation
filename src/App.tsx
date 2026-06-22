import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";

import { Sidebar } from "@/components/Sidebar";
import { Toast } from "@/components/ui/toast";
import { AssetFormDialog } from "@/components/AssetFormDialog";
import {
  Dashboard,
  AssetList,
  AssetDetail,
  Analysis,
  Reports,
  Manual,
  Settings,
} from "@/components/views";

import type {
  Asset,
  AssetWithSchedule,
  Category,
  DashboardStats,
  ImportResult,
  AnnualSummary,
  AssetFilters,
  AppSettings,
  RollForwardReport,
} from "@/types";
import { defaultAssetFilters } from "@/types";

import "@/index.css";

type View = "dashboard" | "assets" | "asset-detail" | "analysis" | "reports" | "manual" | "settings";

const STORAGE_KEY_SCALE = "abacus-ui-scale";
const STORAGE_KEY_THEME = "abacus-theme";
const MIN_SCALE = 0.75;
const MAX_SCALE = 2;
const SCALE_INCREMENT = 0.1;

type Theme = "light" | "dark" | "system";

function App() {
  const [view, setView] = useState<View>("dashboard");
  const [stats, setStats] = useState<DashboardStats | null>(null);
  const [assets, setAssets] = useState<AssetWithSchedule[]>([]);
  const [categories, setCategories] = useState<Category[]>([]);
  const [annualSummary, setAnnualSummary] = useState<AnnualSummary[]>([]);
  const [selectedAsset, setSelectedAsset] = useState<AssetWithSchedule | null>(null);
  const [editingAsset, setEditingAsset] = useState<Asset | null>(null);
  const [assetFormOpen, setAssetFormOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [success, setSuccess] = useState<string | null>(null);
  const [assetFilters, setAssetFilters] = useState<AssetFilters>(defaultAssetFilters);

  const [appSettings, setAppSettings] = useState<AppSettings>({ capitalization_threshold: 0 });
  const [dbPath, setDbPath] = useState<string>("");
  const [rollForward, setRollForward] = useState<RollForwardReport | null>(null);

  const currentYear = new Date().getFullYear();
  const [reportYear, setReportYear] = useState<number>(currentYear);

  // UI Scale state - load from localStorage
  const [scale, setScale] = useState<number>(() => {
    const saved = localStorage.getItem(STORAGE_KEY_SCALE);
    return saved ? parseFloat(saved) : 1;
  });

  // Theme state - load from localStorage
  const [theme, setTheme] = useState<Theme>(() => {
    const saved = localStorage.getItem(STORAGE_KEY_THEME);
    return (saved as Theme) || "system";
  });

  // Persist scale to localStorage and apply to document root
  useEffect(() => {
    localStorage.setItem(STORAGE_KEY_SCALE, scale.toString());
    document.documentElement.style.setProperty("--app-scale", scale.toString());
  }, [scale]);

  // Apply theme to document and persist to localStorage
  useEffect(() => {
    localStorage.setItem(STORAGE_KEY_THEME, theme);

    const applyTheme = (isDark: boolean) => {
      document.documentElement.classList.toggle("dark", isDark);
    };

    if (theme === "system") {
      const mediaQuery = window.matchMedia("(prefers-color-scheme: dark)");
      applyTheme(mediaQuery.matches);
      const handler = (e: MediaQueryListEvent) => applyTheme(e.matches);
      mediaQuery.addEventListener("change", handler);
      return () => mediaQuery.removeEventListener("change", handler);
    } else {
      applyTheme(theme === "dark");
    }
  }, [theme]);

  // Keyboard shortcuts for zoom
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.ctrlKey || e.metaKey) {
        if (e.key === "=" || e.key === "+") {
          e.preventDefault();
          setScale((prev) => Math.min(MAX_SCALE, Math.round((prev + SCALE_INCREMENT) * 100) / 100));
        } else if (e.key === "-") {
          e.preventDefault();
          setScale((prev) => Math.max(MIN_SCALE, Math.round((prev - SCALE_INCREMENT) * 100) / 100));
        } else if (e.key === "0") {
          e.preventDefault();
          setScale(1);
        }
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, []);

  useEffect(() => {
    loadData();
    invoke<AppSettings>("get_settings").then(setAppSettings).catch(() => {});
    invoke<string>("get_database_path").then(setDbPath).catch(() => {});
  }, []);

  // Refresh the roll-forward whenever the chosen fiscal year changes.
  useEffect(() => {
    invoke<RollForwardReport>("get_rollforward", { year: reportYear })
      .then(setRollForward)
      .catch((e) => setError(String(e)));
  }, [reportYear, assets]);

  const loadData = async () => {
    try {
      const [statsData, assetsData, categoriesData, summaryData] = await Promise.all([
        invoke<DashboardStats>("get_dashboard_stats"),
        invoke<AssetWithSchedule[]>("get_assets"),
        invoke<Category[]>("get_categories"),
        invoke<AnnualSummary[]>("get_annual_summary"),
      ]);
      setStats(statsData);
      setAssets(assetsData);
      setCategories(categoriesData);
      setAnnualSummary(summaryData);
    } catch (e) {
      setError(String(e));
    }
  };

  const availableYears = (() => {
    const years = new Set<number>(annualSummary.map((s) => s.year));
    years.add(currentYear);
    years.add(reportYear);
    return Array.from(years).sort((a, b) => b - a);
  })();

  const handleImport = async () => {
    try {
      const file = await open({ filters: [{ name: "Excel", extensions: ["xlsx", "xls"] }] });
      if (file) {
        const result = await invoke<ImportResult>("import_assets_from_excel", { filePath: file });
        if (result.errors.length > 0) {
          setError(`Imported ${result.imported} asset(s). Skipped rows:\n${result.errors.join("\n")}`);
        } else {
          setSuccess(`Successfully imported ${result.imported} assets`);
        }
        await loadData();
      }
    } catch (e) {
      setError(String(e));
    }
  };

  const handleExportTemplate = async () => {
    try {
      const file = await save({
        defaultPath: "asset_import_template.xlsx",
        filters: [{ name: "Excel", extensions: ["xlsx"] }],
      });
      if (file) {
        await invoke("export_template", { filePath: file });
        setSuccess("Template saved");
      }
    } catch (e) {
      setError(String(e));
    }
  };

  const handleExportReport = async () => {
    try {
      const file = await save({
        defaultPath: `depreciation_report_${reportYear}.xlsx`,
        filters: [{ name: "Excel", extensions: ["xlsx"] }],
      });
      if (file) {
        await invoke("export_depreciation_report", { filePath: file, year: reportYear });
        setSuccess("Report saved");
      }
    } catch (e) {
      setError(String(e));
    }
  };

  const handleSaveAsset = async () => {
    if (!editingAsset) return;
    try {
      if (editingAsset.id) {
        await invoke("update_asset", { asset: editingAsset });
        setSuccess("Asset updated");
        await refreshSelected(editingAsset.id);
      } else {
        await invoke("create_asset", { asset: editingAsset });
        setSuccess("Asset created");
      }
      await loadData();
      setAssetFormOpen(false);
      setEditingAsset(null);
    } catch (e) {
      setError(String(e));
    }
  };

  const refreshSelected = async (id: number) => {
    if (selectedAsset && selectedAsset.asset.id === id) {
      const updated = await invoke<AssetWithSchedule>("get_asset", { id });
      setSelectedAsset(updated);
    }
  };

  const handleDeleteAsset = async () => {
    if (!selectedAsset) return;
    try {
      await invoke("delete_asset", { id: selectedAsset.asset.id });
      setSuccess("Asset deleted");
      await loadData();
      setView("assets");
      setSelectedAsset(null);
    } catch (e) {
      setError(String(e));
    }
  };

  const handleDispose = async (disposedDate: string, disposedValue: number | null) => {
    if (!selectedAsset?.asset.id) return;
    try {
      await invoke("dispose_asset", {
        id: selectedAsset.asset.id,
        disposedDate,
        disposedValue,
      });
      setSuccess("Asset marked as disposed");
      await refreshSelected(selectedAsset.asset.id);
      await loadData();
    } catch (e) {
      setError(String(e));
    }
  };

  const handleReactivate = async () => {
    if (!selectedAsset?.asset.id) return;
    try {
      await invoke("reactivate_asset", { id: selectedAsset.asset.id });
      setSuccess("Asset reactivated");
      await refreshSelected(selectedAsset.asset.id);
      await loadData();
    } catch (e) {
      setError(String(e));
    }
  };

  const handleBackup = async () => {
    try {
      const date = new Date().toISOString().split("T")[0];
      const file = await save({
        defaultPath: `abacus-backup-${date}.db`,
        filters: [{ name: "Abacus backup", extensions: ["db"] }],
      });
      if (file) {
        await invoke("backup_database", { destPath: file });
        setSuccess("Backup saved");
      }
    } catch (e) {
      setError(String(e));
    }
  };

  const handleRestore = async () => {
    try {
      const file = await open({ filters: [{ name: "Abacus backup", extensions: ["db"] }] });
      if (file) {
        await invoke("restore_database", { srcPath: file });
        setSuccess("Data restored from backup");
        await loadData();
        setSelectedAsset(null);
        setView("dashboard");
      }
    } catch (e) {
      setError(String(e));
    }
  };

  const handleRevealFolder = async () => {
    try {
      if (dbPath) await revealItemInDir(dbPath);
    } catch (e) {
      setError(String(e));
    }
  };

  const handleThresholdChange = async (value: number) => {
    try {
      const next: AppSettings = { capitalization_threshold: value };
      await invoke("set_settings", { settings: next });
      setAppSettings(next);
      setSuccess("Settings saved");
    } catch (e) {
      setError(String(e));
    }
  };

  const navigateTo = useCallback((newView: View) => {
    setView(newView);
    if (newView !== "asset-detail") setSelectedAsset(null);
  }, []);

  const newAsset = (): Asset => ({
    name: "",
    date_placed_in_service: new Date().toISOString().split("T")[0],
    cost: 0,
    salvage_value: 0,
    useful_life_years: 5,
    is_donated: false,
  });

  const handleAddAsset = useCallback(() => {
    setEditingAsset(newAsset());
    setAssetFormOpen(true);
  }, []);

  const handleViewAsset = useCallback((asset: AssetWithSchedule) => {
    setSelectedAsset(asset);
    setView("asset-detail");
  }, []);

  const handleEditAsset = useCallback(() => {
    if (selectedAsset) {
      setEditingAsset(selectedAsset.asset);
      setAssetFormOpen(true);
    }
  }, [selectedAsset]);

  const updateAssetField = <K extends keyof Asset>(field: K, value: Asset[K]) => {
    if (editingAsset) {
      setEditingAsset({ ...editingAsset, [field]: value });
    }
  };

  const handleFilterByCategory = useCallback((categoryName: string) => {
    setAssetFilters({ ...defaultAssetFilters, category: categoryName });
    setView("assets");
  }, []);

  const handleResetFilters = useCallback(() => {
    setAssetFilters(defaultAssetFilters);
  }, []);

  const renderView = () => {
    switch (view) {
      case "dashboard":
        return (
          <Dashboard
            stats={stats}
            assets={assets}
            currentYear={currentYear}
            onViewAsset={handleViewAsset}
            onNavigate={navigateTo}
          />
        );
      case "analysis":
        return (
          <Analysis
            assets={assets}
            annualSummary={annualSummary}
            currentYear={currentYear}
            onFilterByCategory={handleFilterByCategory}
          />
        );
      case "assets":
        return (
          <AssetList
            assets={assets}
            currentYear={currentYear}
            filters={assetFilters}
            onFiltersChange={setAssetFilters}
            onResetFilters={handleResetFilters}
            onViewAsset={handleViewAsset}
            onAddAsset={handleAddAsset}
          />
        );
      case "asset-detail":
        return selectedAsset ? (
          <AssetDetail
            asset={selectedAsset}
            currentYear={currentYear}
            onEdit={handleEditAsset}
            onDelete={handleDeleteAsset}
            onDispose={handleDispose}
            onReactivate={handleReactivate}
            onBack={() => navigateTo("assets")}
          />
        ) : null;
      case "reports":
        return (
          <Reports
            annualSummary={annualSummary}
            rollForward={rollForward}
            selectedYear={reportYear}
            availableYears={availableYears}
            currentYear={currentYear}
            onYearChange={setReportYear}
            onExportReport={handleExportReport}
            onExportTemplate={handleExportTemplate}
          />
        );
      case "manual":
        return <Manual />;
      case "settings":
        return (
          <Settings
            scale={scale}
            onScaleChange={setScale}
            theme={theme}
            onThemeChange={setTheme}
            onCategoriesChange={loadData}
            dbPath={dbPath}
            capitalizationThreshold={appSettings.capitalization_threshold}
            onThresholdChange={handleThresholdChange}
            onBackup={handleBackup}
            onRestore={handleRestore}
            onRevealFolder={handleRevealFolder}
          />
        );
      default:
        return null;
    }
  };

  return (
    <div
      className="app-container flex h-screen w-screen overflow-hidden bg-background"
      style={{ zoom: scale }}
    >
      <Sidebar
        currentView={view}
        onNavigate={navigateTo}
        onImport={handleImport}
        onExportTemplate={handleExportTemplate}
        onAddAsset={handleAddAsset}
        theme={theme}
        onThemeChange={setTheme}
      />

      <main
        className={`flex-1 min-w-0 overflow-x-hidden ${
          view === "analysis" ? "overflow-hidden" : "overflow-y-auto"
        }`}
      >
        <div className={`max-w-full ${view === "analysis" ? "p-4 h-full" : "p-6 lg:p-8"}`}>
          {renderView()}
        </div>
      </main>

      {/* Asset Form Dialog */}
      <AssetFormDialog
        open={assetFormOpen}
        onOpenChange={(open) => {
          setAssetFormOpen(open);
          if (!open) setEditingAsset(null);
        }}
        asset={editingAsset}
        categories={categories}
        capitalizationThreshold={appSettings.capitalization_threshold}
        onChange={updateAssetField}
        onSubmit={handleSaveAsset}
      />

      {/* Toast Notifications */}
      {error && <Toast message={error} type="error" onClose={() => setError(null)} />}
      {success && <Toast message={success} type="success" onClose={() => setSuccess(null)} />}
    </div>
  );
}

export default App;
