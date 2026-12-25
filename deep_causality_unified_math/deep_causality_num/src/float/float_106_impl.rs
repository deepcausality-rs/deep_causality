/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::float_106::{reduce_pi_16, two_prod, two_sum};
use crate::{Float, Float106, Zero};
use core::num::FpCategory;

/// Whether a value carries a negative sign, negative zero included.
///
/// `hi < 0.0` is false for `-0.0`, so a sign test written that way turns a negative zero into a
/// positive one. The high word carries the sign of every canonical
/// value — `Float106::new` leaves `lo` at zero whenever the sum is zero — and `is_sign_negative` reads it. The low word is consulted
/// only for the non-canonical pairs `Float106::from_raw` admits, where `hi` may be `+0.0`
/// while `lo` holds the value.
/// The zero test is `Zero::is_zero`, which carries the same canonical rule for the other
/// distinguished value; it is used directly rather than restated here.
#[inline]
fn is_negative(x: Float106) -> bool {
    x.hi.is_sign_negative() || (x.hi == 0.0 && x.lo < 0.0)
}

/// Past this magnitude `e^-|x|` is below the last bit of `e^|x|`: `e^-80 < 2^-115`.
const ONE_SIDED_EXPONENTIAL: f64 = 40.0;

/// Past this magnitude, `2⁶⁰`, `x² ± 1` rounds to `x²` in the type.
const LARGE_SQUARE: f64 = (1u64 << 60) as f64;

/// `e^x · 2^p`, for a small `p`. The scale joins the binary exponent of the result, so `e^x / 2` is
/// available where `e^x` overflows.
fn exp_scaled(x: Float106, p: i32) -> Float106 {
    if x.is_nan() {
        return Float106::nan();
    }
    // ln(f64::MAX) is 709.78, and half the smallest subnormal is e^-745.13. Between those two and
    // the bounds here the scaling at the end overflows and underflows by itself.
    if x.hi > 712.0 {
        return Float106::infinity();
    }
    if x.hi < -747.0 {
        return Float106::from(0.0);
    }

    // Range reduction: e^x = 2^k * e^r where r = x - k*ln(2)
    let k = (x.hi * core::f64::consts::LOG2_E).round();

    // Fused: a rounded product would carry an error of k ulp into r, which is a relative error of
    // the result.
    let r = Float106::LN_2.mul_add(Float106::from(-k), x);

    // Taylor series for e^r
    let mut sum = Float106::from(1.0) + r;
    let mut term = r;
    for i in 2..60 {
        term = term * r / i as f64;
        sum += term;
        if term.abs().hi < 1e-32 {
            break;
        }
    }

    sum.scale_binary(k as i32 + p)
}

/// `atanh(z) = z + z³/3 + z⁵/5 + …`, for the small `z` the logarithms reduce to. Every term has the
/// sign of `z`, so the sum keeps its relative accuracy however small `z` is.
fn atanh_series(z: Float106) -> Float106 {
    let z2 = z * z;
    let mut sum = z;
    let mut power = z;
    let mut n = 1.0;
    loop {
        power *= z2;
        n += 2.0;
        let term = power / n;
        sum += term;
        if term.hi.abs() <= sum.hi.abs() * 1e-33 {
            break;
        }
    }
    sum
}

/// The logarithm `y` of `x` to `base`, or the integer next to it when `x` is exactly that power of
/// the base. The quotient of two rounded logarithms can miss the integer by a unit in the last
/// place. Below `2⁻⁹⁰⁰` the type runs out of low-word digits and a rounded power can coincide with
/// a value that is not that power, so nothing is snapped there.
fn snap_to_exact_power(y: Float106, x: Float106, base: Float106) -> Float106 {
    let n = y.hi.round();
    let is_wide = x.hi > f64::from_bits((1023 - 900) << 52);
    if n == y.hi && n.abs() <= 1024.0 && is_wide && base.powi(n as i32) == x {
        Float106::from(n)
    } else {
        y
    }
}

