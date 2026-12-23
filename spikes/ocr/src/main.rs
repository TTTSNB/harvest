//! S3: which one OCR engine do we bundle? See docs/specs/W0-spikes.md, sections 10 to 14.
mod engines;
mod find;
mod make;
mod private;
mod score;

use private::Finalist;
use score::{outcome, Candidate, Read, TURNS};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

const SYSTEM: &str = if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "mac" } else { "linux" };

fn cache() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("cache")
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    path: String,
    url: String,
    sha256: String,
    size: u64,
    engines: Vec<String>,
}

fn assets() -> Vec<Asset> {
    #[derive(Deserialize)]
    struct File {
        asset: Vec<Asset>,
    }
    toml::from_str::<File>(include_str!("../assets.toml")).expect("assets.toml").asset
}

fn sha256(path: &Path) -> Option<String> {
    let data = std::fs::read(path).ok()?;
    Some(Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect())
}

fn fetch() -> Result<(), String> {
    for a in assets() {
        let to = cache().join(&a.path);
        if sha256(&to).as_deref() == Some(&a.sha256) {
            continue;
        }
        std::fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
        let part = to.with_extension("part");
        let status = std::process::Command::new("curl")
            .args(["--proto", "=https", "-fsSL", "--retry", "3", "--max-time", "600", "-o"])
            .arg(&part)
            .arg(&a.url)
            .status()
            .map_err(|e| format!("curl: {e}"))?;
        if !status.success() {
            return Err(format!("{}: download failed", a.name));
        }
        if sha256(&part).as_deref() != Some(&a.sha256) {
            let _ = std::fs::remove_file(&part);
            return Err(format!("{}: SHA-256 differs from assets.toml", a.name));
        }
        std::fs::rename(&part, &to).map_err(|e| e.to_string())?;
        println!("fetched {}", a.name);
    }
    println!("every asset is present and matches its SHA-256");
    Ok(())
}

fn finalists() -> Result<Vec<Finalist>, String> {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("finalists.txt")).map_err(|e| format!("finalists.txt: {e}"))?;
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|line| match line.split_whitespace().collect::<Vec<_>>()[..] {
            [key, turning @ ("own" | "shared"), setting] => {
                setting.parse().map(|setting| Finalist { key: key.into(), turning: turning.into(), setting }).map_err(|_| "finalists.txt: a setting is not a number".into())
            }
            _ => Err("finalists.txt: each line is `key own|shared setting`".into()),
        })
        .collect()
}

#[cfg(unix)]
fn load_average() -> Option<f64> {
    let mut load = [0f64; 1];
    (unsafe { libc::getloadavg(load.as_mut_ptr(), 1) } == 1).then_some(load[0])
}
#[cfg(not(unix))]
fn load_average() -> Option<f64> {
    None
}

#[cfg(unix)]
fn peak_memory() -> u64 {
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) };
    // Bytes on macOS, kilobytes elsewhere.
    usage.ru_maxrss as u64 * if cfg!(target_os = "macos") { 1 } else { 1024 }
}
#[cfg(windows)]
fn peak_memory() -> u64 {
    use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut c: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut c, size) };
    c.PeakWorkingSetSize.max(c.PeakPagefileUsage) as u64
}

#[derive(Serialize, Deserialize)]
struct RunFile {
    set: String,
    engine: String,
    setting: u32,
    setting_name: String,
    system: String,
    set_sha256: String,
    load_average: Option<f64>,
    seconds: f64,
    /// Readings the engine failed on; they count as nothing found.
    errors: usize,
    /// Readings by turning method, `own` and `shared`.
    methods: BTreeMap<String, Vec<Read>>,
}

#[derive(Serialize, Deserialize)]
struct SpeedFile {
    engine: String,
    setting: u32,
    turning: String,
    system: String,
    pictures: usize,
    median_seconds: f64,
    slowest_seconds: f64,
    peak_memory_bytes: u64,
    load_average: Option<f64>,
}

#[derive(Deserialize)]
struct BuildFile {
    name: String,
    system: String,
    success: bool,
    seconds: u64,
    program_bytes: u64,
}

