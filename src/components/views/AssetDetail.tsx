import { useState } from "react";
import { ChevronRight, Pencil, Trash2, PackageX, RotateCcw, Gift } from "lucide-react";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Separator } from "@/components/ui/separator";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogClose,
} from "@/components/ui/dialog";
import { DisposeDialog } from "@/components/DisposeDialog";
import { formatCurrency, formatDate } from "@/lib/utils";
import type { AssetWithSchedule } from "@/types";

interface AssetDetailProps {
  asset: AssetWithSchedule;
  currentYear: number;
  onEdit: () => void;
  onDelete: () => void;
  onDispose: (disposedDate: string, disposedValue: number | null) => void;
  onReactivate: () => void;
  onBack: () => void;
}

export function AssetDetail({
  asset,
  currentYear,
  onEdit,
  onDelete,
  onDispose,
  onReactivate,
  onBack,
}: AssetDetailProps) {
  const [showDeleteDialog, setShowDeleteDialog] = useState(false);
  const [showDisposeDialog, setShowDisposeDialog] = useState(false);

  const { asset: assetData, schedule, category_name } = asset;
  const isDisposed = !!assetData.disposed_date;

  const detailItems = [
    { label: "Category", value: category_name || "None" },
    { label: "Date Placed in Service", value: formatDate(assetData.date_placed_in_service) },
    { label: "Cost", value: formatCurrency(assetData.cost) },
    { label: "Salvage Value", value: formatCurrency(assetData.salvage_value) },
    { label: "Useful Life", value: `${assetData.useful_life_years} years` },
    { label: "Acquired", value: assetData.is_donated ? "Donated (fair value)" : "Purchased" },
  ];

  // Net book value at the end of a chosen year, derived from the schedule so it
  // matches the backend exactly. Used to preview gain/loss while disposing.
  const bookValueAtYearEnd = (year: number): number => {
    let bv = assetData.cost;
    for (const entry of schedule) {
      if (entry.year <= year) bv = entry.ending_book_value;
      else break;
    }
    return bv;
  };

  const bookValueAtDisposal = (dateStr: string): number => {
    const m = /^(\d{4})/.exec(dateStr);
    if (!m) return assetData.cost;
    // No depreciation in the disposal year → book value = end of prior year.
    return bookValueAtYearEnd(Number(m[1]) - 1);
  };

  const handleDeleteConfirm = () => {
    onDelete();
    setShowDeleteDialog(false);
  };

  return (
    <div className="space-y-6">
      {/* Breadcrumb & Actions */}
      <div className="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
        <div className="flex items-center gap-2 text-sm min-w-0">
          <button
            onClick={onBack}
            className="text-muted-foreground hover:text-foreground transition-colors shrink-0"
          >
            Assets
          </button>
          <ChevronRight className="h-4 w-4 text-muted-foreground shrink-0" />
          <span className="font-medium truncate">{assetData.name}</span>
          {assetData.is_donated && (
            <Badge variant="secondary" className="ml-2 shrink-0 gap-1">
              <Gift className="h-3 w-3" /> Donated
            </Badge>
          )}
          {isDisposed && (
            <Badge variant="destructive" className="ml-2 shrink-0">Disposed</Badge>
          )}
        </div>

        {/* All Action Buttons */}
        <div className="flex items-center gap-2 flex-wrap shrink-0">
          {isDisposed ? (
            <Button variant="outline" onClick={onReactivate} className="gap-2">
              <RotateCcw className="h-4 w-4" />
              Reactivate
            </Button>
          ) : (
            <Button variant="outline" onClick={() => setShowDisposeDialog(true)} className="gap-2">
              <PackageX className="h-4 w-4" />
              Mark as Disposed
            </Button>
          )}

          <Button variant="outline" onClick={onEdit} className="gap-2">
            <Pencil className="h-4 w-4" />
            Edit
          </Button>

          <Button
            variant="destructive"
            className="gap-2"
            onClick={() => setShowDeleteDialog(true)}
          >
            <Trash2 className="h-4 w-4" />
            Delete
          </Button>
        </div>
      </div>

      {/* Asset Details Grid */}
      <Card>
        <CardHeader>
          <CardTitle>Asset Information</CardTitle>
        </CardHeader>
        <CardContent>
          <div className="grid gap-4 md:grid-cols-2 lg:grid-cols-3">
            {detailItems.map((item) => (
              <div key={item.label} className="space-y-1">
                <div className="text-sm text-muted-foreground">{item.label}</div>
                <div className="font-medium">{item.value}</div>
              </div>
            ))}
          </div>

          {(assetData.description || assetData.notes) && (
            <>
              <Separator className="my-6" />
              <div className="grid gap-4 md:grid-cols-2">
                {assetData.description && (
                  <div className="space-y-1">
                    <div className="text-sm text-muted-foreground">Description</div>
                    <div>{assetData.description}</div>
                  </div>
                )}
                {assetData.notes && (
                  <div className="space-y-1">
                    <div className="text-sm text-muted-foreground">Notes</div>
                    <div>{assetData.notes}</div>
                  </div>
                )}
              </div>
            </>
          )}

          {isDisposed && (
            <>
              <Separator className="my-6" />
              <div className="grid gap-4 md:grid-cols-2 lg:grid-cols-4">
                <div className="space-y-1">
                  <div className="text-sm text-muted-foreground">Disposed Date</div>
                  <div className="font-medium">{formatDate(assetData.disposed_date!)}</div>
                </div>
                <div className="space-y-1">
                  <div className="text-sm text-muted-foreground">Book Value at Disposal</div>
                  <div className="font-medium font-mono">
                    {formatCurrency(asset.book_value_at_disposal ?? 0)}
                  </div>
                </div>
                <div className="space-y-1">
                  <div className="text-sm text-muted-foreground">Sale Price</div>
                  <div className="font-medium font-mono">
                    {assetData.disposed_value != null
                      ? formatCurrency(assetData.disposed_value)
                      : "—"}
                  </div>
                </div>
                {asset.gain_loss != null && (
                  <div className="space-y-1">
                    <div className="text-sm text-muted-foreground">
                      {asset.gain_loss >= 0 ? "Gain on Sale" : "Loss on Sale"}
                    </div>
                    <div
                      className={`font-medium font-mono ${
                        asset.gain_loss >= 0
                          ? "text-green-600 dark:text-green-400"
                          : "text-red-600 dark:text-red-400"
                      }`}
                    >
                      {asset.gain_loss >= 0 ? "+" : ""}
                      {formatCurrency(asset.gain_loss)}
                    </div>
                  </div>
                )}
              </div>
            </>
          )}
        </CardContent>
      </Card>

      {/* Depreciation Schedule */}
      <Card>
        <CardHeader>
          <CardTitle>Depreciation Schedule</CardTitle>
        </CardHeader>
        <CardContent className="p-0">
          {schedule.length === 0 ? (
            <p className="px-6 py-8 text-sm text-muted-foreground">
              No depreciation recorded{" "}
              {isDisposed ? "(disposed in its first year)." : "."}
            </p>
          ) : (
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Year</TableHead>
                  <TableHead className="text-right">Beginning Value</TableHead>
                  <TableHead className="text-right">Depreciation</TableHead>
                  <TableHead className="text-right">Accumulated</TableHead>
                  <TableHead className="text-right">Ending Value</TableHead>
                  <TableHead></TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {schedule.map((entry) => (
                  <TableRow
                    key={entry.year}
                    className={entry.year === currentYear ? "bg-primary/5" : ""}
                  >
                    <TableCell className="font-medium">{entry.year}</TableCell>
                    <TableCell className="text-right font-mono">
                      {formatCurrency(entry.beginning_book_value)}
                    </TableCell>
                    <TableCell className="text-right font-mono">
                      {formatCurrency(entry.depreciation_expense)}
                    </TableCell>
                    <TableCell className="text-right font-mono">
                      {formatCurrency(entry.accumulated_depreciation)}
                    </TableCell>
                    <TableCell className="text-right font-mono">
                      {formatCurrency(entry.ending_book_value)}
                    </TableCell>
                    <TableCell>
                      {entry.year === currentYear && <Badge variant="default">Current</Badge>}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          )}
        </CardContent>
      </Card>

      {/* Dispose Dialog */}
      <DisposeDialog
        open={showDisposeDialog}
        assetName={assetData.name}
        datePlacedInService={assetData.date_placed_in_service}
        bookValueAtDisposal={bookValueAtDisposal}
        onClose={() => setShowDisposeDialog(false)}
        onConfirm={(date, value) => {
          onDispose(date, value);
          setShowDisposeDialog(false);
        }}
      />

      {/* Delete Confirmation Dialog */}
      <Dialog open={showDeleteDialog} onOpenChange={setShowDeleteDialog}>
        <DialogContent>
          <DialogHeader>
            <div className="flex items-center gap-3">
              <div className="flex h-10 w-10 items-center justify-center rounded-full bg-destructive/10">
                <Trash2 className="h-5 w-5 text-destructive" />
              </div>
              <div>
                <DialogTitle>Delete Asset</DialogTitle>
                <DialogDescription>This action cannot be undone</DialogDescription>
              </div>
            </div>
          </DialogHeader>
          <p className="text-sm text-muted-foreground">
            Are you sure you want to delete "{assetData.name}"? This will permanently remove the
            asset and all associated depreciation records. To stop depreciation while keeping the
            record, use "Mark as Disposed" instead.
          </p>
          <DialogFooter>
            <DialogClose asChild>
              <Button variant="outline">Cancel</Button>
            </DialogClose>
            <Button variant="destructive" onClick={handleDeleteConfirm}>
              Delete Asset
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
