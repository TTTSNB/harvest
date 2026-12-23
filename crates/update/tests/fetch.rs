//! F1 to F4 of W1-updater section 8.
#![cfg(feature = "loopback")]
mod common;
#[path = "common/server.rs"]
mod server;

use common::*;
use harvest_update::{
    fetch::{self, allowed, FetchError, Rules, Source, Web, GITHUB, REPOSITORY},
    shelf::Shelf,
    signed::{read, Release, LIST_LIMIT},
};
use server::{Reply, Server};
use std::fs;
use std::io::{self, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const VERSION: &str = "0.1.2";

fn release(data: &[u8]) -> Release {
    Release {
        version: v(VERSION),
        from: v("0.1.0"),
        made: "2031-03-09".into(),
        commit: "0".repeat(40),
        size: data.len() as u64,
        sha256: sha(data),
        notes: vec!["A change.".into()],
    }
}

/// Every file under `folder`, with `/` between the names.
fn files(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().into_string().unwrap();
        if entry.path().is_dir() {
            found.extend(
                files(&entry.path())
                    .into_iter()
                    .map(|f| format!("{name}/{f}")),
            );
        } else {
            found.push(name);
        }
    }
    found.sort();
    found
}

fn go_on(_: u64) -> bool {
    true
}

fn quick(server: &Server) -> Web {
    Web::loopback(server.port).patience(Duration::from_millis(700), Duration::from_secs(20))
}

/// What fetching the installer of 0.1.2 gives against a server that answers its address so, and
/// what is then on the disk.
fn fetched(
    reply: impl Fn(u16) -> Reply + Send + Sync + 'static,
) -> (Result<(), FetchError>, Vec<String>) {
    let data = installer(VERSION);
    let server = Server::start(move |path, port| {
        if path.ends_with("HARVEST-setup.exe") {
            reply(port)
        } else {
            Reply::Status(404)
        }
    });
    let folder = tempfile::tempdir().unwrap();
    let shelf = Shelf::at(folder.path(), &server.base());
    let result = shelf
        .fetch(&release(&data), &quick(&server), &go_on)
        .map(drop);
    (result, files(folder.path()))
}

#[test]
fn f1_list_then_installer_through_two_redirects() {
    let key = Key::new();
    let data = installer(VERSION);
    let list = key.update(&bytes(&release_value(VERSION, &data)), VERSION);
    let (l, d) = (list.clone(), data.clone());
    let server = Server::start(move |path, port| {
        let at = |to: &str| Reply::Redirect(302, format!("http://127.0.0.1:{port}{to}"));
        match path {
            "/releases/latest/download/update.json" => at("/releases/download/v0.1.2/update.json"),
            "/releases/download/v0.1.2/update.json" => at("/files/list?token=1"),
            "/releases/download/v0.1.2/HARVEST-setup.exe" => at("/files/one"),
            "/files/one" => Reply::Redirect(307, format!("http://127.0.0.1:{port}/files/two")),
            "/files/list?token=1" => Reply::With(l.clone(), vec!["Set-Cookie: more=2".into()]),
            "/files/two" => Reply::Body(d.clone()),
            _ => Reply::Status(404),
        }
    });
    let web = Web::loopback(server.port);
    let mut got = Vec::new();
    web.get(
        &fetch::latest_list(&server.base()),
        LIST_LIMIT,
        &mut got,
        &go_on,
    )
    .unwrap();
    assert_eq!(got, list);
    let found = read(&got, &[&key.public()]).unwrap();

    let folder = tempfile::tempdir().unwrap();
    let shelf = Shelf::at(folder.path(), &server.base());
    let seen = Mutex::new(Vec::new());
    let progress = |n: u64| {
        seen.lock().unwrap().push(n);
        true
    };
    let done = shelf.fetch(&found, &web, &progress).unwrap();
    assert_eq!(done, kept(VERSION));
    assert_eq!(files(folder.path()), ["internal/HARVEST 0.1.2.setup"]);
    assert_eq!(
        fs::read(folder.path().join("internal/HARVEST 0.1.2.setup")).unwrap(),
        data
    );
    let seen = seen.into_inner().unwrap();
    assert_eq!(
        (seen.first(), seen.last()),
        (Some(&0), Some(&(data.len() as u64)))
    );

    assert_eq!(server.paths().len(), 6);
    for head in server.heads() {
        let lower: Vec<String> = head.iter().map(|l| l.to_lowercase()).collect();
        let agents: Vec<&String> = head
            .iter()
            .filter(|l| l.to_lowercase().starts_with("user-agent"))
            .collect();
        assert_eq!(agents.len(), 1, "{head:?}");
        assert_eq!(agents[0].split_once(": ").unwrap().1, "HARVEST");
        assert!(
            !lower
                .iter()
                .any(|l| l.starts_with("cookie") || l.starts_with("authorization")),
            "{head:?}"
        );
        assert!(
            lower.iter().all(|l| {
                ["host:", "user-agent:", "accept:", "accept-encoding:"]
                    .iter()
                    .any(|p| l.starts_with(p))
            }),
            "{head:?}"
        );
    }

    // What is kept is not fetched again.
    assert_eq!(shelf.fetch(&found, &web, &go_on), Ok(kept(VERSION)));
    assert_eq!(server.paths().len(), 6);
}

