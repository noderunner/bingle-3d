gilrs-core 0.6.8, patched for bingle-3d
=======================================

A copy of [gilrs-core](https://crates.io/crates/gilrs-core) 0.6.8 as it was published, with one
change, in `src/platform/windows_wgi/gamepad.rs`. The client builds it in place of the published
one (`[patch.crates-io]` in its `Cargo.toml`), on every platform; only Windows is changed.

- **What was wrong.** The loop that reads the controllers kept the new reading as the one to
  compare the next with, and only then passed it over if its time was that of the last one. Steam
  changes what `Windows.Gaming.Input` says of a controller without giving it a new time, so what
  had changed in such a reading was never told of: a press that did nothing, or a button let go
  of that stayed down until it was pressed again.
- **What it does now.** Each reading is compared with the last whatever its time. One that is the
  same says nothing, as before.

Left out: the example, the change log and the lock file. The version after 0.6.8 had not been
published when this was written and still had the fault. **Once a published version has it put
right, take that one and delete this folder** and the patch in `Cargo.toml`.

What follows is the crate's own README.

GilRs Core
==========

[![pipeline status](https://gitlab.com/gilrs-project/gilrs/badges/master/pipeline.svg)](https://gitlab.com/gilrs-project/gilrs-core/commits/master)
[![Minimum rustc version](https://img.shields.io/badge/rustc-1.64.0+-yellow.svg)](https://gitlab.com/gilrs-project/gilrs)

This library is minimal event-based abstraction for working with gamepads. If
you are looking for something more high level, take a look at `gilrs` crate.

Platform specific notes
======================

Linux
-----

On Linux, GilRs read (and write, in case of force feedback) directly from
appropriate `/dev/input/event*` file. This means that user has to have read and
write access to this file. On most distros it shouldn’t be a problem, but if
it is, you will have to create udev rule.

To build GilRs, you will need pkg-config and libudev .pc file. On some
distributions this file is packaged in separate archive (for example
`libudev-dev` in Debian).

License
=======

This project is licensed under the terms of both the Apache License (Version
2.0) and the MIT license. See LICENSE-APACHE and LICENSE-MIT for details.
