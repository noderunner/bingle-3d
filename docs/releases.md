# Signed releases

Every release carries a signature for each archive, so a client that is offered a build by a
server can tell whether the project made it. A server only passes the signature on: it has no key
that makes one. The client checks it before it offers, and again before it installs, an update
(*Updating in place*, below; [docs/plan.md](plan.md), decisions 17 and 18).

## What is signed

For an archive, four lines, each ended by one LF (`\n`), in ASCII, in this order:

```
bingle-3d release 1
version: 0.0.3
platform: linux-x86_64
sha256: <64 lowercase hex digits>
```

- `version` is `MAJOR.MINOR.PATCH` in digits: the release's tag without its `v`, as `release.json`
  writes it.
- `platform` is the one in the archive's name, `bingle-3d-<platform>.zip` or `.tar.gz`
  (`windows-x86_64`, `linux-x86_64`, `steam-frame`).
- `sha256` is the SHA-256 of the archive's bytes, as `GET /api/client` gives it.

The signature is Ed25519 over exactly those bytes. Binding the version stops an old build being
offered as a newer one, and the platform one build as another. `src/release_signature.rs`
(`signed_text`) is the one definition, used by the client's check and by the workflow's tool.

## A `.sig` file

`<archive>.sig` (`bingle-3d-linux-x86_64.tar.gz.sig`) is the 64-byte signature in standard base64
(RFC 4648, with `=` padding: 88 characters) and one LF: **89 bytes of plain text**, nothing else.
No spaces, no CR, no second line. A client refuses anything else.