#[test]
fn f2_a_file_that_is_not_the_signed_one() {
    let data = installer(VERSION);
    let mut tampered = data.clone();
    tampered[7] ^= 1;
    let short = data[..data.len() - 1].to_vec();
    let mut long = data.clone();
    long.push(b'!');
    let mut other = installer("0.1.3");
    other.truncate(data.len());
    let len = data.len();
    type Case = (
        &'static str,
        Box<dyn Fn(u16) -> Reply + Send + Sync>,
        FetchError,
    );
    fn body(b: Vec<u8>) -> Box<dyn Fn(u16) -> Reply + Send + Sync> {
        Box::new(move |_| Reply::Body(b.clone()))
    }
    let cases: Vec<Case> = vec![
        ("tampered", body(tampered), FetchError::Differs),
        ("cut short", body(short.clone()), FetchError::Differs),
        (
            "cut short, no length",
            Box::new(move |_| Reply::Unsized(short.clone())),
            FetchError::Differs,
        ),
        (
            "connection lost",
            Box::new(move |_| Reply::Broken(b"abc".to_vec(), len)),
            FetchError::Offline,
        ),
        ("one byte too long", body(long), FetchError::TooBig),
        ("endless", Box::new(|_| Reply::Endless), FetchError::TooBig),
        ("another version", body(other), FetchError::Differs),
        ("empty", body(Vec::new()), FetchError::Differs),
    ];
    for (name, reply, error) in cases {
        let (result, left) = fetched(reply);
        assert_eq!(result, Err(error), "{name}");
        assert_eq!(left, Vec::<String>::new(), "{name}");
    }
}

#[test]
fn f2_an_answer_that_is_not_a_file() {
    let data = installer(VERSION);
    let good = data.clone();
    for code in [206, 204, 304, 403, 404, 500] {
        let (result, left) = fetched(move |_| Reply::Status(code));
        assert_eq!(result, Err(FetchError::Refused(code)), "{code}");
        assert!(left.is_empty());
    }
    // Another host, another scheme, another port, no address, a part of an address: nothing is
    // asked there, although the right file waits.
    let targets: [fn(u16) -> String; 6] = [
        |p| format!("http://localhost:{p}/good"),
        |p| format!("https://127.0.0.1:{p}/good"),
        |p| format!("http://127.0.0.1.example.com:{p}/good"),
        |_| "http://127.0.0.1:1/good".into(),
        |_| String::new(),
        |_| "/good".into(),
    ];
    for target in targets {
        let good = good.clone();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = asked.clone();
        let server = Server::start(move |path, port| {
            log.lock().unwrap().push(path.to_owned());
            match path {
                "/good" => Reply::Body(good.clone()),
                _ => Reply::Redirect(302, target(port)),
            }
        });
        let folder = tempfile::tempdir().unwrap();
        let shelf = Shelf::at(folder.path(), &server.base());
        let result = shelf.fetch(&release(&data), &quick(&server), &go_on);
        assert_eq!(result, Err(FetchError::WrongAddress));
        assert_eq!(asked.lock().unwrap().len(), 1);
        assert!(files(folder.path()).is_empty());
    }
}

