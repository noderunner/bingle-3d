//! The version a merge into main is released as (`scripts/release-version.sh`), its writing
//! into the build's Cargo.toml and Cargo.lock (`scripts/release-stamp.sh`): docs/plan.md,
//! decision 11; and whether its release is GitHub's latest (`scripts/release-latest.sh`). Run on Unix only, where `bash` is the shell the release workflow runs them in
//! (on Windows a process asking for `bash` may be given WSL's).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// A scratch folder of this test's own.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bingle-3d-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// What release-version.sh prints for a Cargo.toml saying `version`, given these tags; or
/// `Err` with what it said, refusing.
fn next(version: &str, tags: &[&str]) -> Result<String, String> {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let dir = scratch(&format!(
        "release-version-{}",
        COUNT.fetch_add(1, Ordering::Relaxed)
    ));
    let toml = dir.join("Cargo.toml");
    std::fs::write(
        &toml,
        format!("[package]\nname = \"x\"\nversion = \"{version}\"\n"),
    )
    .unwrap();
    let said = run_version(&toml, &tags.join("\n"));
    let _ = std::fs::remove_dir_all(&dir);
    said
}

fn run_version(toml: &Path, input: &str) -> Result<String, String> {
    let mut child = Command::new("bash")
        .arg(root().join("scripts/release-version.sh"))
        .arg(toml)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    if out.status.success() {
        Ok(String::from_utf8(out.stdout).unwrap().trim().to_string())
    } else {
        Err(String::from_utf8(out.stderr).unwrap())
    }
}

#[test]
fn a_merge_is_the_next_patch_of_the_newest_release() {
    assert_eq!(next("0.0.0-dev", &["v0.0.1", "v0.0.2"]).unwrap(), "0.0.3");
    // By number, not by the tags' order or as text.
    assert_eq!(
        next("0.0.0-dev", &["v0.0.10", "v0.0.9", "v0.0.2"]).unwrap(),
        "0.0.11"
    );
    // Lines that are not a release's tag are passed over.
    assert_eq!(
        next(
            "0.0.0-dev",
            &["v0.0.4", "v0.0.x", "w0.0.9", "v0.0.7-rc", ""]
        )
        .unwrap(),
        "0.0.5"
    );
}

#[test]
fn a_minor_or_major_raised_by_hand_starts_at_patch_zero() {
    assert_eq!(next("0.1.0-dev", &["v0.0.1", "v0.0.2"]).unwrap(), "0.1.0");
    assert_eq!(next("1.0.0-dev", &["v0.4.7"]).unwrap(), "1.0.0");
    assert_eq!(next("0.1.0-dev", &["v0.0.9", "v0.1.0"]).unwrap(), "0.1.1");
    assert_eq!(next("0.0.0-dev", &[]).unwrap(), "0.0.0");
}

#[test]
fn a_version_below_a_release_or_not_dev_is_refused() {
    let below = next("0.0.0-dev", &["v0.0.3", "v0.1.0"]).unwrap_err();
    assert!(below.contains("below the release v0.1.0"), "{below}");
    assert!(next("1.2.0-dev", &["v2.0.0"]).is_err());
    let released = next("0.0.3", &["v0.0.2"]).unwrap_err();
    assert!(released.contains("MAJOR.MINOR.0-dev"), "{released}");
    assert!(next("0.0.4-dev", &[]).is_err(), "the patch is the script's");
}

#[test]
fn cargo_toml_is_a_dev_version_the_script_reads() {
    assert_eq!(env!("CARGO_PKG_VERSION_PATCH"), "0");
    assert_eq!(env!("CARGO_PKG_VERSION_PRE"), "dev");
    let major_minor = concat!(
        env!("CARGO_PKG_VERSION_MAJOR"),
        ".",
        env!("CARGO_PKG_VERSION_MINOR")
    );
    assert_eq!(
        run_version(&root().join("Cargo.toml"), "").unwrap(),
        format!("{major_minor}.0")
    );
}

#[test]
fn the_stamp_writes_the_version_into_cargo_toml_and_cargo_lock_alone() {
    let dir = scratch("release-stamp");
    for file in ["Cargo.toml", "Cargo.lock"] {
        std::fs::copy(root().join(file), dir.join(file)).unwrap();
    }
    let status = Command::new("bash")
        .arg(root().join("scripts/release-stamp.sh"))
        .args(["12.34.56"])
        .arg(&dir)
        .status()
        .unwrap();
    assert!(status.success());
    for file in ["Cargo.toml", "Cargo.lock"] {
        let before = std::fs::read_to_string(root().join(file)).unwrap();
        let after = std::fs::read_to_string(dir.join(file)).unwrap();
        let changed: Vec<_> = before
            .lines()
            .zip(after.lines())
            .filter(|(b, a)| b != a)
            .collect();
        assert_eq!(before.lines().count(), after.lines().count(), "{file}");
        assert_eq!(
            changed,
            [(
                concat!("version = \"", env!("CARGO_PKG_VERSION"), "\""),
                "version = \"12.34.56\""
            )],
            "{file}"
        );
    }

    let refused = Command::new("bash")
        .arg(root().join("scripts/release-stamp.sh"))
        .args(["0.0.3-dev"])
        .arg(&dir)
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(!refused.success(), "not a release's version");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The flag release-latest.sh prints for the release of `version`, the latest now being `latest`.
fn latest_flag(version: &str, latest: &str) -> String {
    let out = Command::new("bash")
        .arg(root().join("scripts/release-latest.sh"))
        .args([version, latest])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

#[test]
fn an_older_release_published_last_is_not_the_latest() {
    // Three merges close together, v0.0.120 to v0.0.122: the newest finished first.
    assert_eq!(latest_flag("0.0.120", "v0.0.122"), "--latest=false");
    assert_eq!(latest_flag("0.0.121", "v0.0.122"), "--latest=false");
    // By number, not as text.
    assert_eq!(latest_flag("0.0.9", "v0.0.10"), "--latest=false");
    assert_eq!(latest_flag("0.0.10", "v0.0.9"), "--latest");
    assert_eq!(latest_flag("0.1.0", "v0.0.122"), "--latest");
    // Its own tag already latest, or no release yet.
    assert_eq!(latest_flag("0.0.122", "v0.0.122"), "--latest");
    assert_eq!(latest_flag("0.0.0", ""), "--latest");
}
