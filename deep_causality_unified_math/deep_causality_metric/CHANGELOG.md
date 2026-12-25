# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.4.1](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_metric-v0.4.0...deep_causality_metric-v0.4.1) - 2026-12-25

### Fixed

- *(deep_causality_metric)* reject null generators in detect_convention
- *(deep_causality_metric)* bound the scan of detect_convention
- *(deep_causality_metric)* correct edge-case signatures and pin every sign convention

## [0.4.0](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_metric-v0.3.1...deep_causality_metric-v0.4.0) - 2026-09-29

### Added

- *(deep_causality_metric)* no-std builds on core alone; MetricError holds static messages

### Other

- link-check the core-level crates; README_NO_STD for 11 core crates

## [0.3.1](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_metric-v0.3.0...deep_causality_metric-v0.3.1) - 2026-09-25

### Other

- Merge remote-tracking branch 'origin/main'
- Commit message for the exclude change:

## [0.3.0](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_metric-v0.2.9...deep_causality_metric-v0.3.0) - 2026-09-23

### Added

- *(deep_causality_context)* [**breaking**] add ContextFrame, NoSpaceTime and MetricFamily; declare FloatType per crate

### Other

- edit all READMEs for clarity, concision and correctness
- *(deep_causality_metric)* Improved documentation.
- *(deep_causality_metric)* Improved tests and test coverage.
- *(deep_causality_metric)* Improved tests and test coverage.
- *(metric)* [**breaking**] remove the unqualified metric default
- *(deep_causality_unified_math)* regenerated SBOM.

## [0.2.9](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_metric-v0.2.8...deep_causality_metric-v0.2.9) - 2026-09-15

### Fixed

- *(CI)* Fixing release-plz auto-release.

## [0.2.8](https://github.com/marvin-hansen/deep_causality/compare/deep_causality_metric-v0.2.7...deep_causality_metric-v0.2.8) - 2026-09-08

### Fixed

- *(Bazel)* align crate features with cargo's resolution and recover 161 unrun tests

### Other

- *(Cargo)* Updated metadata in all crates.

## [0.2.4](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_metric-v0.2.3...deep_causality_metric-v0.2.4) - 2026-07-14

### Added

- *(deep_causality_haft)* add Category + Kleisli (named category, compose = bind) — H2

## [0.2.3](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_metric-v0.2.2...deep_causality_metric-v0.2.3) - 2026-07-08

### Other

- *(num)* split deep_causality_num into num-core + algebra + complex + dual
- Generated new SBOM for all crates.
- Updated README file across multiple crates to meet project standard.

## [0.2.2](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_metric-v0.2.1...deep_causality_metric-v0.2.2) - 2026-06-09

### Other

- enforce repo-wide `unsafe_code = "forbid"`; remove avoidable unsafe

## [0.2.1](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_metric-v0.2.0...deep_causality_metric-v0.2.1) - 2026-03-12

### Other

- Updated all SBOMS to reflect lates depdency versions.

## [0.2.0](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_metric-v0.1.2...deep_causality_metric-v0.2.0) - 2026-01-22

### Added

- *(deep_causality_multivector)* Updated tests and applied lints & fixes.

## [0.1.2](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_metric-v0.1.1...deep_causality_metric-v0.1.2) - 2026-01-09

### Other

- updated project wide SBOM files.
- updated project wide copyright note.

## [0.1.1](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_metric-v0.1.0...deep_causality_metric-v0.1.1) - 2025-12-31

### Other

- Updated SBOMs to trigger release.