#[test]
fn f2_five_redirects_are_followed_and_a_sixth_is_not() {
    for (redirects, allowed) in [(5, true), (6, false)] {
        let data = installer(VERSION);
        let server = Server::start(move |path, port| {
            let step = path.rsplit('/').next().unwrap().parse::<u32>().unwrap_or(0);
            if step == redirects {
                Reply::Body(installer(VERSION))
            } else {
                let code = [301, 302, 303, 307, 308][step as usize % 5];
                Reply::Redirect(code, format!("http://127.0.0.1:{port}/step/{}", step + 1))
            }
        });
        let mut got = Vec::new();
        let url = format!("{}/step/0", server.base());
        let result = quick(&server).get(&url, data.len() as u64, &mut got, &go_on);
        assert_eq!(server.paths().len(), 6, "{redirects}");
        if allowed {
            assert_eq!((result, got), (Ok(()), data));
        } else {
            assert_eq!((result, got), (Err(FetchError::WrongAddress), Vec::new()));
        }
    }
}

#[test]
fn f2_a_stall_ends() {
    let start = Instant::now();
    let asked = Arc::new(Mutex::new(0));
    let count = asked.clone();
    let (result, left) = fetched(move |_| {
        *count.lock().unwrap() += 1;
        Reply::Stall
    });
    assert_eq!(result, Err(FetchError::Offline));
    assert_eq!(*asked.lock().unwrap(), 1);
    let waited = start.elapsed();
    assert!(
        (Duration::from_millis(500)..Duration::from_secs(10)).contains(&waited),
        "{waited:?}"
    );
    assert!(left.is_empty());
}

#[test]
fn f2_the_whole_time_is_limited_across_redirects() {
    // Each answer comes within the time for a read; all of them together do not.
    let server = Server::start(|path, port| {
        let step = path.rsplit('/').next().unwrap().parse::<u32>().unwrap_or(0);
        std::thread::sleep(Duration::from_millis(400));
        Reply::Redirect(302, format!("http://127.0.0.1:{port}/step/{}", step + 1))
    });
    let web =
        Web::loopback(server.port).patience(Duration::from_secs(5), Duration::from_millis(1000));
    let result = web.get(
        &format!("{}/step/0", server.base()),
        10,
        &mut Vec::new(),
        &go_on,
    );
    assert_eq!(result, Err(FetchError::Offline));
    assert!((1..5).contains(&server.paths().len()));
}

#[test]
fn f3_the_release_rules_without_a_network() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let refused = [
        "http://github.com/TTTSNB/harvest".to_owned(),
        format!("https://127.0.0.1:{port}/update.json"),
        format!("http://127.0.0.1:{port}/update.json"),
        "https://github.com.example.com/a".into(),
        "https://examplegithubusercontent.com/a".into(),
        "https://.githubusercontent.com/a".into(),
        "https://github.com:8443/a".into(),
        "https://github.com:99999/a".into(),
        "https://github.com./a".into(),
        format!("https://github.com@127.0.0.1:{port}/a"),
        "https://user@github.com/a".into(),
        format!("https://127.0.0.1:{port}\\@github.com/a"),
        "ftp://github.com/a".into(),
        "github.com/a".into(),
        "/a".into(),
        "".into(),
    ];
    let web = Web::new();
    for url in &refused {
        assert!(!allowed(url, &GITHUB), "{url}");
        let result = web.get(url, 10, &mut Vec::new(), &go_on);
        assert_eq!(result, Err(FetchError::WrongAddress), "{url}");
    }
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        io::ErrorKind::WouldBlock,
        "no connection"
    );
    for url in [
        "https://github.com/TTTSNB/harvest/releases/latest/download/update.json",
        "https://github.com:443/a",
        "https://GitHub.com/a",
        "https://release-assets.githubusercontent.com/a?sig=x%3D&n=1",
        "https://objects.githubusercontent.com/a",
    ] {
        assert!(allowed(url, &GITHUB), "{url}");
    }
    let local = Rules {
        scheme: "http",
        hosts: &["127.0.0.1"],
        port,
    };
    assert!(allowed(&format!("http://127.0.0.1:{port}/a"), &local));
    assert!(!allowed("http://127.0.0.1/a", &local));
}

