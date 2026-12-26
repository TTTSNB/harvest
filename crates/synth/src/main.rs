//! `synth <folder>` writes the committed set of invented statements, exports and workbooks.
//! `synth --family <folder> [--seed N] [--year Y]` writes one invented household's year, as files for the inbox.
use std::{path::{Path, PathBuf}, process::ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--family") => family(&args[1..]),
        Some(folder) => committed(Path::new(folder)),
        None => {
            eprintln!("usage: synth <folder> | synth --family <folder> [--seed N] [--year Y]");
            ExitCode::from(2)
        }
    }
}

/// `--family`'s words after it: the folder, and a seed and a year when given.
fn family(args: &[String]) -> ExitCode {
    let (mut folder, mut seed, mut year) = (None, 2025_u64, 2025_i32);
    let mut words = args.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "--seed" => seed = words.next().and_then(|n| n.parse().ok()).unwrap_or(0),
            "--year" => year = words.next().and_then(|n| n.parse().ok()).unwrap_or(0),
            other => folder = Some(PathBuf::from(other)),
        }
    }
    let (Some(folder), true) = (folder, (1990..=2100).contains(&year)) else {
        eprintln!("usage: synth --family <folder> [--seed N] [--year Y], with a year from 1990 to 2100");
        return ExitCode::from(2);
    };
    let made = std::fs::create_dir_all(&folder).and_then(|()| {
        harvest_synth::family::family(seed, year)
            .files
            .into_iter()
            .try_for_each(|(name, bytes)| std::fs::write(folder.join(name), bytes))
    });
    if made.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn committed(folder: &Path) -> ExitCode {
    let written = std::fs::create_dir_all(folder).and_then(|()| {
        harvest_synth::committed()
            .into_iter()
            .try_for_each(|(name, plan)| std::fs::write(folder.join(name), harvest_synth::make(&plan).pdf))
    });
    let written = written.and_then(|()| {
        harvest_synth::table::committed_tables().into_iter().try_for_each(|(name, plan)| {
            std::fs::write(folder.join(name), harvest_synth::table::make_table(&plan).csv)
        })
    });
    let written = written.and_then(|()| {
        harvest_synth::workbook::committed_books().into_iter().try_for_each(|(name, plan)| {
            std::fs::write(folder.join(name), harvest_synth::workbook::make(&plan).bytes)
        })
    });
    match written {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
