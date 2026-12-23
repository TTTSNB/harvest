//! Checks with the app's own code, for `tools/release.py`.
//!
//! check release <update.json> <installer> <main.pub> <spare.pub>
//! check get <url> <limit> <out>          an address the app itself would take, and no other
use harvest_update::{
    fetch::{Source, Web},
    shelf,
    signed::{self, LIST_LIMIT},
    state::Kept,
};
use std::{fs, io::Read, path::Path, process::ExitCode};

fn release(update: &str, installer: &str, keys: &[String]) -> Result<String, String> {
    let mut list = Vec::new();
    fs::File::open(update)
        .and_then(|f| f.take(LIST_LIMIT + 1).read_to_end(&mut list))
        .map_err(|e| format!("{update}: {e}"))?;
    let keys = keys
        .iter()
        .map(|path| fs::read_to_string(path).map_err(|e| format!("{path}: {e}")))
        .collect::<Result<Vec<_>, _>>()?;
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let found = signed::read(&list, &keys).map_err(|e| format!("the list is refused: {e:?}"))?;
    let kept = Kept {
        version: found.version.clone(),
        size: found.size,
        sha256: found.sha256,
    };
    if !shelf::matches(Path::new(installer), &kept) {
        return Err("the installer is not the one the list names".into());
    }
    Ok(format!(
        "{} is signed and its installer fits",
        found.version
    ))
}

fn get(url: &str, limit: &str, out: &str) -> Result<String, String> {
    let limit = limit.parse().map_err(|_| "the limit is not a number")?;
    let mut file = fs::File::create(out).map_err(|e| format!("{out}: {e}"))?;
    Web::new()
        .get(url, limit, &mut file, &|_| true)
        .map_err(|e| format!("{url}: {e:?}"))?;
    Ok("fetched".into())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["release", update, installer, _, _] => release(update, installer, &args[3..]),
        ["get", url, limit, out] => get(url, limit, out),
        _ => Err("usage: check release <update.json> <installer> <pub> <pub> | check get <url> <limit> <out>".into()),
    };
    match done {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(said) => {
            println!("{said}");
            ExitCode::FAILURE
        }
    }
}
