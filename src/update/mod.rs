//! The client's own update from the server it plays on (issue #150): it is offered a newer
//! signed build, downloads and checks it, puts it in place and starts again. Built in steps;
//! so far everything but the question and its wiring is here: nothing offers an update yet,
//! and a start's tidy (`install::tidy_here`) finds nothing to do.

pub mod archive;
pub mod download;
pub mod install;
pub mod offer;
