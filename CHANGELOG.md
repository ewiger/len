# Changelog

Notable changes to LEN, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the versions follow
[SemVer 2](https://semver.org/spec/v2.0.0.html).

The language is in active development.
[What works today](doc/public/status.hmd) says how far each part reaches.

## [Unreleased]

## [0.1.1] — 2026-11-30

A patch release: LEN is one crate, the stated Rust version is one LEN builds
on, and releases carry binaries.

### Changed

- **LEN is one crate, `len-lang`,** laid out as HQL is: the library `len` and
  the binary `len` in one package, the language as modules of the library
  (`len::syntax`, `len::core`, `len::elaborator`, `len::horn`, `len::state`,
  `len::sync`). The six library crates published with 0.1.0 (`len-syntax`,
  `len-core`, `len-elaborator`, `len-horn`, `len-state`, `len-sync`) are not
  updated any more; depend on `len-lang` instead.

### Fixed

- **The minimum Rust version is 1.98.1.** 0.1.0 stated 1.80, on which it
  does not build: its dependencies need edition 2024. LEN now states the one
  compiler it is built and tested with, pinned in `rust-toolchain.toml`.

### Added

- **Release binaries.** A tag `vX.Y.Z` publishes `len` for Linux (x86_64,
  arm64), macOS (Apple silicon, Intel) and Windows on the GitHub release.

## [0.1.0] — 2026-11-30

The first release. One claim goes from its statement to a recorded proof with
nothing done by hand.

### Added

- **`len check`** reads the ontology level in full: `type`, `const`, `rel`,
  `form`, `fact` and `claim`, with modules, imports and visibility.
- **The formal level is parsed and name-checked:** `context`, `define`,
  `formal`, `assume` and `goal` blocks.
- **`len plan` and `len apply`** plan and run `prove` in a Horn context, and
  `conclude` in a two-valued context.
- **The built-in `horn` backend** proves by least fixed point and keeps its
  derivation as an artifact.
- **Records, stamps and a manifest** keep each result with what it rested on.
  A changed input lists its run again.
- **`len init`** creates a project.
- **On crates.io:** `cargo install len-lang` installs the `len` command. The
  libraries are published as `len-syntax`, `len-core`, `len-elaborator`,
  `len-horn`, `len-state` and `len-sync`.

[Unreleased]: https://github.com/ewiger/len/compare/v0.1.1...HEAD
[0.1.1]: https://github.com/ewiger/len/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/ewiger/len/releases/tag/v0.1.0
