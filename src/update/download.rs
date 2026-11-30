//! Downloading the build the server offers (issue #150), on the network thread, a range of
//! bytes at a time as a look's files are (`downloads::fetch`), so that the thread answers
//! everything else in between and a download stopped, by the player or by quitting, goes on
//! from where it was.
//!
//! The archive is written to `<cache>/update/<sha256>.part`, in the client's cache folder and
//! never beside the program; starting a download deletes anything else there, a part of another
//! build. Never more than the listing's size is written: a byte more refuses it.
//!
//! **Before a byte of it is unpacked**, [`check`] reads it through one open handle: its length is
//! the listing's size, its SHA-256 the listing's, and that hash is the one the project signed
//! (`offer::signature_checks`, once more). The same handle, rewound, is what is unpacked, so
//! the file checked is the file read. An archive that fails is deleted; one that only did not
//! all come is kept, to go on from.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use super::offer::{self, MAX_SIZE};
use crate::downloads::cache::Cache;
use crate::net::api::ClientBuild;
use crate::net::session::{Received, Session};
use crate::release_signature;

/// How many bytes are asked for at a time.
pub const CHUNK: u64 = crate::downloads::fetch::CHUNK;

/// How many times running a range is asked for without a byte coming before the download stops.
const TRIES: u32 = 3;

/// The folder downloads are kept in: `update` in the client's cache folder.
pub fn folder() -> PathBuf {
    Cache::default_dir().join("update")
}

/// Why a download ended without an archive to install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// Not all of it came, after a few tries: what did is kept, to go on from next time.
    NotDownloaded(String),
    /// It is not what the project signed, or not what the listing said: it is deleted.
    NotChecked(String),
}

/// An archive downloaded and checked: the handle it was checked through, at its start, and
/// where it is (to delete once it is installed).
#[derive(Debug)]
pub struct Checked {
    pub file: File,
    pub path: PathBuf,
}

/// What a step came to.
#[derive(Debug)]
pub enum Step {
    /// So many bytes of so many are here.
    Progress {
        done: u64,
        total: u64,
    },
    Done(Result<Checked, Failure>),
}

/// A build being downloaded.
pub struct Download {
    folder: PathBuf,
    build: ClientBuild,
    /// The client's own platform, which the signature must be for.
    platform: String,
    chunk: u64,
    /// Times in a row a range was asked for and nothing came.
    failed: u32,
}

