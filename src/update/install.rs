//! Putting a checked build in place of the one running, and starting it (issue #150).
//!
//! F is the program's folder, P the program (`bingle-3d`, `bingle-3d.exe`), K the old program
//! kept one version back ([`PREVIOUS`]), U the new build staged inside F (`.update-<version>`).
//! Everything happens inside F, so every rename stays on one filesystem, only F need be
//! writable, and nothing the archive does not hold (the player's own files, a setup file not yet
//! used) is touched. The program moves last: until it does, the old one starts, and every other
//! file works with either. Each step is stopped short by a hook in the tests, and a start's
//! [`tidy`] leaves a client that starts whatever step a stop came at.
//!
//! On Linux a rename over a running program is allowed:
//!
//! 1. delete K; 2. unpack into `U.part`; 3. sync, try the new program (`--version` and the
//!    options it will start with), rename `U.part` to U; 4. rename each other file of U over F's;
//! 5. hard-link P as K (a copy where links are not supported); 6. rename U/P over P;
//! 7. remove U, start P.
//!
//! On Windows a running program can be renamed but not replaced or deleted, so step 1 fails while
//! K runs (and the update with it), step 5 renames P to K, and step 6 moves U/P to P. A stop
//! between 5 and 6 leaves no P: only K can be started then, and its tidy puts U/P in place.
//! A rename that fails at 6 (an antivirus holding the new file) is tried a few times, then 5 is
//! undone.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::archive::{self, Format};
use super::offer::{PROGRAM, Version};

/// The old program, kept beside the new one until the next update: run it to go back.
pub const PREVIOUS: &str = if cfg!(windows) {
    "bingle-3d.previous.exe"
} else {
    "bingle-3d.previous"
};

/// What a staging folder's name starts with.
const STAGED: &str = ".update-";

/// How long the new program has to say its version.
const DRY_RUN_FOR: Duration = Duration::from_secs(10);

/// How the program is replaced: over it (Unix), or moved aside first (Windows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Unix,
    Windows,
}

/// This system's.
pub const WAY: Way = if cfg!(windows) {
    Way::Windows
} else {
    Way::Unix
};

/// The steps of the tables above, which the hook is told of before each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    DeletePrevious,
    Unpack,
    Stage,
    Others,
    KeepPrevious,
    Program,
    RemoveStaged,
}

/// The names in F of an install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub folder: PathBuf,
    pub program: String,
    pub previous: String,
}

impl Place {
    /// The folder `program` (a path to the running program) is in, with the names a release's
    /// program and its kept one have here.
    pub fn of(program: &Path) -> Option<Place> {
        Some(Place {
            folder: program.parent()?.to_path_buf(),
            program: PROGRAM.into(),
            previous: PREVIOUS.into(),
        })
    }

    fn p(&self) -> PathBuf {
        self.folder.join(&self.program)
    }

    fn k(&self) -> PathBuf {
        self.folder.join(&self.previous)
    }
}

/// A build staged: U, and the files in it (paths with `/`, from the archive).
#[derive(Debug)]
pub struct Staged {
    pub dir: PathBuf,
    pub files: Vec<String>,
}

fn go(hook: &mut dyn FnMut(Step) -> io::Result<()>, step: Step) -> Result<(), String> {
    hook(step).map_err(|e| format!("stopped before {step:?}: {e}"))
}

/// Steps 1 to 3: deletes K, unpacks `archive` (a checked build of `version`, whose top folder is
/// `top`) into U, tries its program with `dry_run`, and names U complete.
pub fn stage(
    place: &Place,
    archive: &mut File,
    format: Format,
    top: &str,
    version: &str,
    dry_run: &dyn Fn(&Path) -> Result<(), String>,
    hook: &mut dyn FnMut(Step) -> io::Result<()>,
) -> Result<Staged, String> {
    if Version::parse(version).is_none() {
        return Err(format!("{version:?} is not a release's version"));
    }
    go(hook, Step::DeletePrevious)?;
    match fs::remove_file(place.k()) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        // On Windows, the old program kept is running: the update waits for it.
        Err(e) => return Err(format!("{} cannot be deleted: {e}", place.previous)),
    }
    go(hook, Step::Unpack)?;
    let part = place.folder.join(format!("{STAGED}{version}.part"));
    let dir = place.folder.join(format!("{STAGED}{version}"));
    for old in [&part, &dir] {
        if old.exists() {
            fs::remove_dir_all(old).map_err(|e| format!("{}: {e}", old.display()))?;
        }
    }
    let unpacked =
        archive::unpack(archive, format, top, &place.program, &part).map_err(|e| e.to_string())?;
    go(hook, Step::Stage)?;
    let staged = (|| {
        sync_folder(&part).map_err(|e| e.to_string())?;
        dry_run(&part.join(&place.program))?;
        fs::rename(&part, &dir).map_err(|e| e.to_string())?;
        sync_folder(&place.folder).map_err(|e| e.to_string())
    })();
    if let Err(e) = staged {
        let _ = fs::remove_dir_all(&part);
        return Err(e);
    }
    Ok(Staged {
        dir,
        files: unpacked.files,
    })
}