/// Splits a positive finite value into `x = m · 2^e` with `√½ <= m < √2` and returns `(e, ln m)`.
fn ln_parts(x: Float106) -> (i32, Float106) {
    // A subnormal high word has no exponent field to read; scaled up it does.
    let lift = if x.hi < f64::MIN_POSITIVE { 108 } else { 0 };
    let lifted = x.scale_binary(lift);
    let mut e = ((lifted.hi.to_bits() >> 52) as i32) - 1023;
    let mut m = lifted.scale_binary(-e);
    if m.hi >= core::f64::consts::SQRT_2 {
        e += 1;
        m *= 0.5;
    }
    // ln m = 2·atanh((m − 1)/(m + 1)). `m − 1` is exact next to one, where the result is small.
    (e - lift, atanh_series((m - 1.0) / (m + 1.0)) * 2.0)
}

impl Float for Float106 {
    #[inline]
    fn nan() -> Self {
        Self {
            hi: f64::NAN,
            lo: f64::NAN,
        }
    }

    #[inline]
    fn infinity() -> Self {
        // The low word is a correction to the high word, and an infinity has none. Setting it to
        // an infinity too makes the value unusable in arithmetic: the low lane then evaluates
        // `inf - inf`, so `x - infinity()` is NaN in the low word and contaminates the result.
        Self {
            hi: f64::INFINITY,
            lo: 0.0,
        }
    }

    #[inline]
    fn neg_infinity() -> Self {
        // See `infinity`: the low word carries no correction to an infinity
        Self {
            hi: f64::NEG_INFINITY,
            lo: 0.0,
        }
    }

    #[inline]
    fn neg_zero() -> Self {
        Self { hi: -0.0, lo: -0.0 }
    }

    #[inline]
    fn min_value() -> Self {
        Self {
            hi: f64::MIN,
            lo: 0.0,
        }
    }

    #[inline]
    fn min_positive_value() -> Self {
        Self {
            hi: f64::MIN_POSITIVE,
            lo: 0.0,
        }
    }

    #[inline]
    fn epsilon() -> Self {
        Self::EPSILON
    }

    #[inline]
    fn pi() -> Self {
        Self::PI
    }

    #[inline]
    fn e() -> Self {
        Self::E
    }

    #[inline]
    fn max_value() -> Self {
        Self {
            hi: f64::MAX,
            lo: 0.0,
        }
    }

    #[inline]
    fn is_nan(self) -> bool {
        self.hi.is_nan()
    }

    #[inline]
    fn is_infinite(self) -> bool {
        self.hi.is_infinite()
    }

    #[inline]
    fn is_finite(self) -> bool {
        self.hi.is_finite()
    }

    #[inline]
    fn is_normal(self) -> bool {
        self.hi.is_normal()
    }

    #[inline]
    fn is_subnormal(self) -> bool {
        self.hi.classify() == FpCategory::Subnormal
    }

    #[inline]
    fn classify(self) -> FpCategory {
        self.hi.classify()
    }

    /// Rounding keeps both halves. When the high half is already integral the low half decides,
    /// and the result is renormalised rather than summed into one `f64`, so an integer past 2⁵³
    /// survives; when the high half is not integral its distance to the nearest integer exceeds
    /// the low half, so the high half alone decides.
    #[inline]
    fn floor(self) -> Self {
        let hi_floor = self.hi.floor();
        if hi_floor == self.hi {
            Self::new(self.hi, self.lo.floor())
        } else {
            Self::from(hi_floor)
        }
    }

    #[inline]
    fn ceil(self) -> Self {
        let hi_ceil = self.hi.ceil();
        if hi_ceil == self.hi {
            Self::new(self.hi, self.lo.ceil())
        } else {
            Self::from(hi_ceil)
        }
    }

    #[inline]
    fn round(self) -> Self {
        let hi_round = self.hi.round();
        if hi_round == self.hi {
            // On a half the tie goes away from zero, and the side away from zero is read off the
            // value: `f64::round` on the low half alone would read it off the low half.
            let lo_round = if (self.lo - self.lo.trunc()).abs() == 0.5 {
                if self.hi.is_sign_negative() {
                    self.lo.floor()
                } else {
                    self.lo.ceil()
                }
            } else {
                self.lo.round()
            };
            Self::new(self.hi, lo_round)
        } else if (self.hi - self.hi.trunc()).abs() == 0.5 && self.lo != 0.0 {
            // The high half sits on a half; the low half says which side the value is on.
            let rounded = if self.lo > 0.0 {
                self.hi + 0.5
            } else {
                self.hi - 0.5
            };
            if rounded == 0.0 && self.hi.is_sign_negative() {
                Self::neg_zero()
            } else {
                Self::from(rounded)
            }
        } else {
            Self::from(hi_round)
        }
    }

