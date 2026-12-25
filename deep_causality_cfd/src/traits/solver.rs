/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::CfdScalar;
use crate::types::flow::Report;
use deep_causality_physics::PhysicsError;

/// The shared seam of the `CfdFlow` cases that run in one call: the MMS verification
/// (`MmsCase`) and the operator-accuracy study (`OperatorStudyCase`). Each consumes its
/// fully-owned case (materializing any borrows as locals) and yields a common [`Report`].
/// The marching runs carry their own `run` methods and do not implement this trait.
pub trait Solver<R: CfdScalar> {
    /// Run the case to completion and return its owned report.
    ///
    /// # Errors
    /// Any failure of materialization, marching, kernel evaluation, or operator
    /// sweep — surfaced as a [`PhysicsError`].
    fn run(self) -> Result<Report<R>, PhysicsError>;
}