/// Steps 4 to 7 but the start: puts what `staged` holds in place, the program last, keeping the
/// old one as K.
pub fn swap(
    place: &Place,
    staged: &Staged,
    way: Way,
    hook: &mut dyn FnMut(Step) -> io::Result<()>,
) -> Result<(), String> {
    let at = |p: &Path| format!("{}", p.display());
    go(hook, Step::Others)?;
    for file in staged.files.iter().filter(|f| **f != place.program) {
        let to = place.folder.join(file);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", at(parent)))?;
        }
        fs::rename(staged.dir.join(file), &to).map_err(|e| format!("{}: {e}", at(&to)))?;
    }
    go(hook, Step::KeepPrevious)?;
    let (p, k, new) = (place.p(), place.k(), staged.dir.join(&place.program));
    match way {
        Way::Unix => {
            if fs::hard_link(&p, &k).is_err() {
                fs::copy(&p, &k).map_err(|e| format!("{}: {e}", at(&k)))?;
            }
        }
        Way::Windows => fs::rename(&p, &k).map_err(|e| format!("{}: {e}", at(&p)))?,
    }
    go(hook, Step::Program)?;
    let mut moved = fs::rename(&new, &p);
    if way == Way::Windows {
        for _ in 0..4 {
            if moved.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
            moved = fs::rename(&new, &p);
        }
        if let Err(e) = moved {
            // Step 5 undone: the old program is the program again.
            let _ = fs::rename(&k, &p);
            return Err(format!("{}: {e}", at(&p)));
        }
    } else {
        moved.map_err(|e| format!("{}: {e}", at(&p)))?;
    }
    go(hook, Step::RemoveStaged)?;
    let _ = sync_folder(&place.folder);
    let _ = fs::remove_dir_all(&staged.dir);
    Ok(())
}

/// What a start's tidy did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tidied {
    Nothing,
    /// Staging folders were removed, an update stopped part way.
    Removed,
    /// A stop between steps 5 and 6 on Windows had left no program: the new one is in place now,
    /// and starts next time.
    Recovered,
}

/// Run at every start of a release once it holds the link channel, so never while another copy
/// updates: removes the staging folders an update stopped part way left, and puts the new
/// program in place where a stop left none. It never installs what it was not asked to.
pub fn tidy(place: &Place) -> Tidied {
    let Ok(entries) = fs::read_dir(&place.folder) else {
        return Tidied::Nothing;
    };
    let mut tidied = Tidied::Nothing;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with(STAGED) || !entry.path().is_dir() {
            continue;
        }
        let dir = entry.path();
        let new = dir.join(&place.program);
        if !name.ends_with(".part")
            && !place.p().exists()
            && new.is_file()
            && fs::rename(&new, place.p()).is_ok()
        {
            tidied = Tidied::Recovered;
        }
        match fs::remove_dir_all(&dir) {
            Ok(()) if tidied == Tidied::Nothing => tidied = Tidied::Removed,
            Ok(()) => {}
            Err(e) => bevy::log::warn!("the update: {}: {e}", dir.display()),
        }
    }
    tidied
}

/// The tidy, for the program running now, if it is a release's.
pub fn tidy_here() {
    let release = !cfg!(debug_assertions)
        && Version::parse(env!("CARGO_PKG_VERSION")).is_some()
        && super::offer::OWN_PLATFORM.is_some();
    if !release {
        return;
    }
    let Some(place) = std::env::current_exe().ok().as_deref().and_then(Place::of) else {
        return;
    };
    match tidy(&place) {
        Tidied::Nothing => {}
        Tidied::Removed => bevy::log::info!("the update: an update stopped part way was removed"),
        Tidied::Recovered => {
            bevy::log::info!("the update: the new program is in place, and starts next time")
        }
    }
}

