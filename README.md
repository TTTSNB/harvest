# HARVEST

A Windows desktop app for the owner of a small rental business. Drop in card statements (PDF) and lists of payments (CSV) through the year. HARVEST reads the layouts it knows on your own PC, asks where each shop belongs, shows the page or row behind every payment, and builds the yearly workbook for your accountant. It keeps bank statements as PDF, photos, receipts, invoices and tax forms safely, but does not read them.

**Status:** early development. There is nothing to install yet.

- **Private by design.** Documents are read on the PC. There is no cloud AI and no usage reporting.
- **Checkable.** A statement counts only when its lines add up to the totals printed on it.
- **Encrypted.** Records are kept in a sealed journal that notices any change made outside the app.

The plan is in [docs/plan/PLAN.md](docs/plan/PLAN.md). The approved design is in [docs/design/redesign/review](docs/design/redesign/review); all of its data is invented.

## Develop
```
git config core.hooksPath tools/hooks   # privacy guard on every commit and push
cargo test
```
Never commit a real document. Test files are generated and live in `fixtures/synthetic/`.

Artwork: Alphonse Mucha, *The Seasons* (1896), public domain, from Wikimedia Commons.
