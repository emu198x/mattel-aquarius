# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.49.3](https://github.com/emu198x/mattel-aquarius/compare/emu198x-machine-mattel-aquarius-v0.49.2...emu198x-machine-mattel-aquarius-v0.49.3) - 2027-01-02

### Added

- load and save Aquarius .caq tapes

## [0.49.2](https://github.com/emu198x/mattel-aquarius/compare/emu198x-machine-mattel-aquarius-v0.49.1...emu198x-machine-mattel-aquarius-v0.49.2) - 2026-12-31

### Fixed

- draw each character as the beam reaches it

## [0.49.1](https://github.com/emu198x/mattel-aquarius/compare/emu198x-machine-mattel-aquarius-v0.49.0...emu198x-machine-mattel-aquarius-v0.49.1) - 2026-12-30

### Dependencies

- updated the following local packages: emu198x-common-mattel-aquarius

## [0.49.0](https://github.com/emu198x/mattel-aquarius/compare/emu198x-machine-mattel-aquarius-v0.48.10...emu198x-machine-mattel-aquarius-v0.49.0) - 2026-12-22

### Added

- [**breaking**] recognise ROMs by checksum and move to shell 0.45

### Changed

- First release under the `emu198x-machine-mattel-aquarius` name. Until now the crate was
  `machine-mattel-aquarius`, versioned with the Emu198x suite and unpublished.

## [0.2.0](https://github.com/emu198x/emu198x/releases/tag/machine-mattel-aquarius-v0.2.0) - 2026-06-04

### Added

- Z80 group on the shared debug tools (9 machines + Sord M5)
- *(aquarius)* operational parity — runtime crate, MCP server, shell-backed script
- *(mattel-aquarius)* port machine + binary + live BIOS boot

### Fixed

- *(z80)* reliable single-instruction stepping via a retirement counter

### Other

- *(release)* independent per-machine versioning, baseline 0.2.0
- *(z80)* collapse per-machine stepping into a shared Z80Stepper trait
- tail of the clippy autofix sweep
