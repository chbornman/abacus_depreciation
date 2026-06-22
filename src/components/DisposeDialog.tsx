import { useState, useEffect } from "react";
import { AlertTriangle } from "lucide-react";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { NumberInput } from "@/components/ui/number-input";
import { Label } from "@/components/ui/label";
import { DatePicker } from "@/components/ui/date-picker";
import { FieldError } from "@/components/ui/field-error";
import { formatCurrency } from "@/lib/utils";
import { validateDispose } from "@/lib/validation";

interface DisposeDialogProps {
  open: boolean;
  assetName: string;
  datePlacedInService: string;
  /** Net book value at disposal for a given disposal date (YYYY-MM-DD). */
  bookValueAtDisposal: (date: string) => number;
  onClose: () => void;
  onConfirm: (disposedDate: string, disposedValue: number | null) => void;
}

export function DisposeDialog({
  open,
  assetName,
  datePlacedInService,
  bookValueAtDisposal,
  onClose,
  onConfirm,
}: DisposeDialogProps) {
  const [disposedDate, setDisposedDate] = useState(
    new Date().toISOString().split("T")[0]
  );
  const [disposedValue, setDisposedValue] = useState<number | undefined>(undefined);
  const [errors, setErrors] = useState<Record<string, string>>({});

  // Clear errors when dialog opens/closes
  useEffect(() => {
    if (open) {
      setErrors({});
    }
  }, [open]);

  const reset = () => {
    setDisposedDate(new Date().toISOString().split("T")[0]);
    setDisposedValue(undefined);
    setErrors({});
  };

  const handleConfirm = () => {
    const result = validateDispose(disposedDate, disposedValue, datePlacedInService);
    if (!result.success) {
      setErrors(result.errors);
      return;
    }
    onConfirm(disposedDate, disposedValue ?? null);
    reset();
  };

  const handleClose = () => {
    reset();
    onClose();
  };

  const handleDateChange = (value: string) => {
    setErrors((prev) => {
      const next = { ...prev };
      delete next.disposed_date;
      return next;
    });
    setDisposedDate(value);
  };

  const handleValueChange = (value: number | undefined) => {
    setErrors((prev) => {
      const next = { ...prev };
      delete next.disposed_value;
      return next;
    });
    setDisposedValue(value);
  };

  const inputErrorClass = (field: string) =>
    errors[field] ? "border-destructive focus-visible:ring-destructive" : "";

  const bookValue = bookValueAtDisposal(disposedDate);
  const hasProceeds = disposedValue != null;
  const gainLoss = (disposedValue ?? 0) - bookValue;

  return (
    <Dialog open={open} onOpenChange={(isOpen) => !isOpen && handleClose()}>
      <DialogContent>
        <DialogHeader>
          <div className="flex items-center gap-3">
            <div className="flex h-10 w-10 items-center justify-center rounded-full bg-warning/10">
              <AlertTriangle className="h-5 w-5 text-warning" />
            </div>
            <div>
              <DialogTitle>Mark Asset as Disposed</DialogTitle>
              <DialogDescription>Record the disposal of "{assetName}"</DialogDescription>
            </div>
          </div>
        </DialogHeader>

        <div className="space-y-4 py-4">
          <div className="space-y-2">
            <Label htmlFor="dispose-date">
              Disposal Date <span className="text-destructive">*</span>
            </Label>
            <DatePicker
              id="dispose-date"
              value={disposedDate}
              onChange={handleDateChange}
              placeholder="Select disposal date"
              className={inputErrorClass("disposed_date")}
            />
            <FieldError error={errors.disposed_date} />
          </div>

          <div className="space-y-2">
            <Label htmlFor="dispose-value">
              Sale/Disposal Value{" "}
              <span className="text-muted-foreground font-normal">(optional)</span>
            </Label>
            <NumberInput
              id="dispose-value"
              step={0.01}
              min={0}
              prefix="$"
              allowEmpty
              placeholder="Enter amount or leave blank"
              value={disposedValue ?? ""}
              onChange={handleValueChange}
              className={inputErrorClass("disposed_value")}
            />
            <FieldError error={errors.disposed_value} />
          </div>

          {/* Live gain/loss preview */}
          <div className="rounded-lg border border-border bg-muted/40 p-3 text-sm space-y-1.5">
            <div className="flex items-center justify-between">
              <span className="text-muted-foreground">Book value at disposal</span>
              <span className="font-mono">{formatCurrency(bookValue)}</span>
            </div>
            {hasProceeds && (
              <>
                <div className="flex items-center justify-between">
                  <span className="text-muted-foreground">Sale price</span>
                  <span className="font-mono">{formatCurrency(disposedValue ?? 0)}</span>
                </div>
                <div className="flex items-center justify-between border-t border-border pt-1.5">
                  <span className="font-medium">{gainLoss >= 0 ? "Gain on sale" : "Loss on sale"}</span>
                  <span
                    className={`font-mono font-medium ${
                      gainLoss >= 0
                        ? "text-green-600 dark:text-green-400"
                        : "text-red-600 dark:text-red-400"
                    }`}
                  >
                    {gainLoss >= 0 ? "+" : ""}
                    {formatCurrency(gainLoss)}
                  </span>
                </div>
              </>
            )}
          </div>
        </div>

        <DialogFooter>
          <Button variant="outline" onClick={handleClose}>
            Cancel
          </Button>
          <Button onClick={handleConfirm}>Mark as Disposed</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
