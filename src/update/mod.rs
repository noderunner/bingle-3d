//! The client's own update from the server it plays on (issue #150): it is offered a newer
//! signed build, downloads and checks it, puts it in place and starts again.
//!
//! - `offer`: whether the server offers this copy a build, decided by one plain function.
//! - `download`: the build fetched a range at a time, and checked before it is read.
//! - `archive`: its `.tar.gz` or `.zip` unpacked, strictly.
//! - `install`: the build staged, tried, swapped in file by file, and started.
//! - `panel`: the question, the progress and what the player is told.
//!
//! [`Updater`] is what the network thread holds; the app sends it `Request::LookForUpdate` once
//! a run, from a player's start on the main screen, and `Request::Update` with the player's
//! answer.

pub mod archive;
pub mod download;
pub mod install;
pub mod offer;
pub mod panel;

use crate::net::api::ClientBuild;
use crate::net::session::Session;
use crate::release_signature;
use download::{Download, Failure, Step};

/// What the network thread says of the update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    /// What the server offers, if anything.
    Offer(offer::Offer),
    /// So many bytes of so many are here.
    Progress {
        done: u64,
        total: u64,
    },
    /// It is all here and checked: it is being put in place.
    Installing,
    /// It is in place: the program, started again, is the new one.
    Installed,
    Failed(Failed),
}

/// What the player is told when an update does not happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failed {
    NotDownloaded,
    NotChecked,
    NotInstalled,
    /// It is installed, but the new program did not start: the player starts it.
    StartAgain,
}

/// The player's answer, for the network thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    /// Download and install this build, which `Offer::Install` named.
    Download(ClientBuild),
    /// Stop downloading: what came is kept, to go on from next time.
    Stop,
}

/// The update, on the network thread.
#[derive(Default)]
pub struct Updater {
    download: Option<Download>,
}

impl Updater {
    /// Whether there is a download to step.
    pub fn busy(&self) -> bool {
        self.download.is_some()
    }

    /// What the server in use offers this copy, a player's start that holds the link channel.
    /// A server that offers no builds, or cannot be asked, offers nothing, and says nothing.
    pub fn look(&self, session: &Session) -> News {
        let here = offer::Here::now(session.own_server(), true);
        let offer = match session.client_builds() {
            Ok(listing) => {
                match offer::weigh(&here, &listing.builds, &release_signature::accepted_keys()) {
                    Ok(offer) => offer,
                    Err(why) => {
                        bevy::log::info!("the update: nothing on offer ({why})");
                        offer::Offer::Nothing
                    }
                }
            }
            Err(problem) => {
                bevy::log::info!("the update: nothing on offer ({})", problem.message());
                offer::Offer::Nothing
            }
        };
        News::Offer(offer)
    }

    /// Acts on the player's answer.
    pub fn call(&mut self, call: Call) -> Option<News> {
        match call {
            Call::Stop => {
                self.download = None;
                None
            }
            Call::Download(build) => {
                let platform = offer::OWN_PLATFORM?;
                match Download::start(download::folder(), build, platform) {
                    Ok(d) => {
                        self.download = Some(d);
                        None
                    }
                    Err(e) => {
                        bevy::log::warn!("the update: {e}");
                        Some(News::Failed(Failed::NotDownloaded))
                    }
                }
            }
        }
    }

    /// Asks for the next range, or, once the build is here and checked, puts it in place. `say`
    /// takes what the player is to see before the install, which takes a moment.
    pub fn step(&mut self, session: &Session, say: &mut dyn FnMut(News)) -> Option<News> {
        let d = self.download.as_mut()?;
        let keys = release_signature::accepted_keys();
        match d.step(session, &keys) {
            Step::Progress { done, total } => Some(News::Progress { done, total }),
            Step::Done(result) => {
                let build = d.build().clone();
                self.download = None;
                Some(match result {
                    Err(Failure::NotDownloaded(why)) => {
                        bevy::log::warn!("the update: not downloaded: {why}");
                        News::Failed(Failed::NotDownloaded)
                    }
                    Err(Failure::NotChecked(why)) => {
                        bevy::log::warn!("the update: not checked: {why}");
                        News::Failed(Failed::NotChecked)
                    }
                    Ok(checked) => {
                        say(News::Installing);
                        match put_in_place(checked, &build) {
                            Ok(()) => News::Installed,
                            Err(why) => {
                                bevy::log::warn!("the update: not installed: {why}");
                                News::Failed(Failed::NotInstalled)
                            }
                        }
                    }
                })
            }
        }
    }
}

/// Stages a checked build beside the program, tries it, and swaps it in (`install`). The
/// downloaded archive is deleted either way: a new try downloads it again.
fn put_in_place(checked: download::Checked, build: &ClientBuild) -> Result<(), String> {
    let download::Checked { mut file, path } = checked;
    let result = (|| {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let place = install::Place::of(&exe).ok_or("the program's folder is not known")?;
        let format = archive::Format::of(&build.file).ok_or("not a release's archive")?;
        let top = build
            .file
            .strip_suffix(".tar.gz")
            .or_else(|| build.file.strip_suffix(".zip"))
            .ok_or("not a release's archive")?;
        let options = install::carried(&std::env::args().skip(1).collect::<Vec<_>>());
        let dry_run =
            |program: &std::path::Path| install::dry_run(program, &options, &build.version);
        let staged = install::stage(
            &place,
            &mut file,
            format,
            top,
            &build.version,
            &dry_run,
            &mut |_| Ok(()),
        )?;
        install::swap(&place, &staged, install::WAY, &mut |_| Ok(()))
    })();
    drop(file);
    let _ = std::fs::remove_file(&path);
    result
}