    /// Toward zero: the floor of a non-negative value and the ceiling of a negative one.
    #[inline]
    fn trunc(self) -> Self {
        if self.hi.is_sign_negative() {
            self.ceil()
        } else {
            self.floor()
        }
    }

    #[inline]
    fn fract(self) -> Self {
        // The halves are subtracted separately. Each difference is exact, where subtracting the
        // pairs would round the two low halves into one word first.
        let whole = self.trunc();
        Self::from(self.lo) - Self::from(whole.lo) + Self::from(self.hi - whole.hi)
    }

    /// `abs(-0.0)` is `+0.0`: taking a magnitude clears the sign bit, it does not keep it.
    #[inline]
    fn abs(self) -> Self {
        if is_negative(self) { -self } else { self }
    }

    /// `1.0` for a positive value, `+0.0` included, and `-1.0` for a negative one, `-0.0`
    /// included, as the trait documents and as `f32`, `f64` and `BFloat16` return.
    #[inline]
    fn signum(self) -> Self {
        if self.is_nan() {
            Self::nan()
        } else if is_negative(self) {
            Self::from(-1.0)
        } else {
            Self::from(1.0)
        }
    }

    #[inline]
    fn is_sign_positive(self) -> bool {
        self.hi.is_sign_positive()
    }

    #[inline]
    fn is_sign_negative(self) -> bool {
        self.hi.is_sign_negative()
    }

    /// Fused multiply-add: `self * a + b`, with the product carried into the sum whole.
    ///
    /// # Why this is not `self * a + b`
    ///
    /// [`Mul`](core::ops::Mul) returns a canonical double-double, which means it rounds: it keeps
    /// the exact leading product `p1 + p2`, folds in the two large cross terms, and drops
    /// `self.lo * a.lo` as "`O(ulp²)` and negligible". Negligible is the right call for a product
    /// standing alone, because that term sits below the last bit of the result.
    ///
    /// It stops being negligible the moment `b` cancels the leading terms, which is the situation
    /// a fused multiply-add exists for. Take `s = 2⁵⁴` and evaluate `(s+1)·(s−1) − s²`. The exact
    /// answer is `−1`, and `lo · lo` is the only term carrying it: the high words give `2¹⁰⁸`, the
    /// two cross terms cancel, and `s²` removes what is left. Round the product first and the `−1`
    /// is gone before `b` arrives, so the answer comes back `0`.
    ///
    /// # How the terms are kept
    ///
    /// The exact product is the expansion `p1 + p2 + c1 + c1e + c2 + c2e + c3`, where `two_prod`
    /// splits each of the three leading products into a value and its exact error. Those terms,
    /// `b`'s two words and nothing else are folded into a double-double accumulator, one exact
    /// `two_sum` at a time, so a small term is never swallowed by a large one on the way in. A
    /// single f64 accumulator is not enough: where the cross terms fail to cancel they are
    /// `2⁶¹` times `c3`, and adding it to them rounds it straight back out.
    ///
    /// The terms go in with the largest first, so a `b` that cancels the leading product does so
    /// immediately and leaves the accumulator small enough to resolve what follows.
    ///
    /// The cost is roughly three times the unfused form. That is what one rounding costs on a
    /// software scalar, and it is what `Float::mul_add` promises — the same promise `f32`, `f64`
    /// and `BFloat16` already keep.
    ///
    /// Where the product alone overflows and `b` can bring the sum back into range, the sum is
    /// formed at a quarter of its size.
    fn mul_add(self, a: Self, b: Self) -> Self {
        // Guarded on the product, the way `Mul` is: a non-finite operand leaves `two_prod` with a
        // NaN error term beside a correct high word, and the high words alone give the IEEE
        // answer. They are fused as well, because a finite product that overflows on its own is not
        // an infinity: `b` can bring the sum back into range, or be the infinity of the other sign.
        let hi_prod = self.hi * a.hi;
        if !hi_prod.is_finite() {
            // `b` is finite, so it can only offset a product below twice the largest value. The
            // quarter is exact: an overflowing product has no factor below one.
            let quarter = self * 0.25;
            if b.hi.is_finite() && (quarter.hi * a.hi).is_finite() {
                return quarter.mul_add(a, b * 0.25) * 4.0;
            }
            return Self::from_raw(self.hi.mul_add(a.hi, b.hi), 0.0);
        }

        // The sign of a zero result is the one IEEE 754 §6.3 gives the sum of the two high words;
        // the expansion below adds positive zeros and would lose it.
        if hi_prod == 0.0 {
            return Self::from(hi_prod) + b;
        }

        // The product as an expansion. Each `two_prod` is exact, so nothing is lost yet.
        let (p1, p2) = two_prod(self.hi, a.hi);
        let (c1, c1e) = two_prod(self.hi, a.lo);
        let (c2, c2e) = two_prod(self.lo, a.hi);
        let c3 = self.lo * a.lo;

        // Fold `b` in beside the product's own terms, rather than after the product is rounded.
        let mut hi = p1;
        let mut lo = 0.0;
        for term in [b.hi, c1, c2, p2, b.lo, c3, c1e, c2e] {
            let (s, e) = two_sum(hi, term);
            if !s.is_finite() {
                // The running sum overflows where the product did not. As in `Add`, the high word
                // carries the IEEE answer and the low word has nothing to pull it back with.
                return Self::from_raw(s, 0.0);
            }
            let (h, l) = two_sum(s, e + lo);
            hi = h;
            lo = l;
        }

        Self::new(hi, lo)
    }

