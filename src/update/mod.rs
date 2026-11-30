//! The client's own update from the server it plays on (issue #150): it is offered a newer
//! signed build, downloads and checks it, puts it in place and starts again. Built in steps;
//! so far the archive readers and the offer are here, and nothing calls them yet.

pub mod archive;
pub mod offer;
