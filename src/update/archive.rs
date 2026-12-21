//! A release's archive unpacked into a folder, refusing anything a release does not hold
//! (issue #150, the client's own update).
//!
//! The release workflow writes two shapes: a `.tar.gz` of GNU tar's on Linux and a `.zip` of
//! 7-Zip's on Windows, each holding one top folder named for the archive
//! (`bingle-3d-<platform>/`), and in it the program and a few plain files. These readers take only
//! that: regular files and folders under the one top folder, with names any system can make,
//! within a count and a size. Anything else refuses **the whole archive**, and the folder being
//! unpacked into is removed. An archive is checked against its signed hash before it is read, so
//! the refusals here are a second line, kept strict so that there is little to audit.
//!
//! `flate2` does the decompression (a dependency Bevy's PNG reading already builds); the two
//! containers are read here. Modes, owners and times in the archive are ignored: folders are
//! 0755, files 0644, and only the program 0755 (on Unix).

use flate2::Crc;
use flate2::read::{DeflateDecoder, GzDecoder};
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// The most entries (files and folders) an archive may hold: a release with a private folder's
/// looks in it has several hundred.
pub const MAX_ENTRIES: usize = 4096;
/// The largest file an archive may hold, unpacked.
pub const MAX_FILE: u64 = 512 << 20;
/// The most an archive may unpack to, all its files together.
pub const MAX_TOTAL: u64 = 2 << 30;
/// The longest path an entry may have, top folder included.
const MAX_PATH: usize = 255;

/// Why an archive was not unpacked.
#[derive(Debug)]
pub enum Error {
    /// The archive holds something a release does not.
    Refused(String),
    /// Reading the archive or writing the folder failed.
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Refused(why) => write!(f, "the archive was refused: {why}"),
            Error::Io(e) => write!(f, "the archive could not be unpacked: {e}"),
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

fn refuse<T>(why: impl Into<String>) -> Result<T, Error> {
    Err(Error::Refused(why.into()))
}

/// The two kinds of archive a release is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    TarGz,
    Zip,
}

impl Format {
    /// The format an archive's file name says, if it is one of the two.
    pub fn of(file_name: &str) -> Option<Format> {
        if file_name.ends_with(".tar.gz") {
            Some(Format::TarGz)
        } else if file_name.ends_with(".zip") {
            Some(Format::Zip)
        } else {
            None
        }
    }
}

/// What was unpacked: each file's path under the folder, with `/` between its parts, in the
/// archive's order. Folders are not listed.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Unpacked {
    pub files: Vec<String>,
}

/// Unpacks `archive` into `dest`, which must not exist yet and is made here. Every entry must lie
/// under the folder `top` (`bingle-3d-<platform>`), which is left out: its contents become
/// `dest`'s. The archive must hold `program` directly under `top`. On any failure `dest` is
/// removed, so nothing half unpacked is left.
pub fn unpack(
    archive: &mut (impl Read + Seek),
    format: Format,
    top: &str,
    program: &str,
    dest: &Path,
) -> Result<Unpacked, Error> {
    if !part_named(top) || !part_named(program) {
        return refuse("a top folder or a program that cannot be named");
    }
    fs::create_dir(dest)?;
    let mut writer = Writer::new(dest, top, program);
    let done = match format {
        Format::TarGz => read_tar(GzDecoder::new(&mut *archive), &mut writer),
        Format::Zip => read_zip(archive, &mut writer),
    }
    .and_then(|()| writer.finish());
    match done {
        Ok(unpacked) => Ok(unpacked),
        Err(e) => {
            let _ = fs::remove_dir_all(dest);
            Err(e)
        }
    }
}

/// Whether one part of a path is a name any system can make: ASCII letters, digits and `._-`,
/// starting with a letter, a digit or `_`, not ending with `.` (Windows drops it), and none of
/// Windows' device names, with or without an extension.
fn part_named(part: &str) -> bool {
    let bytes = part.as_bytes();
    let Some(&first) = bytes.first() else {
        return false;
    };
    if !(first.is_ascii_alphanumeric() || first == b'_') || part.ends_with('.') {
        return false;
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(b))
    {
        return false;
    }
    let stem = part.split('.').next().unwrap_or("").to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit());
    !device
}

/// The path of an entry under the top folder, its parts checked: None for the top folder
/// itself. An entry anywhere else, or with a part that cannot be named, refuses the archive.
fn under_top(name: &str, top: &str) -> Result<Option<Vec<String>>, Error> {
    if name.len() > MAX_PATH {
        return refuse(format!("a path of over {MAX_PATH} bytes"));
    }
    let mut parts = name.split('/');
    if parts.next() != Some(top) {
        return refuse(format!("{name:?} is not under {top}/"));
    }
    let rest: Vec<String> = parts.map(str::to_string).collect();
    if rest.is_empty() {
        return Ok(None);
    }
    if let Some(bad) = rest.iter().find(|p| !part_named(p)) {
        return refuse(format!("{name:?} has a part that cannot be named: {bad:?}"));
    }
    Ok(Some(rest))
}

/// What one entry of an archive is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    File,
    Folder,
}

/// Writes entries into the folder, holding the archive to its limits as it goes.
struct Writer<'a> {
    dest: &'a Path,
    top: &'a str,
    program: &'a str,
    entries: usize,
    total: u64,
    /// Every path made, folders too, by its lowercased form: what it was called and what it is.
    /// Two paths that differ only by case are refused on every system, as one would overwrite
    /// the other on Windows; a folder may be named again, as itself.
    seen: HashMap<String, (String, Kind)>,
    unpacked: Unpacked,
}

impl<'a> Writer<'a> {
    fn new(dest: &'a Path, top: &'a str, program: &'a str) -> Self {
        Writer {
            dest,
            top,
            program,
            entries: 0,
            total: 0,
            seen: HashMap::new(),
            unpacked: Unpacked::default(),
        }
    }

    /// Checks an entry's name and kind before anything is written: its path under the top folder,
    /// None for the top folder itself.
    fn admit(&mut self, name: &str, kind: Kind) -> Result<Option<Vec<String>>, Error> {
        self.entries += 1;
        if self.entries > MAX_ENTRIES {
            return refuse(format!("more than {MAX_ENTRIES} entries"));
        }
        let Some(parts) = under_top(name, self.top)? else {
            return if kind == Kind::Folder {
                Ok(None)
            } else {
                refuse(format!("{name:?} is a file named as the top folder"))
            };
        };
        // Its parents are folders, made with it if no entry has made them yet.
        for i in 1..=parts.len() {
            let path = parts[..i].join("/");
            let is = if i == parts.len() { kind } else { Kind::Folder };
            match self.seen.get(&path.to_ascii_lowercase()) {
                None => {
                    self.seen.insert(path.to_ascii_lowercase(), (path, is));
                }
                Some((was, Kind::Folder)) if *was == path && is == Kind::Folder => {}
                Some(_) => {
                    return refuse(format!("{name:?} is there twice, or twice but for case"));
                }
            }
        }
        Ok(Some(parts))
    }