fn write_json(path: &str, value: &impl Serialize) -> Result<(), String> {
    let path = Path::new(path);
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, serde_json::to_string_pretty(value).map_err(|e| e.to_string())? + "\n").map_err(|e| e.to_string())
}

fn truths(receipts: &Path, set: &str) -> Result<Vec<make::Truth>, String> {
    let text = std::fs::read_to_string(receipts.join(set).join("truth.json")).map_err(|e| format!("{set}/truth.json: {e}; run `make` first"))?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

fn load_picture(receipts: &Path, set: &str, id: u32) -> Result<image::RgbImage, String> {
    image::open(receipts.join(set).join(format!("{id:03}.jpg"))).map(|p| p.to_rgb8()).map_err(|e| format!("{set}/{id:03}.jpg: {e}"))
}

fn judge(truth: &make::Truth, turn: u16, pieces: &[find::Piece]) -> Read {
    let found = find::find(pieces);
    let total = found.total.map(|t| t.to_string());
    Read {
        receipt: truth.id,
        turn,
        total: outcome(&truth.total, total.as_ref()),
        date: outcome(&truth.date, found.date.as_ref()),
        seen: find::amounts(pieces).iter().any(|a| a.to_string() == truth.total),
        total_found: total,
        date_found: found.date,
    }
}

/// How many pictures to read at once, sharing four engine threads. An ONNX engine holds up to
/// 4 GB while reading at the 1536 cap, and more above it, so it gets fewer than Tesseract.
fn default_jobs(key: &str, setting: u32) -> usize {
    match (key.starts_with('T'), setting) {
        (true, _) => 4,
        (false, 3) => 1,
        (false, _) => 2,
    }
}

/// Reads every picture of a set at each of the four turns, `jobs` pictures at once. Each turn is
/// read once; the readings serve every turn and both methods.
#[allow(clippy::too_many_arguments)]
fn accuracy(receipts: &Path, set: &str, truths: &[make::Truth], key: &str, setting: u32, methods: &[&str], limit: usize, jobs: usize) -> Result<(BTreeMap<String, Vec<Read>>, usize), String> {
    let own = methods.contains(&"own");
    // Opened here first, so a missing model is one clear error.
    let threads = (4 / jobs).max(1);
    drop(engines::open(key, setting, &cache(), threads, own)?);
    let next = AtomicUsize::new(0);
    let errors = AtomicUsize::new(0);
    let out: Mutex<BTreeMap<String, Vec<Read>>> = Mutex::default();
    let failed: Mutex<Option<String>> = Mutex::default();
    std::thread::scope(|s| {
        for _ in 0..jobs {
            s.spawn(|| {
                let work = || -> Result<(), String> {
                    let mut engine = engines::open(key, setting, &cache(), threads, own)?;
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(truth) = truths.get(i).filter(|_| i < limit) else { return Ok(()) };
                        let picture = load_picture(receipts, set, truth.id)?;
                        let turned: Vec<_> = TURNS.iter().map(|&t| engines::turn(&picture, t)).collect();
                        let readings: Vec<Vec<find::Piece>> = turned
                            .iter()
                            .map(|p| {
                                engine.read(p).unwrap_or_else(|e| {
                                    eprintln!("receipt {}: {e}", truth.id);
                                    errors.fetch_add(1, Ordering::Relaxed);
                                    Vec::new()
                                })
                            })
                            .collect();
                        for &method in methods {
                            for (n, &t) in TURNS.iter().enumerate() {
                                let chosen = if method == "own" {
                                    let up = engine.upright(&turned[n]).unwrap_or_else(|e| {
                                        eprintln!("receipt {}: {e}", truth.id);
                                        errors.fetch_add(1, Ordering::Relaxed);
                                        0
                                    });
                                    usize::from((t + up) % 360 / 90)
                                } else {
                                    engines::choose_shared(&readings)
                                };
                                out.lock().unwrap().entry(method.into()).or_default().push(judge(truth, t, &readings[chosen]));
                            }
                        }
                    }
                };
                if let Err(e) = work() {
                    *failed.lock().unwrap() = Some(e);
                }
            });
        }
    });
    if let Some(e) = failed.into_inner().unwrap() {
        return Err(e);
    }
    let mut out = out.into_inner().unwrap();
    out.values_mut().for_each(|v| v.sort_by_key(|r| (r.receipt, r.turn)));
    Ok((out, errors.into_inner()))
}

