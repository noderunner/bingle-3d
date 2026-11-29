# Signed releases

Every release carries a signature for each archive, so a client that is offered a build by a
server can tell whether the project made it. A server only passes the signature on: it has no key
that makes one. (The client does not check one yet; the check is `src/release_signature.rs`, and
using it is a later issue. [docs/plan.md](plan.md), decision 17.)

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
