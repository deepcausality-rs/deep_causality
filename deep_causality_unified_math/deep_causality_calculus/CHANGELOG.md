# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.1](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_calculus-v0.2.0...deep_causality_calculus-v0.2.1) - 2026-12-25

### Fixed

- *(deep_causality_calculus)* keep quadrature nodes inside the interval at low precision
- *(deep_causality_calculus)* keep quadrature nodes evenly spaced at any panel count

## [0.2.0](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_calculus-v0.1.9...deep_causality_calculus-v0.2.0) - 2026-09-29

### Fixed

- *(calculus)* no-std builds on core alone; alloc is opt-in

### Other

- link-check the core-level crates; README_NO_STD for 11 core crates

## [0.1.9](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_calculus-v0.1.8...deep_causality_calculus-v0.1.9) - 2026-09-25

### Other

- Merge remote-tracking branch 'origin/main'
- Commit message for the exclude change:

## [0.1.8](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_calculus-v0.1.7...deep_causality_calculus-v0.1.8) - 2026-09-23

### Added

- *(deep_causality_calculus)* add the field Hessian ([#799](https://github.com/deepcausality-rs/deep_causality/pull/799))

### Other

- *(deep_causality_calculus)* tighten the field Hessian tests
- edit all READMEs for clarity, concision and correctness
- *(deep_causality_unified_math)* regenerated SBOM.

## [0.1.7](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_calculus-v0.1.6...deep_causality_calculus-v0.1.7) - 2026-09-15

### Other

- updated the following local packages: deep_causality_haft

## [0.1.6](https://github.com/marvin-hansen/deep_causality/compare/deep_causality_calculus-v0.1.5...deep_causality_calculus-v0.1.6) - 2026-09-08

### Fixed

- *(Bazel)* align crate features with cargo's resolution and recover 161 unrun tests

### Other

- *(Cargo)* Updated metadata in all crates.

## [0.1.3](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_calculus-v0.1.2...deep_causality_calculus-v0.1.3) - 2026-07-14

### Added

- *(deep_causality_haft)* add Category + Kleisli (named category, compose = bind) — H2

## [0.1.2](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_calculus-v0.1.1...deep_causality_calculus-v0.1.2) - 2026-07-08

### Other

- *(num)* split deep_causality_num into num-core + algebra + complex + dual
- Generated new SBOM for all crates.
- Add the readme file to the calculus crate.

## [0.1.1](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_calculus-v0.1.0...deep_causality_calculus-v0.1.1) - 2026-06-09

### Other

- *(deep_causality_discovery)* dual-algorithm CDL (SURD + BRCD) with config-builder surface
