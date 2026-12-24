/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) "2025" . The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::CausalTensor;
use core::ops::Neg;

/// Implements Neg trait for CausalTensor.
impl<T> Neg for CausalTensor<T>
where
    T: Neg<Output = T> + Copy + Clone,
{
    type Output = Self;

    fn neg(self) -> Self::Output {
        -&self
    }
}

impl<T> Neg for &CausalTensor<T>
where
    T: Neg<Output = T> + Copy + Clone,
{
    type Output = CausalTensor<T>;

    fn neg(self) -> Self::Output {
        self.map_in_place_order(|x| -x)
    }
}