    fn path(&self, parts: &[String]) -> PathBuf {
        let mut path = self.dest.to_path_buf();
        path.extend(parts);
        path
    }

    fn folder(&mut self, name: &str) -> Result<(), Error> {
        if let Some(parts) = self.admit(name, Kind::Folder)? {
            make_folders(self.dest, &parts)?;
        }
        Ok(())
    }

    /// Writes a file of exactly `size` bytes from `data`, which may hold more: a file that ends
    /// early refuses the archive, and one that goes on is cut by the caller's framing (tar) or
    /// found by `check` (zip, which reads no further than `size + 1`).
    fn file(
        &mut self,
        name: &str,
        size: u64,
        data: &mut impl Read,
        check: Option<u32>,
    ) -> Result<(), Error> {
        let Some(parts) = self.admit(name, Kind::File)? else {
            return Ok(());
        };
        if size > MAX_FILE {
            return refuse(format!("{name:?} is over {MAX_FILE} bytes"));
        }
        if self.total + size > MAX_TOTAL {
            return refuse(format!("more than {MAX_TOTAL} bytes in all"));
        }
        make_folders(self.dest, &parts[..parts.len() - 1])?;
        let path = self.path(&parts);
        let mut out = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        let mut crc = Crc::new();
        let mut left = size;
        let mut buf = vec![0; 64 << 10];
        while left > 0 {
            let want = buf.len().min(left as usize);
            let n = data.read(&mut buf[..want])?;
            if n == 0 {
                return refuse(format!("{name:?} ends before its {size} bytes"));
            }
            crc.update(&buf[..n]);
            out.write_all(&buf[..n])?;
            left -= n as u64;
        }
        if let Some(expected) = check {
            // A zip's file must end where its size says, and hold what its CRC-32 says.
            let mut more = [0u8; 1];
            if data.read(&mut more)? != 0 {
                return refuse(format!("{name:?} is longer than its {size} bytes"));
            }
            if crc.sum() != expected {
                return refuse(format!("{name:?} does not match its CRC-32"));
            }
        }
        out.sync_all()?;
        drop(out);
        let program = parts.len() == 1 && parts[0] == self.program;
        set_mode(&path, if program { 0o755 } else { 0o644 })?;
        self.total += size;
        self.unpacked.files.push(parts.join("/"));
        Ok(())
    }

    fn finish(self) -> Result<Unpacked, Error> {
        if !self.unpacked.files.iter().any(|f| f == self.program) {
            return refuse(format!("no {} in {}/", self.program, self.top));
        }
        Ok(self.unpacked)
    }
}