#[cfg(unix)]
fn sync_folder(dir: &Path) -> io::Result<()> {
    File::open(dir)?.sync_all()
}

#[cfg(not(unix))]
fn sync_folder(_: &Path) -> io::Result<()> {
    Ok(())
}

/// Runs the new `program` with the options it will be started with and `--version`: it must say
/// exactly `bingle-3d <version>` within [`DRY_RUN_FOR`]. A program that does not start on this
/// machine, or no longer knows an option, is not installed.
pub fn dry_run(program: &Path, options: &[String], version: &str) -> Result<(), String> {
    let mut command = Command::new(program);
    command
        .args(options)
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    // A program just written can be busy for a moment on Linux, while a process another thread
    // started between fork and exec still holds it open.
    let mut child = None;
    for _ in 0..5 {
        match command.spawn() {
            Ok(c) => {
                child = Some(c);
                break;
            }
            Err(e) if e.kind() == io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(format!("the new program does not start: {e}")),
        }
    }
    let mut child = child.ok_or("the new program stays busy")?;
    let mut out = child.stdout.take().expect("piped");
    let reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = (&mut out).take(4096).read_to_end(&mut text);
        text
    });
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if started.elapsed() > DRY_RUN_FOR {
            let _ = child.kill();
            let _ = child.wait();
            return Err("the new program did not say its version in time".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let said = reader.join().unwrap_or_default();
    let said = String::from_utf8_lossy(&said);
    let want = format!("bingle-3d {version}");
    if !status.success() || said.trim_end() != want {
        return Err(format!(
            "the new program said {:?} ({status}), not {want:?}",
            said.trim_end()
        ));
    }
    Ok(())
}

/// The options that say how the client runs, carried on to the new program; their values with
/// them. Never one that does something once (a game to watch, a friend to call, a link, a setup
/// file), which would do it twice.
const CARRIED_FLAGS: &[&str] = &[
    "--fullscreen",
    "--windowed",
    "--desktop",
    "--hud",
    "--vr-ui",
    "--vr-hand",
    "--vr-pull",
    "--vr-slate",
    "--vr-window",
    "--vr-mirror",
    "--no-bloom",
    "--no-dof",
    "--legal-moves",
    "--no-audio-devices",
    "--relay-only",
    "--frame-times",
];
const CARRIED_VALUED: &[&str] = &[
    "--server",
    "--private-dir",
    "--environment",
    "--max-fps",
    "--vr-refresh",
    "--table-size",
    "--vr-trade",
];
/// Every other option that takes a value, whose value is left out with it.
const OTHER_VALUED: &[&str] = &[
    "--watch",
    "--watch-bots",
    "--play-bot",
    "--host",
    "--join",
    "--new-game",
    "--test-room",
    "--at-ply",
    "--talk",
    "--menu",
    "--card",
    "--call",
    "--setup",
    "--view",
    "--center-on",
    "--models",
    "--card-face",
    "--card-back",
    "--test-hand",
    "--frames",
    "--screenshot",
    "--card-pictures",
    // The new program's would be written over the old one's.
    "--telemetry",
    "--updated-from",
];

/// The options of `args` (as the program was started, without its name) carried on to the new
/// program, in the form each came in (`--x v` or `--x=v`). `--link` and all after it are left out.
pub fn carried(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let (name, inline) = match arg.split_once('=') {
            Some((n, _)) if n.starts_with("--") => (n, true),
            _ => (arg.as_str(), false),
        };
        if name == "--link" {
            break;
        }
        if CARRIED_FLAGS.contains(&name) && !inline {
            out.push(arg.clone());
        } else if CARRIED_VALUED.contains(&name) {
            out.push(arg.clone());
            if !inline && let Some(value) = args.next() {
                out.push(value.clone());
            }
        } else if OTHER_VALUED.contains(&name) && !inline {
            args.next();
        }
    }
    out
}

