/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::UncertainBool;
use deep_causality_rand::RandScalar;

impl<R: RandScalar> PartialEq for UncertainBool<R> {
    fn eq(&self, other: &Self) -> bool {
        // Structural: two separately built graphs of the same shape and parameters are equal,
        // although their leaves are different variables.
        self.root_node() == other.root_node()
    }
}
