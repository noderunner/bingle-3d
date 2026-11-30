//! Signed releases: what is signed, how a signature is written down, and the check that a build
//! is the project's own (docs/plan.md, decision 17; docs/releases.md says it for people).
//!
//! The release workflow signs each archive with `tools/release-sign`, which includes this very
//! file, so the text that is signed and the check cannot drift apart. The file therefore uses
//! nothing but `std` and `ring`. The client's update (`update::offer`, `update::download`) checks
//! with it; signing is the tool's alone.
//!
//! **The signed text** binds a format line, the version, the platform and the archive's SHA-256,
//! as four lines each ended by a single LF (`\n`), in this order, in ASCII:
//!
//! ```text
//! bingle-3d release 1
//! version: 0.0.3
//! platform: linux-x86_64
//! sha256: <64 lowercase hex digits>
//! ```
//!
//! The version is `MAJOR.MINOR.PATCH` in digits (the release's tag without its `v`, as
//! `release.json` writes it), the platform is the one in the archive's name
//! (`bingle-3d-<platform>.zip` or `.tar.gz`). The signature is Ed25519 over those bytes.
//!
//! **A `<archive>.sig` file** is the 64-byte signature in standard base64 (RFC 4648, with `=`
//! padding: 88 characters) and one LF: 89 bytes of plain text, nothing else.

use ring::{digest, signature};
use std::io::Read;

/// The first line of the signed text. A change to the text raises the number, so a signature
/// made for one form is never taken for another.
pub const FORMAT_LINE: &str = "bingle-3d release 1";

/// The size of a `.sig` file: 88 characters of base64 and one LF.
pub const SIGNATURE_FILE_LEN: usize = 89;

/// The keys a client accepts, each a public key as a PEM (what `openssl pkey -pubout` writes),
/// the project's first. A key is added here in a release before the one it replaces is taken
/// away (docs/releases.md says how, and what to do if a key is lost).
pub const ACCEPTED_KEY_PEMS: &[&str] = &["-----BEGIN PUBLIC KEY-----\n\
MCowBQYDK2VwAyEAWvYiEuaPokEf3nWnCHoAEnWuxLSjQ70rDBoMTmikOiA=\n\
-----END PUBLIC KEY-----\n"];

/// Why a key, a signature or a check was refused. Never carries the bytes it was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The version is not `MAJOR.MINOR.PATCH` in digits.
    Version,
    /// The platform is not made of `a-z`, `0-9`, `-` and `_`.
    Platform,
    /// The hash is not 64 lowercase hex digits.
    Hash,
    /// A PEM that is not the form expected, or its base64 is not canonical.
    Pem,
    /// A key that is not an Ed25519 key in the form expected.
    Key,
    /// A `.sig` file that is not exactly a 64-byte signature as base64 and one LF.
    SignatureFile,
    /// No accepted key made this signature for this text.
    NotSigned,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Error::Version => "the version is not MAJOR.MINOR.PATCH",
            Error::Platform => "the platform is not made of a-z, 0-9, - and _",
            Error::Hash => "the hash is not 64 lowercase hex digits",
            Error::Pem => "not a PEM of the form expected",
            Error::Key => "not an Ed25519 key of the form expected",
            Error::SignatureFile => "not a signature file (base64 of 64 bytes and one newline)",
            Error::NotSigned => "no accepted key signed this build",
        })
    }
}

impl std::error::Error for Error {}

/// Whether `v` is a version as a release's is written: `MAJOR.MINOR.PATCH`, each at most nine
/// digits with no leading zero.
pub fn valid_version(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.len() <= 9
                && p.bytes().all(|b| b.is_ascii_digit())
                && (*p == "0" || !p.starts_with('0'))
        })
}

fn valid_platform(p: &str) -> bool {
    !p.is_empty()
        && p.len() <= 64
        && p.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
        && !p.starts_with('-')
        && !p.ends_with('-')
}

fn valid_hash(h: &str) -> bool {
    h.len() == 64 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The text that is signed for an archive: `sha256` is the archive's SHA-256 as 64 lowercase
/// hex digits, as Bingle's `GET /api/client` gives it.
pub fn signed_text(version: &str, platform: &str, sha256: &str) -> Result<String, Error> {
    if !valid_version(version) {
        return Err(Error::Version);
    }
    if !valid_platform(platform) {
        return Err(Error::Platform);
    }
    if !valid_hash(sha256) {
        return Err(Error::Hash);
    }
    Ok(format!(
        "{FORMAT_LINE}\nversion: {version}\nplatform: {platform}\nsha256: {sha256}\n"
    ))
}

/// The SHA-256 of `bytes` as 64 lowercase hex digits.
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(digest::digest(&digest::SHA256, bytes).as_ref())
}

