//! Whether the server this client plays on offers it a newer build of itself to install (issue
//! #150). [`decide`] is the whole rule, a plain function: nothing is asked of the player, and
//! nothing is fetched, for a build the project did not sign.
//!
//! In order:
//!
//! 1. **This copy may be offered anything**: a release (a strict `MAJOR.MINOR.PATCH`, never `-dev`
//!    and never a debug build), on a platform installed by unpacking (Linux or Windows on
//!    x86_64, never the Steam Frame's aarch64), run as the program it ships as (not
//!    `bingle-3d.previous`, nor a copy renamed), connected to the server `config.toml` names
//!    (not a link's or a `--server` for one run), and started by a player as the only copy.
//! 2. **The build is this platform's and newer**: its version, by the same rule, is greater than
//!    the client's own, compared as numbers.
//! 3. **It is what a release is**: the archive's file name for this platform, and a size within
//!    [`MAX_SIZE`].
//! 4. **Its signature checks**, over its version, this client's own platform (never the
//!    listing's) and its SHA-256, with the keys the client accepts.
//!
//! Then it is offered: to install when the program's folder can be written, and otherwise only
//! said to be there.

use std::path::Path;

use crate::net::api::ClientBuild;
use crate::release_signature;

/// The largest archive the client will download for itself. A release's are about 150 MB, and
/// several hundred where a server bundles a private folder's looks with it: 256 MiB turned down
/// the first of those without a word, and a copy that refuses one stays behind for good.
pub const MAX_SIZE: u64 = 1 << 30;

/// The platform this build is, as release archives are named, where it is installed by
/// unpacking; None elsewhere (the Steam Frame's build is uploaded with its own tool).
pub const OWN_PLATFORM: Option<&str> = if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
    Some("linux-x86_64")
} else if cfg!(all(windows, target_arch = "x86_64")) {
    Some("windows-x86_64")
} else {
    None
};

/// The program's file name, as a release ships it.
pub const PROGRAM: &str = if cfg!(windows) {
    "bingle-3d.exe"
} else {
    "bingle-3d"
};

/// The archive a release has for `platform`: a zip for Windows, a gzipped tar elsewhere.
pub fn archive_name(platform: &str) -> String {
    if platform.starts_with("windows-") {
        format!("bingle-3d-{platform}.zip")
    } else {
        format!("bingle-3d-{platform}.tar.gz")
    }
}

/// A release's version: `MAJOR.MINOR.PATCH`, compared as numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    /// The version `text` is, by the rule a signed release's is written in: three numbers of at
    /// most nine digits, without leading zeros. None for anything else (`0.0.0-dev`, `1.2`).
    pub fn parse(text: &str) -> Option<Version> {
        if !release_signature::valid_version(text) {
            return None;
        }
        let mut n = text.split('.').map(|p| p.parse::<u32>().ok());
        Some(Version(n.next()??, n.next()??, n.next()??))
    }
}

/// What is known of this copy that decides whether it may be offered anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Here {
    /// The client's version (`CARGO_PKG_VERSION`).
    pub version: String,
    /// Built for release, not with debug assertions.
    pub release: bool,
    pub platform: Option<String>,
    /// The running program's file name.
    pub program: Option<String>,
    /// Connected to the server `config.toml` names.
    pub own_server: bool,
    /// A player's start, and the only copy running (the one holding the link channel).
    pub player_start: bool,
    /// The program's folder can be written.
    pub writable: bool,
}

impl Here {
    /// This copy as it runs now, given what only its caller knows.
    pub fn now(own_server: bool, player_start: bool) -> Here {
        let exe = std::env::current_exe().ok();
        let program = exe
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .map(str::to_string);
        let writable = exe.as_ref().and_then(|p| p.parent()).is_some_and(can_write);
        Here {
            version: env!("CARGO_PKG_VERSION").to_string(),
            release: !cfg!(debug_assertions),
            platform: OWN_PLATFORM.map(str::to_string),
            program,
            own_server,
            player_start,
            writable,
        }
    }
}

/// Whether a file can be made in `folder`, by making one and removing it. A system folder, a
/// read-only disk, or a path that is not a folder cannot.
pub fn can_write(folder: &Path) -> bool {
    let probe = folder.join(format!(".bingle-3d-write-probe-{}", std::process::id()));
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(file) => {
            drop(file);
            std::fs::remove_file(&probe).is_ok()
        }
        Err(_) => false,
    }
}