/// Makes the folders `parts` names under `dest`, each 0755. A file in the way fails.
fn make_folders(dest: &Path, parts: &[String]) -> Result<(), Error> {
    let mut path = dest.to_path_buf();
    for part in parts {
        path.push(part);
        match fs::create_dir(&path) {
            Ok(()) => set_mode(&path, 0o755)?,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && path.is_dir() => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn set_mode(_: &Path, _: u32) -> io::Result<()> {
    Ok(())
}

// ---- tar -----------------------------------------------------------------------------------

const BLOCK: usize = 512;
/// The most zeros read after the end of a tar: GNU tar pads its output to a record of 10 KiB.
const MAX_TAIL: u64 = 1 << 20;

/// Reads a tar (ustar, as POSIX or GNU tar writes it) entry by entry into the writer, up to its
/// end, then the rest of the stream, which must be zeros. Reading to the end of the gzip stream
/// is what makes the decoder check its CRC.
fn read_tar(mut stream: impl Read, writer: &mut Writer) -> Result<(), Error> {
    let mut header = [0u8; BLOCK];
    loop {
        if !read_block(&mut stream, &mut header)? {
            return refuse("the tar ends without its end");
        }
        if header.iter().all(|&b| b == 0) {
            break;
        }
        let entry = tar_header(&header)?;
        match entry.kind {
            Kind::Folder => writer.folder(&entry.name)?,
            Kind::File => {
                let mut data = (&mut stream).take(entry.size);
                writer.file(&entry.name, entry.size, &mut data, None)?;
                let pad = (BLOCK as u64 - entry.size % BLOCK as u64) % BLOCK as u64;
                skip_zeros(&mut stream, pad, "a file's padding")?;
            }
        }
    }
    let mut tail = (&mut stream).take(MAX_TAIL + 1);
    let mut buf = [0u8; 8192];
    let mut read = 0u64;
    loop {
        let n = tail.read(&mut buf)?;
        if n == 0 {
            break;
        }
        read += n as u64;
        if read > MAX_TAIL || buf[..n].iter().any(|&b| b != 0) {
            return refuse("something after the tar's end");
        }
    }
    Ok(())
}

/// Reads one block; false at the end of the stream before any of it, an error part way.
fn read_block(stream: &mut impl Read, block: &mut [u8; BLOCK]) -> Result<bool, Error> {
    let mut got = 0;
    while got < BLOCK {
        let n = stream.read(&mut block[got..])?;
        if n == 0 {
            return if got == 0 {
                Ok(false)
            } else {
                refuse("the tar ends part way through a block")
            };
        }
        got += n;
    }
    Ok(true)
}

fn skip_zeros(stream: &mut impl Read, mut n: u64, what: &str) -> Result<(), Error> {
    let mut buf = [0u8; BLOCK];
    while n > 0 {
        let want = buf.len().min(n as usize);
        stream.read_exact(&mut buf[..want])?;
        if buf[..want].iter().any(|&b| b != 0) {
            return refuse(format!("{what} is not zeros"));
        }
        n -= want as u64;
    }
    Ok(())
}

#[derive(Debug)]
struct TarEntry {
    name: String,
    kind: Kind,
    size: u64,
}

/// One ustar header, checked: its checksum, its magic (POSIX's or GNU's), a regular file or a
/// folder and nothing else, and a size in octal digits.
fn tar_header(h: &[u8; BLOCK]) -> Result<TarEntry, Error> {
    let stored =
        octal(&h[148..156]).ok_or(Error::Refused("a header's checksum is not a number".into()))?;
    let sum: u64 = h
        .iter()
        .enumerate()
        .map(|(i, &b)| {
            if (148..156).contains(&i) {
                b' ' as u64
            } else {
                b as u64
            }
        })
        .sum();
    if sum != stored {
        return refuse("a header's checksum is wrong");
    }
    let posix = &h[257..265] == b"ustar\x0000";
    let gnu = &h[257..265] == b"ustar  \x00";
    if !posix && !gnu {
        return refuse("a header that is not ustar's");
    }
    let field = |range: std::ops::Range<usize>| -> Result<String, Error> {
        let bytes = &h[range];
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        if bytes[end..].iter().any(|&b| b != 0) {
            return refuse("a name with something after its end");
        }
        match std::str::from_utf8(&bytes[..end]) {
            Ok(s) if s.is_ascii() => Ok(s.to_string()),
            _ => refuse("a name that is not ASCII"),
        }
    };
    let mut name = field(0..100)?;
    if posix {
        // POSIX keeps a long name's first part in its prefix; GNU's format puts other things
        // there, and writes a long name as an entry of its own, which is refused below.
        let prefix = field(345..500)?;
        if !prefix.is_empty() {
            name = format!("{prefix}/{name}");
        }
    }
    let size =
        octal(&h[124..136]).ok_or(Error::Refused(format!("{name:?}'s size is not a number")))?;
    let kind = match h[156] {
        b'0' | 0 => Kind::File,
        b'5' => Kind::Folder,
        b'1' => return refuse(format!("{name:?} is a hard link")),
        b'2' => return refuse(format!("{name:?} is a symbolic link")),
        b'3' | b'4' => return refuse(format!("{name:?} is a device")),
        b'6' => return refuse(format!("{name:?} is a FIFO")),
        b'L' | b'K' => return refuse("a GNU long name"),
        b'x' | b'g' => return refuse("a pax header"),
        other => return refuse(format!("{name:?} is an entry of type {:?}", other as char)),
    };
    match kind {
        Kind::Folder => {
            let Some(bare) = name.strip_suffix('/') else {
                return refuse(format!("the folder {name:?} does not end with /"));
            };
            if size != 0 {
                return refuse(format!("the folder {name:?} has a size"));
            }
            name = bare.to_string();
        }
        Kind::File if name.ends_with('/') => {
            return refuse(format!("the file {name:?} ends with /"));
        }
        Kind::File => {}
    }
    Ok(TarEntry { name, kind, size })
}

/// An octal number as tar writes one: spaces allowed before the digits, then only spaces and
/// NULs after them. GNU's base-256, for sizes over 8 GiB, is refused with the rest.
fn octal(field: &[u8]) -> Option<u64> {
    let lead = field.iter().take_while(|&&b| b == b' ').count();
    let rest = &field[lead..];
    let end = rest
        .iter()
        .position(|&b| b == 0 || b == b' ')
        .unwrap_or(rest.len());
    let (digits, tail) = rest.split_at(end);
    if digits.is_empty()
        || !tail.iter().all(|&b| b == 0 || b == b' ')
        || !digits.iter().all(|b| (b'0'..=b'7').contains(b))
    {
        return None;
    }
    digits.iter().try_fold(0u64, |n, &b| {
        n.checked_mul(8)?.checked_add((b - b'0') as u64)
    })
}

// ---- zip -----------------------------------------------------------------------------------

const END_SIG: u32 = 0x0605_4b50;
const CENTRAL_SIG: u32 = 0x0201_4b50;
const LOCAL_SIG: u32 = 0x0403_4b50;
const END_LEN: u64 = 22;
/// The host systems whose external attributes are read: MS-DOS (and the FAT and NTFS kin that
/// share its attributes) and Unix.
const HOST_DOS: u8 = 0;
const HOST_UNIX: u8 = 3;
const HOST_NTFS: u8 = 10;
const HOST_VFAT: u8 = 14;

fn le16(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

#[derive(Debug)]
struct ZipEntry {
    name: String,
    kind: Kind,
    deflated: bool,
    crc: u32,
    packed: u64,
    size: u64,
    local: u64,
}

/// Reads a zip by its central directory, each entry's data found through its local header, which
/// must agree with it. No zip64, no encryption, no method but stored or deflate, one disk, and
/// no two entries' data overlapping.
fn read_zip(file: &mut (impl Read + Seek), writer: &mut Writer) -> Result<(), Error> {
    let len = file.seek(SeekFrom::End(0))?;
    if len < END_LEN {
        return refuse("too short to be a zip");
    }
    // The end record is the last thing in the file: with no comment, its last 22 bytes.
    let mut end = [0u8; END_LEN as usize];
    file.seek(SeekFrom::Start(len - END_LEN))?;
    file.read_exact(&mut end)?;
    if le32(&end, 0) != END_SIG || le16(&end, 20) != 0 {
        return refuse("no zip end record at the end (or a comment after it)");
    }
    let (disk, cd_disk) = (le16(&end, 4), le16(&end, 6));
    let (here, count) = (le16(&end, 8), le16(&end, 10));
    let (cd_size, cd_at) = (le32(&end, 12) as u64, le32(&end, 16) as u64);
    if disk != 0 || cd_disk != 0 || here != count {
        return refuse("a zip of several disks");
    }
    if count == 0xffff || cd_size == 0xffff_ffff || cd_at == 0xffff_ffff {
        return refuse("a zip64");
    }
    if count as usize > MAX_ENTRIES {
        return refuse(format!("more than {MAX_ENTRIES} entries"));
    }
    if cd_at + cd_size != len - END_LEN {
        return refuse("the central directory is not just before the end record");
    }
    let mut cd = vec![0u8; cd_size as usize];
    file.seek(SeekFrom::Start(cd_at))?;
    file.read_exact(&mut cd)?;

    let mut entries = Vec::with_capacity(count as usize);
    let mut at = 0usize;
    for _ in 0..count {
        let (entry, next) = central_entry(&cd, at)?;
        entries.push(entry);
        at = next;
    }
    if at != cd.len() {
        return refuse("the central directory holds more than its entries");
    }

    // Each entry's data, from its local header, in the order it lies in the file, none
    // overlapping another or the central directory.
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by_key(|&i| entries[i].local);
    let mut data_at = vec![0u64; entries.len()];
    let mut free_from = 0u64;
    for &i in &order {
        let e = &entries[i];
        if e.local < free_from {
            return refuse(format!("{:?} overlaps another entry", e.name));
        }
        let start = local_header(file, e)?;
        let stop = start
            .checked_add(e.packed)
            .filter(|&s| s <= cd_at)
            .ok_or(Error::Refused(format!(
                "{:?}'s data runs past its room",
                e.name
            )))?;
        data_at[i] = start;
        free_from = stop;
    }

    for (i, e) in entries.iter().enumerate() {
        match e.kind {
            Kind::Folder => writer.folder(&e.name)?,
            Kind::File => {
                file.seek(SeekFrom::Start(data_at[i]))?;
                let packed = (&mut *file).take(e.packed);
                if e.deflated {
                    let mut inflated = DeflateDecoder::new(packed).take(e.size + 1);
                    writer.file(&e.name, e.size, &mut inflated, Some(e.crc))?;
                } else {
                    let mut stored = packed;
                    writer.file(&e.name, e.size, &mut stored, Some(e.crc))?;
                }
            }
        }
    }
    Ok(())
}

/// One entry of the central directory at `at`, and where the next begins.
fn central_entry(cd: &[u8], at: usize) -> Result<(ZipEntry, usize), Error> {
    if at + 46 > cd.len() || le32(cd, at) != CENTRAL_SIG {
        return refuse("a central directory entry that is not one");
    }
    let host = (le16(cd, at + 4) >> 8) as u8;
    let flags = le16(cd, at + 8);
    let method = le16(cd, at + 10);
    let crc = le32(cd, at + 16);
    let packed = le32(cd, at + 20) as u64;
    let size = le32(cd, at + 24) as u64;
    let (name_len, extra_len, comment_len) = (
        le16(cd, at + 28) as usize,
        le16(cd, at + 30) as usize,
        le16(cd, at + 32) as usize,
    );
    let disk = le16(cd, at + 34);
    let external = le32(cd, at + 38);
    let local = le32(cd, at + 42) as u64;
    let next = at + 46 + name_len + extra_len + comment_len;
    if next > cd.len() {
        return refuse("a central directory entry runs past its end");
    }
    let name = match std::str::from_utf8(&cd[at + 46..at + 46 + name_len]) {
        Ok(n) if n.is_ascii() => n.to_string(),
        _ => return refuse("a name that is not ASCII"),
    };
    if flags & 0x0001 != 0 || flags & 0x0040 != 0 {
        return refuse(format!("{name:?} is encrypted"));
    }
    if packed == 0xffff_ffff || size == 0xffff_ffff || local == 0xffff_ffff || disk != 0 {
        return refuse(format!("{name:?} is a zip64 entry or on another disk"));
    }
    let deflated = match method {
        0 => false,
        8 => true,
        m => return refuse(format!("{name:?} is packed by method {m}")),
    };
    if !deflated && packed != size {
        return refuse(format!("{name:?} is stored but its sizes differ"));
    }
    let slash = name.ends_with('/');
    let kind = match host {
        HOST_UNIX if external >> 16 != 0 => match (external >> 16) & 0o170000 {
            0o100000 => Kind::File,
            0o040000 => Kind::Folder,
            0o120000 => return refuse(format!("{name:?} is a symbolic link")),
            _ => return refuse(format!("{name:?} is neither a file nor a folder")),
        },
        HOST_UNIX | HOST_DOS | HOST_NTFS | HOST_VFAT => {
            // DOS attributes: 0x10 a folder, 0x400 a reparse point (a link).
            if external & 0x400 != 0 {
                return refuse(format!("{name:?} is a link"));
            }
            if external & 0x10 != 0 {
                Kind::Folder
            } else {
                Kind::File
            }
        }
        h => return refuse(format!("{name:?} was made on host system {h}")),
    };
    let name = match (kind, slash) {
        (Kind::Folder, true) => name[..name.len() - 1].to_string(),
        (Kind::File, false) => name,
        (Kind::Folder, false) | (Kind::File, true) => {
            return refuse(format!("{name:?}: its kind and its name disagree"));
        }
    };
    if kind == Kind::Folder && size != 0 {
        return refuse(format!("the folder {name:?} has a size"));
    }
    Ok((
        ZipEntry {
            name,
            kind,
            deflated,
            crc,
            packed,
            size,
            local,
        },
        next,
    ))
}

/// Reads an entry's local header and returns where its data starts. Its name and method must be
/// the central directory's; its sizes and CRC are the central directory's too, or zeros when a
/// data descriptor follows the data.
fn local_header(file: &mut (impl Read + Seek), e: &ZipEntry) -> Result<u64, Error> {
    let mut h = [0u8; 30];
    file.seek(SeekFrom::Start(e.local))?;
    file.read_exact(&mut h)?;
    if le32(&h, 0) != LOCAL_SIG {
        return refuse(format!("{:?} has no local header", e.name));
    }
    let flags = le16(&h, 6);
    let described = flags & 0x0008 != 0;
    let same = le16(&h, 8) == if e.deflated { 8 } else { 0 }
        && flags & 0x0041 == 0
        && (described
            || (le32(&h, 14) == e.crc
                && le32(&h, 18) as u64 == e.packed
                && le32(&h, 22) as u64 == e.size));
    let (name_len, extra_len) = (le16(&h, 26) as u64, le16(&h, 28) as u64);
    let mut name = vec![0u8; name_len as usize];
    file.read_exact(&mut name)?;
    let wanted = match e.kind {
        Kind::Folder => format!("{}/", e.name),
        Kind::File => e.name.clone(),
    };
    if !same || name != wanted.as_bytes() {
        return refuse(format!(
            "{:?}'s local header disagrees with the directory",
            e.name
        ));
    }
    Ok(e.local + 30 + name_len + extra_len)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::{DeflateEncoder, GzEncoder};
    use std::fs::File;
    use std::io::Cursor;

    const TOP: &str = "bingle-3d-test";
    const PROGRAM: &str = "bingle-3d";

    /// A folder of its own under the system's temporary one, removed when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("bingle-3d-archive-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }
        fn dest(&self) -> PathBuf {
            self.0.join("out")
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    // -- tar, written byte by byte --

    #[derive(Clone)]
    pub(crate) struct TarItem {
        name: String,
        kind: u8,
        data: Vec<u8>,
        /// The size the header says, when it is not the data's.
        size: Option<u64>,
        magic: &'static [u8; 8],
        prefix: String,
    }

    const GNU: &[u8; 8] = b"ustar  \x00";
    const POSIX: &[u8; 8] = b"ustar\x0000";

    pub(crate) fn file(name: &str, data: &[u8]) -> TarItem {
        TarItem {
            name: name.into(),
            kind: b'0',
            data: data.to_vec(),
            size: None,
            magic: GNU,
            prefix: String::new(),
        }
    }

    pub(crate) fn folder(name: &str) -> TarItem {
        TarItem {
            kind: b'5',
            ..file(name, b"")
        }
    }

    fn header(item: &TarItem) -> [u8; BLOCK] {
        let mut h = [0u8; BLOCK];
        h[..item.name.len()].copy_from_slice(item.name.as_bytes());
        h[100..108].copy_from_slice(b"0000755\0");
        h[108..116].copy_from_slice(b"0001750\0");
        h[116..124].copy_from_slice(b"0001750\0");
        let size = item.size.unwrap_or(item.data.len() as u64);
        h[124..136].copy_from_slice(format!("{size:011o}\0").as_bytes());
        h[136..148].copy_from_slice(b"15000000000\0");
        h[156] = item.kind;
        h[257..265].copy_from_slice(item.magic);
        h[345..345 + item.prefix.len()].copy_from_slice(item.prefix.as_bytes());
        h[148..156].copy_from_slice(b"        ");
        let sum: u32 = h.iter().map(|&b| b as u32).sum();
        h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
        h
    }

    /// The entries of a tar, without its end.
    fn tar_body(items: &[TarItem]) -> Vec<u8> {
        let mut out = Vec::new();
        for item in items {
            out.extend_from_slice(&header(item));
            out.extend_from_slice(&item.data);
            out.resize(out.len().div_ceil(BLOCK) * BLOCK, 0);
        }
        out
    }

    /// A whole tar: its entries, two blocks of zeros, and zeros to the end of a 10 KiB record.
    pub(crate) fn tar(items: &[TarItem]) -> Vec<u8> {
        let mut out = tar_body(items);
        out.resize(out.len() + 2 * BLOCK, 0);
        out.resize(out.len().div_ceil(10240) * 10240, 0);
        out
    }

    pub(crate) fn gz(bytes: &[u8]) -> Vec<u8> {
        let mut e = GzEncoder::new(Vec::new(), Compression::default());
        e.write_all(bytes).unwrap();
        e.finish().unwrap()
    }

    fn good_tar() -> Vec<TarItem> {
        vec![
            folder(&format!("{TOP}/")),
            file(&format!("{TOP}/{PROGRAM}"), b"#!/bin/sh\necho new\n"),
            folder(&format!("{TOP}/lib/")),
            file(&format!("{TOP}/lib/libopenxr_loader.so.1"), &[7u8; 1500]),
            file(&format!("{TOP}/LICENSE"), b"MIT\n"),
        ]
    }

    fn unpack_bytes(bytes: Vec<u8>, format: Format, dest: &Path) -> Result<Unpacked, Error> {
        unpack(&mut Cursor::new(bytes), format, TOP, PROGRAM, dest)
    }

    fn refused(result: Result<Unpacked, Error>, dest: &Path, what: &str) {
        match result {
            Err(Error::Refused(_)) => {}
            other => panic!("{what}: {other:?}, want refused"),
        }
        assert!(!dest.exists(), "{what}: the folder is left behind");
    }

    #[test]
    fn a_tar_unpacks_under_its_top_folder() {
        let s = Scratch::new("tar-good");
        let got = unpack_bytes(gz(&tar(&good_tar())), Format::TarGz, &s.dest()).unwrap();
        assert_eq!(
            got.files,
            ["bingle-3d", "lib/libopenxr_loader.so.1", "LICENSE"]
        );
        assert_eq!(
            fs::read(s.dest().join("bingle-3d")).unwrap(),
            b"#!/bin/sh\necho new\n"
        );
        assert_eq!(
            fs::read(s.dest().join("lib/libopenxr_loader.so.1")).unwrap(),
            [7u8; 1500]
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode =
                |p: &str| fs::metadata(s.dest().join(p)).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode("bingle-3d"), 0o755);
            assert_eq!(mode("LICENSE"), 0o644);
            assert_eq!(
                mode("lib/libopenxr_loader.so.1"),
                0o644,
                "the archive's 0755 is not kept"
            );
            assert_eq!(mode("lib"), 0o755);
        }
    }

    #[test]
    fn a_posix_tar_and_its_prefix() {
        let s = Scratch::new("tar-posix");
        let mut items = good_tar();
        for item in &mut items {
            item.magic = POSIX;
        }
        items[4].prefix = TOP.into();
        items[4].name = "LICENSE".into();
        let got = unpack_bytes(gz(&tar(&items)), Format::TarGz, &s.dest()).unwrap();
        assert!(got.files.contains(&"LICENSE".to_string()));
    }

    #[test]
    fn a_tar_with_anything_but_files_and_folders_is_refused() {
        for (kind, what) in [
            (b'1', "a hard link"),
            (b'2', "a symbolic link"),
            (b'3', "a character device"),
            (b'4', "a block device"),
            (b'6', "a FIFO"),
            (b'7', "a contiguous file"),
            (b'L', "a GNU long name"),
            (b'x', "a pax header"),
            (b'g', "a global pax header"),
            (b'S', "a sparse file"),
        ] {
            let s = Scratch::new("tar-kind");
            let mut items = good_tar();
            items.push(TarItem {
                kind,
                ..file(&format!("{TOP}/other"), b"")
            });
            refused(
                unpack_bytes(gz(&tar(&items)), Format::TarGz, &s.dest()),
                &s.dest(),
                what,
            );
        }
    }

    /// Names that would climb out, land elsewhere, or that some system cannot make.
    const BAD_NAMES: &[&str] = &[
        "/etc/passwd",
        "../escape",
        "bingle-3d-test/../escape",
        "bingle-3d-test/./bingle-3d2",
        "bingle-3d-test/lib/../../escape",
        "bingle-3d-test//double",
        "bingle-3d-test/C:evil",
        "bingle-3d-test/back\\slash",
        "bingle-3d-test/.hidden",
        "bingle-3d-test/trailing.",
        "bingle-3d-test/CON",
        "bingle-3d-test/nul.txt",
        "bingle-3d-test/com1",
        "bingle-3d-test/Lpt9.log",
        "bingle-3d-test/space name",
        "bingle-3d-test/ünicode",
        "elsewhere/file",
        "bingle-3d-test",
    ];

    #[test]
    fn a_tar_name_that_climbs_out_or_cannot_be_made_is_refused() {
        for name in BAD_NAMES {
            let s = Scratch::new("tar-name");
            let mut items = good_tar();
            items.push(file(name, b"x"));
            let bytes = tar(&items);
            refused(
                unpack_bytes(gz(&bytes), Format::TarGz, &s.dest()),
                &s.dest(),
                name,
            );
        }
        assert!(!std::env::temp_dir().join("escape").exists());
    }

    #[test]
    fn names_that_differ_only_by_case_are_refused() {
        let s = Scratch::new("tar-case");
        let mut items = good_tar();
        items.push(file(&format!("{TOP}/license"), b"again"));
        refused(
            unpack_bytes(gz(&tar(&items)), Format::TarGz, &s.dest()),
            &s.dest(),
            "LICENSE and license",
        );
        let s = Scratch::new("tar-case-folder");
        let mut items = good_tar();
        items.push(file(&format!("{TOP}/LIB"), b"a file named as a folder"));
        refused(
            unpack_bytes(gz(&tar(&items)), Format::TarGz, &s.dest()),
            &s.dest(),
            "lib and LIB",
        );
    }

    #[test]
    fn a_folder_may_come_after_what_it_holds() {
        let s = Scratch::new("tar-folder-late");
        let mut items = good_tar();
        let lib = items.remove(2);
        items.push(lib);
        unpack_bytes(gz(&tar(&items)), Format::TarGz, &s.dest()).unwrap();
        let s = Scratch::new("tar-folder-case");
        let mut items = good_tar();
        items.push(folder(&format!("{TOP}/LIB/")));
        refused(
            unpack_bytes(gz(&tar(&items)), Format::TarGz, &s.dest()),
            &s.dest(),
            "lib/ and LIB/",
        );
    }

    #[test]
    fn a_tar_with_no_program_or_too_much_is_refused() {
        let s = Scratch::new("tar-no-program");
        let items: Vec<_> = good_tar()
            .into_iter()
            .filter(|i| !i.name.ends_with(PROGRAM))
            .collect();
        refused(
            unpack_bytes(gz(&tar(&items)), Format::TarGz, &s.dest()),
            &s.dest(),
            "no program",
        );

        // As many entries as an archive may have, and then one more: a folder named over and over,
        // since each file is synced to the disk, which takes Windows most of a minute for so many.
        let s = Scratch::new("tar-many");
        let mut items = good_tar();
        items.resize_with(MAX_ENTRIES, || folder(&format!("{TOP}/private/")));
        unpack_bytes(gz(&tar(&items)), Format::TarGz, &s.dest()).unwrap();
        let s = Scratch::new("tar-too-many");
        items.push(folder(&format!("{TOP}/private/")));
        refused(
            unpack_bytes(gz(&tar(&items)), Format::TarGz, &s.dest()),
            &s.dest(),
            "too many entries",
        );

        // A header that says more than any file may be: refused before a byte is written.
        let s = Scratch::new("tar-huge");
        let mut bytes = tar_body(&good_tar());
        bytes.extend_from_slice(&header(&TarItem {
            size: Some(MAX_FILE + 1),
            ..file(&format!("{TOP}/huge"), b"")
        }));
        refused(
            unpack_bytes(gz(&bytes), Format::TarGz, &s.dest()),
            &s.dest(),
            "a file over the cap",
        );
    }

    #[test]
    fn a_tar_that_ends_early_or_goes_on_is_refused() {
        let s = Scratch::new("tar-short");
        let mut bytes = tar(&good_tar());
        bytes.truncate(BLOCK * 2 + 10);
        refused(
            unpack_bytes(gz(&bytes), Format::TarGz, &s.dest()),
            &s.dest(),
            "cut part way through a file",
        );

        let s = Scratch::new("tar-no-end");
        let mut bytes = tar(&good_tar());
        while bytes.ends_with(&[0u8; BLOCK]) {
            bytes.truncate(bytes.len() - BLOCK);
        }
        refused(
            unpack_bytes(gz(&bytes), Format::TarGz, &s.dest()),
            &s.dest(),
            "no end blocks",
        );

        let s = Scratch::new("tar-after");
        let mut bytes = tar(&good_tar());
        let n = bytes.len();
        bytes[n - 1] = 1;
        refused(
            unpack_bytes(gz(&bytes), Format::TarGz, &s.dest()),
            &s.dest(),
            "something after the end",
        );

        let s = Scratch::new("tar-checksum");
        let mut bytes = tar(&good_tar());
        bytes[BLOCK + 20] ^= 1;
        refused(
            unpack_bytes(gz(&bytes), Format::TarGz, &s.dest()),
            &s.dest(),
            "a wrong checksum",
        );
    }

    #[test]
    fn a_damaged_gzip_fails() {
        let s = Scratch::new("tar-gzip");
        let mut bytes = gz(&tar(&good_tar()));
        let n = bytes.len();
        bytes[n - 6] ^= 0xff; // in the gzip's CRC
        assert!(unpack_bytes(bytes, Format::TarGz, &s.dest()).is_err());
        assert!(!s.dest().exists());
    }

    #[test]
    fn the_folder_must_be_new() {
        let s = Scratch::new("tar-exists");
        fs::create_dir(s.dest()).unwrap();
        fs::write(s.dest().join("mine"), b"kept").unwrap();
        assert!(unpack_bytes(gz(&tar(&good_tar())), Format::TarGz, &s.dest()).is_err());
        assert_eq!(fs::read(s.dest().join("mine")).unwrap(), b"kept");
    }

    // -- zip, written byte by byte --

    #[derive(Clone)]
    struct ZipItem {
        name: String,
        data: Vec<u8>,
        deflate: bool,
        host: u8,
        external: u32,
        flags: u16,
        method: Option<u16>,
        crc: Option<u32>,
        size: Option<u32>,
        local_name: Option<String>,
    }

    fn zfile(name: &str, data: &[u8]) -> ZipItem {
        ZipItem {
            name: name.into(),
            data: data.to_vec(),
            deflate: true,
            host: HOST_DOS,
            external: 0x20,
            flags: 0,
            method: None,
            crc: None,
            size: None,
            local_name: None,
        }
    }

    fn zfolder(name: &str) -> ZipItem {
        ZipItem {
            deflate: false,
            external: 0x10,
            ..zfile(name, b"")
        }
    }

    fn crc_of(data: &[u8]) -> u32 {
        let mut c = Crc::new();
        c.update(data);
        c.sum()
    }

    fn zip(items: &[ZipItem]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for item in items {
            let packed = if item.deflate {
                let mut e = DeflateEncoder::new(Vec::new(), Compression::default());
                e.write_all(&item.data).unwrap();
                e.finish().unwrap()
            } else {
                item.data.clone()
            };
            let method = item.method.unwrap_or(if item.deflate { 8 } else { 0 });
            let crc = item.crc.unwrap_or(crc_of(&item.data));
            let size = item.size.unwrap_or(item.data.len() as u32);
            let offset = out.len() as u32;
            let local_name = item.local_name.clone().unwrap_or(item.name.clone());
            let mut h = Vec::new();
            h.extend_from_slice(&LOCAL_SIG.to_le_bytes());
            h.extend_from_slice(&20u16.to_le_bytes());
            h.extend_from_slice(&item.flags.to_le_bytes());
            h.extend_from_slice(&method.to_le_bytes());
            h.extend_from_slice(&[0, 0, 0x21, 0]);
            h.extend_from_slice(&crc.to_le_bytes());
            h.extend_from_slice(&(packed.len() as u32).to_le_bytes());
            h.extend_from_slice(&size.to_le_bytes());
            h.extend_from_slice(&(local_name.len() as u16).to_le_bytes());
            h.extend_from_slice(&4u16.to_le_bytes());
            h.extend_from_slice(local_name.as_bytes());
            h.extend_from_slice(&[0xfe, 0xca, 0, 0]); // an extra field, skipped
            out.extend_from_slice(&h);
            out.extend_from_slice(&packed);

            central.extend_from_slice(&CENTRAL_SIG.to_le_bytes());
            central.extend_from_slice(&(((item.host as u16) << 8) | 20).to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&item.flags.to_le_bytes());
            central.extend_from_slice(&method.to_le_bytes());
            central.extend_from_slice(&[0, 0, 0x21, 0]);
            central.extend_from_slice(&crc.to_le_bytes());
            central.extend_from_slice(&(packed.len() as u32).to_le_bytes());
            central.extend_from_slice(&size.to_le_bytes());
            central.extend_from_slice(&(item.name.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&item.external.to_le_bytes());
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(item.name.as_bytes());
        }
        let cd_at = out.len() as u32;
        out.extend_from_slice(&central);
        out.extend_from_slice(&END_SIG.to_le_bytes());
        out.extend_from_slice(&[0, 0, 0, 0]);
        out.extend_from_slice(&(items.len() as u16).to_le_bytes());
        out.extend_from_slice(&(items.len() as u16).to_le_bytes());
        out.extend_from_slice(&(central.len() as u32).to_le_bytes());
        out.extend_from_slice(&cd_at.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    fn good_zip() -> Vec<ZipItem> {
        vec![
            zfolder(&format!("{TOP}/")),
            zfile(&format!("{TOP}/{PROGRAM}"), &[42u8; 5000]),
            ZipItem {
                deflate: false,
                ..zfile(&format!("{TOP}/LICENSE"), b"MIT\n")
            },
        ]
    }

    #[test]
    fn a_zip_unpacks_under_its_top_folder() {
        let s = Scratch::new("zip-good");
        let got = unpack_bytes(zip(&good_zip()), Format::Zip, &s.dest()).unwrap();
        assert_eq!(got.files, ["bingle-3d", "LICENSE"]);
        assert_eq!(fs::read(s.dest().join("bingle-3d")).unwrap(), [42u8; 5000]);
        assert_eq!(fs::read(s.dest().join("LICENSE")).unwrap(), b"MIT\n");
    }

    #[test]
    fn a_release_with_a_private_folder_unpacks() {
        // 0.0.98's archives held 592 entries, a private folder's looks among them: once refused.
        // Most of them are folders here, since each file is synced to the disk.
        let s = Scratch::new("tar-many-looks");
        let mut items = good_tar();
        items.push(folder(&format!("{TOP}/private/")));
        for i in 0..600 {
            items.push(folder(&format!("{TOP}/private/m{i}/")));
        }
        items.push(file(&format!("{TOP}/private/m599/a.glb"), b"glTF"));
        let got = unpack_bytes(gz(&tar(&items)), Format::TarGz, &s.dest()).unwrap();
        assert_eq!(got.files.len(), 4);
        assert!(s.dest().join("private/m599/a.glb").is_file());

        let s = Scratch::new("zip-many-looks");
        let mut items = good_zip();
        items.push(zfolder(&format!("{TOP}/private/")));
        for i in 0..600 {
            items.push(zfolder(&format!("{TOP}/private/m{i}/")));
        }
        items.push(zfile(&format!("{TOP}/private/m599/a.glb"), b"glTF"));
        let got = unpack_bytes(zip(&items), Format::Zip, &s.dest()).unwrap();
        assert_eq!(got.files.len(), 3);
        assert!(s.dest().join("private/m599/a.glb").is_file());
    }

    #[test]
    fn a_zip_with_unix_attributes() {
        let s = Scratch::new("zip-unix");
        let mut items = good_zip();
        for item in &mut items {
            item.host = HOST_UNIX;
            item.external = if item.name.ends_with('/') {
                0o040755 << 16 | 0x10
            } else {
                0o100644 << 16
            };
        }
        unpack_bytes(zip(&items), Format::Zip, &s.dest()).unwrap();

        for (mode, what) in [
            (0o120777u32, "a symbolic link"),
            (0o010644, "a FIFO"),
            (0o060644, "a device"),
        ] {
            let s = Scratch::new("zip-unix-kind");
            let mut items = good_zip();
            items.push(ZipItem {
                host: HOST_UNIX,
                external: mode << 16,
                ..zfile(&format!("{TOP}/other"), b"x")
            });
            refused(
                unpack_bytes(zip(&items), Format::Zip, &s.dest()),
                &s.dest(),
                what,
            );
        }
    }

    #[test]
    fn a_zip_name_that_climbs_out_or_cannot_be_made_is_refused() {
        for name in BAD_NAMES {
            let s = Scratch::new("zip-name");
            let mut items = good_zip();
            items.push(zfile(name, b"x"));
            refused(
                unpack_bytes(zip(&items), Format::Zip, &s.dest()),
                &s.dest(),
                name,
            );
        }
        assert!(!std::env::temp_dir().join("escape").exists());
    }

    #[test]
    fn a_zip_that_says_one_thing_and_holds_another_is_refused() {
        type Change = fn(&mut ZipItem);
        let cases: Vec<(&str, Change)> = vec![
            ("a wrong CRC-32", |i| i.crc = Some(1)),
            ("a size too small", |i| i.size = Some(4999)),
            ("a size too large", |i| i.size = Some(5001)),
            ("encrypted", |i| i.flags = 1),
            ("another method", |i| i.method = Some(12)),
            ("a local name of its own", |i| {
                i.local_name = Some(format!("{TOP}/other"))
            }),
            ("a folder by its attributes, a file by its name", |i| {
                i.external = 0x10
            }),
            ("a reparse point", |i| i.external = 0x420),
            ("made on another host", |i| i.host = 19),
        ];
        for (what, change) in cases {
            let s = Scratch::new("zip-lies");
            let mut items = good_zip();
            change(&mut items[1]);
            refused(
                unpack_bytes(zip(&items), Format::Zip, &s.dest()),
                &s.dest(),
                what,
            );
        }
    }

    #[test]
    fn a_zip_that_is_not_one_zip_is_refused() {
        let base = zip(&good_zip());
        let n = base.len();
        let cases: Vec<(&str, Vec<u8>)> = vec![
            ("a comment", {
                let mut b = base.clone();
                b[n - 2] = 3;
                b.extend_from_slice(b"hey");
                b
            }),
            ("zip64", {
                let mut b = base.clone();
                b[n - 6..n - 2].copy_from_slice(&[0xff; 4]);
                b
            }),
            ("several disks", {
                let mut b = base.clone();
                b[n - 18] = 1;
                b
            }),
            ("something before the end", {
                let mut b = base.clone();
                b.splice(n - 22..n - 22, [0u8; 4]);
                b
            }),
            ("too short", base[..10].to_vec()),
        ];
        for (what, bytes) in cases {
            let s = Scratch::new("zip-shape");
            refused(unpack_bytes(bytes, Format::Zip, &s.dest()), &s.dest(), what);
        }
    }

    #[test]
    fn zip_entries_that_share_their_data_are_refused() {
        // Two directory entries pointing at the same local header: a zip bomb's trick.
        let s = Scratch::new("zip-overlap");
        let mut bytes = zip(&good_zip());
        let n = bytes.len();
        let cd_at = le32(&bytes, n - 6) as usize;
        // The third entry (LICENSE) is made to point at the second's local header.
        let mut at = cd_at;
        let mut offsets = Vec::new();
        for _ in 0..3 {
            offsets.push(at + 42);
            at += 46 + le16(&bytes, at + 28) as usize;
        }
        let second = le32(&bytes, offsets[1]);
        bytes[offsets[2]..offsets[2] + 4].copy_from_slice(&second.to_le_bytes());
        refused(
            unpack_bytes(bytes, Format::Zip, &s.dest()),
            &s.dest(),
            "overlapping entries",
        );
    }

    #[test]
    fn a_zip_with_no_program_is_refused() {
        let s = Scratch::new("zip-no-program");
        let items: Vec<_> = good_zip()
            .into_iter()
            .filter(|i| !i.name.ends_with(PROGRAM))
            .collect();
        refused(
            unpack_bytes(zip(&items), Format::Zip, &s.dest()),
            &s.dest(),
            "no program",
        );
    }

    #[test]
    fn a_zip_bomb_stops_at_its_size() {
        // A file that inflates past what its header says is refused at one byte more.
        let s = Scratch::new("zip-bomb");
        let mut items = good_zip();
        items.push(ZipItem {
            size: Some(1000),
            crc: Some(crc_of(&[0u8; 1000])),
            ..zfile(&format!("{TOP}/bomb"), &vec![0u8; 4 << 20])
        });
        refused(
            unpack_bytes(zip(&items), Format::Zip, &s.dest()),
            &s.dest(),
            "a file longer than it says",
        );
    }

    #[test]
    fn device_names_and_plain_names() {
        for good in [
            "bingle-3d",
            "bingle-3d.exe",
            "LICENSE",
            "lib",
            "libopenxr_loader.so.1",
            "_x",
            "console",
            "com10",
            "lpt",
        ] {
            assert!(part_named(good), "{good}");
        }
        for bad in [
            "", ".", "..", "CON", "con.txt", "Aux", "COM1", "lpt3.dll", "a b", "a.", "-a",
        ] {
            assert!(!part_named(bad), "{bad}");
        }
    }

    #[test]
    fn octal_fields() {
        assert_eq!(octal(b"00000001750\0"), Some(0o1750));
        assert_eq!(octal(b"     1750 \0\0"), Some(0o1750));
        assert_eq!(octal(b"001750\0 "), Some(0o1750));
        assert_eq!(octal(b"0001758\0"), None);
        assert_eq!(octal(b"00017 50\0"), None);
        assert_eq!(octal(b"\0\0\0\0"), None);
        assert_eq!(
            octal(&[0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]),
            None,
            "base-256"
        );
    }

    #[test]
    fn formats_by_name() {
        assert_eq!(
            Format::of("bingle-3d-linux-x86_64.tar.gz"),
            Some(Format::TarGz)
        );
        assert_eq!(
            Format::of("bingle-3d-windows-x86_64.zip"),
            Some(Format::Zip)
        );
        assert_eq!(Format::of("bingle-3d-linux-x86_64.tar"), None);
    }

    // -- archives the system's own tools make, as the release workflow does --

    /// A folder laid out as a release's, made in `scratch`, and the name of its top folder.
    fn release_folder(scratch: &Scratch) -> PathBuf {
        let top = scratch.0.join(TOP);
        fs::create_dir_all(top.join("lib")).unwrap();
        fs::write(top.join(PROGRAM), b"the program").unwrap();
        fs::write(top.join("LICENSE"), b"MIT\n").unwrap();
        fs::write(
            top.join("lib").join("libopenxr_loader.so.1"),
            vec![3u8; 70_000],
        )
        .unwrap();
        top
    }

    fn tool(name: &str) -> bool {
        std::process::Command::new(name)
            .arg("--help")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok()
    }

    #[cfg(unix)]
    #[test]
    fn what_gnu_tar_writes_unpacks() {
        if !tool("tar") {
            eprintln!("no tar here: skipped");
            return;
        }
        let s = Scratch::new("system-tar");
        release_folder(&s);
        let archive = s.0.join("a.tar.gz");
        let ok = std::process::Command::new("tar")
            .current_dir(&s.0)
            .args(["-czf", "a.tar.gz", TOP])
            .status()
            .unwrap()
            .success();
        assert!(ok);
        let mut file = File::open(&archive).unwrap();
        let got = unpack(&mut file, Format::TarGz, TOP, PROGRAM, &s.dest()).unwrap();
        let mut files = got.files.clone();
        files.sort();
        assert_eq!(files, ["LICENSE", "bingle-3d", "lib/libopenxr_loader.so.1"]);
        assert_eq!(
            fs::read(s.dest().join("lib/libopenxr_loader.so.1")).unwrap(),
            vec![3u8; 70_000]
        );
    }

    #[test]
    fn what_7zip_and_info_zip_write_unpacks() {
        let tools: [(&str, &[&str]); 2] = [
            ("7z", &["a", "-tzip", "a.zip", TOP]),
            ("zip", &["-qr", "a.zip", TOP]),
        ];
        for (name, args) in tools {
            if !tool(name) {
                eprintln!("no {name} here: skipped");
                continue;
            }
            let s = Scratch::new(&format!("system-{name}"));
            release_folder(&s);
            let made = std::process::Command::new(name)
                .current_dir(&s.0)
                .args(args)
                .stdout(std::process::Stdio::null())
                .status()
                .is_ok_and(|st| st.success());
            assert!(made, "{name}");
            let mut file = File::open(s.0.join("a.zip")).unwrap();
            let got = unpack(&mut file, Format::Zip, TOP, PROGRAM, &s.dest()).unwrap();
            let mut files = got.files.clone();
            files.sort();
            assert_eq!(
                files,
                ["LICENSE", "bingle-3d", "lib/libopenxr_loader.so.1"],
                "{name}"
            );
            assert_eq!(
                fs::read(s.dest().join(PROGRAM)).unwrap(),
                b"the program",
                "{name}"
            );
        }
    }
}