An operator copies each `.sig` into the version's folder with its archive and `release.json`
(Bingle's `docs/client-builds.md`):

```
0.0.3/
  bingle-3d-linux-x86_64.tar.gz
  bingle-3d-linux-x86_64.tar.gz.sig
  bingle-3d-windows-x86_64.zip
  bingle-3d-windows-x86_64.zip.sig
  release.json
```

`release.json` is not signed: what it says (the API) only decides whether a server offers a build.

## How a release is signed

The release workflow's `sign` job runs on a merge into main, after the builds, and nowhere else.

- The private key (Ed25519, PEM, PKCS#8, as `openssl genpkey -algorithm ed25519` writes) is the secret
  `RELEASE_SIGNING_KEY` of the Actions **environment** `releases`, whose deployments are limited to
  `main`. It is not a repository secret: those can be read by a run of any branch pushed here.
  The `sign` job declares `environment: releases`; no other job is given the secret.
- The environment's name in the workflow must be exactly the one in the repository's settings (`releases`): a name that does not exist is created empty and unprotected, not refused.
- The secret reaches one step, the one that signs, as an environment variable. It is never a
  command-line argument, never printed, never written to a file.
- `tools/release-sign` (a package of its own that needs `ring` only, built before that step) signs
  each archive, then checks the signature against the public keys in the source. A missing secret,
  a secret that is not the committed key's, or a bad signature fails the release. A second step
  checks every archive again with no secret in reach.
- The signatures are published with the archives.

Check a release's signature by hand, with the archives and `.sig` files beside each other:

```sh
cargo run --release --manifest-path tools/release-sign/Cargo.toml -- \
  verify 0.0.3 bingle-3d-linux-x86_64.tar.gz
```

## The keys the client accepts

`ACCEPTED_KEY_PEMS` in `src/release_signature.rs` is a list of public keys (PEM); a signature by any
of them is good. The first is the maintainer's.

**Changing the key**, because it is due or after a loss, in this order:

1. Make a new Ed25519 key pair. Put its public PEM **after** the old one in `ACCEPTED_KEY_PEMS`
   and ship that in a release (signed by the old key). Clients that update accept both.
2. Replace the secret `RELEASE_SIGNING_KEY` with the new private key. The sign job checks against
   the list, so it works as soon as the list has the new key. Releases from then on are signed
   with the new key.
3. Once clients have updated past step 1, remove the old key from the list in a later release.

**If the private key is lost** (not leaked): nothing can be signed with it, and nothing signed
before stops being good. Do step 1 and 2 above at once; a client too old to have the new key cannot
take an update, and is reinstalled by hand.

**If the private key is leaked**: whoever has it can sign a program that every client accepts,
until the key is out of the list.

1. Delete the secret from the `releases` environment, and the leaked key's other copies.
2. Make a new key pair and ship a release that lists **only** the new public key (take the old one
   out in the same change). It must be signed with the new key, so set the secret first.
3. Clients that have not yet updated still accept the old key and cannot take that update: tell
   players to reinstall from the releases page, and tell server operators to drop the builds signed
   by the old key from their folders.
4. Look at how the key leaked, and at the workflow runs that could have used it.

The `.sig` files of earlier releases are not re-made: a client that accepts only the new key
refuses them, which is the point.

## Updating in place

A client updates itself from the server it plays on (issue #150; `src/update/`).

**What a player sees.** Once a run, when the main screen is first up and connected, the client
asks its server (`GET /api/client`) whether a newer build is on offer. If one is, it asks:
*Update to 0.0.21?* *Not now* asks nothing more this run. *Update* shows the download, with
*Stop*; a download stopped goes on from where it was the next time. Then the window closes and
the new version opens on the main screen, signed in as before. Where the program's folder cannot
be written (a system folder, a read-only disk), the client says instead where the server has the
build (`<server>/client`), and installs nothing.

**When nothing is offered.** A build from the source (`-dev`) or a debug build; the Steam Frame
(uploaded with its own tool); the old program kept (below), or a copy renamed; a server the client
was pointed at by a link or by `--server` for one run, rather than the one `config.toml` names; a
script's run (`--frames`, `--watch`…) or a second copy; and any build that is not newer (compared
as numbers), not this platform's release archive, over 1 GiB, or **not signed by a key the
client accepts**, for this client's own platform. A server that offers no builds says nothing.
The player is told nothing then, and the log says why (`the update: nothing on offer (…)`).

**The limits are the installed copy's.** A copy refuses a build by the limits it was built with,
so a release past an older copy's can only reach it by hand. Copies before 0.0.99 refused an
archive over 256 MiB or of over 256 entries, which a release with a private folder's looks in it
is (0.0.98: 373 MB, 592 entries): those copies are updated by hand once.

**What is checked, and when.** The signature, before the question is asked. After the download
(kept in the client's cache folder, `update/<sha256>.part`): the length, the SHA-256 and the
signature again, through the one open handle the archive is then unpacked from. The archive is
read strictly (`src/update/archive.rs`): only files and folders under the one top folder, with
names any system can make, at most 4,096 of them and 2 GiB in all; anything else refuses it whole. The new program is
run once with `--version` and the options it will be started with, and must answer with its
version. A build that fails any of these is deleted, and the player told it could not be checked
or installed.

**How it is put in place.** Inside the program's folder, file by file, the program last: unpacked
to `.update-<version>`, the other files moved over the old, the old program kept as
`bingle-3d.previous` (`.exe`), and the new program moved into place (on Windows the running
program is moved aside first, as it cannot be replaced). A stop at any point leaves a client that
starts; the next start tidies what was left. Files in the folder that the archive does not hold
(a setup file not yet used, anything a player put there) are not touched, and the config and keys
are elsewhere.

**Going back.** Run `bingle-3d.previous` in the same folder: it is the version before, with the
same config, and offers no update. To stay on it, delete `bingle-3d` and rename it. The next update
replaces it. Every version is also on the releases page.

**What an operator does.** Run Bingle at API 1.47 or later (what the client needs) with `BINGLE_CLIENT_BUILDS`, and keep
each version's archives with their `.sig` files and `release.json`, as the release publishes them
(Bingle's `docs/client-builds.md`); restart the server after adding a version. A build with no
`.sig` is still on the server's page for people to download, and never offered as an update. A
build of a client made locally is not signed, so it is never offered either.
