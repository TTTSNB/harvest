//! `synth <folder>` writes the committed set of invented statements, exports and workbooks.
use std::{path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    let Some(folder) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: synth <folder>");
        return ExitCode::from(2);
    };
    let written = std::fs::create_dir_all(&folder).and_then(|()| {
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
