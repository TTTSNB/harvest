//! W0 spikes S1 (store) and S4 (shapes). Throwaway code.
mod check;
mod make;
mod measure;
mod open;

use std::path::{Path, PathBuf};

fn run(args: &[String]) -> Result<(), String> {
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).map(String::as_str);
    let need = |name: &str| flag(name).ok_or(format!("{name} is needed"));
    let number = |name: &str, or: u64| flag(name).map_or(Ok(or), |v| v.parse().map_err(|_| format!("{name}: not a number")));
    let data = || need("--data").map(PathBuf::from);
    let json = flag("--json").map(Path::new);
    match args.first().map(String::as_str) {
        Some("make") => {
            let meta = make::make(number("--seed", 1)?, number("--triples", 2_000_000)?, Path::new(need("--out")?))?;
            let mut shown = serde_json::to_value(&meta).map_err(|e| e.to_string())?;
            for k in ["expected", "accounts", "categories", "retired"] {
                shown.as_object_mut().map(|o| o.remove(k));
            }
            println!("{}", serde_json::to_string_pretty(&shown).map_err(|e| e.to_string())?);
            Ok(())
        }
        Some("open") => {
            let layouts = match need("--layout")? {
                "all" => open::Layout::ALL.to_vec(),
                one => vec![open::Layout::parse(one)?],
            };
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            open::run(&exe, &data()?, &layouts, number("--runs", 9)? as usize, number("--seed", 1)?, json)
        }
        Some("child") => open::child(&data()?, open::Layout::parse(need("--layout")?)?),
        Some("probe") => {
            measure::probe(number("--sleep-ms", 0)?, number("--mb", 0)? as usize);
            Ok(())
        }
        Some("check") => match need("--option")? {
            "c" => check::run(&data()?, number("--sets", 200)? as usize, json),
            other => Err(format!("option {other} is not built")),
        },
        Some("agree") => match need("--option")? {
            "c" => check::agree(Path::new("out/agree")),
            other => Err(format!("option {other} is not built")),
        },
        _ => Err("use: make, open, check or agree".into()),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run(&args) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
