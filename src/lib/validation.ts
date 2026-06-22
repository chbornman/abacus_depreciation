import { z } from "zod";
import type { Asset, Category } from "@/types";

const MAX_USEFUL_LIFE = 100;

// Date format regex (YYYY-MM-DD)
const DATE_REGEX = /^(\d{4})-(\d{2})-(\d{2})$/;

/** Parse a YYYY-MM-DD string as a LOCAL calendar date (no UTC shift). */
function parseLocalDate(dateStr: string): Date | null {
  const m = DATE_REGEX.exec(dateStr);
  if (!m) return null;
  const year = Number(m[1]);
  const month = Number(m[2]);
  const day = Number(m[3]);
  if (month < 1 || month > 12 || day < 1 || day > 31) return null;
  const date = new Date(year, month - 1, day);
  // Reject impossible dates that JS would roll over (e.g. 2024-02-30).
  if (
    date.getFullYear() !== year ||
    date.getMonth() !== month - 1 ||
    date.getDate() !== day
  ) {
    return null;
  }
  return date;
}

function isValidDate(dateStr: string): boolean {
  return parseLocalDate(dateStr) !== null;
}

function isNotFutureDate(dateStr: string): boolean {
  const date = parseLocalDate(dateStr);
  if (!date) return true; // format errors are reported separately
  const today = new Date();
  today.setHours(23, 59, 59, 999);
  return date <= today;
}

// Asset validation schema
export const AssetSchema = z
  .object({
    id: z.number().optional(),
    name: z
      .string()
      .transform((s) => s.trim())
      .refine((s) => s.length > 0, "Asset name is required")
      .refine((s) => s.length <= 200, "Asset name must be 200 characters or less"),
    description: z
      .string()
      .max(500, "Description must be 500 characters or less")
      .optional()
      .nullable()
      .transform((s) => (s?.trim() || undefined)),
    category_id: z.number().optional().nullable(),
    date_placed_in_service: z
      .string()
      .min(1, "Date placed in service is required")
      .refine(isValidDate, "Invalid date (use YYYY-MM-DD)")
      .refine(isNotFutureDate, "Date cannot be in the future"),
    cost: z.number().gt(0, "Cost must be greater than $0"),
    salvage_value: z.number().min(0, "Salvage value cannot be negative"),
    useful_life_years: z
      .number()
      .int("Useful life must be a whole number")
      .min(1, "Useful life must be at least 1 year")
      .max(MAX_USEFUL_LIFE, `Useful life must be ${MAX_USEFUL_LIFE} years or less`),
    is_donated: z.boolean().optional().default(false),
    notes: z
      .string()
      .max(2000, "Notes must be 2000 characters or less")
      .optional()
      .nullable()
      .transform((s) => (s?.trim() || undefined)),
    disposed_date: z
      .string()
      .refine((val) => !val || isValidDate(val), "Invalid disposal date")
      .refine((val) => !val || isNotFutureDate(val), "Disposal date cannot be in the future")
      .optional()
      .nullable(),
    disposed_value: z
      .number()
      .min(0, "Disposal value cannot be negative")
      .optional()
      .nullable(),
  })
  .refine((data) => data.salvage_value <= data.cost, {
    message: "Salvage value cannot exceed cost",
    path: ["salvage_value"],
  })
  .refine(
    (data) => {
      if (!data.disposed_date) return true;
      const service = parseLocalDate(data.date_placed_in_service);
      const disposed = parseLocalDate(data.disposed_date);
      if (!service || !disposed) return true;
      return disposed >= service;
    },
    {
      message: "Disposal date must be on or after the date placed in service",
      path: ["disposed_date"],
    }
  )
  .refine((data) => data.disposed_value == null || !!data.disposed_date, {
    message: "A disposal value requires a disposal date",
    path: ["disposed_value"],
  });

// Category validation schema
export const CategorySchema = z.object({
  id: z.number().optional(),
  name: z
    .string()
    .transform((s) => s.trim())
    .refine((s) => s.length > 0, "Category name is required")
    .refine((s) => s.length <= 100, "Category name must be 100 characters or less"),
  default_useful_life: z
    .number()
    .int("Default useful life must be a whole number")
    .min(1, "Default useful life must be at least 1 year")
    .max(MAX_USEFUL_LIFE, `Default useful life must be ${MAX_USEFUL_LIFE} years or less`)
    .optional()
    .nullable(),
});

// Dispose validation schema (for the dispose dialog)
export const DisposeSchema = z
  .object({
    disposed_date: z
      .string()
      .min(1, "Disposal date is required")
      .refine(isValidDate, "Invalid date")
      .refine(isNotFutureDate, "Disposal date cannot be in the future"),
    disposed_value: z
      .number()
      .min(0, "Disposal value cannot be negative")
      .optional()
      .nullable(),
    // Service date is passed in for cross-field validation
    date_placed_in_service: z.string(),
  })
  .refine(
    (data) => {
      const service = parseLocalDate(data.date_placed_in_service);
      const disposed = parseLocalDate(data.disposed_date);
      if (!service || !disposed) return true;
      return disposed >= service;
    },
    {
      message: "Disposal date must be on or after the date placed in service",
      path: ["disposed_date"],
    }
  );

// Validation result type
export type ValidationResult<T> =
  | { success: true; data: T }
  | { success: false; errors: Record<string, string> };

// Helper to convert Zod errors to a simple field -> message map
function zodErrorsToMap(error: z.ZodError): Record<string, string> {
  const errors: Record<string, string> = {};
  for (const issue of error.issues) {
    const path = issue.path.join(".");
    if (!errors[path]) {
      errors[path] = issue.message;
    }
  }
  return errors;
}

// Validation functions
export function validateAsset(asset: Asset): ValidationResult<Asset> {
  const result = AssetSchema.safeParse(asset);
  if (result.success) {
    return { success: true, data: result.data as Asset };
  }
  return { success: false, errors: zodErrorsToMap(result.error) };
}

export function validateCategory(category: Category): ValidationResult<Category> {
  const result = CategorySchema.safeParse(category);
  if (result.success) {
    return { success: true, data: result.data as Category };
  }
  return { success: false, errors: zodErrorsToMap(result.error) };
}

export function validateDispose(
  disposedDate: string,
  disposedValue: number | undefined | null,
  datePlacedInService: string
): ValidationResult<{ disposed_date: string; disposed_value?: number | null }> {
  const result = DisposeSchema.safeParse({
    disposed_date: disposedDate,
    disposed_value: disposedValue,
    date_placed_in_service: datePlacedInService,
  });
  if (result.success) {
    return {
      success: true,
      data: {
        disposed_date: result.data.disposed_date,
        disposed_value: result.data.disposed_value,
      },
    };
  }
  return { success: false, errors: zodErrorsToMap(result.error) };
}