/// What the player is offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offer {
    /// Nothing: this copy may not update, or nothing newer is signed for it.
    Nothing,
    /// The build, to download and install.
    Install(ClientBuild),
    /// The build, to be told of: the program's folder cannot be written.
    Elsewhere(ClientBuild),
}

/// The base64 of a signature, as `GET /api/client` gives it: the `.sig` file without its LF.
const SIGNATURE_CHARS: usize = release_signature::SIGNATURE_FILE_LEN - 1;

/// What `builds` (a server's `GET /api/client`) offers this copy, `here`, checked with `keys`.
#[cfg(test)]
pub fn decide(here: &Here, builds: &[ClientBuild], keys: &[[u8; 32]]) -> Offer {
    weigh(here, builds, keys).unwrap_or(Offer::Nothing)
}

/// [`decide`], with why nothing is offered: for the log, since the player is told nothing then.
pub fn weigh(here: &Here, builds: &[ClientBuild], keys: &[[u8; 32]]) -> Result<Offer, String> {
    let Some(own) = Version::parse(&here.version) else {
        return Err(format!("{} is not a release", here.version));
    };
    let Some(platform) = here.platform.as_deref() else {
        return Err("this platform updates otherwise".into());
    };
    if !here.release
        || here.program.as_deref() != Some(PROGRAM)
        || !here.own_server
        || !here.player_start
    {
        return Err("this copy is not one that updates itself".into());
    }
    let Some(build) = builds.iter().find(|b| b.platform == platform) else {
        return Err(format!("no build for {platform}"));
    };
    if Version::parse(&build.version).is_none_or(|v| v <= own) {
        return Err(format!("{} is not newer", build.version));
    }
    if build.file != archive_name(platform) {
        return Err(format!("{} is not a release's archive", build.file));
    }
    if build.size == 0 || build.size > MAX_SIZE {
        return Err(format!(
            "{} is {} bytes, past the {MAX_SIZE} a build may have",
            build.version, build.size
        ));
    }
    if !signature_checks(build, platform, keys) {
        return Err(format!("{}'s signature does not check", build.version));
    }
    Ok(if here.writable {
        Offer::Install(build.clone())
    } else {
        Offer::Elsewhere(build.clone())
    })
}

