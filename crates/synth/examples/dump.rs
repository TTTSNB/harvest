//! Throw-away: writes made books and their truth for a check with another reader.
use harvest_synth::workbook::*;

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("a folder"));
    std::fs::create_dir_all(&out).unwrap();
    let with = |seed, flaw| BookPlan { flaws: vec![flaw], ..BookPlan::seeded(seed, 2024) };
    let mut all: Vec<(String, BookPlan)> = (0..12).map(|s| (format!("seed{s}"), BookPlan::seeded(s, 2024))).collect();
    all.push(("total".into(), with(1, BookFlaw::TotalWrong)));
    all.push(("errors".into(), with(2, BookFlaw::ErrorCells)));
    all.push(("noresults".into(), with(3, BookFlaw::NoResults)));
    all.push(("far".into(), with(4, BookFlaw::FarCorner)));
    all.push(("export".into(), with(5, BookFlaw::ResavedExport)));
    for (name, plan) in all {
        let made = make(&plan);
        let mut truth = String::new();
        for (at, words) in &made.cells {
            truth += &format!("cell\t{}\t{}\t{}\t{words}\n", at.page, at.left, at.top);
        }
        for s in &made.sheets {
            truth += &format!("sheet\t{}\t{:?}\t{}\t{}\n", s.number, s.shape, s.name, s.rows.len());
            for t in &s.totals {
                truth += &format!("total\t{}\t{}\t{}\t{}\t{}\n", s.number, t.at.left, t.at.top, t.says, t.adds);
            }
            for r in &s.rows {
                truth += &format!("row\t{}\t{}\t{}\t{}\t{}\t{:?}\n", s.number, r.at.left, r.at.top, r.cents, r.times, r.sort);
            }
        }
        std::fs::write(out.join(format!("{name}.xlsx")), made.bytes).unwrap();
        std::fs::write(out.join(format!("{name}.tsv")), truth).unwrap();
    }
}
