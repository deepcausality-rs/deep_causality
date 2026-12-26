# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.6.0](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_quantum-v0.5.1...deep_causality_quantum-v0.6.0) - 2026-12-26

### Fixed

- satisfy the lints of Rust 1.101

### Other

- *(deep_causality_quantum)* cover the cycle search on nodes with two paths
- *(ultragraph)* [**breaking**] return to unkeyed edges and retire ultragraph_traits
- *(deep_causality_quantum)* state that eigen_hermitian assumes a Hermitian input

## [0.5.1](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_quantum-v0.5.0...deep_causality_quantum-v0.5.1) - 2026-10-28

### Added

- *(deep_causality_quantum)* QCM readers on permanent causaloid indices

### Fixed

- *(ultragraph)* CI review follow-ups to stable ids and keyed edges

## [0.5.0](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_quantum-v0.4.2...deep_causality_quantum-v0.5.0) - 2026-10-09

### Added

- *(lean/quantum)* prove five deferred quantum targets; one remains open
- *(website/quantum)* add the quantum sensing section
- *(quantum)* add the sensing verification harnesses V1-V7 and V10
- *(quantum_examples)* source the gravimeter example's placeholders
- *(deep_causality_quantum)* baseline_with observes the baseline from an evidence source
- *(deep_causality_quantum)* sequential campaign; port qcl_crosstalk onto the pipeline
- *(deep_causality_quantum)* refuse structural candidates that are not normalised processes
- *(deep_causality_quantum)* [**breaking**] campaign adjudication and instrument time
- *(deep_causality_quantum)* [**breaking**] configured experiments and evidence sources
- *(deep_causality_quantum)* [**breaking**] wire the baseline and the evidence budget into control

### Fixed

- *(quantum)* address PR #838 round-2 review findings
- *(quantum)* address PR #838 review findings
- *(deep_causality_quantum)* form gate constants at the scalar's precision
- *(deep_causality_quantum)* normalisation for dilation legs; port the crosstalk sibling and site
- address the PR 837 review round

### Other

- *(quantum)* rewrite the reference pages around one claim per section
- *(deep_causality_quantum)* add open-access papers for QCL quantum sensing
- *(website/quantum)* rebuild the quantum site around one demonstration and a plain vocabulary

### Removed

- removed a bunch of python scripts

## [0.4.2](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_quantum-v0.4.1...deep_causality_quantum-v0.4.2) - 2026-09-29

### Added

- *(deep_causality_metric)* no-std builds on core alone; MetricError holds static messages
- lift context_store, uncertain and context to no_std

### Other

- link-check the core-level crates; README_NO_STD for 11 core crates
- Merge branch 'deepcausality-rs:main' into main

## [0.4.1](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_quantum-v0.4.0...deep_causality_quantum-v0.4.1) - 2026-09-29

### Fixed

- *(deep_causality_physics)* build under no_std; gate topology behind a feature ([#816](https://github.com/deepcausality-rs/deep_causality/pull/816))

### Other

- alloc-only check, std-only list, no_std port of algorithms

## [0.4.0](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_quantum-v0.3.0...deep_causality_quantum-v0.4.0) - 2026-09-23

### Added

- *(quantum)* [**breaking**] let ? join a multivector construction to a kernel, and print laws readably
- *(deep_causality_quantum)* the crosstalk decision over circuit-derived candidates, and the QCL-2 close-out (group 8)
- *(deep_causality_quantum)* the decoder as an abstraction over a detector error model (QCL-2 group 7)
- *(deep_causality_quantum)* abstraction composition, its law with two computed constants, and three chains (QCL-2 group 6)

### Fixed

- *(deep_causality_quantum)* resolve the QCL-2 review findings on composition, norms, DEM caps and the specifications

### Other

- edit all READMEs for clarity, concision and correctness
- *(deep_causality_quantum)* regenerated SBOM.
- *(examples)* fold chronometric_examples into physics_examples
- Update deep_causality_quantum/tests/types/abstraction/composition_tests.rs
- Update deep_causality_quantum/src/types/abstraction/chains.rs

## [0.3.0](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_quantum-v0.2.5...deep_causality_quantum-v0.3.0) - 2026-09-15

### Added

- *(deep_causality_quantum)* Lining, fixes, and other improvements.
- *(deep_causality_quantum)* fault sets, the fault-tolerance predicate and the Haruna filter (QCL-2 group 5)
- *(deep_causality_quantum)* structural precheck, code abstraction and the abstraction pipeline stages (QCL-2 group 4)
- *(deep_causality_quantum)* type alignment, query signatures, abstractions and the naturality check (QCL-2 group 3)
- *(deep_causality_quantum)* Add the circuit model, its two semantics, and the BLO dilation (QCL-2 groups 0-2)

### Fixed

- *(deep_causality_quantum)* widen the chain-complex check and accept repeated interchange nodes
- *(deep_causality_quantum)* resolve the QCL-2 review findings on caps, ordering, validation and errors

### Other

- *(uncertain)* [**breaking**] migrate the consumers, and take the last lifetime off the scalar
- *(uncertain)* [**breaking**] replace the global sample cache with a caller-owned session
- *(deep_causality_quantum)* close the coverage gaps in the qpu, circuit and pipeline layers
- *(openspec)* Updated specs for quantum crate.
