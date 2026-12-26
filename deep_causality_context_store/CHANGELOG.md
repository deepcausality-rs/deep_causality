# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.0](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_context_store-v0.2.1...deep_causality_context_store-v0.3.0) - 2026-12-26

### Other

- *(ultragraph)* [**breaking**] return to unkeyed edges and retire ultragraph_traits

## [0.2.1](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_context_store-v0.2.0...deep_causality_context_store-v0.2.1) - 2026-10-28

### Added

- *(deep_causality_context_store)* RelationKind implements EdgeKey and Ord

### Fixed

- *(ultragraph)* CI review follow-ups to stable ids and keyed edges

## [0.2.0](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_context_store-v0.1.2...deep_causality_context_store-v0.2.0) - 2026-10-09

### Added

- *(deep_causality_context_store)* [**breaking**] add ProjectionError::Frozen

### Fixed

- *(deep_causality_context_store)* carry the node's own message in ProjectionError::Rejected

### Other

- *(deep_causality_context_store)* [**breaking**] name the spacetime and time records after their geometries

## [0.1.2](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_context_store-v0.1.1...deep_causality_context_store-v0.1.2) - 2026-09-29

### Added

- lift context_store, uncertain and context to no_std

### Other

- link-check the core-level crates; README_NO_STD for 11 core crates

## [0.1.1](https://github.com/deepcausality-rs/deep_causality/compare/deep_causality_context_store-v0.1.0...deep_causality_context_store-v0.1.1) - 2026-09-25

### Other

- Commit message for the exclude change:
