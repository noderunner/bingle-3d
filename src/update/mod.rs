//! The client's own update from the server it plays on (issue #150): it is offered a newer
//! signed build, downloads and checks it, puts it in place and starts again. Built in steps;
//! so far the archive readers, the offer and the download are here, and nothing calls them yet.

pub mod archive;
pub mod download;
pub mod offer;