/// Starts the new program, `place`'s P, with `options` and `--updated-from <old version>`, and
/// leaves it running: the caller then quits.
pub fn restart(place: &Place, options: &[String], old_version: &str) -> io::Result<()> {
    Command::new(place.p())
        .args(options)
        .arg("--updated-from")
        .arg(old_version)
        .stdin(Stdio::null())
        .spawn()
        .map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::archive::tests::{file, folder, gz, tar};
    use std::io::Write;

    /// Writes `bytes` to a new file at `path`, synced: what a test's made-up program is.
    fn write_synced(path: &Path, bytes: &[u8]) {
        let mut f = File::create(path).unwrap();
        f.write_all(bytes).unwrap();
        f.sync_all().unwrap();
    }

    const TOP: &str = "bingle-3d-test";
    const VERSION: &str = "0.0.20";

    /// F with an old install in it: P, K from an update before, `lib/` with a loader, LICENSE,
    /// and a file of the player's.
    struct Install {
        root: PathBuf,
        place: Place,
    }

    impl Install {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir()
                .join(format!("bingle-3d-install-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let folder = root.join("F");
            fs::create_dir_all(folder.join("lib")).unwrap();
            let place = Place {
                folder,
                program: "bingle-3d".into(),
                previous: "bingle-3d.previous".into(),
            };
            write_synced(&place.p(), b"old program");
            write_synced(&place.k(), b"older program");
            write_synced(&place.folder.join("lib/loader"), b"old loader");
            write_synced(&place.folder.join("LICENSE"), b"old licence");
            write_synced(&place.folder.join("mine.txt"), b"the player's");
            Install { root, place }
        }

        fn read(&self, name: &str) -> Option<String> {
            fs::read_to_string(self.place.folder.join(name)).ok()
        }

        /// What is in F, by name, the staging folders among it.
        fn names(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(&self.place.folder)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Install {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    /// The new build's archive, written to a file in `root`.
    fn new_build(root: &Path) -> File {
        let bytes = gz(&tar(&[
            folder(&format!("{TOP}/")),
            file(&format!("{TOP}/bingle-3d"), b"new program"),
            folder(&format!("{TOP}/lib/")),
            file(&format!("{TOP}/lib/loader"), b"new loader"),
            file(&format!("{TOP}/LICENSE"), b"new licence"),
        ]));
        let path = root.join("build.tar.gz");
        fs::write(&path, bytes).unwrap();
        File::open(path).unwrap()
    }

    fn ok(_: &Path) -> Result<(), String> {
        Ok(())
    }

    /// Installs the new build, stopping before `stop` (None: all the way), and returns whether
    /// it got to the end.
    fn install(i: &Install, way: Way, stop: Option<Step>) -> bool {
        let mut hook = |step: Step| {
            if Some(step) == stop {
                Err(io::Error::other("stopped"))
            } else {
                Ok(())
            }
        };
        let mut archive = new_build(&i.root);
        let staged = match stage(
            &i.place,
            &mut archive,
            Format::TarGz,
            TOP,
            VERSION,
            &ok,
            &mut hook,
        ) {
            Ok(s) => s,
            Err(_) => return false,
        };
        swap(&i.place, &staged, way, &mut hook).is_ok()
    }

    const STEPS: [Step; 7] = [
        Step::DeletePrevious,
        Step::Unpack,
        Step::Stage,
        Step::Others,
        Step::KeepPrevious,
        Step::Program,
        Step::RemoveStaged,
    ];

    /// After a stop before `stop` (None: none) and a start's tidy: (P, K, LICENSE).
    fn after(
        way: Way,
        stop: Option<Step>,
    ) -> (Option<String>, Option<String>, Option<String>, Tidied) {
        let i = Install::new(&format!("{way:?}-{stop:?}"));
        let done = install(&i, way, stop);
        assert_eq!(done, stop.is_none(), "{way:?}, stopped before {stop:?}");
        let tidied = tidy(&i.place);
        let names = i.names();
        assert!(
            names.iter().all(|n| !n.starts_with(STAGED)),
            "{way:?}, stopped before {stop:?}: {names:?}"
        );
        assert_eq!(i.read("mine.txt").as_deref(), Some("the player's"));
        assert_eq!(
            tidy(&i.place),
            Tidied::Nothing,
            "a second tidy finds nothing"
        );
        (
            i.read("bingle-3d"),
            i.read("bingle-3d.previous"),
            i.read("LICENSE"),
            tidied,
        )
    }

    fn s(text: &str) -> Option<String> {
        Some(text.into())
    }

    #[test]
    fn stopped_at_any_step_a_client_still_starts() {
        use Tidied::*;
        for way in [Way::Unix, Way::Windows] {
            let windows = way == Way::Windows;
            let want = [
                // Stopped before: P, K, LICENSE, what the tidy did.
                (
                    Step::DeletePrevious,
                    s("old program"),
                    s("older program"),
                    s("old licence"),
                    Nothing,
                ),
                (
                    Step::Unpack,
                    s("old program"),
                    None,
                    s("old licence"),
                    Nothing,
                ),
                (
                    Step::Stage,
                    s("old program"),
                    None,
                    s("old licence"),
                    Removed,
                ),
                (
                    Step::Others,
                    s("old program"),
                    None,
                    s("old licence"),
                    Removed,
                ),
                (
                    Step::KeepPrevious,
                    s("old program"),
                    None,
                    s("new licence"),
                    Removed,
                ),
                (
                    Step::Program,
                    // Windows: P was moved aside, and the tidy puts the new one in place.
                    if windows {
                        s("new program")
                    } else {
                        s("old program")
                    },
                    s("old program"),
                    s("new licence"),
                    if windows { Recovered } else { Removed },
                ),
                (
                    Step::RemoveStaged,
                    s("new program"),
                    s("old program"),
                    s("new licence"),
                    Removed,
                ),
            ];
            for (stop, p, k, licence, tidied) in want {
                assert_eq!(
                    after(way, Some(stop)),
                    (p, k, licence, tidied),
                    "{way:?}, before {stop:?}"
                );
            }
            assert_eq!(
                after(way, None),
                (
                    s("new program"),
                    s("old program"),
                    s("new licence"),
                    Nothing
                ),
                "{way:?}, all the way"
            );
        }
        assert_eq!(STEPS.len(), 7);
    }

    #[test]
    fn the_new_files_go_where_the_old_were() {
        let i = Install::new("files");
        assert!(install(&i, WAY, None));
        assert_eq!(i.read("lib/loader").as_deref(), Some("new loader"));
        assert_eq!(
            i.names(),
            [
                "LICENSE",
                "bingle-3d",
                "bingle-3d.previous",
                "lib",
                "mine.txt"
            ]
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(i.place.p()).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o755);
        }
    }

    #[test]
    fn a_new_program_that_fails_its_dry_run_is_not_installed() {
        let i = Install::new("dry-run");
        let mut archive = new_build(&i.root);
        let refuse = |p: &Path| -> Result<(), String> {
            assert_eq!(
                fs::read(p).unwrap(),
                b"new program",
                "the staged program is tried"
            );
            Err("no".into())
        };
        let mut hook = |_: Step| Ok(());
        assert!(
            stage(
                &i.place,
                &mut archive,
                Format::TarGz,
                TOP,
                VERSION,
                &refuse,
                &mut hook
            )
            .is_err()
        );
        assert_eq!(i.read("bingle-3d").as_deref(), Some("old program"));
        assert!(
            i.names().iter().all(|n| !n.starts_with(STAGED)),
            "{:?}",
            i.names()
        );
    }

    #[test]
    fn a_program_that_will_not_move_into_place_on_windows_leaves_the_old_one() {
        let i = Install::new("windows-undo");
        let mut archive = new_build(&i.root);
        let staged = stage(
            &i.place,
            &mut archive,
            Format::TarGz,
            TOP,
            VERSION,
            &ok,
            &mut |_| Ok(()),
        )
        .unwrap();
        let new = staged.dir.join("bingle-3d");
        // Something holds the new program: here, it is simply gone.
        let mut hook = |step: Step| {
            if step == Step::Program {
                fs::remove_file(&new)?;
            }
            Ok(())
        };
        assert!(swap(&i.place, &staged, Way::Windows, &mut hook).is_err());
        assert_eq!(
            i.read("bingle-3d").as_deref(),
            Some("old program"),
            "step 5 is undone"
        );
    }

    #[test]
    fn an_archive_refused_leaves_everything_as_it_was() {
        let i = Install::new("refused");
        let path = i.root.join("bad.tar.gz");
        fs::write(&path, gz(&tar(&[file("elsewhere/bingle-3d", b"x")]))).unwrap();
        let mut archive = File::open(path).unwrap();
        assert!(
            stage(
                &i.place,
                &mut archive,
                Format::TarGz,
                TOP,
                VERSION,
                &ok,
                &mut |_| Ok(())
            )
            .is_err()
        );
        assert_eq!(
            i.names(),
            ["LICENSE", "bingle-3d", "lib", "mine.txt"],
            "only K is gone"
        );
        assert!(
            stage(
                &i.place,
                &mut new_build(&i.root),
                Format::TarGz,
                TOP,
                "0.0.20-dev",
                &ok,
                &mut |_| Ok(())
            )
            .is_err()
        );
    }

    #[test]
    fn the_tidy_leaves_a_folder_with_nothing_staged_alone() {
        let i = Install::new("tidy");
        fs::create_dir(i.place.folder.join(".config")).unwrap();
        fs::write(
            i.place.folder.join(".update-notes"),
            b"a file, not a folder",
        )
        .unwrap();
        assert_eq!(tidy(&i.place), Tidied::Nothing);
        assert!(i.place.folder.join(".config").exists());
        assert!(i.place.folder.join(".update-notes").exists());
    }

    #[test]
    fn options_carried_on() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            carried(&args(&[
                "--server",
                "games.example.com",
                "--watch",
                "ABCD",
                "--windowed",
                "--max-fps=30",
                "--talk",
                "ana",
                "--private-dir=/x y",
                "--frames",
                "10",
                "--no-bloom",
                "--models",
                "knight",
                "--no-dof",
                "--setup",
                "s.toml",
                "--relay-only",
                "--link",
                "bingle-3d://join?x",
                "--desktop",
            ])),
            args(&[
                "--server",
                "games.example.com",
                "--windowed",
                "--max-fps=30",
                "--private-dir=/x y",
                "--no-bloom",
                "--no-dof",
                "--relay-only"
            ]),
        );
        assert_eq!(
            carried(&args(&["--updated-from", "0.0.19", "--fullscreen"])),
            args(&["--fullscreen"])
        );
        assert!(
            carried(&args(&["--new-game", "--windowed"])).is_empty(),
            "a value is a value"
        );
    }

    /// Every option the usage lists is either carried on or left out on purpose, so a new one
    /// is classified when it is added.
    #[test]
    fn every_option_is_carried_or_not() {
        let mut once = vec![
            "--sign-in",
            "--chat",
            "--global-chat",
            "--friends",
            "--voice",
            "--voice-check",
            "--link",
            "--register-link",
            "--unregister-link",
            "--showcase",
            "--test-deal",
            "--no-panels",
            "--loading-screen",
            "--vr",
            "-h",
            "--help",
            "--version",
        ];
        once.extend_from_slice(OTHER_VALUED);
        for line in crate::cli::USAGE.lines() {
            let Some(option) = line.split_whitespace().next() else {
                continue;
            };
            let option = option.trim_end_matches(',');
            if !option.starts_with('-') || !line.starts_with("  -") {
                continue;
            }
            assert!(
                CARRIED_FLAGS.contains(&option)
                    || CARRIED_VALUED.contains(&option)
                    || once.contains(&option),
                "{option} is neither carried nor left out"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_dry_run_runs_the_program() {
        use std::os::unix::fs::PermissionsExt;
        let i = Install::new("dry");
        let script = |name: &str, body: &str| {
            let path = i.root.join(name);
            write_synced(&path, format!("#!/bin/sh\n{body}\n").as_bytes());
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            path
        };
        let says = script(
            "says",
            r#"[ "$1" = "--windowed" ] && [ "$2" = "--version" ] && echo "bingle-3d 0.0.20""#,
        );
        let windowed = ["--windowed".to_string()];
        assert_eq!(dry_run(&says, &windowed, VERSION), Ok(()));
        assert!(
            dry_run(&says, &windowed, "0.0.21").is_err(),
            "another version"
        );
        assert!(
            dry_run(&says, &[], VERSION).is_err(),
            "options not passed on"
        );
        let fails = script("fails", "echo 'bingle-3d 0.0.20'; exit 2");
        assert!(
            dry_run(&fails, &[], VERSION).is_err(),
            "exits with an error"
        );
        assert!(
            dry_run(&i.root.join("none"), &[], VERSION).is_err(),
            "no program"
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_new_program_is_started_with_the_options_and_where_it_came_from() {
        use std::os::unix::fs::PermissionsExt;
        let i = Install::new("restart");
        let said = i.root.join("said");
        write_synced(
            &i.place.p(),
            format!(
                "#!/bin/sh\necho \"$@\" > '{}.tmp' && mv '{0}.tmp' '{0}'\n",
                said.display()
            )
            .as_bytes(),
        );
        fs::set_permissions(i.place.p(), fs::Permissions::from_mode(0o755)).unwrap();
        let options = ["--server".to_string(), "localhost:8080".to_string()];
        let mut tries = 0;
        while restart(&i.place, &options, "0.0.19").is_err() && tries < 5 {
            // Busy for a moment, as in `dry_run`.
            tries += 1;
            std::thread::sleep(Duration::from_millis(50));
        }
        let started = Instant::now();
        while !said.exists() && started.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(
            fs::read_to_string(&said).unwrap().trim_end(),
            "--server localhost:8080 --updated-from 0.0.19"
        );
    }
}