/// Whether `build`'s signature is the project's, over its version, `platform` (the client's
/// own, never the listing's) and its SHA-256. The listing's 88 characters are given back the
/// LF a `.sig` file ends with, so the file's own rule still holds them to exactly 89 bytes.
pub fn signature_checks(build: &ClientBuild, platform: &str, keys: &[[u8; 32]]) -> bool {
    let Some(signature) = build
        .signature
        .as_deref()
        .filter(|s| s.len() == SIGNATURE_CHARS)
    else {
        return false;
    };
    let file = format!("{signature}\n");
    release_signature::verify(
        keys,
        &build.version,
        platform,
        &build.sha256,
        file.as_bytes(),
    )
    .is_ok()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ring::rand::SystemRandom;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    const HASH: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
    const PLATFORM: &str = "linux-x86_64";

    pub(crate) fn throwaway() -> (Vec<u8>, [u8; 32]) {
        let doc = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        let pair = Ed25519KeyPair::from_pkcs8(doc.as_ref()).unwrap();
        (
            doc.as_ref().to_vec(),
            pair.public_key().as_ref().try_into().unwrap(),
        )
    }

    /// The signature `GET /api/client` would give: the `.sig` file without its LF.
    pub(crate) fn signature(key: &[u8], version: &str, platform: &str, sha256: &str) -> String {
        let text = release_signature::signed_text(version, platform, sha256).unwrap();
        let sig = release_signature::sign(key, &text).unwrap();
        release_signature::signature_file(&sig)
            .trim_end_matches('\n')
            .to_string()
    }

    fn here() -> Here {
        Here {
            version: "0.0.19".into(),
            release: true,
            platform: Some(PLATFORM.into()),
            program: Some(PROGRAM.into()),
            own_server: true,
            player_start: true,
            writable: true,
        }
    }

    fn build(key: &[u8], version: &str) -> ClientBuild {
        ClientBuild {
            platform: PLATFORM.into(),
            version: version.into(),
            file: archive_name(PLATFORM),
            size: 60_000_000,
            sha256: HASH.into(),
            signature: Some(signature(key, version, PLATFORM, HASH)),
        }
    }

    #[test]
    fn versions_are_compared_as_numbers() {
        assert_eq!(Version::parse("0.0.19"), Some(Version(0, 0, 19)));
        assert!(Version::parse("0.0.10") > Version::parse("0.0.9"));
        assert!(Version::parse("1.0.0") > Version::parse("0.99.99"));
        for bad in [
            "0.0.0-dev",
            "0.0",
            "0.0.1.2",
            "01.0.0",
            "v0.0.1",
            "",
            "0.0.1 ",
            "1234567890.0.0",
        ] {
            assert_eq!(Version::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_newer_signed_build_is_offered() {
        let (private, public) = throwaway();
        let b = build(&private, "0.0.20");
        assert_eq!(
            decide(&here(), std::slice::from_ref(&b), &[public]),
            Offer::Install(b.clone())
        );
        // Numbers, not text: 0.0.100 is newer than 0.0.20.
        let mut newer = here();
        newer.version = "0.0.9".into();
        let b10 = build(&private, "0.0.10");
        assert_eq!(
            decide(&newer, std::slice::from_ref(&b10), &[public]),
            Offer::Install(b10)
        );
        // Another platform's build beside it does not matter.
        let other = ClientBuild {
            platform: "windows-x86_64".into(),
            file: archive_name("windows-x86_64"),
            ..b.clone()
        };
        assert_eq!(
            decide(&here(), &[other, b.clone()], &[public]),
            Offer::Install(b)
        );
    }

    #[test]
    fn a_large_build_is_offered_and_one_past_the_cap_says_why() {
        let (private, public) = throwaway();
        // 0.0.98's Linux archive, with a private folder's looks in it: once turned down.
        let large = ClientBuild {
            size: 373_417_871,
            ..build(&private, "0.0.20")
        };
        assert_eq!(
            decide(&here(), std::slice::from_ref(&large), &[public]),
            Offer::Install(large.clone())
        );
        let past = ClientBuild {
            size: MAX_SIZE + 1,
            ..large
        };
        let why = weigh(&here(), &[past], &[public]).unwrap_err();
        assert!(why.contains("past the"), "{why}");
    }

    #[test]
    fn an_equal_or_older_build_is_not() {
        let (private, public) = throwaway();
        for v in ["0.0.19", "0.0.18", "0.0.2"] {
            assert_eq!(
                decide(&here(), &[build(&private, v)], &[public]),
                Offer::Nothing,
                "{v}"
            );
        }
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_told_not_offered_an_install() {
        let (private, public) = throwaway();
        let b = build(&private, "0.0.20");
        let here = Here {
            writable: false,
            ..here()
        };
        assert_eq!(
            decide(&here, std::slice::from_ref(&b), &[public]),
            Offer::Elsewhere(b)
        );
    }

    #[test]
    fn this_copy_may_be_offered_nothing() {
        let (private, public) = throwaway();
        let b = build(&private, "0.0.20");
        type Change = fn(&mut Here);
        let cases: [(&str, Change); 8] = [
            ("a build from the source", |h| {
                h.version = "0.0.0-dev".into()
            }),
            ("a debug build", |h| h.release = false),
            ("a platform not installed by unpacking", |h| {
                h.platform = None
            }),
            ("the old program kept", |h| {
                h.program = Some("bingle-3d.previous".into())
            }),
            ("a program renamed", |h| h.program = Some("game".into())),
            ("a link's server, or --server", |h| h.own_server = false),
            ("a script's start, or a second copy", |h| {
                h.player_start = false
            }),
            ("no program name at all", |h| h.program = None),
        ];
        for (what, change) in cases {
            let mut h = here();
            change(&mut h);
            assert_eq!(
                decide(&h, std::slice::from_ref(&b), &[public]),
                Offer::Nothing,
                "{what}"
            );
        }
    }

    #[test]
    fn a_build_whose_signature_does_not_check_is_not_offered() {
        let (private, public) = throwaway();
        let (stranger, _) = throwaway();
        let good = build(&private, "0.0.20");
        let cases: Vec<(&str, ClientBuild)> = vec![
            (
                "no signature",
                ClientBuild {
                    signature: None,
                    ..good.clone()
                },
            ),
            ("another key's", build(&stranger, "0.0.20")),
            (
                "another version's",
                ClientBuild {
                    signature: Some(signature(&private, "0.0.21", PLATFORM, HASH)),
                    ..good.clone()
                },
            ),
            (
                "an older version's, listed as newer",
                ClientBuild {
                    signature: Some(signature(&private, "0.0.18", PLATFORM, HASH)),
                    ..good.clone()
                },
            ),
            (
                "another platform's",
                ClientBuild {
                    signature: Some(signature(&private, "0.0.20", "windows-x86_64", HASH)),
                    ..good.clone()
                },
            ),
            (
                "another archive's",
                ClientBuild {
                    sha256: "0".repeat(64),
                    ..good.clone()
                },
            ),
            (
                "with its LF",
                ClientBuild {
                    signature: good.signature.clone().map(|s| s + "\n"),
                    ..good.clone()
                },
            ),
            (
                "short by one",
                ClientBuild {
                    signature: good.signature.clone().map(|s| s[1..].to_string()),
                    ..good.clone()
                },
            ),
            (
                "not base64",
                ClientBuild {
                    signature: Some("!".repeat(SIGNATURE_CHARS)),
                    ..good.clone()
                },
            ),
        ];
        for (what, b) in cases {
            assert_eq!(decide(&here(), &[b], &[public]), Offer::Nothing, "{what}");
        }
        // A build signed for another platform and listed as one, to a client of this one.
        let mut windows_here = here();
        windows_here.platform = Some("windows-x86_64".into());
        let listed = ClientBuild {
            platform: "windows-x86_64".into(),
            file: archive_name("windows-x86_64"),
            ..good.clone()
        };
        assert_eq!(decide(&windows_here, &[listed], &[public]), Offer::Nothing);
    }

    #[test]
    fn a_build_that_is_not_what_a_release_is_is_not_offered() {
        let (private, public) = throwaway();
        let good = build(&private, "0.0.20");
        let cases: Vec<(&str, ClientBuild)> = vec![
            (
                "over the size",
                ClientBuild {
                    size: MAX_SIZE + 1,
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
                "another file",
                ClientBuild {
                    file: "bingle-3d-linux-x86_64.zip".into(),
                    ..good.clone()
                },
            ),
            (
                "a path",
                ClientBuild {
                    file: format!("../{}", good.file),
                    ..good.clone()
                },
            ),
            (
                "a version that is not one",
                ClientBuild {
                    version: "0.0.20-rc1".into(),
                    ..good.clone()
                },
            ),
            (
                "for another platform alone",
                ClientBuild {
                    platform: "steam-frame".into(),
                    ..good.clone()
                },
            ),
        ];
        for (what, b) in cases {
            assert_eq!(decide(&here(), &[b], &[public]), Offer::Nothing, "{what}");
        }
        assert_eq!(
            decide(&here(), &[], &[public]),
            Offer::Nothing,
            "nothing listed"
        );
    }

    #[test]
    fn archive_names() {
        assert_eq!(
            archive_name("linux-x86_64"),
            "bingle-3d-linux-x86_64.tar.gz"
        );
        assert_eq!(
            archive_name("windows-x86_64"),
            "bingle-3d-windows-x86_64.zip"
        );
    }

    #[test]
    fn a_folder_that_can_or_cannot_be_written() {
        let dir = std::env::temp_dir().join(format!("bingle-3d-offer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(can_write(&dir));
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            0,
            "the probe is removed"
        );
        let file = dir.join("a-file");
        std::fs::write(&file, b"").unwrap();
        assert!(!can_write(&file.join("under")), "a path under a file");
        assert!(
            !can_write(&dir.join("missing")),
            "a folder that is not there"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let locked = dir.join("locked");
            std::fs::create_dir(&locked).unwrap();
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o555)).unwrap();
            // Root writes anywhere: the case says nothing there.
            let root = std::fs::write(locked.join("x"), b"").is_ok();
            if !root {
                assert!(!can_write(&locked), "a folder of mode 0555");
            }
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn this_copy_as_it_runs() {
        let h = Here::now(true, true);
        assert_eq!(h.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(h.platform.as_deref(), OWN_PLATFORM);
        assert!(h.program.is_some());
        // A test binary is never a release's program, so nothing is ever offered to it.
        let (private, public) = throwaway();
        assert_eq!(
            decide(&h, &[build(&private, "999.0.0")], &[public]),
            Offer::Nothing
        );
    }
}