    fn recip(self) -> Self {
        Self::from(1.0) / self
    }

    fn powi(self, n: i32) -> Self {
        if n == 0 {
            return Self::from(1.0);
        }

        let mut result = Self::from(1.0);
        let mut base = if n < 0 { self.recip() } else { self };
        let mut exp = n.unsigned_abs();

        while exp > 0 {
            if exp & 1 == 1 {
                result *= base;
            }
            base *= base;
            exp >>= 1;
        }

        result
    }

    /// Follows IEEE 754 §9.2.1 where the logarithm cannot: `x^0` and `1^n` are one for every `x`
    /// and `n`, NaN included, and a negative base has a power for every integer exponent.
    fn powf(self, n: Self) -> Self {
        let one = Self::from(1.0);
        if n.is_zero() || self == one {
            return one;
        }
        if self.is_nan() || n.is_nan() {
            return Self::nan();
        }

        if is_negative(self) {
            // An infinite exponent counts as an even integer.
            let half = n * 0.5;
            let is_even = n.is_infinite() || half.trunc() == half;
            let is_integer = n.is_infinite() || n.trunc() == n;
            if !is_integer && self.is_finite() && !self.is_zero() {
                return Self::nan();
            }
            let magnitude = (-self).powf(n);
            return if is_integer && !is_even {
                -magnitude
            } else {
                magnitude
            };
        }

        if self.is_zero() {
            return if n.hi > 0.0 {
                Self::from(0.0)
            } else {
                Self::infinity()
            };
        }
        // x^n = 2^(n · log2 x), which is exact when `x` is a power of two and `n · log2 x` an
        // integer.
        (n * self.log2()).exp2()
    }

    fn sqrt(self) -> Self {
        // sqrt(±0) = ±0, and sqrt(+inf) = +inf. The zero test comes first because `-0.0 < 0.0`
        // is false, so a negative zero is not the NaN case.
        if self.hi == 0.0 || self.hi == f64::INFINITY {
            return self;
        }
        if self.hi < 0.0 {
            return Self::nan();
        }

        // Newton-Raphson iteration: x_{n+1} = 0.5 * (x_n + a/x_n)
        let x0 = self.hi.sqrt();
        let mut x = Self::from(x0);

        // Two iterations for full precision
        x = (x + self / x) * Self::from(0.5);
        x = (x + self / x) * Self::from(0.5);

        x
    }

    fn exp(self) -> Self {
        exp_scaled(self, 0)
    }

    fn exp2(self) -> Self {
        if self.is_nan() {
            return Self::nan();
        }
        // 2^1024 overflows and 2^-1075 is half the smallest subnormal.
        if self.hi > 1025.0 {
            return Self::infinity();
        }
        if self.hi < -1076.0 {
            return Self::from(0.0);
        }
        // The integer part of the exponent is a scaling, so integer powers are exact.
        let k_f = self.hi.round();
        ((self - k_f) * Self::LN_2).exp().scale_binary(k_f as i32)
    }

    fn ln(self) -> Self {
        if self.hi <= 0.0 {
            if self.hi == 0.0 {
                return Self::neg_infinity();
            }
            return Self::nan();
        }
        if !self.hi.is_finite() {
            // ln(+inf) = +inf, and ln(NaN) = NaN.
            return self;
        }
        let (e, ln_m) = ln_parts(self);
        Self::LN_2 * (e as f64) + ln_m
    }

    fn log(self, base: Self) -> Self {
        snap_to_exact_power(self.ln() / base.ln(), self, base)
    }

    fn log2(self) -> Self {
        if self.hi <= 0.0 || !self.hi.is_finite() {
            return self.ln();
        }
        // The binary exponent is an exact part of the answer.
        let (e, ln_m) = ln_parts(self);
        ln_m / Self::LN_2 + e as f64
    }

    fn log10(self) -> Self {
        snap_to_exact_power(self.ln() / Self::LN_10, self, Self::from(10.0))
    }

    fn to_degrees(self) -> Self {
        // A large argument is divided first, because `x · 180` can overflow where the result does
        // not. A small one is multiplied first, because `x / π` can fall below the normal range.
        let half_turn = Self::from(180.0);
        if self.hi.abs() > 1.0 {
            self / Self::PI * half_turn
        } else {
            self * half_turn / Self::PI
        }
    }

    fn to_radians(self) -> Self {
        // The order follows `to_degrees`.
        let half_turn = Self::from(180.0);
        if self.hi.abs() > 1.0 {
            self / half_turn * Self::PI
        } else {
            self * Self::PI / half_turn
        }
    }

    fn max(self, other: Self) -> Self {
        if self.is_nan() {
            return other;
        }
        if other.is_nan() {
            return self;
        }
        if self > other { self } else { other }
    }

    fn min(self, other: Self) -> Self {
        if self.is_nan() {
            return other;
        }
        if other.is_nan() {
            return self;
        }
        if self < other { self } else { other }
    }

    fn clamp(self, min: Self, max: Self) -> Self {
        debug_assert!(min <= max);
        if self < min {
            min
        } else if self > max {
            max
        } else {
            self
        }
    }

    fn cbrt(self) -> Self {
        // cbrt(±0) = ±0; the cube root is odd, so the sign of a zero survives it. The iteration
        // would evaluate inf/inf on an infinity, whose cube root is itself.
        if self.hi == 0.0 || !self.hi.is_finite() {
            return self;
        }

        let sign = if is_negative(self) {
            Self::from(-1.0)
        } else {
            Self::from(1.0)
        };
        let abs_self = self.abs();

        // Newton-Raphson: x_{n+1} = (2*x_n + a/x_n^2) / 3
        let x0 = abs_self.hi.cbrt();
        let mut x = Self::from(x0);

        // 1/3 is not representable, so `Self::from(1.0 / 3.0)` would round it to f64 first and
        // widen a value whose low word is zero, capping the iteration below at f64 accuracy.
        // Dividing in double-double keeps the extra bits.
        let third = Self::from(1.0) / Self::from(3.0);
        x = (x * Self::from(2.0) + abs_self / (x * x)) * third;
        x = (x * Self::from(2.0) + abs_self / (x * x)) * third;

        sign * x
    }

    fn hypot(self, other: Self) -> Self {
        /// `2⁵⁰⁰`
        const LARGE_SIDE: f64 = f64::from_bits((1023 + 500) << 52);
        /// `2⁻⁴⁰⁰`
        const SMALL_SIDE: f64 = f64::from_bits((1023 - 400) << 52);

        // An infinite side makes the hypotenuse infinite, whatever the other side is.
        if self.is_infinite() || other.is_infinite() {
            return Self::infinity();
        }
        // The squares of sides outside these bounds leave the range although the hypotenuse does
        // not, or lose their low words to it.
        let longer = self.hi.abs().max(other.hi.abs());
        let k = if longer > LARGE_SIDE {
            -600
        } else if longer < SMALL_SIDE {
            600
        } else {
            0
        };
        let (a, b) = (self.scale_binary(k), other.scale_binary(k));
        (a * a + b * b).sqrt().scale_binary(-k)
    }

    fn sin(self) -> Self {
        self.sin_cos().0
    }

    fn cos(self) -> Self {
        self.sin_cos().1
    }

    fn tan(self) -> Self {
        // tan(±0) = ±0. The quotient ±0/1 renormalises to +0, so the sign is taken directly.
        if self.is_zero() {
            return self;
        }
        self.sin() / self.cos()
    }

    fn asin(self) -> Self {
        let one = Self::from(1.0);
        if self.abs() > one {
            return Self::nan();
        }

        // asin(x) = atan(x / sqrt(1 - x²)). The factored form of the radicand has no cancellation.
        self.atan2(((one - self) * (one + self)).sqrt())
    }

    fn acos(self) -> Self {
        let one = Self::from(1.0);
        if self.abs() > one {
            return Self::nan();
        }

        // The angle of the point (x, sqrt(1 - x²)), accurate next to x = 1 where the angle is small.
        ((one - self) * (one + self)).sqrt().atan2(self)
    }

    fn atan(self) -> Self {
        if self.is_nan() {
            return self;
        }
        // atan(±0) = ±0. The series below sums `-0.0 + 0.0`, which is `+0.0`.
        if self.is_zero() {
            return self;
        }
        let one = Self::from(1.0);
        if self.hi.is_infinite() {
            return if self.hi > 0.0 {
                Self::FRAC_PI_2
            } else {
                -Self::FRAC_PI_2
            };
        }

        // |x| > 1 goes through the reciprocal: atan(x) = ±π/2 − atan(1/x). This brings every
        // argument into [−1, 1] before the series, and keeps `x * x` below from overflowing.
        if self.abs().hi > 1.0 {
            let inner = (one / self).atan();
            return if self.hi > 0.0 {
                Self::FRAC_PI_2 - inner
            } else {
                -Self::FRAC_PI_2 - inner
            };
        }

        // Halve until the series argument is small: atan(x) = 2·atan(x / (1 + √(1 + x²))).
        // The series converges as y², so a single halving is not enough — an argument left
        // near 1 needs thousands of terms, far more than the loop below runs, and the sum is
        // then truncated rather than converged. Four halvings take |y| under 1/16, where
        // fifteen terms reach the type's precision.
        let mut y = self;
        let mut doublings = 0u32;
        while y.abs().hi > 0.0625 {
            y = y / (one + (one + y * y).sqrt());
            doublings += 1;
        }

        // atan(y) = y − y³/3 + y⁵/5 − …
        let y2 = y * y;
        let mut sum = y;
        let mut term = y;
        for i in 1..80 {
            let n = 2 * i + 1;
            term = -term * y2;
            let contribution = term / Self::from(n as f64);
            sum += contribution;
            if contribution.abs().hi < 1e-35 {
                break;
            }
        }

        for _ in 0..doublings {
            sum *= Self::from(2.0);
        }
        sum
    }

    fn atan2(self, other: Self) -> Self {
        // A NaN in either argument is a NaN out, as for every other elementary function. The
        // sign tests below are all false for a NaN, so without this guard a NaN numerator over a
        // zero denominator would read as negative and come back as −π/2.
        if self.hi.is_nan() || other.hi.is_nan() {
            return Self::nan();
        }

        // Both arguments infinite: the diagonal of the quadrant their signs name. The quotient of
        // two infinities has no value to read it from.
        if self.is_infinite() && other.is_infinite() {
            return self.signum().atan2(other.signum());
        }

        // Both arguments zero. IEEE 754 fixes this case on the signs of the two zeros rather than
        // leaving it undefined, and the primitive floats follow it:
        //
        //     atan2(±0, +0) = ±0        atan2(±0, −0) = ±π
        //
        // The origin is where a direction stops being defined, so a caller reading an angle off a
        // vector that happens to vanish reaches this branch as a matter of course — a polar angle
        // at a pole, or a Berry phase where the gap closes. Returning NaN there propagates through
        // every later sum and takes the whole result with it, and does so only at this precision,
        // which is the hardest kind of disagreement to find.
        if self.is_zero() && other.is_zero() {
            return if is_negative(other) {
                if is_negative(self) {
                    -Self::PI
                } else {
                    Self::PI
                }
            } else {
                // `self` is the zero the caller passed, so its sign rides along.
                self
            };
        }

        // The low word holds the sign of a non-canonical pair with a zero high word.
        let is_above = self.hi > 0.0 || (self.hi == 0.0 && self.lo > 0.0);

        // `other` zero and `self` not: the angle is a right angle, signed by `self`.
        if other.is_zero() {
            return if is_above {
                Self::FRAC_PI_2
            } else {
                -Self::FRAC_PI_2
            };
        }

        // atan2(±0, y) with y non-zero and not NaN: ±0 for a positive y, ±π for a negative
        // one. The quotient below is a signed zero whose sign the division normalisation
        // drops, so the sign is read off the numerator here instead.
        if self.is_zero() && !other.hi.is_nan() {
            return if other.hi > 0.0 {
                self
            } else if is_negative(self) {
                -Self::PI
            } else {
                Self::PI
            };
        }

        let ratio = self / other;
        let atan_ratio = ratio.atan();

        // Adjust based on quadrant
        if other.hi >= 0.0 {
            atan_ratio
        } else if is_above {
            atan_ratio + Self::PI
        } else {
            atan_ratio - Self::PI
        }
    }

    fn sin_cos(self) -> (Self, Self) {
        // sin(±0) = ±0 and cos(±0) = 1. The recombination below ends in a sum, and
        // `-0.0 + 0.0` is `+0.0`, so the sign is returned directly.
        if self.is_zero() {
            return (self, Self::from(1.0));
        }

        if !self.hi.is_finite() {
            return (Self::nan(), Self::nan());
        }

        // Table-based reduction x = k·π/16 + s with |s| ≤ π/32, so the Taylor pair below converges
        // in ~9 terms instead of the ~40+ a full-range argument needs.
        let (k, s) = if self.hi.abs() < core::f64::consts::PI / 32.0 {
            (0, self)
        } else {
            reduce_pi_16(self)
        };

        // Taylor pair on the reduced argument, sharing s².
        let s2 = s * s;

        let mut sin_s = s;
        let mut term = s;
        for i in 1..10 {
            let n = 2 * i;
            term = -term * s2 / (n * (n + 1)) as f64;
            sin_s += term;
            if term.abs().hi < 1e-33 {
                break;
            }
        }

        let mut cos_s = Self::from(1.0);
        let mut term = Self::from(1.0);
        for i in 1..10 {
            let n = 2 * i;
            term = -term * s2 / (n * (n - 1)) as f64;
            cos_s += term;
            if term.abs().hi < 1e-33 {
                break;
            }
        }

        // Recombine via angle addition with the precomputed sin/cos(k·π/16);
        // sin is odd and cos is even in k.
        let idx = k.unsigned_abs() as usize;
        let sin_k = if k < 0 {
            -Self::SIN_K_PI_16[idx]
        } else {
            Self::SIN_K_PI_16[idx]
        };
        let cos_k = Self::COS_K_PI_16[idx];

        (sin_k * cos_s + cos_k * sin_s, cos_k * cos_s - sin_k * sin_s)
    }

    fn exp_m1(self) -> Self {
        // exp_m1(±0) = ±0; the series adds `-0.0 + 0.0` and loses the sign.
        if self.is_zero() {
            return self;
        }
        // For small x, use Taylor series directly
        if self.abs().hi < 0.5 {
            let mut sum = self;
            let mut term = self;
            for i in 2..60 {
                term = term * self / i as f64;
                sum += term;
                if term.abs().hi < 1e-33 {
                    break;
                }
            }
            sum
        } else {
            self.exp() - Self::from(1.0)
        }
    }

    fn ln_1p(self) -> Self {
        // ln_1p(x) = x·(1 − x/2 + …), which is x itself once x/2 is below the last bit. That covers
        // ±0, whose sign the series would lose, and the subnormals, which it could not halve.
        if self.hi.abs() < f64::from_bits((1023 - 110) << 52) {
            return self;
        }
        if self.hi > -0.25 && self.hi < 0.5 {
            // ln(1 + x) = 2·atanh(x/(2 + x)), without rounding a small x into 1 + x.
            atanh_series(self / (Self::from(2.0) + self)) * Self::from(2.0)
        } else {
            (Self::from(1.0) + self).ln()
        }
    }

