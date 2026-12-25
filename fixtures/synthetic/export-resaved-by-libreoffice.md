# export-resaved-by-libreoffice.xlsx

An export of HARVEST, saved again by LibreOffice. All of it is invented: two sheets, "Start here" and
"Supplies" (two payments at invented shops and their total), each with the mark
`HARVEST export 2025-1, 12345678` as a text in a heading row.

How it was made (2026-12-25, LibreOffice 26.2.3.2 on macOS, once, by hand):

1. A throwaway test wrote the workbook with `harvest_core::export::workbook` from a `Plan` of those two
   sheets (`year` 2025, `made` `Time(1_771_586_040)`, `mark` `Mark { year: 2025, number: 1, check: 0x1234_5678 }`;
   the mark text in `Start here` at E1 and in `Supplies` at C2, `headings: 2`, a `Cell::Sum` of B3:B4 in B1).
   The test was not kept.
2. `soffice -env:UserInstallation=file:///tmp/profile --headless --convert-to 'xlsx:Calc MS Excel 2007 XML' --outdir out export-2025.xlsx`
   (one short run, no change made by hand). The file here is `out/export-2025.xlsx`.

What LibreOffice changed: every part is written again (its own styles, theme and shared strings), the
author and the creation time are its own, and the properties keep `HARVEST export` as a custom property.
The mark stays in its cells, which is what `read::book::mark` finds.
