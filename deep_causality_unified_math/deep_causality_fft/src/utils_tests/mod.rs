/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Shared fixtures for the test suite.
//!
//! Bazel test targets reach the `src` tree and no helper file under `tests/`, so the fixtures are
//! library code. Their own tests are at `tests/utils_tests`.

pub mod modular;
pub mod oracle;
