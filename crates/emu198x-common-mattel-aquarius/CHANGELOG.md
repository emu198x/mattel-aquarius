# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.49.3](https://github.com/emu198x/mattel-aquarius/compare/emu198x-common-mattel-aquarius-v0.49.2...emu198x-common-mattel-aquarius-v0.49.3) - 2027-01-02

### Added

- load and save Aquarius .caq tapes
- put a cassette recorder on the Aquarius's port $FC

## [0.49.2](https://github.com/emu198x/mattel-aquarius/compare/emu198x-common-mattel-aquarius-v0.49.1...emu198x-common-mattel-aquarius-v0.49.2) - 2026-12-31

### Fixed

- draw each character as the beam reaches it

## [0.49.1](https://github.com/emu198x/mattel-aquarius/compare/emu198x-common-mattel-aquarius-v0.49.0...emu198x-common-mattel-aquarius-v0.49.1) - 2026-12-30

### Performance

- run the Aquarius with 64% less processor time

## [0.49.0](https://github.com/emu198x/mattel-aquarius/compare/emu198x-common-mattel-aquarius-v0.48.10...emu198x-common-mattel-aquarius-v0.49.0) - 2026-12-22

### Added

- [**breaking**] recognise ROMs by checksum and move to shell 0.45

## [0.48.10](https://github.com/emu198x/mattel-aquarius/compare/emu198x-common-mattel-aquarius-v0.48.9...emu198x-common-mattel-aquarius-v0.48.10) - 2026-12-05

### Fixed

- *(aquarius)* apply the port FD memory bank swap

## [0.48.9](https://github.com/emu198x/mattel-aquarius/compare/emu198x-common-mattel-aquarius-v0.48.8...emu198x-common-mattel-aquarius-v0.48.9) - 2026-12-04

### Fixed

- *(aquarius)* decode the full 32 KiB RAM expansion

### Changed

- First release under the `emu198x-common-mattel-aquarius` name. Until now the crate was
  `common-mattel-aquarius`, versioned with the Emu198x suite and unpublished.
