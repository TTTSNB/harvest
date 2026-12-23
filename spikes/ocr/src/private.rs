//! The check on real receipts. The parent decodes each picture and hands only pixels to a child
//! process that holds the engine; the child's error stream goes nowhere, and of its output only
//! the lines that start with `HARVEST-RESULT ` are used, and none of it is ever repeated.
//! Everything the parent prints is a fixed sentence or a whole percentage per engine.
use crate::engines::{self, Engine};
use crate::find::find;
use image::RgbImage;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

const PREFIX: &[u8] = b"HARVEST-RESULT ";
/// A stand-in engine for the tests: it answers with made-up values and writes to both streams.
const NOISY: &str = "noisy";

#[derive(Clone)]
pub struct Finalist {
    pub key: String,
    /// `own` or `shared`.
    pub turning: String,
    pub setting: u32,
}

struct Label {
    total: String,
    date: String,
}

fn fixed_total(s: &str) -> bool {
    let digits = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
    s.split_once('.').is_some_and(|(a, b)| digits(a) && b.len() == 2 && digits(b))
}

fn fixed_date(s: &str) -> bool {
    s.len() == 10 && s.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
}

/// The pictures with their labels, or the fixed sentence that says why not.
fn open_folder(folder: &Path, repository: &Path) -> Result<Vec<(PathBuf, Label)>, &'static str> {
    let folder = folder.canonicalize().map_err(|_| "the folder cannot be opened")?;
    let here = std::env::current_dir().ok().and_then(|d| d.ancestors().find(|a| a.join(".git").exists()).map(Path::to_path_buf));
    for root in [Some(repository.to_path_buf()), here].into_iter().flatten() {
        if root.canonicalize().is_ok_and(|root| folder.starts_with(root)) {
            return Err("the folder is inside the repository");
        }
    }
    let mut pictures: Vec<String> = std::fs::read_dir(&folder)
        .map_err(|_| "the folder cannot be opened")?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.to_lowercase().ends_with(".jpg"))
        .collect();
    pictures.sort();
    if pictures.len() < 20 {
        return Err("fewer than 20 pictures");
    }
    const BAD: &str = "a label is missing or unreadable";
    let text = std::fs::read_to_string(folder.join("labels.csv")).map_err(|_| BAD)?;
    let mut lines = text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty());
    if lines.next() != Some("file,total,date") {
        return Err(BAD);
    }
    let mut labels = BTreeMap::new();
    for line in lines {
        let [file, total, date] = line.split(',').collect::<Vec<_>>()[..] else { return Err(BAD) };
        if !fixed_total(total) || !fixed_date(date) || !pictures.iter().any(|p| p == file) {
            return Err(BAD);
        }
        labels.insert(file.to_owned(), Label { total: total.to_owned(), date: date.to_owned() });
    }
    pictures.into_iter().map(|name| Ok((folder.join(&name), labels.remove(&name).ok_or(BAD)?))).collect()
}

struct Worker {
    child: Child,
    to: ChildStdin,
    from: BufReader<ChildStdout>,
}

impl Worker {
    fn start(f: &Finalist) -> Option<Worker> {
        let mut child = Command::new(std::env::current_exe().ok()?)
            .args(["private-child", &f.key, &f.turning, &f.setting.to_string()])
            .env_remove("HARVEST_PRIVATE_RECEIPTS")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let (to, from) = (child.stdin.take()?, BufReader::new(child.stdout.take()?));
        let mut worker = Worker { child, to, from };
        (worker.result()? == "ready").then_some(worker)
    }

    /// What follows the prefix on the next line that has it; `None` once the child is gone.
    fn result(&mut self) -> Option<String> {
        let mut line = Vec::new();
        loop {
            line.clear();
            if self.from.read_until(b'\n', &mut line).ok()? == 0 {
                return None;
            }
            if let Some(rest) = line.strip_prefix(PREFIX) {
                return Some(String::from_utf8_lossy(rest).trim().to_owned());
            }
        }
    }

    fn ask(&mut self, picture: &RgbImage) -> Option<String> {
        self.to.write_all(&picture.width().to_le_bytes()).ok()?;
        self.to.write_all(&picture.height().to_le_bytes()).ok()?;
        self.to.write_all(picture.as_raw()).ok()?;
        self.to.flush().ok()?;
        self.result()
    }

    fn stop(mut self) {
        drop(self.to);
        let _ = self.child.wait();
    }
}

fn percent(n: usize, of: usize) -> usize {
    (n * 100 + of / 2) / of
}

/// Runs the check and returns the exit status. Prints only fixed sentences and percentages.
pub fn run(finalists: &[Finalist], repository: &Path) -> i32 {
    std::panic::set_hook(Box::new(|_| println!("private: stopped on an internal error")));
    std::panic::catch_unwind(|| check(finalists, repository)).unwrap_or(1)
}