/// The SHA-256 of what `reader` holds, read in pieces, as 64 lowercase hex digits.
pub fn sha256_hex_of(mut reader: impl Read) -> std::io::Result<String> {
    let mut ctx = digest::Context::new(&digest::SHA256);
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            return Ok(hex(ctx.finish().as_ref()));
        }
        ctx.update(&buf[..n]);
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64 with padding.
pub fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Standard base64 with padding, and nothing else: the one that `base64_encode` would write for
/// what it returns (so no stray bits, no whitespace, no other alphabet).
fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for quad in bytes.chunks(4) {
        let mut n = 0u32;
        let mut digits = 0;
        for &c in quad {
            n <<= 6;
            if c != b'=' {
                n |= B64.iter().position(|&b| b == c)? as u32;
                digits += 1;
            } else if digits < 2 {
                return None;
            }
        }
        out.extend_from_slice(&n.to_be_bytes()[1..][..digits * 6 / 8]);
    }
    (base64_encode(&out) == text).then_some(out)
}

/// The DER bytes inside a PEM of the given label: the lines between the two markers, joined.
fn pem_body(pem: &str, label: &str) -> Result<Vec<u8>, Error> {
    let mut lines = pem.lines().map(str::trim_end);
    if lines.next() != Some(&format!("-----BEGIN {label}-----")) {
        return Err(Error::Pem);
    }
    let mut body = String::new();
    loop {
        match lines.next() {
            Some(l) if l == format!("-----END {label}-----") => break,
            Some(l) => body.push_str(l),
            None => return Err(Error::Pem),
        }
    }
    // Nothing may follow the end marker, but blank lines.
    if lines.any(|l| !l.is_empty()) {
        return Err(Error::Pem);
    }
    base64_decode(&body).ok_or(Error::Pem)
}

/// What an Ed25519 SubjectPublicKeyInfo starts with (RFC 8410): a 44-byte sequence holding the
/// algorithm identifier 1.3.101.112 and a 33-byte bit string, whose first byte is the number of
/// unused bits (0). The 32 bytes of the key follow.
const SPKI_PREFIX: [u8; 12] = [
    0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
];

/// The 32 raw bytes of the Ed25519 public key a PEM holds (`-----BEGIN PUBLIC KEY-----`).
pub fn public_key_from_pem(pem: &str) -> Result<[u8; 32], Error> {
    let der = pem_body(pem, "PUBLIC KEY")?;
    if der.len() != SPKI_PREFIX.len() + 32 || der[..SPKI_PREFIX.len()] != SPKI_PREFIX {
        return Err(Error::Key);
    }
    der[SPKI_PREFIX.len()..].try_into().map_err(|_| Error::Key)
}

/// The keys the client accepts, parsed from [`ACCEPTED_KEY_PEMS`]. A test holds every one of
/// them to parsing; one that did not would be left out here, and so accept nothing.
pub fn accepted_keys() -> Vec<[u8; 32]> {
    ACCEPTED_KEY_PEMS
        .iter()
        .filter_map(|pem| public_key_from_pem(pem).ok())
        .collect()
}

/// The PKCS#8 bytes inside a private key's PEM (`-----BEGIN PRIVATE KEY-----`, what
/// `openssl genpkey` writes), for [`sign`].
pub fn private_key_from_pem(pem: &str) -> Result<Vec<u8>, Error> {
    pem_body(pem, "PRIVATE KEY")
}

/// The contents of a `.sig` file for a signature: base64 and one LF.
pub fn signature_file(sig: &[u8; 64]) -> String {
    format!("{}\n", base64_encode(sig))
}

/// The signature in a `.sig` file, which must be exactly [`signature_file`]'s form: 89 bytes,
/// no more and no less.
pub fn parse_signature_file(file: &[u8]) -> Result<[u8; 64], Error> {
    if file.len() != SIGNATURE_FILE_LEN || file[SIGNATURE_FILE_LEN - 1] != b'\n' {
        return Err(Error::SignatureFile);
    }
    let text =
        std::str::from_utf8(&file[..SIGNATURE_FILE_LEN - 1]).map_err(|_| Error::SignatureFile)?;
    let raw = base64_decode(text).ok_or(Error::SignatureFile)?;
    raw.try_into().map_err(|_| Error::SignatureFile)
}

