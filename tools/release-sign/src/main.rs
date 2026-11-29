//! Signs the archives of a release, and checks that they are signed (docs/releases.md).
//!
//! ```text
//! release-sign sign   <version> <archive>...   writes <archive>.sig for each
//! release-sign verify <version> <archive>...   checks each <archive>.sig
//! ```
//!
//! `sign` reads the private key (a PEM, PKCS#8) from the environment variable
//! `RELEASE_SIGNING_KEY`, which the workflow gives that one step; it is never an argument and
//! is never printed. After signing an archive it checks the signature against the keys the
//! client accepts, so a key that is not one of them, or a mistake, fails the release. `verify`
//! needs no secret. The platform is read from the archive's name
//! (`bingle-3d-<platform>.zip` or `.tar.gz`). Anything wrong exits with 1, and what is printed
//! names a file and a reason, never a key.

#[path = "../../../src/release_signature.rs"]
#[allow(dead_code)]
mod release_signature;

use release_signature as rs;
use std::fs::File;
use std::path::Path;
use std::process::ExitCode;

/// The variable that holds the private key's PEM.
const KEY_VARIABLE: &str = "RELEASE_SIGNING_KEY";

fn platform_of(archive: &Path) -> Result<String, String> {
    let name = archive
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("an archive with no name")?;
    name.strip_prefix("bingle-3d-")
        .and_then(|rest| {
            rest.strip_suffix(".tar.gz")
                .or_else(|| rest.strip_suffix(".zip"))
        })
        .map(str::to_string)
        .ok_or_else(|| format!("{name}: not bingle-3d-<platform>.zip or .tar.gz"))
}

fn sig_path(archive: &Path) -> std::path::PathBuf {
    let mut name = archive.as_os_str().to_owned();
    name.push(".sig");
    name.into()
}

fn hash_of(archive: &Path) -> Result<String, String> {
    let file = File::open(archive).map_err(|e| format!("{}: {e}", archive.display()))?;
    rs::sha256_hex_of(file).map_err(|e| format!("{}: {e}", archive.display()))
}

/// Writes `<archive>.sig` and checks it against `keys`.
fn sign(pkcs8: &[u8], keys: &[[u8; 32]], version: &str, archive: &Path) -> Result<(), String> {
    let platform = platform_of(archive)?;
    let hash = hash_of(archive)?;
    let text = rs::signed_text(version, &platform, &hash).map_err(|e| e.to_string())?;
    let sig = rs::sign(pkcs8, &text).map_err(|e| format!("the signing key: {e}"))?;
    let file = rs::signature_file(&sig);
    rs::verify(keys, version, &platform, &hash, file.as_bytes()).map_err(|e| {
        format!(
            "{}: {e} (is the secret the key committed in the source?)",
            archive.display()
        )
    })?;
    std::fs::write(sig_path(archive), file).map_err(|e| format!("{}: {e}", archive.display()))
}

/// Checks `<archive>.sig` against `keys`.
fn verify(keys: &[[u8; 32]], version: &str, archive: &Path) -> Result<(), String> {
    let platform = platform_of(archive)?;
    let hash = hash_of(archive)?;
    let sig =
        std::fs::read(sig_path(archive)).map_err(|e| format!("{}.sig: {e}", archive.display()))?;
    rs::verify(keys, version, &platform, &hash, &sig)
        .map_err(|e| format!("{}: {e}", archive.display()))
}

