# Abacus Depreciation Manual

Welcome to Abacus, a desktop app for tracking **straight-line book depreciation** of your fixed assets. It produces the kind of depreciation your accountant uses for financial statements and IRS Form 990 — not business income-tax (MACRS) depreciation.

---

## Getting Started

### Adding Your First Asset

1. Click **Add Asset** in the sidebar.
2. Fill in the required fields:
   - **Asset Name** — a descriptive name
   - **Date Placed in Service** — when it was put into use
   - **Cost** — what you paid (or fair value, if donated)
   - **Useful Life (Years)** — how long you expect to use it
3. Optionally add:
   - **Category** — group similar assets
   - **Salvage Value** — estimated value at end of life (often $0)
   - **Donated / In-Kind** — tick this if the item was contributed (recorded at fair value)
   - **Description** and **Notes**
4. Click **Add Asset**. The depreciation schedule is calculated and stored automatically.

---

## Understanding Depreciation

### Straight-Line Method

Abacus spreads an asset's cost (less salvage value) evenly over its useful life:

```
Annual Depreciation = (Cost − Salvage Value) / Useful Life
```

**Example**
- Cost: $10,000 · Salvage: $1,000 · Life: 5 years
- Annual depreciation: ($10,000 − $1,000) / 5 = **$1,800/year**

### The convention Abacus uses

A **full year** of depreciation is recorded in the year an asset is **placed in service**, and **none** in the year it is **disposed**. So buying in June still records a full year that first year, and the year you sell it records no depreciation. This keeps the totals reconciling and is a standard simplification for a small set of assets. It is applied the same way to every asset.

### Depreciation Schedule

Each asset shows a year-by-year schedule:
- **Beginning Book Value** — value at the start of the year
- **Depreciation Expense** — amount expensed that year
- **Accumulated Depreciation** — total expensed to date
- **Ending Book Value** — value at the end of the year

---

## Categories

Categories help organize assets and can suggest a default useful life. Manage them under **Settings → Categories**: add, rename, set a default life, or delete (you'll be asked to move any assets first).

---

## Disposing Assets

When you sell, scrap, or retire an asset:

1. Open the asset's detail page.
2. Click **Mark as Disposed**.
3. Enter the **Disposal Date** and, optionally, the **Sale/Disposal Value**.
4. The dialog shows the **book value at disposal** and the resulting **gain or loss** as you type.
5. Click **Mark as Disposed**.

Disposed assets stop depreciating and are excluded from your active totals, but stay on the books for your records. To undo a disposal, open the asset and click **Reactivate**.

### Gain or Loss on Disposal

- **Gain**: sale price is greater than book value at disposal
- **Loss**: sale price is less than book value at disposal

Gain/loss appears on the asset's detail page and in the Excel export.

---

## Reports

Open **Reports** and pick a **fiscal year** at the top right.

- **Fixed-Asset Roll-Forward** — for the chosen year, by category: beginning net book value, additions, depreciation, disposals, and ending net book value, plus cost / accumulated depreciation / net book value columns (these map to **Form 990 Part X, lines 10a / 10b / 10c**). This is the page to hand your accountant.
- **Depreciation by Year** — total depreciation expense per year.

Click **Export to Excel** to save all of this (plus per-asset schedules) as a spreadsheet, or **Download Template** to get a blank import file.

---

## Import & Export

### Importing from Excel

1. Click **Import Excel** in the sidebar and choose your `.xlsx` file.
2. Review the results — any rows with problems are listed and skipped.

**Required columns:** Asset Name · Date Placed in Service · Cost · Useful Life (Years)
**Optional columns:** Description · Category · Salvage Value · Donated (Yes/No) · Notes

Use **Download Template** for a correctly-formatted starting file.

---

## Backing Up Your Data

Your records live in a single file on this computer. Under **Settings → Data & Backup**:

- **Back Up Now** — save a complete copy you can keep on a USB drive or in a cloud folder.
- **Restore from Backup** — replace your current data with a backup (a safety copy of the current data is made first).
- **Show Data Folder** — open the folder where the database lives.

Excel exports are reports, not backups — use **Back Up Now** to protect your data.

---

## Settings

- **Capitalization threshold** — set a dollar amount; when you enter an asset that costs less, Abacus reminds you that small purchases are usually expensed rather than depreciated. Set it to $0 to turn the reminder off.
- **Display** — adjust interface scale (`Ctrl/Cmd +` / `-` / `0`) and choose a light, dark, or system theme.

---

## Need Help?

Check the project repository for updates and support options.