fn print_scores(label: &str, reads: &[Read]) {
    for turn in TURNS.iter().map(|&t| Some(t)).chain([None]) {
        let s = score::scores(reads, turn);
        let turn = turn.map_or("all".into(), |t| t.to_string());
        println!(
            "| {label} | {turn} | {} | {} | {} | {} | {} | {} | {} |",
            s.total.right, s.total.wrong, s.total.none, s.date.right, s.date.wrong, s.date.none, s.seen
        );
    }
}

const SCORE_HEADER: &str = "| run | turn | total right | wrong | none | date right | wrong | none | total seen |\n|---|---|---|---|---|---|---|---|---|";

struct Args(Vec<String>);

impl Args {
    fn get(&self, name: &str) -> Option<&str> {
        self.0.iter().position(|a| a == name).and_then(|i| self.0.get(i + 1)).map(String::as_str)
    }
    fn need(&self, name: &str) -> Result<&str, String> {
        self.get(name).ok_or(format!("{name} is required"))
    }
}

/// Turning and setting: from finalists.txt, unless the command line gives them.
fn chosen(args: &Args, key: &str) -> Result<Option<(String, u32)>, String> {
    let listed = finalists()?.into_iter().find(|f| f.key == key);
    let setting = match args.get("--setting") {
        Some(s) => Some(s.parse().map_err(|_| "--setting is a number")?),
        None => listed.as_ref().map(|f| f.setting),
    };
    let turning = args.get("--turning").map(str::to_owned).or_else(|| listed.map(|f| f.turning));
    Ok(setting.map(|s| (turning.unwrap_or_else(|| "shared".into()), s)))
}

fn run(args: &Args) -> Result<(), String> {
    let (set, key, json) = (args.need("--set")?, args.need("--engine")?, args.need("--json")?);
    let receipts = PathBuf::from(args.get("--receipts").unwrap_or("out/receipts"));
    let limit = args.get("--limit").map_or(Ok(usize::MAX), str::parse).map_err(|_| "--limit is a number")?;
    let (methods, setting) = match set {
        "tune" => (vec!["own".to_owned(), "shared".to_owned()], args.need("--setting")?.parse().map_err(|_| "--setting is a number")?),
        "test" => {
            let f = finalists()?.into_iter().find(|f| f.key == key).ok_or(format!("{key} is not in finalists.txt; TEST runs finalists only"))?;
            (vec![f.turning], f.setting)
        }
        _ => return Err("--set is tune or test".into()),
    };
    let jobs = args.get("--jobs").map_or(Ok(default_jobs(key, setting)), str::parse).map_err(|_| "--jobs is a number")?;
    let all = truths(&receipts, set)?;
    let sha = make::set_hash(&receipts)?;
    let (start, load) = (Instant::now(), load_average());
    let names: Vec<&str> = methods.iter().map(String::as_str).collect();
    let (methods, errors) = accuracy(&receipts, set, &all, key, setting, &names, limit, jobs.clamp(1, 4))?;
    let file = RunFile {
        set: set.into(),
        engine: key.into(),
        setting,
        setting_name: engines::setting_name(key, setting).into(),
        system: SYSTEM.into(),
        set_sha256: sha,
        load_average: load,
        seconds: start.elapsed().as_secs_f64(),
        errors,
        methods,
    };
    write_json(json, &file)?;
    println!("{SCORE_HEADER}");
    for (method, reads) in &file.methods {
        print_scores(&format!("{key} setting {setting} {method}"), reads);
    }
    println!("{:.0} s, {errors} engine errors", file.seconds);
    Ok(())
}

