//! Timing, peak memory and seeded randomness.
#![allow(dead_code)] // the tests include these modules one by one
use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    time::Instant,
};

/// splitmix64: small, seeded, the same on every system.
pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    pub fn between(&mut self, low: u64, high: u64) -> u64 {
        low + self.below(high - low + 1)
    }
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i as u64 + 1) as usize);
        }
    }
}

pub struct Timed {
    /// From starting the child to its first line.
    pub ms: f64,
    pub first: String,
    pub rest: Vec<String>,
    pub ok: bool,
}

pub fn run_child(cmd: &mut Command) -> Result<Timed, String> {
    let start = Instant::now();
    let mut child = cmd.stdout(Stdio::piped()).spawn().map_err(|e| format!("cannot start the child: {e}"))?;
    let mut out = BufReader::new(child.stdout.take().ok_or("no child output")?);
    let mut first = String::new();
    out.read_line(&mut first).map_err(|e| e.to_string())?;
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    let rest = out.lines().collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    let ok = child.wait().map_err(|e| e.to_string())?.success();
    Ok(Timed { ms, first: first.trim_end().to_owned(), rest, ok })
}

/// The `PEAK n` line a child prints about itself, in bytes.
pub fn peak_of(t: &Timed) -> u64 {
    std::iter::once(&t.first).chain(&t.rest).find_map(|l| l.strip_prefix("PEAK ")?.parse().ok()).unwrap_or(0)
}

#[cfg(unix)]
pub fn peak_bytes() -> u64 {
    // SAFETY: getrusage fills the zeroed struct it is given.
    let peak = unsafe {
        let mut u: libc::rusage = std::mem::zeroed();
        if libc::getrusage(libc::RUSAGE_SELF, &mut u) != 0 {
            return 0;
        }
        u.ru_maxrss as u64
    };
    if cfg!(target_os = "macos") { peak } else { peak * 1024 }
}

#[cfg(windows)]
pub fn peak_bytes() -> u64 {
    use windows_sys::Win32::System::{ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS}, Threading::GetCurrentProcess};
    // SAFETY: the struct is zeroed and its size is passed with it.
    unsafe {
        let mut c: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        if GetProcessMemoryInfo(GetCurrentProcess(), &mut c, std::mem::size_of_val(&c) as u32) == 0 {
            return 0;
        }
        c.PeakWorkingSetSize.max(c.PeakPagefileUsage) as u64
    }
}

/// One-minute load average; Windows has none.
pub fn load_average() -> Option<f64> {
    #[cfg(unix)]
    {
        let mut a = [0f64; 3];
        // SAFETY: room for the three values asked for.
        if unsafe { libc::getloadavg(a.as_mut_ptr(), 3) } >= 1 {
            return Some((a[0] * 100.0).round() / 100.0);
        }
    }
    None
}

pub fn system() -> &'static str {
    if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "mac" } else { "linux" }
}

/// Nearest-rank percentile.
pub fn percentile(values: &[f64], p: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut v = values.to_vec();
    v.sort_by(f64::total_cmp);
    v[((p / 100.0 * v.len() as f64).ceil() as usize).clamp(1, v.len()) - 1]
}

/// The child of the timing test: wait, touch memory, report.
pub fn probe(sleep_ms: u64, mb: usize) {
    std::thread::sleep(std::time::Duration::from_millis(sleep_ms));
    let block = std::hint::black_box(vec![1u8; mb * 1_000_000]);
    println!("READY {}", block.get(block.len() / 2).copied().unwrap_or(0));
    println!("PEAK {}", peak_bytes());
}