#[test]
fn the_addresses_are_built_here() {
    let version = v("0.1.2");
    assert_eq!(
        fetch::latest_list(REPOSITORY),
        "https://github.com/TTTSNB/harvest/releases/latest/download/update.json"
    );
    assert_eq!(
        fetch::release_list(REPOSITORY, &version),
        "https://github.com/TTTSNB/harvest/releases/download/v0.1.2/update.json"
    );
    assert_eq!(
        fetch::release_installer(REPOSITORY, &version),
        "https://github.com/TTTSNB/harvest/releases/download/v0.1.2/HARVEST-setup.exe"
    );
    assert!(allowed(
        &fetch::release_installer(REPOSITORY, &version),
        &GITHUB
    ));
    let _ = (Web::default(), Shelf::new("unused"));
}

struct Full(usize);

impl Write for Full {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.0 == 0 {
            return Err(io::ErrorKind::StorageFull.into());
        }
        let n = bytes.len().min(self.0);
        self.0 -= n;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn f4_a_full_disk_and_a_folder_that_cannot_be_made() {
    let server = Server::start(|_, _| Reply::Body(vec![1; 200_000]));
    let web = quick(&server);
    let result = web.get(&server.base(), 200_000, &mut Full(70_000), &go_on);
    assert_eq!(result, Err(FetchError::Disk(io::ErrorKind::StorageFull)));

    let data = installer(VERSION);
    let folder = tempfile::tempdir().unwrap();
    let blocked = folder.path().join("a file");
    fs::write(&blocked, b"x").unwrap();
    let shelf = Shelf::at(&blocked, &server.base());
    let result = shelf.fetch(&release(&data), &web, &go_on);
    assert!(matches!(result, Err(FetchError::Disk(_))), "{result:?}");
}

#[test]
fn f4_a_stop_half_way_and_a_part_left_by_a_crash() {
    let data = vec![7u8; 500_000];
    let body = data.clone();
    let server = Server::start(move |_, _| Reply::Body(body.clone()));
    let web = quick(&server);
    let folder = tempfile::tempdir().unwrap();
    let shelf = Shelf::at(folder.path(), &server.base());
    let release = release(&data);
    let result = shelf.fetch(&release, &web, &|n| n < 200_000);
    assert_eq!(result, Err(FetchError::Stopped));
    assert!(files(folder.path()).is_empty());
    // A stop before anything is asked.
    let asked = server.paths().len();
    assert_eq!(
        shelf.fetch(&release, &web, &|_| false),
        Err(FetchError::Stopped)
    );
    assert_eq!(server.paths().len(), asked);

    fs::create_dir_all(folder.path().join("internal")).unwrap();
    fs::write(
        folder.path().join("internal/HARVEST 0.1.2.part"),
        vec![9; 900_000],
    )
    .unwrap();
    // A damaged copy that already has the final name is fetched again too.
    fs::write(
        folder.path().join("internal/HARVEST 0.1.2.setup"),
        b"damaged",
    )
    .unwrap();
    let done = shelf.fetch(&release, &web, &go_on).unwrap();
    assert_eq!(done.sha256, sha(&data));
    assert_eq!(files(folder.path()), ["internal/HARVEST 0.1.2.setup"]);
}
