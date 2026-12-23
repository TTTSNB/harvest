//! fetch <url> <limit> <out> | launch <exe> [args] | hold <exe> <seconds> [args] | unheld, the same
use sha2::{Digest, Sha256};
use std::{fs, io::Read, process::Command, time::Duration};
use ureq::{
    http::{header, Uri},
    tls::{RootCerts, TlsConfig, TlsProvider},
    Agent,
};

/// The release rules of section 4: https, GitHub's two hosts, port 443.
fn allowed(url: &str) -> bool {
    let Ok(uri) = url.parse::<Uri>() else {
        return false;
    };
    let host = uri.host().unwrap_or("");
    uri.scheme_str() == Some("https")
        && (host == "github.com" || host.ends_with(".githubusercontent.com"))
        && uri.port_u16().is_none_or(|port| port == 443)
}

fn agent() -> Agent {
    Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .max_redirects(0)
        .http_status_as_error(false)
        .proxy(None)
        .user_agent("HARVEST")
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_per_read(Some(Duration::from_secs(30)))
        .timeout_global(Some(Duration::from_secs(1800)))
        .build()
        .new_agent()
}

/// Our own redirect loop, at most five, each address checked before anything connects.
fn get(first: &str, limit: u64) -> Result<Vec<u8>, String> {
    let agent = agent();
    let mut url = first.to_string();
    for _ in 0..=5 {
        if !allowed(&url) {
            return Err(format!("wrong address: {}", url.split('?').next().unwrap_or("")));
        }
        let mut response = agent.get(&url).call().map_err(|e| format!("request: {e}"))?;
        let status = response.status().as_u16();
        let host = url.parse::<Uri>().ok().and_then(|u| u.host().map(str::to_string));
        println!(
            "  {status} from {} (set-cookie: {})",
            host.unwrap_or_default(),
            response.headers().contains_key(header::SET_COOKIE)
        );
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            url = response
                .headers()
                .get(header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or("redirect without a location")?
                .to_string();
            continue;
        }
        if status != 200 {
            return Err(format!("status {status}"));
        }
        let mut body = Vec::new();
        response
            .body_mut()
            .as_reader()
            .take(limit + 1)
            .read_to_end(&mut body)
            .map_err(|e| format!("body: {e}"))?;
        if body.len() as u64 > limit {
            return Err(format!("too big: stopped at {} bytes", body.len()));
        }
        return Ok(body);
    }
    Err("too many redirects".into())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn attempts(exe: &str) {
    let parent = std::path::Path::new(exe).parent().unwrap();
    let write = fs::OpenOptions::new().write(true).open(exe).map(drop);
    println!("  write: {}", said(write));
    let moved = format!("{exe}.moved");
    println!("  rename: {}", said(fs::rename(exe, &moved)));
    let _ = fs::rename(&moved, exe);
    let folder = format!("{}.moved", parent.display());
    let renamed = fs::rename(parent, &folder);
    if renamed.is_ok() {
        let _ = fs::rename(&folder, parent);
    }
    println!("  rename folder: {}", said(renamed));
    // Last: if it works there is nothing left to try.
    println!("  delete: {}", said(fs::remove_file(exe)));
}

fn said(result: std::io::Result<()>) -> String {
    match result {
        Ok(()) => "DONE".into(),
        Err(e) => format!("refused ({e})"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("fetch") => {
            let limit: u64 = args[2].parse().expect("limit");
            match get(&args[1], limit) {
                Ok(body) => {
                    println!("  got {} bytes, sha256 {}", body.len(), hex(&Sha256::digest(&body)));
                    fs::write(&args[3], body).expect("write");
                }
                Err(e) => {
                    println!("  {e}");
                    std::process::exit(1);
                }
            }
        }
        Some("launch") => {
            let child = Command::new(&args[1]).args(&args[2..]).spawn().expect("spawn");
            println!("  started pid {}; this program now exits", child.id());
        }
        Some(mode @ ("hold" | "unheld")) => {
            use std::os::windows::fs::OpenOptionsExt;
            const FILE_SHARE_READ: u32 = 1;
            let exe = &args[1];
            let held = (mode == "hold").then(|| {
                fs::OpenOptions::new()
                    .read(true)
                    .share_mode(FILE_SHARE_READ)
                    .open(exe)
                    .expect("hold")
            });
            match Command::new(exe).args(&args[3..]).spawn() {
                Ok(child) => println!("  started: pid {}", child.id()),
                Err(e) => println!("  NOT STARTED: {e}"),
            }
            attempts(exe);
            println!("  holding");
            std::thread::sleep(Duration::from_secs(args[2].parse().expect("seconds")));
            drop(held);
        }
        _ => std::process::exit(2),
    }
}
