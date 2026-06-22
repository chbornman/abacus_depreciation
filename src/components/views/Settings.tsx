import { useState, useEffect } from "react";
import {
  Minus,
  Plus,
  RotateCcw,
  Monitor,
  Sun,
  Moon,
  Database,
  FolderOpen,
  Save,
  Upload,
  Coins,
} from "lucide-react";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import { Separator } from "@/components/ui/separator";
import { Label } from "@/components/ui/label";
import { NumberInput } from "@/components/ui/number-input";
import { cn, formatCurrency } from "@/lib/utils";
import { CategoryManagement } from "./CategoryManagement";

type Theme = "light" | "dark" | "system";

interface SettingsProps {
  scale: number;
  onScaleChange: (scale: number) => void;
  theme: Theme;
  onThemeChange: (theme: Theme) => void;
  onCategoriesChange?: () => void;
  dbPath: string;
  capitalizationThreshold: number;
  onThresholdChange: (value: number) => void;
  onBackup: () => void;
  onRestore: () => void;
  onRevealFolder: () => void;
}

const MIN_SCALE = 0.75;
const MAX_SCALE = 2;
const SCALE_INCREMENT = 0.1;

export function Settings({
  scale,
  onScaleChange,
  theme,
  onThemeChange,
  onCategoriesChange,
  dbPath,
  capitalizationThreshold,
  onThresholdChange,
  onBackup,
  onRestore,
  onRevealFolder,
}: SettingsProps) {
  const [threshold, setThreshold] = useState<number>(capitalizationThreshold);
  useEffect(() => setThreshold(capitalizationThreshold), [capitalizationThreshold]);
  const thresholdDirty = threshold !== capitalizationThreshold;

  const handleZoomIn = () =>
    onScaleChange(Math.min(MAX_SCALE, Math.round((scale + SCALE_INCREMENT) * 100) / 100));
  const handleZoomOut = () =>
    onScaleChange(Math.max(MIN_SCALE, Math.round((scale - SCALE_INCREMENT) * 100) / 100));
  const handleReset = () => onScaleChange(1);

  const scalePercent = Math.round(scale * 100);

  return (
    <div className="space-y-6">
      {/* Header */}
      <div>
        <h1 className="text-3xl font-bold tracking-tight">Settings</h1>
        <p className="text-muted-foreground">Customize your application preferences</p>
      </div>

      {/* Display Settings */}
      <Card>
        <CardHeader>
          <div className="flex items-center gap-3">
            <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-primary/10">
              <Monitor className="h-5 w-5 text-primary" />
            </div>
            <div>
              <CardTitle>Display</CardTitle>
              <CardDescription>Adjust the interface scale and appearance</CardDescription>
            </div>
          </div>
        </CardHeader>
        <CardContent className="space-y-6">
          <div className="flex items-start gap-8 flex-wrap">
            <div className="space-y-4">
              <div className="font-medium">Interface Scale</div>
              <div className="flex items-center gap-4">
                <Button variant="outline" size="icon" onClick={handleZoomOut} disabled={scale <= MIN_SCALE}>
                  <Minus className="h-4 w-4" />
                </Button>
                <div className="min-w-[80px] text-center">
                  <span className="text-2xl font-bold text-primary">{scalePercent}%</span>
                </div>
                <Button variant="outline" size="icon" onClick={handleZoomIn} disabled={scale >= MAX_SCALE}>
                  <Plus className="h-4 w-4" />
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={handleReset}
                  disabled={scale === 1}
                  className="gap-2 ml-2"
                >
                  <RotateCcw className="h-4 w-4" />
                  Reset
                </Button>
              </div>
            </div>
          </div>

          <Separator />

          {/* Theme */}
          <div className="space-y-4">
            <div className="font-medium">Theme</div>
            <div className="flex gap-3">
              {(["light", "system", "dark"] as Theme[]).map((t) => {
                const Icon = t === "light" ? Sun : t === "dark" ? Moon : Monitor;
                const active = theme === t;
                return (
                  <button
                    key={t}
                    onClick={() => onThemeChange(t)}
                    className={cn(
                      "flex flex-1 flex-col items-center gap-2 rounded-lg border-2 p-4 transition-colors",
                      active ? "border-primary bg-primary/5" : "border-border hover:border-primary/50"
                    )}
                  >
                    <Icon className={cn("h-6 w-6", active ? "text-primary" : "text-muted-foreground")} />
                    <span
                      className={cn(
                        "text-sm font-medium capitalize",
                        active ? "text-primary" : "text-muted-foreground"
                      )}
                    >
                      {t}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>
        </CardContent>
      </Card>

      {/* Bookkeeping */}
      <Card>
        <CardHeader>
          <div className="flex items-center gap-3">
            <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-primary/10">
              <Coins className="h-5 w-5 text-primary" />
            </div>
            <div>
              <CardTitle>Bookkeeping</CardTitle>
              <CardDescription>Policies that match how your accountant works</CardDescription>
            </div>
          </div>
        </CardHeader>
        <CardContent className="space-y-3">
          <Label htmlFor="cap-threshold">Capitalization threshold</Label>
          <div className="flex items-center gap-3 flex-wrap">
            <div className="w-48">
              <NumberInput
                id="cap-threshold"
                step={50}
                min={0}
                prefix="$"
                value={threshold}
                onChange={(v) => setThreshold(v ?? 0)}
              />
            </div>
            <Button onClick={() => onThresholdChange(threshold)} disabled={!thresholdDirty} className="gap-2">
              <Save className="h-4 w-4" />
              Save
            </Button>
          </div>
          <p className="text-sm text-muted-foreground">
            New assets costing less than{" "}
            {capitalizationThreshold > 0 ? formatCurrency(capitalizationThreshold) : "this amount"}{" "}
            will show a reminder that they are usually expensed rather than depreciated. Set to $0
            to turn the reminder off.
          </p>
        </CardContent>
      </Card>

      {/* Data & Backup */}
      <Card>
        <CardHeader>
          <div className="flex items-center gap-3">
            <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-primary/10">
              <Database className="h-5 w-5 text-primary" />
            </div>
            <div>
              <CardTitle>Data &amp; Backup</CardTitle>
              <CardDescription>Your records live in a single file on this computer</CardDescription>
            </div>
          </div>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="flex flex-wrap gap-2">
            <Button onClick={onBackup} className="gap-2">
              <Save className="h-4 w-4" />
              Back Up Now
            </Button>
            <Button variant="outline" onClick={onRestore} className="gap-2">
              <Upload className="h-4 w-4" />
              Restore from Backup
            </Button>
            <Button variant="outline" onClick={onRevealFolder} className="gap-2">
              <FolderOpen className="h-4 w-4" />
              Show Data Folder
            </Button>
          </div>
          <div className="space-y-1">
            <div className="text-sm text-muted-foreground">Database location</div>
            <code className="block break-all rounded-md bg-muted px-3 py-2 text-xs">{dbPath}</code>
          </div>
          <p className="text-sm text-muted-foreground">
            "Back Up Now" saves a complete copy of your data that you can keep on a USB drive or
            cloud folder. Restoring replaces your current data with a backup (a safety copy of the
            current data is made first).
          </p>
        </CardContent>
      </Card>

      {/* Categories */}
      <CategoryManagement onCategoriesChange={onCategoriesChange} />

      {/* About */}
      <Card>
        <CardHeader>
          <CardTitle>About</CardTitle>
        </CardHeader>
        <CardContent>
          <div className="flex items-center gap-4">
            <img src="/logo-black-minimal.svg" alt="Abacus" className="h-12 w-12 dark:hidden" />
            <img src="/logo-white-minimal.svg" alt="Abacus" className="h-12 w-12 hidden dark:block" />
            <div>
              <div className="font-bold tracking-widest">ABACUS</div>
              <div className="text-sm text-muted-foreground">Depreciation Tracker v0.1.0</div>
            </div>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
