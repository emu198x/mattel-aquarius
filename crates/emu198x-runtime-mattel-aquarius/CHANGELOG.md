# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.49.4](https://github.com/emu198x/mattel-aquarius/compare/emu198x-runtime-mattel-aquarius-v0.49.3...emu198x-runtime-mattel-aquarius-v0.49.4) - 2027-01-02

### Added

- load and save Aquarius .caq tapes

## [0.49.3](https://github.com/emu198x/mattel-aquarius/compare/emu198x-runtime-mattel-aquarius-v0.49.2...emu198x-runtime-mattel-aquarius-v0.49.3) - 2026-12-31

### Fixed

- draw each character as the beam reaches it

## [0.49.2](https://github.com/emu198x/mattel-aquarius/compare/emu198x-runtime-mattel-aquarius-v0.49.1...emu198x-runtime-mattel-aquarius-v0.49.2) - 2026-12-30

### Performance

- run the Aquarius with a sixth less processor time

## [0.49.1](https://github.com/emu198x/mattel-aquarius/compare/emu198x-runtime-mattel-aquarius-v0.49.0...emu198x-runtime-mattel-aquarius-v0.49.1) - 2026-12-30

### Performance

- run the Aquarius with 64% less processor time

## [0.49.0](https://github.com/emu198x/mattel-aquarius/compare/emu198x-runtime-mattel-aquarius-v0.48.10...emu198x-runtime-mattel-aquarius-v0.49.0) - 2026-12-22

### Added

- [**breaking**] recognise ROMs by checksum and move to shell 0.45

## [0.48.10](https://github.com/emu198x/mattel-aquarius/compare/emu198x-runtime-mattel-aquarius-v0.48.9...emu198x-runtime-mattel-aquarius-v0.48.10) - 2026-12-05

### Fixed

- *(aquarius)* apply the port FD memory bank swap

## [0.48.9](https://github.com/emu198x/mattel-aquarius/compare/emu198x-runtime-mattel-aquarius-v0.48.8...emu198x-runtime-mattel-aquarius-v0.48.9) - 2026-12-04

### Fixed

- *(aquarius)* decode the full 32 KiB RAM expansion

### Changed

- First release under the `emu198x-runtime-mattel-aquarius` name. Until now the crate was
  `runtime-mattel-aquarius`, versioned with the Emu198x suite and unpublished.
- Preserve both controllers’ logical held inputs in version-5 snapshots; reject version 4 before decoding because its electrical bytes cannot recover opposing directions

- Advance live-machine snapshots to version 3 and rehydrate the Z80 walker sequence before resumed execution; version 2 cannot preserve accepted interrupt response identity

## [0.2.0](https://github.com/emu198x/emu198x/releases/tag/runtime-mattel-aquarius-v0.2.0) - 2026-06-04

### Added

- Z80 group on the shared debug tools (9 machines + Sord M5)
- *(aquarius)* operational parity — runtime crate, MCP server, shell-backed script

### Other

- *(release)* independent per-machine versioning, baseline 0.2.0
- rustfmt the workspace clean
- workspace clippy autofix sweep