fn check(finalists: &[Finalist], repository: &Path) -> i32 {
    let refuse = |why: &str| {
        println!("private: refused: {why}");
        1
    };
    let Some(folder) = std::env::var_os("HARVEST_PRIVATE_RECEIPTS") else { return refuse("no folder is set") };
    let pictures = match open_folder(Path::new(&folder), repository) {
        Ok(p) => p,
        Err(why) => return refuse(why),
    };
    let finalists: Vec<Finalist> = if std::env::var("HARVEST_PRIVATE_ENGINE").is_ok_and(|e| e == NOISY) {
        vec![Finalist { key: NOISY.into(), turning: "shared".into(), setting: 1 }]
    } else if finalists.is_empty() {
        engines::built().into_iter().map(|k| Finalist { key: k.into(), turning: "shared".into(), setting: 1 }).collect()
    } else {
        finalists.to_vec()
    };
    if finalists.is_empty() {
        return refuse("no engine is built");
    }

    let (mut unreadable, mut stopped, mut failed) = (false, false, false);
    println!("HARVEST private check");
    for f in &finalists {
        // Only the fixed keys are ever printed.
        let Some(key) = ["T1", "T2", "P1", "P2", "P3", NOISY].into_iter().find(|k| *k == f.key) else {
            failed = true;
            println!("private: an engine could not be started");
            continue;
        };
        let Some(mut worker) = Worker::start(f) else {
            failed = true;
            println!("{key}: private: the engine could not be started");
            continue;
        };
        let mut n = [0usize; 4]; // total right, total wrong, date right, date wrong
        for (path, label) in &pictures {
            let Ok(picture) = image::open(path).map(|p| p.to_rgb8()) else {
                unreadable = true;
                continue;
            };
            let answer = match worker.ask(&picture) {
                Some(a) => a,
                None => {
                    stopped = true;
                    worker.stop();
                    match Worker::start(f) {
                        Some(w) => worker = w,
                        None => return refuse("an engine could not be started again"),
                    }
                    continue;
                }
            };
            let mut parts = answer.split_whitespace();
            for (i, truth) in [&label.total, &label.date].into_iter().enumerate() {
                match parts.next() {
                    Some(found) if found == truth => n[2 * i] += 1,
                    Some("-") | None => {}
                    Some(_) => n[2 * i + 1] += 1,
                }
            }
        }
        worker.stop();
        let of = pictures.len();
        let [a, b, c, d] = n.map(|n| percent(n, of));
        println!("{key}: total right {a}%, total wrong {b}%, date right {c}%, date wrong {d}%");
    }
    if unreadable {
        println!("private: some pictures could not be read");
    }
    if stopped {
        println!("private: an engine stopped on some picture");
    }
    i32::from(failed)
}

/// One picture by the finalist's own way of turning.
fn read_one(engine: &mut dyn Engine, turning: &str, picture: &RgbImage) -> Result<Vec<crate::find::Piece>, String> {
    if turning == "own" {
        let up = engine.upright(picture)?;
        return engine.read(&engines::turn(picture, up));
    }
    let mut readings = [0, 90, 180, 270].iter().map(|&d| engine.read(&engines::turn(picture, d))).collect::<Result<Vec<_>, _>>()?;
    let best = engines::choose_shared(&readings);
    Ok(readings.swap_remove(best))
}

/// The child: pixels in on standard input, one result line out for each picture.
pub fn child(key: &str, turning: &str, setting: u32, cache: &Path) -> i32 {
    let mut engine = if key == NOISY {
        None
    } else {
        match engines::open(key, setting, cache, 4, turning == "own") {
            Ok(e) => Some(e),
            Err(e) => {
                // The parent sends this stream nowhere; it is for running the child by hand.
                eprintln!("{e}");
                return 1;
            }
        }
    };
    let say = |result: &str| {
        // A newline first, in case the engine has left a line of its own unfinished.
        println!("\nHARVEST-RESULT {result}");
        let _ = std::io::stdout().flush();
    };
    say("ready");
    let mut input = std::io::stdin().lock();
    loop {
        let mut size = [0u8; 8];
        if input.read_exact(&mut size).is_err() {
            return 0;
        }
        let side = |at: usize| u32::from_le_bytes(size[at..at + 4].try_into().unwrap());
        let (w, h) = (side(0), side(4));
        let mut pixels = vec![0u8; w as usize * h as usize * 3];
        if input.read_exact(&mut pixels).is_err() {
            return 1;
        }
        let Some(picture) = RgbImage::from_raw(w, h, pixels) else { return 1 };
        let Some(engine) = engine.as_mut() else {
            eprintln!("SECRET 1234.56 001.jpg");
            println!("SECRET 1234.56 001.jpg labels");
            print!("SECRET unfinished");
            say("1234.56 2026-03-14");
            continue;
        };
        let found = read_one(engine.as_mut(), turning, &picture).map(|p| find(&p)).unwrap_or_default();
        let total = found.total.map_or("-".into(), |t| t.to_string());
        say(&format!("{total} {}", found.date.as_deref().unwrap_or("-")));
    }
}
