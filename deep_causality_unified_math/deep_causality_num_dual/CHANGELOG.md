# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.13](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_num_dual-v0.1.12...deep_causality_num_dual-v0.1.13) - 2026-12-26

### Fixed

- *(deep_causality_num_dual)* keep the sign of a nested slope above the range
- *(deep_causality_num_dual)* return an infinite nested slope above the range
- *(deep_causality_num_dual)* keep slopes finite at extreme magnitudes
- *(deep_causality_num_dual)* give the slope of a power of a small negative base its sign
- *(deep_causality_num_dual)* keep slopes in range in division and powf
- *(deep_causality_num_dual)* keep slopes in range and undefined outside the domain
- *(deep_causality_num_dual)* correct derivatives at negative bases and range ends

## [0.1.12](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_num_dual-v0.1.11...deep_causality_num_dual-v0.1.12) - 2026-09-29

### Other

- link-check the core-level crates; README_NO_STD for 11 core crates

## [0.1.11](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_num_dual-v0.1.10...deep_causality_num_dual-v0.1.11) - 2026-09-25

### Other

- Merge remote-tracking branch 'origin/main'
- Commit message for the exclude change:

## [0.1.10](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_num_dual-v0.1.9...deep_causality_num_dual-v0.1.10) - 2026-09-23

### Other

- edit all READMEs for clarity, concision and correctness
- *(deep_causality_unified_math)* regenerated SBOM.

## [0.1.9](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_num_dual-v0.1.8...deep_causality_num_dual-v0.1.9) - 2026-09-15

### Other

- updated the following local packages: deep_causality_haft

## [0.1.8](https://github.com/marvin-hansen/deep_causality/compare/deep_causality_num_dual-v0.1.7...deep_causality_num_dual-v0.1.8) - 2026-09-08

### Added

- *(num,algebra)* add Real::cbrt and RealField: ToPrimitive, and replace the

### Fixed

- *(Bazel)* align crate features with cargo's resolution and recover 161 unrun tests

### Other

- *(Cargo)* Updated metadata in all crates.
- *(num_dual)* close the derivative-seed gap in the Real implementation

## [0.1.4](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_num_dual-v0.1.3...deep_causality_num_dual-v0.1.4) - 2026-07-14

### Other

- *(miri)* ignore compute-heavy FFT/multivector tests; fix nextest period
- drop Aeneas / L4 from the verification program (non-goal)
- *(num)* add crate-local Lean verification status notes for the numeric tower
- *(openspec)* close out formalize-main-crate — main-crate Lean status note, sync + archive

## [0.1.3](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_num_dual-v0.1.2...deep_causality_num_dual-v0.1.3) - 2026-07-08

### Other

- release

## [0.1.2](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_num_dual-v0.1.0...deep_causality_num_dual-v0.1.2) - 2026-07-08

### Other

- Bumping up versions of dual and complex crate.
- release

## [0.1.0](https://github.com/deepcausality-rs/deep_causality/releases/tag/deep_causality_num_dual-v0.1.0) - 2026-07-08

### Added

- *(lean)* formalize the extracted num/algebra/complex/dual crates (L1)

### Other

- Update Cargo.toml
- Fixed dependencies version in various crate to fix CI auto release.
- *(num)* split deep_causality_num into num-core + algebra + complex + dual