fn speed(args: &Args) -> Result<(), String> {
    let (key, json) = (args.need("--engine")?, args.need("--json")?);
    let receipts = PathBuf::from(args.get("--receipts").unwrap_or("out/receipts"));
    let limit: usize = args.get("--limit").map_or(Ok(20), str::parse).map_err(|_| "--limit is a number")?;
    let (turning, setting) = chosen(args, key)?.ok_or(format!("{key} is not in finalists.txt; give --setting"))?;
    let load = load_average();
    let mut engine = engines::open(key, setting, &cache(), 4, turning == "own")?;
    let pictures = truths(&receipts, "test")?.iter().take(limit).map(|t| load_picture(&receipts, "test", t.id)).collect::<Result<Vec<_>, _>>()?;
    let mut one = |p: &image::RgbImage| -> Result<(), String> {
        if turning == "own" {
            let up = engine.upright(p)?;
            engine.read(&engines::turn(p, up))?;
        } else {
            let readings = TURNS.iter().map(|&t| engine.read(&engines::turn(p, t))).collect::<Result<Vec<_>, _>>()?;
            engines::choose_shared(&readings);
        }
        Ok(())
    };
    one(pictures.first().ok_or("no pictures")?)?;
    let mut times = Vec::new();
    for p in &pictures {
        let start = Instant::now();
        one(p)?;
        times.push(start.elapsed().as_secs_f64());
    }
    times.sort_by(f64::total_cmp);
    let n = times.len();
    let file = SpeedFile {
        engine: key.into(),
        setting,
        turning,
        system: SYSTEM.into(),
        pictures: n,
        median_seconds: (times[(n - 1) / 2] + times[n / 2]) / 2.0,
        slowest_seconds: times[n - 1],
        peak_memory_bytes: peak_memory(),
        load_average: load,
    };
    write_json(json, &file)?;
    println!("| engine | median s | slowest s | peak MB |\n|---|---|---|---|");
    println!("| {key} | {:.2} | {:.2} | {:.0} |", file.median_seconds, file.slowest_seconds, file.peak_memory_bytes as f64 / 1e6);
    Ok(())
}

/// Tools to install plus fixes needed, by family: Tesseract needs CMake on a Mac; nothing else
/// is installed for either.
fn effort(key: &str) -> u32 {
    u32::from(key.starts_with('T'))
}

fn compare(dir: &str) -> Result<(), String> {
    let mut runs: Vec<RunFile> = Vec::new();
    let mut speeds: Vec<SpeedFile> = Vec::new();
    let mut builds: Vec<BuildFile> = Vec::new();
    let mut names: Vec<_> = std::fs::read_dir(dir).map_err(|e| e.to_string())?.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect();
    names.sort();
    for name in names.iter().filter(|n| n.starts_with("s3-") && n.ends_with(".json")) {
        let text = std::fs::read_to_string(Path::new(dir).join(name)).map_err(|e| e.to_string())?;
        let bad = |e: serde_json::Error| format!("{name}: {e}");
        if name.starts_with("s3-build-") {
            builds.push(serde_json::from_str(&text).map_err(bad)?);
        } else if name.starts_with("s3-speed-") {
            speeds.push(serde_json::from_str(&text).map_err(bad)?);
        } else {
            runs.push(serde_json::from_str(&text).map_err(bad)?);
        }
    }

    println!("Builds\n| build | system | ok | seconds | program MB |\n|---|---|---|---|---|");
    for b in &builds {
        println!("| {} | {} | {} | {} | {:.1} |", b.name, b.system, b.success, b.seconds, b.program_bytes as f64 / 1e6);
    }

    let tune: Vec<&RunFile> = runs.iter().filter(|r| r.set == "tune").collect();
    if !tune.is_empty() {
        let share = |reads: &[Read]| 100.0 * f64::from(score::scores(reads, None).total.right) / reads.len().max(1) as f64;
        let best = tune.iter().flat_map(|r| r.methods.values()).map(|v| share(v)).fold(0.0, f64::max);
        println!("\nTUNE\n| engine | setting | turning | total right % | total wrong % | date right % | within 10 points |\n|---|---|---|---|---|---|---|");
        for r in &tune {
            for (method, reads) in &r.methods {
                let s = score::scores(reads, None);
                let pct = |n: u32| 100.0 * f64::from(n) / reads.len().max(1) as f64;
                println!(
                    "| {} | {} | {method} | {:.1} | {:.1} | {:.1} | {} |",
                    r.engine,
                    r.setting,
                    pct(s.total.right),
                    pct(s.total.wrong),
                    pct(s.date.right),
                    if best - share(reads) <= 10.0 { "yes" } else { "no" }
                );
            }
        }
    }

    let built = |key: &str, system: &str| {
        let name = if key.starts_with('T') { "tesseract" } else { "paddle" };
        builds.iter().find(|b| b.name == name && b.system == system && b.success)
    };
    let mut candidates = Vec::new();
    println!("\nTEST\n{SCORE_HEADER}");
    for f in finalists()? {
        let reads = |system: &str| -> Vec<Read> {
            runs.iter()
                .find(|r| r.set == "test" && r.engine == f.key && r.system == system)
                .and_then(|r| r.methods.get(&f.turning).cloned())
                .unwrap_or_default()
        };
        let (mac, windows) = (reads("mac"), reads("windows"));
        for (system, r) in [("mac", &mac), ("windows", &windows)] {
            if !r.is_empty() {
                print_scores(&format!("{} {system}", f.key), r);
            }
        }
        let mut why = score::disqualified(&mac, &windows);
        for system in ["mac", "windows"] {
            if built(&f.key, system).is_none() {
                why.push(format!("no successful {system} build recorded"));
            }
        }
        let files: u64 = assets()
            .iter()
            .filter(|a| a.engines.contains(&f.key) || (f.turning == "own" && f.key.starts_with('P') && a.engines.iter().any(|e| e == "turn")))
            .map(|a| a.size)
            .sum();
        // Tesseract's `own` turning needs the osd model beside the English one.
        let files = files - if f.key.starts_with('T') && f.turning != "own" { assets().iter().find(|a| a.engines.contains(&f.key) && a.path.ends_with("osd.traineddata")).map_or(0, |a| a.size) } else { 0 };
        let program = match (built(&f.key, "mac"), builds.iter().find(|b| b.name == "none" && b.system == "mac")) {
            (Some(with), Some(none)) => with.program_bytes.saturating_sub(none.program_bytes),
            _ => 0,
        };
        let size = program + files;
        let seconds = speeds.iter().find(|s| s.engine == f.key && s.system == "mac").map_or(f64::MAX, |s| s.median_seconds);
        println!("\n{}: size {:.1} MB; {}", f.key, size as f64 / 1e6, if why.is_empty() { "qualifies".into() } else { why.join("; ") });
        candidates.push(Candidate { key: f.key.clone(), reads: [mac, windows].concat(), qualifies: why.is_empty(), effort: effort(&f.key), size, seconds });
    }
    let verdict = score::decide(&candidates, 1);
    println!("\nSpeed\n| engine | system | median s | slowest s | peak MB |\n|---|---|---|---|---|");
    for s in &speeds {
        println!("| {} | {} | {:.2} | {:.2} | {:.0} |", s.engine, s.system, s.median_seconds, s.slowest_seconds, s.peak_memory_bytes as f64 / 1e6);
    }
    match verdict.winner {
        Some(w) => println!("\nTie group: {}. Winner: {w}.", verdict.tie_group.join(", ")),
        None => println!("\nNo engine qualifies."),
    }
    println!("Licences and rule 7 are checked by hand and recorded in RESULTS-ocr.md.");
    Ok(())
}

fn main() {
    let args = Args(std::env::args().skip(1).collect());
    let word = |i: usize| args.0.get(i).map(String::as_str).unwrap_or("");
    let done = match word(0) {
        "fetch" => fetch(),
        "make" => args.need("--out").and_then(|out| {
            println!("{}", make::write_sets(&cache(), Path::new(out))?);
            Ok(())
        }),
        "run" => run(&args),
        "speed" => speed(&args),
        "compare" => compare(if word(1).is_empty() { "results" } else { word(1) }),
        "private" => {
            std::process::exit(match finalists() {
                Ok(f) => private::run(&f, &repository()),
                Err(_) => {
                    println!("private: refused: finalists.txt cannot be read");
                    1
                }
            })
        }
        "private-child" => std::process::exit(private::child(word(1), word(2), word(3).parse().unwrap_or(1), &cache())),
        "engines" => {
            println!("built engines: {}", engines::built().join(" "));
            Ok(())
        }
        _ => Err("usage: ocr fetch | make --out DIR | run | speed | compare DIR | private | engines".into()),
    };
    if let Err(e) = done {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
