/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use super::range::{
    balanced_product, is_ordinary, is_out_of_range, is_value_zero, reciprocal_factors,
};
use crate::{Dual, Real};
use core::ops::Div;

/// `Dual<T>` is itself an analytic real scalar: every elementary function carries its
/// closed-form derivative through the `ε` channel by the chain rule
/// (`f(a + bε) = f(a) + f'(a)·b·ε`). Non-smooth operations (`floor`, `ceil`, `round`,
/// the constants) propagate a zero `ε`. Because `Dual<T>: Real`, a dual flows through any
/// `Real`-generic numeric, and duals nest: `Dual<Dual<T>>` recovers second derivatives.
///
/// `Dual<T>` is **not** a `Field`/`RealField` (see the algebra module): `ε` is a zero
/// divisor, so there is no total inverse.
impl<T: Real + Div<Output = T>> Real for Dual<T> {
    #[inline]
    fn nan() -> Self {
        Self::new(T::nan(), T::zero())
    }

    #[inline]
    fn is_nan(self) -> bool {
        self.re.is_nan()
    }

    #[inline]
    fn is_infinite(self) -> bool {
        self.re.is_infinite()
    }

    #[inline]
    fn is_finite(self) -> bool {
        self.re.is_finite()
    }

    #[inline]
    fn clamp(self, min: Self, max: Self) -> Self {
        // Clamp by value; at a boundary the result is the bound (carrying the bound's
        // derivative, which is zero for constant bounds), otherwise a passthrough.
        if self.re < min.re {
            min
        } else if self.re > max.re {
            max
        } else {
            self
        }
    }

    #[inline]
    fn sqrt(self) -> Self {
        // d/dx √x = 1 / (2√x)
        let s = self.re.sqrt();
        Self::new(s, self.du / (s * (T::one() + T::one())))
    }

    #[inline]
    fn cbrt(self) -> Self {
        // d/dx ∛x = 1 / (3·∛x²). Real and defined for a negative argument, unlike
        // powf(1/3). At re = 0 the derivative is unbounded and the division produces the
        // infinity rather than a guard substituting a finite value, as `sqrt` does above.
        let c = self.re.cbrt();
        let three = T::one() + T::one() + T::one();
        Self::new(c, self.du / (c * c * three))
    }

    #[inline]
    fn abs(self) -> Self {
        // d/dx |x| = sign(x)
        if self.re < T::zero() {
            Self::new(self.re.abs(), -self.du)
        } else {
            Self::new(self.re.abs(), self.du)
        }
    }

    #[inline]
    fn floor(self) -> Self {
        Self::new(self.re.floor(), T::zero())
    }

    #[inline]
    fn ceil(self) -> Self {
        Self::new(self.re.ceil(), T::zero())
    }

    #[inline]
    fn round(self) -> Self {
        Self::new(self.re.round(), T::zero())
    }

    #[inline]
    fn exp(self) -> Self {
        // d/dx eˣ = eˣ
        let e = self.re.exp();
        Self::new(e, e * self.du)
    }

    #[inline]
    fn ln(self) -> Self {
        // d/dx ln x = 1/x
        logarithm(self.re.ln(), self.du / self.re)
    }

    #[inline]
    fn log(self, base: Self) -> Self {
        // d log_b x = (dx/x − log_b(x)·db/b) / ln b. A constant base contributes nothing, also
        // where log_b(x) is infinite. A logarithm that does not exist has no slope.
        let value = self.re.log(base.re);
        if value.is_nan() {
            return Self::new(value, value);
        }
        let slope = self.du / self.re;
        let slope = if base.du.is_zero() {
            slope
        } else {
            slope - value * (base.du / base.re)
        };
        Self::new(value, slope / base.re.ln())
    }

    #[inline]
    fn log2(self) -> Self {
        // d/dx log₂ x = 1 / (x · ln 2)
        let two = T::one() + T::one();
        logarithm(self.re.log2(), self.du / (self.re * two.ln()))
    }

    #[inline]
    fn log10(self) -> Self {
        // d/dx log₁₀ x = 1 / (x · ln 10)
        //
        // Ten is built as 3² + 1 rather than 2 + 2 + 1 doubled: in the latter, swapping the
        // first operator gives 2 * 2 + 1, which is also five, so that spelling contains a
        // decision no test can pin. Every operator here changes the constant if it changes.
        let two = T::one() + T::one();
        let three = two + T::one();
        let ten = three * three + T::one();
        logarithm(self.re.log10(), self.du / (self.re * ten.ln()))
    }

    #[inline]
    fn powf(self, n: Self) -> Self {
        // d xⁿ = n·xⁿ⁻¹·dx + xⁿ·ln(x)·dn. Each partial is formed only where it contributes, because
        // its other factor may be infinite or NaN there:
        // - `n = 0`: x⁰ is constant in x, including at x = 0 where x⁻¹ is infinite.
        // - `dx = 0`: a constant base contributes nothing, also where xⁿ⁻¹ is infinite.
        // - `dn = 0`: a constant exponent needs no ln x, which is NaN for a negative base.
        // - `xⁿ = 0` at x = 0 or x = ∞: xⁿ·ln x tends to 0, while ln x is infinite.
        let value = self.re.powf(n.re);
        if value.is_nan() {
            return Self::new(value, value);
        }
        let by_base = if n.re.is_zero() || self.du.is_zero() {
            T::zero()
        } else {
            let power = self.re.powf(n.re - T::one());
            let partial = n.re * power;
            // An ordinary partial product has factors in range.
            if is_ordinary(partial) {
                partial * self.du
            } else {
                slope_by_base(self, n.re, value, power)
            }
        };
        let by_exponent = if n.du.is_zero() {
            T::zero()
        } else {
            let ln = self.re.ln();
            let partial = value * ln;
            if is_ordinary(partial) {
                partial * n.du
            } else {
                slope_by_exponent(self.re, n, value, ln)
            }
        };
        Self::new(value, by_base + by_exponent)
    }

    #[inline]
    fn sin(self) -> Self {
        // d/dx sin x = cos x
        Self::new(self.re.sin(), self.re.cos() * self.du)
    }

    #[inline]
    fn asin(self) -> Self {
        // d/dx asin x = 1 / √(1 − x²). The factored radicand loses no digits near |x| = 1.
        let d = ((T::one() - self.re) * (T::one() + self.re)).sqrt();
        Self::new(self.re.asin(), self.du / d)
    }

    #[inline]
    fn cos(self) -> Self {
        // d/dx cos x = −sin x
        Self::new(self.re.cos(), -(self.re.sin() * self.du))
    }

    #[inline]
    fn acos(self) -> Self {
        // d/dx acos x = −1 / √(1 − x²), with the radicand factored as in `asin`.
        let d = ((T::one() - self.re) * (T::one() + self.re)).sqrt();
        Self::new(self.re.acos(), -(self.du / d))
    }

    #[inline]
    fn tan(self) -> Self {
        // d/dx tan x = 1 / cos²x
        let c = self.re.cos();
        Self::new(self.re.tan(), self.du / (c * c))
    }

    #[inline]
    fn sinh(self) -> Self {
        // d/dx sinh x = cosh x
        Self::new(self.re.sinh(), self.re.cosh() * self.du)
    }

    #[inline]
    fn cosh(self) -> Self {
        // d/dx cosh x = sinh x
        Self::new(self.re.cosh(), self.re.sinh() * self.du)
    }

    #[inline]
    fn tanh(self) -> Self {
        // d/dx tanh x = sech²x, with sech x = 2u/(1 + u²) for u = e^(−|x|). This form neither
        // cancels where tanh x rounds to ±1 nor overflows as cosh x does.
        let u = (-self.re.abs()).exp();
        let sech = (u + u) / (T::one() + u * u);
        Self::new(self.re.tanh(), sech * sech * self.du)
    }

    #[inline]
    fn atan(self) -> Self {
        // d/dx atan x = 1 / (1 + x²)
        Self::new(self.re.atan(), self.du / (T::one() + self.re * self.re))
    }

    #[inline]
    fn atan2(self, other: Self) -> Self {
        // d/dt atan2(y, x) = (x·y' − y·x') / (x² + y²), with self = y, other = x. Both
        // coordinates are divided by the larger one, `m`, so that no square leaves the range.
        let m = if self.re.abs() > other.re.abs() {
            self.re
        } else {
            other.re
        };
        let (y, x) = (self.re / m, other.re / m);
        Self::new(
            self.re.atan2(other.re),
            (x * self.du - y * other.du) / (x * x + y * y) / m,
        )
    }

    #[inline]
    fn pi() -> Self {
        Self::new(T::pi(), T::zero())
    }

    #[inline]
    fn e() -> Self {
        Self::new(T::e(), T::zero())
    }

    #[inline]
    fn epsilon() -> Self {
        Self::new(T::epsilon(), T::zero())
    }
}

/// A logarithm and its slope. The quotient that gives the slope is finite at a negative argument,
/// where the logarithm does not exist and has no slope.
#[inline]
fn logarithm<T: Real>(value: T, slope: T) -> Dual<T> {
    if value.is_nan() {
        Dual::new(value, value)
    } else {
        Dual::new(value, slope)
    }
}

/// `true` if `x` is neither zero nor infinite.
#[inline]
fn is_interior<T: Real>(x: T) -> bool {
    !is_value_zero(x) && !x.is_infinite()
}

/// `n·xⁿ⁻¹·dx`, with the factors `value = xⁿ` and `power = xⁿ⁻¹` given, in range where the product
/// is and `xⁿ⁻¹` or `n·xⁿ⁻¹` is not.
#[cold]
fn slope_by_base<T: Real + Div<Output = T>>(x: Dual<T>, n: T, value: T, power: T) -> T {
    let partial = n * power;
    let in_range = !is_out_of_range(power) && !is_out_of_range(partial);
    if in_range || !is_interior(x.re) || value.is_infinite() || is_value_zero(n) {
        return partial * x.du;
    }
    if power.is_infinite() {
        let [r, s] = reciprocal_factors(x.re);
        return balanced_product([value, r, s, n, x.du]);
    }
    if !is_out_of_range(power) {
        return balanced_product([n, power, x.du]);
    }
    // The square root of a power that underflows is in range. A negative base has no real root, and
    // only integer powers: they have the size of the power of `|x|` and the sign of that of −1.
    let exponent = n - T::one();
    let root = x.re.abs().powf(exponent / (T::one() + T::one()));
    let sign = if x.re < T::zero() {
        (-T::one()).powf(exponent)
    } else {
        T::one()
    };
    balanced_product([sign, root, root, n, x.du])
}

/// `xⁿ·ln x·dn`, with the factors `value = xⁿ` and `ln = ln x` given, in range where the product is
/// and `xⁿ` or `xⁿ·ln x` is not. It tends to zero where `xⁿ` does, at `x = 0` and at `x = ∞`.
#[cold]
fn slope_by_exponent<T: Real + Div<Output = T>>(x: T, n: Dual<T>, value: T, ln: T) -> T {
    let partial = value * ln;
    let is_interior = is_interior(x);
    if !is_interior && value.is_zero() {
        return T::zero();
    }
    let in_range = !is_out_of_range(value) && !is_out_of_range(partial);
    if in_range || !is_interior || value.is_infinite() || is_value_zero(ln) {
        return partial * n.du;
    }
    if !is_out_of_range(value) {
        return balanced_product([value, ln, n.du]);
    }
    // The square root of a power that underflows is in range.
    let root = x.powf(n.re / (T::one() + T::one()));
    balanced_product([root, root, ln, n.du])
}
