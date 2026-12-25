# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.5](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_file-v0.2.4...deep_causality_file-v0.2.5) - 2026-12-25

### Fixed

- satisfy the lints of Rust 1.101
- *(deep_causality_num)* make Float106 accurate over its whole range

## [0.2.4](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_file-v0.2.3...deep_causality_file-v0.2.4) - 2026-11-26

### Other

- Updated all Rust and web dependencies to the latest version.

## [0.2.3](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_file-v0.2.2...deep_causality_file-v0.2.3) - 2026-10-09

### Fixed

- *(clippy)* clear clippy 1.99 lints in tests and one cfd example

## [0.2.2](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_file-v0.2.1...deep_causality_file-v0.2.2) - 2026-09-29

### Other

- *(rand)* release deep_causality_rand 0.3.0" manually

## [0.2.1](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_file-v0.2.0...deep_causality_file-v0.2.1) - 2026-09-23

### Added

- replace the tempfile dev-dependency with deep_causality_tempfile

### Other

- align READMEs, rustdoc and example comments with the code
- edit all READMEs for clarity, concision and correctness
- *(deep_causality_file)* regenerated SBOM.

## [0.2.0](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_file-v0.1.5...deep_causality_file-v0.2.0) - 2026-09-15

### Fixed

- *(unified_math)* [**breaking**] replace From<f64> bounds with FromPrimitive, add software-scalar tensor ops

### Other

- *(deep_causality_par)* Pin the fan-out, the serial bound, and the untested configuration
- *(deep_causality_file)* Repair the three audited test defects and close the gaps behind them

## [0.1.5](https://github.com/marvin-hansen/deep_causality/compare/deep_causality_file-v0.1.4...deep_causality_file-v0.1.5) - 2026-09-08

### Other

- *(Cargo)* Updated metadata in all crates.
- *(workspace)* move ast, file and par into deep_causality_utils

## [0.1.3](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_file-v0.1.2...deep_causality_file-v0.1.3) - 2026-07-14

### Added

- *(deep_causality_haft)* add Category + Kleisli (named category, compose = bind) — H2

### Other

- Improved test coverage.

## [0.1.2](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_file-v0.1.1...deep_causality_file-v0.1.2) - 2026-07-08

### Other

- release

## [0.1.1](https://github.com/deepcausality-rs/deep_causality/releases/tag/deep_causality_file-v0.1.1) - 2026-07-08

### Added

- *(deep_causality_cfd)* Added a group 1 of the cfd flow DSL rework
- *(cfd,physics,file,examples)* study DSL (sweep, Gates, run_owned, duct_march) + three gated examples
- *(file,cfd)* CFD file IO seams — typed tables, sensor traces, snapshot/resume
- *(deep_causality_file)* initial version of the file crate for handling data loading and processing

### Fixed

- *(deep_causality_file)* Set publish to false to fix CI auto-release for the time being.
- *(deep_causality_file)* Fixed dependencies versioning issue in Cargo.toml that prevented auto-release via CI.

### Other

- Releasig new file crate
- release
- *(num)* split deep_causality_num into num-core + algebra + complex + dual
- *(physics,tensor,file)* skip Miri-incompatible tests
- code formatting and linting.
- code formatting and linting.
- code formatting and linting.
- *(deep_causality_cfd)* Increased test coverage
- *(deep_causality_cfd)* Increased test coverage
- *(cfd)* compile_fail doctests for the study phase discipline (DSL rework group 5.4)
- *(deep_causality_file)* full test suite for loaders, types, errors