    fn sinh(self) -> Self {
        // Evaluated on |x| and signed afterwards, which carries the sign of a zero and of an
        // infinity.
        let x = self.abs();
        let magnitude = if x.hi < 1.0 {
            // sinh(x) = (m + m/(m + 1))/2 with m = e^x − 1, which does not cancel for a small x.
            let m = x.exp_m1();
            (m + m / (m + Self::from(1.0))) * Self::from(0.5)
        } else if x.hi < ONE_SIDED_EXPONENTIAL {
            (x.exp() - (-x).exp()) * Self::from(0.5)
        } else {
            // e^x/2, halved in the exponent: e^x overflows before sinh does.
            exp_scaled(x, -1)
        };
        if is_negative(self) {
            -magnitude
        } else {
            magnitude
        }
    }

    fn cosh(self) -> Self {
        // cosh is even, so both infinities give +inf; a NaN stays NaN.
        let x = self.abs();
        if x.hi < ONE_SIDED_EXPONENTIAL {
            // cosh(x) = (e^x + e^{-x}) / 2
            (x.exp() + (-x).exp()) * Self::from(0.5)
        } else {
            // e^x/2, halved in the exponent: e^x overflows before cosh does.
            exp_scaled(x, -1)
        }
    }

    fn tanh(self) -> Self {
        // tanh(x) = m / (m + 2) with m = e^{2x} − 1, evaluated on |x| and signed afterwards, so
        // that it is exactly odd. `m` keeps the digits of a small x.
        if self.hi.is_nan() {
            return self;
        }
        let x = self.abs();
        let magnitude = if x.hi > ONE_SIDED_EXPONENTIAL {
            Self::from(1.0)
        } else {
            let m = (x * Self::from(2.0)).exp_m1();
            m / (m + Self::from(2.0))
        };
        if is_negative(self) {
            -magnitude
        } else {
            magnitude
        }
    }

    fn asinh(self) -> Self {
        let one = Self::from(1.0);
        // Evaluated on |x| and signed afterwards: for a negative x the sum x + sqrt(x² + 1) cancels.
        let x = self.abs();
        let magnitude = if x.hi > LARGE_SQUARE {
            // asinh(x) = ln(2x), and x² may overflow.
            x.ln() + Self::LN_2
        } else {
            // x + sqrt(x² + 1) = 1 + (x + x²/(1 + sqrt(x² + 1)))
            let x2 = x * x;
            (x + x2 / (one + (x2 + one).sqrt())).ln_1p()
        };
        if is_negative(self) {
            -magnitude
        } else {
            magnitude
        }
    }

    fn acosh(self) -> Self {
        let one = Self::from(1.0);
        if self < one {
            return Self::nan();
        }
        if self.hi > LARGE_SQUARE {
            // acosh(x) = ln(2x), and x² may overflow.
            return self.ln() + Self::LN_2;
        }
        // acosh(x) = ln(x + sqrt(x² − 1)) = ln(1 + t + sqrt(t·(t + 2))) with t = x − 1.
        let t = self - one;
        (t + (t * (t + Self::from(2.0))).sqrt()).ln_1p()
    }

    fn atanh(self) -> Self {
        // atanh(±0) = ±0; the series adds `-0.0 + 0.0` and loses the sign.
        if self.is_zero() {
            return self;
        }
        let one = Self::from(1.0);
        let x = self.abs();
        if x > one {
            return Self::nan();
        }
        let magnitude = if x == one {
            Self::infinity()
        } else if x.hi < 0.25 {
            atanh_series(x)
        } else {
            // atanh(x) = ln((1+x)/(1-x)) / 2
            ((one + x) / (one - x)).ln() * Self::from(0.5)
        };
        if is_negative(self) {
            -magnitude
        } else {
            magnitude
        }
    }

    fn integer_decode(self) -> (u64, i16, i8) {
        self.hi.integer_decode()
    }

    fn copysign(self, sign: Self) -> Self {
        if is_negative(sign) {
            -self.abs()
        } else {
            self.abs()
        }
    }
}
