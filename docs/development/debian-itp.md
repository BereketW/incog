# Getting Incog into Debian (and from there, Ubuntu)

Debian packaging lives in `packaging/debian-official/debian/`. It builds from
Debian's own Rust crates, offline, linking the system `libsqlite3` instead of
the bundled copy release builds use (`--no-default-features --features
incog-cli/tray`). The tray icon is implemented on `zbus`, which Debian has. The `debian/` directory
at the top of the repository is different: it builds the `.deb` attached to
GitHub releases and the APT repository, with crates from crates.io.

The packaging is checked on every change by `.github/workflows/distro.yml`
(`packaging/ci/debian-unstable.sh`): built in `debian:sid` with
`dpkg-buildpackage`, linted with `lintian`, installed and run.

**Status:** the ITP is filed as [#1156660](https://bugs.debian.org/1156660) (2026-12-07). Next: upload to mentors.debian.net and ask for a sponsor.

## Steps

1. **File the Intent to Package (ITP) bug.** Send the text below to
   `submit@bugs.debian.org` (or run `reportbug wnpp`, choose ITP and paste the
   description). Debian replies with a bug number.
2. Put the bug number in `packaging/debian-official/debian/changelog`
   (`Closes: #NNNNNN`).
3. **Find a sponsor.** Only Debian Developers can upload. Ask the Debian Rust
   team (Matrix `#debian-rust:matrix.org`, mailing list
   `debian-rust@lists.debian.org`) or post an RFS ("request for sponsorship")
   bug against the `sponsorship-requests` pseudo-package with the package on
   [mentors.debian.net](https://mentors.debian.net). Link the ITP.
4. The sponsor reviews and uploads to unstable. After about five days without
   release-critical bugs it reaches testing. Ubuntu imports it for its next
   release automatically.

## ITP text

```
To: submit@bugs.debian.org
Subject: ITP: incog -- incognito mode for the terminal

Package: wnpp
Severity: wishlist
Owner: Bereket Wolde <bereketsodenoo@gmail.com>
X-Debbugs-Cc: debian-devel@lists.debian.org, debian-rust@lists.debian.org

* Package name    : incog
  Version         : 0.1.13
  Upstream Contact: Bereket Wolde <https://github.com/BereketW>
* URL             : https://incog.bereketw.me
* License         : Apache-2.0 or MIT
  Programming Lang: Rust
  Description     : incognito mode for the terminal

Incog runs your shell, or a single command, in a Bubblewrap sandbox: a
throwaway home that is deleted on exit, separate persistent profiles for
work and personal identities (git, SSH, Claude Code, Codex), and hardened
policies for untrusted code and AI coding agents, enforced with
namespaces, Landlock and seccomp. It works in the terminal you already
use and needs no root.

Why package it: people increasingly run AI coding agents and other code
they do not fully trust in their terminal, with their SSH keys, cloud
tokens and logins one directory away. Incog keeps those out, with policies
whose isolation is measured by an audit shipped with the source
(https://incog.bereketw.me/security.html). Similar tools in Debian are
bubblewrap and firejail; Incog builds on bubblewrap and is aimed at
interactive terminal use and per-identity profiles rather than desktop
applications.

Dependencies: every crate it needs is already in Debian. The package
builds in unstable from Debian's crates only, passes its 93 unit tests
there and is lintian-clean apart from this bug's number; it links the
system libsqlite3 instead of a bundled copy. I intend to maintain it within the Debian Rust team and
am looking for a sponsor.
```
