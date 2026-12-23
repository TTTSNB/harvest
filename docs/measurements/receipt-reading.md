# W0 Part B results: reading receipts (S3)

Code and raw numbers: branch `spike/w0-ocr`. The method is in `docs/specs/W0-spikes.md`, sections 10 to 14. All receipts are invented. Windows: GitHub `windows-latest`, run 51228739562, commit `f4e9912`. Mac: Apple M4 Pro, 48 GB. TEST ran with the network blocked on both.

**Decision: PP-OCRv6 small through ONNX Runtime (`oar-ocr` 0.12.0), on the processor alone.** W2 bundles it.

## TEST: 120 receipts, each at four turns
| Engine | Total right | Total wrong | No total | Date right | Same on Mac and Windows | Qualifies |
|---|---|---|---|---|---|---|
| **P2**, PP-OCRv6 small, `shared` turning, setting 1 | 480 of 480 | 0 | 0 | 468 | yes | yes |
| P1, PP-OCRv6 tiny, `own` turning, setting 1 | 466 | 5 | 9 | 468 | yes | yes |
| T2, Tesseract `best`, `shared` turning, setting 3 | 272 | 36 | 172 | 340 | yes | no: under 90% right, over 2% wrong |

P3 (PP-OCRv5 mobile) got 159 of 160 on TUNE and gave its place to Tesseract, as the method asks for one of each kind. T1 was dropped after TUNE.

## Speed and size
| Engine | Median on Windows | Slowest | Peak memory | Median on the Mac | Program and models |
|---|---|---|---|---|---|
| P2 | 3.4 s | 3.9 s | 400 MB | 1.3 s | 54 MB |
| P1 | 0.3 s | 0.4 s | 309 MB | 0.1 s | 36 MB |
| T2 | 0.9 s | 1.2 s | 121 MB | 0.5 s | 18 MB |

P2 reads each picture four times to find which side is up, and that is most of its time. Reading runs in the background. Mac speeds were taken while other builds ran.

## What W2 must know
- **Name the processor.** The `ort` crate's default features include `api-22`, which hands models to CoreML on a Mac without being asked. That garbled P3 and left compiled models in the temp folder. Turn `ort`'s default features off, as `oar-ocr` does.
- **Cap the picture.** The library's preset let a 12-megapixel photo through at full size and took 21 GB for one reading. The longest side is capped at 1,536.
- **No network code** is in the program's own dependencies. At build time ONNX Runtime is downloaded from `cdn.pyke.io`; its hash is in `assets.toml` on the branch. Before release, keep our own copy.
- **Licences** allow bundling: Apache-2.0 (`oar-ocr`, models), MIT or Apache-2.0 (`ort`), MIT (ONNX Runtime). Their notices must ship.
- **The finder is a measuring tool, not the product.** It knows printed till receipts. Invoices, rent receipts and handwritten papers name their total in other ways. In the app an amount read from a picture counts only when it matches a statement row or he confirms it beside the page (PLAN section 3), so W2 should offer every amount the engine read, best guess first, and match all of them.

## Deviations
Settings of the ONNX engines were capped before the first full run. The first TUNE of P1 and P3 ran through CoreML and was thrown away. Setting 3 of the ONNX engines was not run on TUNE.
