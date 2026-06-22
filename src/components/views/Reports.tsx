import { Download, FileDown, BarChart3, TableProperties } from "lucide-react";
import { Card, CardContent } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { formatCurrency } from "@/lib/utils";
import type { AnnualSummary, RollForwardReport } from "@/types";

interface ReportsProps {
  annualSummary: AnnualSummary[];
  rollForward: RollForwardReport | null;
  selectedYear: number;
  availableYears: number[];
  currentYear: number;
  onYearChange: (year: number) => void;
  onExportReport: () => void;
  onExportTemplate: () => void;
}

export function Reports({
  annualSummary,
  rollForward,
  selectedYear,
  availableYears,
  currentYear,
  onYearChange,
  onExportReport,
  onExportTemplate,
}: ReportsProps) {
  const hasRollForward =
    rollForward && (rollForward.rows.length > 0 || rollForward.totals.gross_cost !== 0);

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
        <div className="min-w-0">
          <h1 className="text-3xl font-bold tracking-tight">Reports</h1>
          <p className="text-muted-foreground">
            Book (GAAP) straight-line depreciation for your accountant
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2 shrink-0">
          <Select value={String(selectedYear)} onValueChange={(v) => onYearChange(Number(v))}>
            <SelectTrigger className="w-[140px]">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {availableYears.map((y) => (
                <SelectItem key={y} value={String(y)}>
                  FY {y}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <Button variant="outline" onClick={onExportTemplate} className="gap-2">
            <FileDown className="h-4 w-4" />
            Download Template
          </Button>
          <Button onClick={onExportReport} className="gap-2">
            <Download className="h-4 w-4" />
            Export to Excel
          </Button>
        </div>
      </div>

      {/* Fixed-Asset Roll-Forward */}
      <div className="space-y-4">
        <div className="flex items-center gap-3">
          <TableProperties className="h-5 w-5 text-muted-foreground" />
          <h2 className="text-xl font-semibold">Fixed-Asset Roll-Forward — FY {selectedYear}</h2>
        </div>

        {!hasRollForward ? (
          <Card>
            <CardContent className="flex flex-col items-center justify-center py-12">
              <TableProperties className="h-12 w-12 text-muted-foreground/50 mb-4" />
              <p className="text-muted-foreground text-center">
                No assets on the books for {selectedYear}. Add assets or choose another year.
              </p>
            </CardContent>
          </Card>
        ) : (
          <Card>
            <CardContent className="p-0 overflow-x-auto">
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>Category</TableHead>
                    <TableHead className="text-right">Beginning NBV</TableHead>
                    <TableHead className="text-right">Additions</TableHead>
                    <TableHead className="text-right">Depreciation</TableHead>
                    <TableHead className="text-right">Disposals</TableHead>
                    <TableHead className="text-right">Ending NBV</TableHead>
                    <TableHead className="text-right">Cost (10a)</TableHead>
                    <TableHead className="text-right">Accum. Depr. (10b)</TableHead>
                    <TableHead className="text-right">Net (10c)</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {rollForward!.rows.map((row) => (
                    <TableRow key={row.category_name}>
                      <TableCell className="font-medium">{row.category_name}</TableCell>
                      <TableCell className="text-right font-mono">{formatCurrency(row.beginning_book_value)}</TableCell>
                      <TableCell className="text-right font-mono">{formatCurrency(row.additions)}</TableCell>
                      <TableCell className="text-right font-mono">{formatCurrency(row.depreciation)}</TableCell>
                      <TableCell className="text-right font-mono">{formatCurrency(row.disposals)}</TableCell>
                      <TableCell className="text-right font-mono">{formatCurrency(row.ending_book_value)}</TableCell>
                      <TableCell className="text-right font-mono">{formatCurrency(row.gross_cost)}</TableCell>
                      <TableCell className="text-right font-mono">{formatCurrency(row.accumulated_depreciation)}</TableCell>
                      <TableCell className="text-right font-mono">{formatCurrency(row.net_book_value)}</TableCell>
                    </TableRow>
                  ))}
                  <TableRow className="border-t-2 font-semibold bg-muted/30">
                    <TableCell>Total</TableCell>
                    <TableCell className="text-right font-mono">{formatCurrency(rollForward!.totals.beginning_book_value)}</TableCell>
                    <TableCell className="text-right font-mono">{formatCurrency(rollForward!.totals.additions)}</TableCell>
                    <TableCell className="text-right font-mono">{formatCurrency(rollForward!.totals.depreciation)}</TableCell>
                    <TableCell className="text-right font-mono">{formatCurrency(rollForward!.totals.disposals)}</TableCell>
                    <TableCell className="text-right font-mono">{formatCurrency(rollForward!.totals.ending_book_value)}</TableCell>
                    <TableCell className="text-right font-mono">{formatCurrency(rollForward!.totals.gross_cost)}</TableCell>
                    <TableCell className="text-right font-mono">{formatCurrency(rollForward!.totals.accumulated_depreciation)}</TableCell>
                    <TableCell className="text-right font-mono">{formatCurrency(rollForward!.totals.net_book_value)}</TableCell>
                  </TableRow>
                </TableBody>
              </Table>
            </CardContent>
          </Card>
        )}
        {hasRollForward && rollForward!.gain_loss_on_disposals !== 0 && (
          <p className="text-sm text-muted-foreground">
            Gain/(loss) on disposals in {selectedYear}:{" "}
            <span className="font-mono font-medium">
              {formatCurrency(rollForward!.gain_loss_on_disposals)}
            </span>
          </p>
        )}
        <p className="text-xs text-muted-foreground">
          Columns 10a/10b/10c map to IRS Form 990 Part X (gross cost, accumulated depreciation,
          and net book value). Convention: a full year of depreciation in the year placed in
          service, none in the year of disposal.
        </p>
      </div>

      {/* Annual Summary */}
      <div className="space-y-4">
        <div className="flex items-center gap-3">
          <BarChart3 className="h-5 w-5 text-muted-foreground" />
          <h2 className="text-xl font-semibold">Depreciation by Year</h2>
        </div>

        {annualSummary.length === 0 ? (
          <Card>
            <CardContent className="flex flex-col items-center justify-center py-12">
              <BarChart3 className="h-12 w-12 text-muted-foreground/50 mb-4" />
              <p className="text-muted-foreground text-center">
                No depreciation data yet. Add some assets first.
              </p>
            </CardContent>
          </Card>
        ) : (
          <Card>
            <CardContent className="p-0">
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>Year</TableHead>
                    <TableHead className="text-right">Total Depreciation</TableHead>
                    <TableHead className="text-right">Number of Assets</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {annualSummary.map((row) => (
                    <TableRow
                      key={row.year}
                      className={row.year === currentYear ? "bg-primary/5" : ""}
                    >
                      <TableCell className="font-medium">
                        {row.year}
                        {row.year === currentYear && (
                          <Badge variant="default" className="ml-2">
                            Current
                          </Badge>
                        )}
                      </TableCell>
                      <TableCell className="text-right font-mono">
                        {formatCurrency(row.total_depreciation)}
                      </TableCell>
                      <TableCell className="text-right">{row.asset_count}</TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </CardContent>
          </Card>
        )}
      </div>
    </div>
  );
}