/// Signs `text` with a private key given as PKCS#8 bytes (as `openssl genpkey -algorithm
/// ed25519` writes, or ring generates).
pub fn sign(pkcs8: &[u8], text: &str) -> Result<[u8; 64], Error> {
    let pair =
        signature::Ed25519KeyPair::from_pkcs8_maybe_unchecked(pkcs8).map_err(|_| Error::Key)?;
    pair.sign(text.as_bytes())
        .as_ref()
        .try_into()
        .map_err(|_| Error::Key)
}

/// The check: `Ok` only if one of `keys` signed exactly the text for this version, platform and
/// archive hash, and `signature_file` is exactly a `.sig` file. An empty list accepts nothing.
pub fn verify(
    keys: &[[u8; 32]],
    version: &str,
    platform: &str,
    sha256: &str,
    signature_file: &[u8],
) -> Result<(), Error> {
    let text = signed_text(version, platform, sha256)?;
    let sig = parse_signature_file(signature_file)?;
    let signed = keys.iter().any(|key| {
        signature::UnparsedPublicKey::new(&signature::ED25519, key)
            .verify(text.as_bytes(), &sig)
            .is_ok()
    });
    if signed {
        Ok(())
    } else {
        Err(Error::NotSigned)
    }
}

/// [`verify`] against the keys the client accepts, with the archive's own bytes.
pub fn verify_archive(
    version: &str,
    platform: &str,
    archive: &[u8],
    signature_file: &[u8],
) -> Result<(), Error> {
    verify(
        &accepted_keys(),
        version,
        platform,
        &sha256_hex(archive),
        signature_file,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::rand::SystemRandom;
    use ring::signature::KeyPair;

    /// A key pair made for one test, in memory: (PKCS#8, public key).
    pub(crate) fn throwaway() -> (Vec<u8>, [u8; 32]) {
        let doc = signature::Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        let pair = signature::Ed25519KeyPair::from_pkcs8(doc.as_ref()).unwrap();
        (
            doc.as_ref().to_vec(),
            pair.public_key().as_ref().try_into().unwrap(),
        )
    }

    const HASH: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    fn signed(key: &[u8], v: &str, p: &str, h: &str) -> Vec<u8> {
        let sig = sign(key, &signed_text(v, p, h).unwrap()).unwrap();
        signature_file(&sig).into_bytes()
    }

    #[test]
    fn the_signed_text_is_these_four_lines() {
        assert_eq!(
            signed_text("0.0.3", "linux-x86_64", HASH).unwrap(),
            format!(
                "bingle-3d release 1\nversion: 0.0.3\nplatform: linux-x86_64\nsha256: {HASH}\n"
            )
        );
    }

    #[test]
    fn the_text_refuses_what_could_change_its_lines() {
        for v in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "v1.2.3",
            "1.2.3\n",
            "01.2.3",
            "1.2.3-dev",
            "1.2.x",
            "1..3",
        ] {
            assert_eq!(signed_text(v, "p", HASH), Err(Error::Version), "{v:?}");
        }
        for p in [
            "",
            "Linux",
            "a b",
            "a\nb",
            "-a",
            "a-",
            "a/b",
            &"a".repeat(65),
        ] {
            assert_eq!(signed_text("1.2.3", p, HASH), Err(Error::Platform), "{p:?}");
        }
        for h in [
            "",
            "ABCDEF",
            &HASH.to_uppercase(),
            &format!("{HASH}0"),
            &HASH[1..],
        ] {
            assert_eq!(signed_text("1.2.3", "p", h), Err(Error::Hash), "{h:?}");
        }
    }

    #[test]
    fn the_hash_is_sha256_in_lowercase_hex() {
        assert_eq!(sha256_hex(b""), HASH);
        assert_eq!(sha256_hex_of(&b"abc"[..]).unwrap(), sha256_hex(b"abc"));
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn base64_is_the_standard_one() {
        for (raw, text) in [
            (&b""[..], ""),
            (b"f", "Zg=="),
            (b"fo", "Zm8="),
            (b"foo", "Zm9v"),
            (b"foob", "Zm9vYg=="),
            (b"\xfb\xff", "+/8="),
        ] {
            assert_eq!(base64_encode(raw), text);
            assert_eq!(base64_decode(text).as_deref(), Some(raw));
        }
        // Not canonical: stray bits, missing padding, whitespace, the URL alphabet, a pad
        // inside.
        for bad in [
            "Zh==", "Zg=", "Zg", "Zm9v\n", "Zm 9v", "-_8=", "Zg=a", "=Zg=", "Zm8=Zm9v",
        ] {
            assert_eq!(base64_decode(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_committed_keys_parse_and_the_first_is_the_projects() {
        assert!(!ACCEPTED_KEY_PEMS.is_empty());
        for pem in ACCEPTED_KEY_PEMS {
            public_key_from_pem(pem).unwrap();
        }
        assert_eq!(accepted_keys().len(), ACCEPTED_KEY_PEMS.len());
        let first = public_key_from_pem(ACCEPTED_KEY_PEMS[0]).unwrap();
        assert_eq!(
            hex(&first),
            "5af62212e68fa2411fde75a7087a001275aec4b4a343bd2b0c1a0c4e68a43a20"
        );
    }

    #[test]
    fn a_public_key_pem_is_read_carefully() {
        let ok = ACCEPTED_KEY_PEMS[0];
        let body = "MCowBQYDK2VwAyEAWvYiEuaPokEf3nWnCHoAEnWuxLSjQ70rDBoMTmikOiA=";
        let pem = |l: &str, b: &str| format!("-----BEGIN {l}-----\n{b}\n-----END {l}-----\n");
        assert!(public_key_from_pem(&ok.replace('\n', "\r\n")).is_ok());
        assert!(public_key_from_pem(ok.trim_end()).is_ok());
        assert_eq!(
            public_key_from_pem(&pem("PRIVATE KEY", body)),
            Err(Error::Pem)
        );
        assert_eq!(public_key_from_pem(&format!("{ok}junk\n")), Err(Error::Pem));
        assert_eq!(
            public_key_from_pem("-----BEGIN PUBLIC KEY-----\n"),
            Err(Error::Pem)
        );
        assert_eq!(
            public_key_from_pem(&pem("PUBLIC KEY", "not base64!")),
            Err(Error::Pem)
        );
        // A wrong algorithm identifier (X25519, 1.3.101.110), a short key, a long one.
        let der = base64_decode(body).unwrap();
        let mut x25519 = der.clone();
        x25519[8] = 0x6e;
        assert_eq!(
            public_key_from_pem(&pem("PUBLIC KEY", &base64_encode(&x25519))),
            Err(Error::Key)
        );
        assert_eq!(
            public_key_from_pem(&pem("PUBLIC KEY", &base64_encode(&der[..43]))),
            Err(Error::Key)
        );
        let mut long = der;
        long.push(0);
        assert_eq!(
            public_key_from_pem(&pem("PUBLIC KEY", &base64_encode(&long))),
            Err(Error::Key)
        );
    }

    #[test]
    fn a_good_signature_is_accepted() {
        let (key, public) = throwaway();
        let file = signed(&key, "0.0.3", "linux-x86_64", HASH);
        assert_eq!(file.len(), SIGNATURE_FILE_LEN);
        assert!(file.ends_with(b"\n"));
        verify(&[public], "0.0.3", "linux-x86_64", HASH, &file).unwrap();
    }

    #[test]
    fn the_second_of_several_keys_is_enough() {
        let (key, public) = throwaway();
        let (_, other) = throwaway();
        let file = signed(&key, "1.0.0", "p", HASH);
        verify(&[other, public], "1.0.0", "p", HASH, &file).unwrap();
    }

    #[test]
    fn a_changed_archive_is_refused() {
        let (key, public) = throwaway();
        let file = signed(&key, "0.0.3", "p", &sha256_hex(b"the archive"));
        verify(&[public], "0.0.3", "p", &sha256_hex(b"the archive"), &file).unwrap();
        let changed = sha256_hex(b"the archivf");
        assert_eq!(
            verify(&[public], "0.0.3", "p", &changed, &file),
            Err(Error::NotSigned)
        );
    }

    #[test]
    fn another_version_or_platform_is_refused() {
        let (key, public) = throwaway();
        let file = signed(&key, "0.0.3", "linux-x86_64", HASH);
        for v in ["0.0.2", "0.0.4", "0.1.3", "1.0.3"] {
            assert_eq!(
                verify(&[public], v, "linux-x86_64", HASH, &file),
                Err(Error::NotSigned)
            );
        }
        for p in ["windows-x86_64", "steam-frame", "linux-x86_6"] {
            assert_eq!(
                verify(&[public], "0.0.3", p, HASH, &file),
                Err(Error::NotSigned)
            );
        }
    }

    #[test]
    fn a_key_that_is_not_listed_is_refused() {
        let (key, _) = throwaway();
        let (_, other) = throwaway();
        let file = signed(&key, "0.0.3", "p", HASH);
        assert_eq!(
            verify(&[other], "0.0.3", "p", HASH, &file),
            Err(Error::NotSigned)
        );
        // Nor does the project's own key accept it.
        assert_eq!(
            verify_archive("0.0.3", "p", b"x", &file),
            Err(Error::NotSigned)
        );
    }

    #[test]
    fn no_keys_accept_nothing() {
        let (key, _) = throwaway();
        let file = signed(&key, "0.0.3", "p", HASH);
        assert_eq!(
            verify(&[], "0.0.3", "p", HASH, &file),
            Err(Error::NotSigned)
        );
    }

    #[test]
    fn a_signature_file_must_be_exactly_the_form() {
        let (key, public) = throwaway();
        let file = signed(&key, "0.0.3", "p", HASH);
        let check = |f: &[u8]| verify(&[public], "0.0.3", "p", HASH, f);
        assert_eq!(check(&file), Ok(()));
        let text = std::str::from_utf8(&file).unwrap().trim_end().to_string();
        assert_eq!(
            check(&file[..file.len() - 1]),
            Err(Error::SignatureFile),
            "no newline"
        );
        assert_eq!(check(&file[..40]), Err(Error::SignatureFile), "truncated");
        assert_eq!(
            check(&[&file[..], b"\n"].concat()),
            Err(Error::SignatureFile),
            "blank line"
        );
        assert_eq!(
            check(&[&file[..], b"x"].concat()),
            Err(Error::SignatureFile),
            "junk"
        );
        assert_eq!(
            check(format!("{text}\r\n").as_bytes()),
            Err(Error::SignatureFile),
            "CRLF"
        );
        assert_eq!(
            check(format!(" {text}\n").as_bytes()),
            Err(Error::SignatureFile),
            "space"
        );
        assert_eq!(check(&[]), Err(Error::SignatureFile), "empty");
        assert_eq!(
            check(&[&file[..], &file[..]].concat()),
            Err(Error::SignatureFile),
            "twice"
        );
        // The same signature in other encodings: hex, URL-safe base64 (when it differs), and
        // the right length of something else.
        let raw = base64_decode(&text).unwrap();
        assert_eq!(
            check(format!("{}\n", hex(&raw)).as_bytes()),
            Err(Error::SignatureFile),
            "hex"
        );
        let url = text.replace('+', "-").replace('/', "_");
        if url != text {
            assert_eq!(
                check(format!("{url}\n").as_bytes()),
                Err(Error::SignatureFile),
                "url-safe"
            );
        }
        assert_eq!(
            check(&[b'A'; SIGNATURE_FILE_LEN]),
            Err(Error::SignatureFile)
        );
        let mut bad = file.clone();
        bad[0] = if bad[0] == b'A' { b'B' } else { b'A' };
        assert!(check(&bad).is_err(), "a changed signature");
    }

    #[test]
    fn a_private_key_pem_signs_what_a_public_key_checks() {
        let (key, public) = throwaway();
        let pem = format!(
            "-----BEGIN PRIVATE KEY-----\n{}\n-----END PRIVATE KEY-----\n",
            base64_encode(&key)
        );
        assert_eq!(private_key_from_pem(&pem).unwrap(), key);
        assert_eq!(
            private_key_from_pem("-----BEGIN PUBLIC KEY-----\nAA==\n-----END PUBLIC KEY-----"),
            Err(Error::Pem)
        );
        assert_eq!(sign(b"not a key", "x"), Err(Error::Key));
        let file = signed(&private_key_from_pem(&pem).unwrap(), "0.0.3", "p", HASH);
        verify(&[public], "0.0.3", "p", HASH, &file).unwrap();
    }

    #[test]
    fn signing_is_deterministic_so_a_run_again_writes_the_same_file() {
        let (key, _) = throwaway();
        assert_eq!(
            signed(&key, "0.0.3", "p", HASH),
            signed(&key, "0.0.3", "p", HASH)
        );
    }
}