fn run(args: &[String], secret: Option<String>, keys: &[[u8; 32]]) -> Result<Vec<String>, String> {
    let [command, version, archives @ ..] = args else {
        return Err("usage: release-sign sign|verify <version> <archive>...".into());
    };
    if archives.is_empty() {
        return Err("no archives given".into());
    }
    let pkcs8 = match command.as_str() {
        "sign" => {
            let pem = secret
                .filter(|s| !s.trim().is_empty())
                .ok_or(format!("{KEY_VARIABLE} is not set"))?;
            Some(rs::private_key_from_pem(&pem).map_err(|e| format!("{KEY_VARIABLE}: {e}"))?)
        }
        "verify" => None,
        _ => return Err(format!("unknown command {command}")),
    };
    let mut done = Vec::new();
    for archive in archives {
        let archive = Path::new(archive);
        match &pkcs8 {
            Some(key) => sign(key, keys, version, archive)?,
            None => verify(keys, version, archive)?,
        }
        done.push(archive.display().to_string());
    }
    Ok(done)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let verb = if args.first().is_some_and(|c| c == "sign") {
        "signed"
    } else {
        "good"
    };
    match run(
        &args,
        std::env::var(KEY_VARIABLE).ok(),
        &rs::accepted_keys(),
    ) {
        Ok(done) => {
            for archive in done {
                println!("{verb}: {archive}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("release-sign: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::rand::SystemRandom;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    struct Scratch(std::path::PathBuf);
    impl Scratch {
        fn new(tag: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!(
                "bingle-3d-test-release-sign-{tag}-{}",
                std::process::id()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A key pair for one test: the private key as the PEM the workflow's secret holds, and
    /// the public key.
    fn throwaway() -> (String, [u8; 32]) {
        let doc = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        let public = Ed25519KeyPair::from_pkcs8(doc.as_ref())
            .unwrap()
            .public_key()
            .as_ref()
            .try_into()
            .unwrap();
        (pem_of(doc.as_ref()), public)
    }

    fn pem_of(der: &[u8]) -> String {
        format!(
            "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
            rs::base64_encode(der)
        )
    }

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn signs_what_the_clients_check_accepts_and_verify_agrees() {
        let dir = Scratch::new("sign");
        let (pem, public) = throwaway();
        let zip = dir.0.join("bingle-3d-windows-x86_64.zip");
        let tgz = dir.0.join("bingle-3d-steam-frame.tar.gz");
        std::fs::write(&zip, b"a zip").unwrap();
        std::fs::write(&tgz, b"a tarball").unwrap();
        let (z, t) = (zip.to_str().unwrap(), tgz.to_str().unwrap());

        let done = run(&args(&["sign", "0.0.7", z, t]), Some(pem), &[public]).unwrap();
        assert_eq!(done.len(), 2);

        // The files are what the docs say, and the client's own check takes them.
        let sig = std::fs::read(sig_path(&zip)).unwrap();
        assert_eq!(sig.len(), rs::SIGNATURE_FILE_LEN);
        rs::verify(
            &[public],
            "0.0.7",
            "windows-x86_64",
            &rs::sha256_hex(b"a zip"),
            &sig,
        )
        .unwrap();
        let sig = std::fs::read(sig_path(&tgz)).unwrap();
        rs::verify(
            &[public],
            "0.0.7",
            "steam-frame",
            &rs::sha256_hex(b"a tarball"),
            &sig,
        )
        .unwrap();

        run(&args(&["verify", "0.0.7", z, t]), None, &[public]).unwrap();
        // Another version, another key, or a changed archive fails the check.
        assert!(run(&args(&["verify", "0.0.8", z]), None, &[public]).is_err());
        assert!(run(&args(&["verify", "0.0.7", z]), None, &[throwaway().1]).is_err());
        std::fs::write(&zip, b"a zap").unwrap();
        assert!(run(&args(&["verify", "0.0.7", z]), None, &[public]).is_err());
        // A missing .sig fails, so an archive left unsigned stops the release.
        std::fs::remove_file(sig_path(&tgz)).unwrap();
        assert!(run(&args(&["verify", "0.0.7", t]), None, &[public]).is_err());
    }

    #[test]
    fn a_missing_empty_or_foreign_secret_signs_nothing() {
        let dir = Scratch::new("secret");
        let (pem, _) = throwaway();
        let (_, other) = throwaway();
        let tgz = dir.0.join("bingle-3d-linux-x86_64.tar.gz");
        std::fs::write(&tgz, b"x").unwrap();
        let t = tgz.to_str().unwrap();
        for secret in [
            None,
            Some(String::new()),
            Some("  \n".into()),
            Some("junk".into()),
        ] {
            assert!(run(&args(&["sign", "0.0.1", t]), secret, &[other]).is_err());
        }
        // A key that is not one the client accepts: signed, then refused by the check.
        let err = run(&args(&["sign", "0.0.1", t]), Some(pem), &[other]).unwrap_err();
        assert!(err.contains("no accepted key"), "{err}");
        assert!(!sig_path(&tgz).exists());
    }

    #[test]
    fn the_error_never_carries_the_key() {
        let (pem, public) = throwaway();
        let body: String = pem.lines().nth(1).unwrap().to_string();
        for bad in [
            pem.replace("PRIVATE", "PUBLIC"),
            pem[..40].to_string(),
            pem.replace('\n', " "),
        ] {
            let err = run(
                &args(&["sign", "0.0.1", "bingle-3d-p.zip"]),
                Some(bad),
                &[public],
            )
            .unwrap_err();
            assert!(!err.contains(&body[..20]), "{err}");
        }
    }

    #[test]
    fn archive_names_give_the_platform() {
        assert_eq!(
            platform_of(Path::new("d/bingle-3d-linux-x86_64.tar.gz")).unwrap(),
            "linux-x86_64"
        );
        assert_eq!(
            platform_of(Path::new("bingle-3d-windows-x86_64.zip")).unwrap(),
            "windows-x86_64"
        );
        for bad in [
            "release.json",
            "bingle-3d-.zip.sig",
            "other-linux.zip",
            "bingle-3d-x.tgz",
        ] {
            assert!(platform_of(Path::new(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn bad_use_is_refused() {
        let (_, public) = throwaway();
        for a in [
            &[][..],
            &["sign"],
            &["sign", "0.0.1"],
            &["frob", "0.0.1", "a"],
        ] {
            assert!(run(&args(a), None, &[public]).is_err());
        }
    }
}