impl Download {
    /// Starts downloading `build`, offered to a client of `platform`, into `folder`, or goes on
    /// with what an earlier start fetched of it. Anything else in the folder is deleted.
    pub fn start(folder: PathBuf, build: ClientBuild, platform: &str) -> io::Result<Download> {
        let hash = build.sha256.len() == 64
            && build
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if !hash || build.size == 0 || build.size > MAX_SIZE {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "not a build the client downloads",
            ));
        }
        fs::create_dir_all(&folder)?;
        let download = Download {
            folder,
            build,
            platform: platform.to_string(),
            chunk: CHUNK,
            failed: 0,
        };
        let keep = download.part();
        for entry in fs::read_dir(&download.folder)? {
            let path = entry?.path();
            if path != keep {
                let gone = if path.is_dir() {
                    fs::remove_dir_all(&path)
                } else {
                    fs::remove_file(&path)
                };
                if let Err(e) = gone {
                    bevy::log::warn!("the update's folder: {}: {e}", path.display());
                }
            }
        }
        Ok(download)
    }

    /// The build being downloaded.
    pub fn build(&self) -> &ClientBuild {
        &self.build
    }

    /// Where the archive is written.
    pub fn part(&self) -> PathBuf {
        self.folder.join(format!("{}.part", self.build.sha256))
    }

    fn have(&self) -> u64 {
        fs::metadata(self.part()).map(|m| m.len()).unwrap_or(0)
    }

    /// Does the next thing: asks for the next range, or, once it is all here, checks it.
    pub fn step(&mut self, session: &Session, keys: &[[u8; 32]]) -> Step {
        let size = self.build.size;
        let part = self.part();
        let have = self.have();
        if have > size {
            return self.refuse("longer than the listing says".into());
        }
        if have == size {
            return Step::Done(match check(&part, &self.build, &self.platform, keys) {
                Ok(file) => Ok(Checked { file, path: part }),
                Err(e) => {
                    let _ = fs::remove_file(&part);
                    Err(Failure::NotChecked(e))
                }
            });
        }
        match self.fetch_range(session, have) {
            Ok(()) => self.failed = 0,
            Err(Fetch::Longer) => return self.refuse("longer than the listing says".into()),
            Err(Fetch::Failed(e)) => {
                self.failed = if self.have() > have {
                    1
                } else {
                    self.failed + 1
                };
                bevy::log::info!("downloading {}: {e}", self.build.file);
                if self.failed >= TRIES {
                    return Step::Done(Err(Failure::NotDownloaded(e)));
                }
            }
        }
        Step::Progress {
            done: self.have().min(size),
            total: size,
        }
    }

    fn refuse(&self, why: String) -> Step {
        let _ = fs::remove_file(self.part());
        Step::Done(Err(Failure::NotChecked(why)))
    }

    /// Asks for the next range, from `from`, and writes it to the end of the part as it comes: a
    /// range broken off is kept as far as it came.
    fn fetch_range(&self, session: &Session, from: u64) -> Result<(), Fetch> {
        let size = self.build.size;
        let to = size.min(from + self.chunk);
        let (received, mut body) = session
            .client_build(&self.build.file, &self.build.sha256, from, to)
            .map_err(|p| Fetch::Failed(p.message()))?;
        // The whole file, from its start: the server will not send a part, or has another file.
        let (mut out, most) = match received {
            Received::Part => (
                OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(self.part()),
                to - from,
            ),
            Received::Whole => (File::create(self.part()), size + 1),
        };
        let out = out
            .as_mut()
            .map_err(|e| Fetch::Failed(format!("the update's folder: {e}")))?;
        let mut buf = vec![0; 64 << 10];
        let mut left = most;
        while left > 0 {
            let room = left.min(buf.len() as u64) as usize;
            let n = body
                .read(&mut buf[..room])
                .map_err(|e| Fetch::Failed(format!("broken off: {e}")))?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])
                .map_err(|e| Fetch::Failed(format!("the update's folder: {e}")))?;
            left -= n as u64;
        }
        if received == Received::Whole && left == 0 {
            return Err(Fetch::Longer);
        }
        if received == Received::Part && left > 0 {
            return Err(Fetch::Failed("broken off".into()));
        }
        Ok(())
    }
}

enum Fetch {
    /// More came than the listing's size.
    Longer,
    Failed(String),
}

