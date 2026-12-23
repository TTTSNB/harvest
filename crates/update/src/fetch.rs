//! The one way this program reaches the network. A request is a GET that says it is HARVEST and
//! nothing else; each address is checked before anything connects.
use semver::Version;
use std::io::{self, Read, Write};
use std::time::{Duration, Instant};
use ureq::{
    http::{header, Uri},
    tls::{RootCerts, TlsConfig, TlsProvider},
    Agent,
};

/// The base of every release address. No address is ever read from the list.
pub const REPOSITORY: &str = "https://github.com/TTTSNB/harvest";
const REDIRECTS: usize = 5;

pub fn latest_list(base: &str) -> String {
    format!("{base}/releases/latest/download/update.json")
}

pub fn release_list(base: &str, version: &Version) -> String {
    format!("{base}/releases/download/v{version}/update.json")
}

pub fn release_installer(base: &str, version: &Version) -> String {
    format!("{base}/releases/download/v{version}/HARVEST-setup.exe")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    Offline,
    Refused(u16),
    WrongAddress,
    TooBig,
    Differs,
    Stopped,
    Disk(io::ErrorKind),
}

/// What an address must be. A host that starts with a dot means a name ending in it.
#[derive(Debug, Clone, Copy)]
pub struct Rules {
    pub scheme: &'static str,
    pub hosts: &'static [&'static str],
    pub port: u16,
}

pub const GITHUB: Rules = Rules {
    scheme: "https",
    hosts: &["github.com", ".githubusercontent.com"],
    port: 443,
};

pub fn allowed(url: &str, rules: &Rules) -> bool {
    let Ok(uri) = url.parse::<Uri>() else {
        return false;
    };
    let (Some(scheme), Some(authority), Some(host)) =
        (uri.scheme_str(), uri.authority(), uri.host())
    else {
        return false;
    };
    // No user name, and nothing in the host that could be read two ways.
    let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'.';
    if authority.as_str().contains('@') || !host.bytes().all(plain) {
        return false;
    }
    let port = match authority.as_str().strip_prefix(host) {
        Some("") => Some(if scheme == "https" { 443 } else { 80 }),
        Some(rest) => rest.strip_prefix(':').and_then(|p| p.parse::<u16>().ok()),
        None => None,
    };
    let host = host.to_ascii_lowercase();
    let known = rules.hosts.iter().any(|known| {
        if known.starts_with('.') {
            host.len() > known.len() && host.ends_with(known)
        } else {
            host == *known
        }
    });
    scheme == rules.scheme && port == Some(rules.port) && known
}

pub trait Source {
    /// Writes what `url` holds into `to`, at most `limit` bytes of it. `go_on` is told how many
    /// bytes have arrived and may end it.
    fn get(
        &self,
        url: &str,
        limit: u64,
        to: &mut dyn Write,
        go_on: &dyn Fn(u64) -> bool,
    ) -> Result<(), FetchError>;
}

/// Without the feature `loopback` the only rules are GitHub's:
#[cfg_attr(not(feature = "loopback"), doc = "```")]
#[cfg_attr(
    not(feature = "loopback"),
    doc = "let web = harvest_update::fetch::Web::new();"
)]
#[cfg_attr(not(feature = "loopback"), doc = "```")]
#[cfg_attr(not(feature = "loopback"), doc = "```compile_fail,E0599")]
#[cfg_attr(
    not(feature = "loopback"),
    doc = "let web = harvest_update::fetch::Web::loopback(80);"
)]
#[cfg_attr(not(feature = "loopback"), doc = "```")]
pub struct Web {
    rules: Rules,
    /// For one read without a byte.
    read: Duration,
    /// For a request with all its redirects.
    all: Duration,
}

impl Web {
    pub fn new() -> Self {
        Web {
            rules: GITHUB,
            read: Duration::from_secs(30),
            all: Duration::from_secs(30 * 60),
        }
    }

    /// For tests and the test build: `http://127.0.0.1:<port>` and nothing else.
    #[cfg(feature = "loopback")]
    pub fn loopback(port: u16) -> Self {
        Web {
            rules: Rules {
                scheme: "http",
                hosts: &["127.0.0.1"],
                port,
            },
            ..Web::new()
        }
    }

    /// Shorter times, for tests.
    #[cfg(feature = "loopback")]
    pub fn patience(self, read: Duration, all: Duration) -> Self {
        Web { read, all, ..self }
    }

    fn agent(&self) -> Agent {
        // TLS is the system's own, with the certificates it trusts. It has to be said: the default
        // is a list that is not compiled in.
        let tls = TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(RootCerts::PlatformVerifier)
            .build();
        Agent::config_builder()
            .tls_config(tls)
            .max_redirects(0)
            .http_status_as_error(false)
            .proxy(None)
            .user_agent("HARVEST")
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_per_read(Some(self.read))
            .build()
            .new_agent()
    }
}

impl Default for Web {
    fn default() -> Self {
        Self::new()
    }
}

impl Source for Web {
    fn get(
        &self,
        url: &str,
        limit: u64,
        to: &mut dyn Write,
        go_on: &dyn Fn(u64) -> bool,
    ) -> Result<(), FetchError> {
        let agent = self.agent();
        let start = Instant::now();
        let mut url = url.to_owned();
        for _ in 0..=REDIRECTS {
            if !allowed(&url, &self.rules) {
                return Err(FetchError::WrongAddress);
            }
            if !go_on(0) {
                return Err(FetchError::Stopped);
            }
            let left = self.all.checked_sub(start.elapsed());
            let mut response = agent
                .get(&url)
                .config()
                .timeout_global(Some(left.ok_or(FetchError::Offline)?))
                .build()
                .call()
                .map_err(|_| FetchError::Offline)?;
            match response.status().as_u16() {
                200 => return copy(response.body_mut().as_reader(), limit, to, go_on),
                301 | 302 | 303 | 307 | 308 => {
                    url = response
                        .headers()
                        .get(header::LOCATION)
                        .and_then(|v| v.to_str().ok())
                        .ok_or(FetchError::WrongAddress)?
                        .to_owned();
                }
                status => return Err(FetchError::Refused(status)),
            }
        }
        Err(FetchError::WrongAddress)
    }
}

fn copy(
    mut from: impl Read,
    limit: u64,
    to: &mut dyn Write,
    go_on: &dyn Fn(u64) -> bool,
) -> Result<(), FetchError> {
    let mut block = vec![0; 64 * 1024];
    let mut total = 0;
    loop {
        // Never more than one byte past the limit is read.
        let room = (limit - total).saturating_add(1).min(block.len() as u64) as usize;
        let n = from
            .read(&mut block[..room])
            .map_err(|_| FetchError::Offline)?;
        if n == 0 {
            return Ok(());
        }
        total += n as u64;
        if total > limit {
            return Err(FetchError::TooBig);
        }
        to.write_all(&block[..n])
            .map_err(|e| FetchError::Disk(e.kind()))?;
        if !go_on(total) {
            return Err(FetchError::Stopped);
        }
    }
}
