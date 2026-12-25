/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::complex::scaling::{is_safe_square, max_abs, reciprocal_of_infinite};
use crate::{Octonion, RealField};

impl<T> Octonion<T>
where
    T: RealField,
{
    pub(crate) fn _norm_sqr_impl(&self) -> T {
        self.s * self.s
            + self.e1 * self.e1
            + self.e2 * self.e2
            + self.e3 * self.e3
            + self.e4 * self.e4
            + self.e5 * self.e5
            + self.e6 * self.e6
            + self.e7 * self.e7
    }

    pub(crate) fn _conjugate_impl(&self) -> Self {
        Self {
            s: self.s,
            e1: -self.e1,
            e2: -self.e2,
            e3: -self.e3,
            e4: -self.e4,
            e5: -self.e5,
            e6: -self.e6,
            e7: -self.e7,
        }
    }

    pub(crate) fn _inverse_impl(&self) -> Self {
        let n_sqr = self._norm_sqr_impl();
        if is_safe_square(n_sqr) {
            return self._conjugate_impl() / n_sqr;
        }
        let max = max_abs(self._components());
        if max.is_infinite() {
            let conj = self._conjugate_impl()._components();
            return Self::_from_components(conj.map(reciprocal_of_infinite));
        }
        // Dividing by the largest component keeps |o|² representable. For zero it is 0/0.
        let unit = *self / max;
        unit._conjugate_impl() / unit._norm_sqr_impl() / max
    }

    pub(crate) fn _from_components([s, e1, e2, e3, e4, e5, e6, e7]: [T; 8]) -> Self {
        Self::new(s, e1, e2, e3, e4, e5, e6, e7)
    }

    pub(crate) fn _components(&self) -> [T; 8] {
        [
            self.s, self.e1, self.e2, self.e3, self.e4, self.e5, self.e6, self.e7,
        ]
    }
}