/// Opens the archive at `path` and checks it is `build`, signed by the project for `platform`:
/// its length, its SHA-256, and the signature over that hash. The handle it was read through is
/// returned at its start, for it to be unpacked from.
pub fn check(
    path: &Path,
    build: &ClientBuild,
    platform: &str,
    keys: &[[u8; 32]],
) -> Result<File, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    if len != build.size {
        return Err(format!("{len} bytes, not the {} listed", build.size));
    }
    let hash = release_signature::sha256_hex_of(&mut file).map_err(|e| e.to_string())?;
    if hash != build.sha256 {
        return Err("its SHA-256 is not the one listed".into());
    }
    if !offer::signature_checks(build, platform, keys) {
        return Err("its signature does not check".into());
    }
    file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::session::tests::session;
    use crate::update::offer::archive_name;
    use crate::update::offer::tests::{signature, throwaway};
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    const PLATFORM: &str = "linux-x86_64";

    /// A folder of its own, removed when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("bingle-3d-download-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            Scratch(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// How the test's server answers.
    #[derive(Clone, Copy)]
    enum Mode {
        /// Each range asked for, as Bingle does.
        Ranges,
        /// The whole of what it has, whatever is asked.
        Whole,
        /// Ranges for the first so many requests, then the head of an answer and none of it.
        StallAfter(usize),
        /// 404 for everything.
        Missing,
    }

    /// One request: its path, its range and its If-Range.
    type Asked = (String, Option<String>, Option<String>);

    /// A Bingle that serves `bytes` as `/api/client/files/<anything>`.
    fn serving(bytes: Vec<u8>, mode: Mode) -> (String, Arc<Mutex<Vec<Asked>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let log = asked.clone();
        std::thread::spawn(move || {
            for (n, stream) in listener.incoming().enumerate() {
                let Ok(mut stream) = stream else { return };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let path = line
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or_default()
                    .to_string();
                let (mut range, mut if_range) = (None, None);
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).unwrap();
                    if header.trim().is_empty() {
                        break;
                    }
                    if let Some((name, value)) = header.split_once(':') {
                        if name.eq_ignore_ascii_case("range") {
                            range = Some(value.trim().to_string());
                        } else if name.eq_ignore_ascii_case("if-range") {
                            if_range = Some(value.trim().to_string());
                        }
                    }
                }
                log.lock().unwrap().push((path, range.clone(), if_range));
                let slice = || {
                    let (a, b) = range
                        .as_deref()
                        .and_then(|r| r.strip_prefix("bytes="))
                        .and_then(|r| r.split_once('-'))
                        .map(|(a, b)| (a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap()))
                        .unwrap();
                    let b = b.min(bytes.len() - 1);
                    (
                        206,
                        format!("Content-Range: bytes {a}-{b}/{}\r\n", bytes.len()),
                        bytes[a..=b].to_vec(),
                    )
                };
                let (status, extra, body, send) = match mode {
                    Mode::Missing => (404, String::new(), b"{\"error\":\"no\"}".to_vec(), true),
                    Mode::Whole => (200, String::new(), bytes.clone(), true),
                    Mode::Ranges => {
                        let (s, e, b) = slice();
                        (s, e, b, true)
                    }
                    Mode::StallAfter(k) => {
                        let (s, e, b) = slice();
                        (s, e, b, n < k)
                    }
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                if send {
                    let _ = stream.write_all(&body);
                }
            }
        });
        (addr, asked)
    }

    fn sha(bytes: &[u8]) -> String {
        release_signature::sha256_hex(bytes)
    }

    /// The listing of `bytes` as version 0.0.20, signed by `key`.
    fn listed(key: &[u8], bytes: &[u8]) -> ClientBuild {
        ClientBuild {
            platform: PLATFORM.into(),
            version: "0.0.20".into(),
            file: archive_name(PLATFORM),
            size: bytes.len() as u64,
            sha256: sha(bytes),
            signature: Some(signature(key, "0.0.20", PLATFORM, &sha(bytes))),
        }
    }

    fn archive() -> Vec<u8> {
        (0..5000u32).map(|i| (i % 251) as u8).collect()
    }

    /// Steps until the download ends; the progress it reported on the way.
    fn run(
        d: &mut Download,
        s: &Session,
        keys: &[[u8; 32]],
    ) -> (Vec<u64>, Result<Checked, Failure>) {
        let mut progress = Vec::new();
        for _ in 0..100 {
            match d.step(s, keys) {
                Step::Progress { done, total } => {
                    assert_eq!(total, d.build.size);
                    progress.push(done);
                }
                Step::Done(result) => return (progress, result),
            }
        }
        panic!("the download never ended");
    }

    #[test]
    fn a_build_comes_in_ranges_and_is_checked() {
        let (private, public) = throwaway();
        let bytes = archive();
        let (addr, asked) = serving(bytes.clone(), Mode::Ranges);
        let scratch = Scratch::new("ranges");
        let build = listed(&private, &bytes);
        let mut d = Download::start(scratch.0.clone(), build.clone(), PLATFORM).unwrap();
        d.chunk = 1000;
        let (progress, result) = run(&mut d, &session(&addr), &[public]);
        assert_eq!(progress, [1000, 2000, 3000, 4000, 5000]);
        let mut checked = result.unwrap();
        let mut read = Vec::new();
        checked.file.read_to_end(&mut read).unwrap();
        assert_eq!(read, bytes, "the handle is at the start of the archive");
        assert_eq!(
            checked.path,
            scratch.0.join(format!("{}.part", build.sha256))
        );
        let asked = asked.lock().unwrap();
        assert_eq!(
            asked[0].0,
            "/api/client/files/bingle-3d-linux-x86_64.tar.gz"
        );
        assert_eq!(asked[0].1.as_deref(), Some("bytes=0-999"));
        assert_eq!(asked[4].1.as_deref(), Some("bytes=4000-4999"));
        assert_eq!(asked[0].2, Some(format!("\"{}\"", build.sha256)));
    }

    #[test]
    fn a_download_stopped_goes_on_from_where_it_was() {
        let (private, public) = throwaway();
        let bytes = archive();
        let (addr, asked) = serving(bytes.clone(), Mode::Ranges);
        let scratch = Scratch::new("resume");
        let build = listed(&private, &bytes);
        let s = session(&addr);
        let mut d = Download::start(scratch.0.clone(), build.clone(), PLATFORM).unwrap();
        d.chunk = 1000;
        d.step(&s, &[public]);
        d.step(&s, &[public]);
        drop(d);
        let mut d = Download::start(scratch.0.clone(), build, PLATFORM).unwrap();
        d.chunk = 1000;
        let (progress, result) = run(&mut d, &s, &[public]);
        assert_eq!(progress, [3000, 4000, 5000]);
        assert!(result.is_ok());
        assert_eq!(
            asked.lock().unwrap()[2].1.as_deref(),
            Some("bytes=2000-2999")
        );
    }

    #[test]
    fn starting_deletes_what_another_build_left() {
        let (private, _) = throwaway();
        let bytes = archive();
        let scratch = Scratch::new("tidy");
        let build = listed(&private, &bytes);
        fs::create_dir_all(scratch.0.join("old")).unwrap();
        fs::write(
            scratch.0.join(format!("{}.part", "a".repeat(64))),
            b"another",
        )
        .unwrap();
        fs::write(
            scratch.0.join(format!("{}.part", build.sha256)),
            &bytes[..10],
        )
        .unwrap();
        let d = Download::start(scratch.0.clone(), build, PLATFORM).unwrap();
        let left: Vec<_> = fs::read_dir(&scratch.0)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(left, [d.part()]);
        assert_eq!(d.have(), 10, "this build's own part is kept");
    }

    #[test]
    fn a_server_that_sends_it_whole() {
        let (private, public) = throwaway();
        let bytes = archive();
        let (addr, _) = serving(bytes.clone(), Mode::Whole);
        let scratch = Scratch::new("whole");
        // Half of it is here already, and the server sends the whole file anyway.
        let build = listed(&private, &bytes);
        fs::create_dir_all(&scratch.0).unwrap();
        fs::write(
            scratch.0.join(format!("{}.part", build.sha256)),
            b"not even the start",
        )
        .unwrap();
        let mut d = Download::start(scratch.0.clone(), build, PLATFORM).unwrap();
        let (progress, result) = run(&mut d, &session(&addr), &[public]);
        assert_eq!(progress, [5000]);
        assert!(result.is_ok());
    }

    /// The download ended refused, and its part is gone.
    fn not_checked(d: &Download, result: Result<Checked, Failure>, what: &str) {
        match result {
            Err(Failure::NotChecked(why)) => eprintln!("{what}: {why}"),
            other => panic!("{what}: {other:?}, want not checked"),
        }
        assert!(!d.part().exists(), "{what}: the part is left");
    }

    #[test]
    fn a_build_longer_than_listed_is_refused_and_deleted() {
        let (private, public) = throwaway();
        let bytes = archive();
        let mut longer = bytes.clone();
        longer.extend_from_slice(b"and more");
        let (addr, _) = serving(longer, Mode::Whole);
        let scratch = Scratch::new("longer");
        let mut d = Download::start(scratch.0.clone(), listed(&private, &bytes), PLATFORM).unwrap();
        let (_, result) = run(&mut d, &session(&addr), &[public]);
        not_checked(&d, result, "a longer file");
    }

    #[test]
    fn a_build_that_is_not_the_one_signed_is_refused_and_deleted() {
        let (private, public) = throwaway();
        let (stranger, _) = throwaway();
        let bytes = archive();
        let mut changed = bytes.clone();
        changed[4321] ^= 1;
        // The server has another file than the one listed and signed.
        let (addr, _) = serving(changed, Mode::Ranges);
        let scratch = Scratch::new("changed");
        let mut d = Download::start(scratch.0.clone(), listed(&private, &bytes), PLATFORM).unwrap();
        let (_, result) = run(&mut d, &session(&addr), &[public]);
        not_checked(&d, result, "a byte changed");

        // The right file, signed by a key the client does not hold.
        let (addr, _) = serving(bytes.clone(), Mode::Ranges);
        let scratch = Scratch::new("stranger");
        let mut d =
            Download::start(scratch.0.clone(), listed(&stranger, &bytes), PLATFORM).unwrap();
        let (_, result) = run(&mut d, &session(&addr), &[public]);
        not_checked(&d, result, "another key's signature");

        // The right file, its signature for another platform than the client's.
        let (addr, _) = serving(bytes.clone(), Mode::Ranges);
        let scratch = Scratch::new("platform");
        let mut d = Download::start(
            scratch.0.clone(),
            listed(&private, &bytes),
            "windows-x86_64",
        )
        .unwrap();
        let (_, result) = run(&mut d, &session(&addr), &[public]);
        not_checked(&d, result, "another platform's signature");

        // A part grown past the size on the disk.
        let scratch = Scratch::new("grown");
        let build = listed(&private, &bytes);
        fs::create_dir_all(&scratch.0).unwrap();
        fs::write(
            scratch.0.join(format!("{}.part", build.sha256)),
            [0u8; 5001],
        )
        .unwrap();
        let mut d = Download::start(scratch.0.clone(), build, PLATFORM).unwrap();
        let (_, result) = run(&mut d, &session("127.0.0.1:9"), &[public]);
        not_checked(&d, result, "a part longer than the build");
    }

    #[test]
    fn a_download_that_keeps_failing_stops_and_keeps_what_came() {
        let (private, public) = throwaway();
        let bytes = archive();
        let (addr, asked) = serving(bytes.clone(), Mode::StallAfter(2));
        let scratch = Scratch::new("stall");
        let mut d = Download::start(scratch.0.clone(), listed(&private, &bytes), PLATFORM).unwrap();
        d.chunk = 1000;
        let (progress, result) = run(&mut d, &session(&addr), &[public]);
        assert_eq!(progress, [1000, 2000, 2000, 2000]);
        match result {
            Err(Failure::NotDownloaded(why)) => assert!(why.starts_with("broken off"), "{why}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(d.have(), 2000, "what came is kept");
        assert_eq!(asked.lock().unwrap().len(), 2 + TRIES as usize);

        let (addr, _) = serving(bytes.clone(), Mode::Missing);
        let scratch = Scratch::new("missing");
        let mut d = Download::start(scratch.0.clone(), listed(&private, &bytes), PLATFORM).unwrap();
        let (_, result) = run(&mut d, &session(&addr), &[public]);
        assert!(
            matches!(result, Err(Failure::NotDownloaded(_))),
            "{result:?}"
        );
    }

    #[test]
    fn only_a_build_the_client_downloads_is_started() {
        let (private, _) = throwaway();
        let bytes = archive();
        let scratch = Scratch::new("start");
        let good = listed(&private, &bytes);
        for (what, build) in [
            (
                "a hash that climbs out",
                ClientBuild {
                    sha256: format!("../{}", &good.sha256[3..]),
                    ..good.clone()
                },
            ),
            (
                "an upper-case hash",
                ClientBuild {
                    sha256: good.sha256.to_uppercase(),
                    ..good.clone()
                },
            ),
            (
                "empty",
                ClientBuild {
                    size: 0,
                    ..good.clone()
                },
            ),
            (
                "over the size",
                ClientBuild {
                    size: MAX_SIZE + 1,
                    ..good.clone()
                },
            ),
        ] {
            assert!(
                Download::start(scratch.0.clone(), build, PLATFORM).is_err(),
                "{what}"
            );
        }
        assert!(!scratch.0.exists(), "nothing is made for a build refused");
    }

    #[test]
    fn the_check_reads_through_one_handle() {
        let (private, public) = throwaway();
        let bytes = archive();
        let scratch = Scratch::new("check");
        fs::create_dir_all(&scratch.0).unwrap();
        let path = scratch.0.join("a");
        fs::write(&path, &bytes).unwrap();
        let build = listed(&private, &bytes);
        let mut file = check(&path, &build, PLATFORM, &[public]).unwrap();
        let mut read = Vec::new();
        file.read_to_end(&mut read).unwrap();
        assert_eq!(read, bytes);
        fs::write(&path, &bytes[1..]).unwrap();
        assert!(
            check(&path, &build, PLATFORM, &[public]).is_err(),
            "a byte short"
        );
        assert!(check(&scratch.0.join("none"), &build, PLATFORM, &[public]).is_err());
    }
}
