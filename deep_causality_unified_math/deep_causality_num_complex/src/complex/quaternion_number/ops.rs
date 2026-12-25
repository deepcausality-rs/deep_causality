/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::complex::quaternion_number::Quaternion;
use crate::complex::scaling::{direction, euclidean_norm, four, is_safe_square, max_abs};
use crate::{Complex, Matrix3, One, RealField, Vector3, Zero};

impl<T: RealField> Quaternion<T> {
    /// Computes the norm (magnitude or absolute value) of the quaternion.
    ///
    /// For a quaternion `q = w + xi + yj + zk`, the norm is `sqrt(w^2 + x^2 + y^2 + z^2)`.
    ///
    /// # Examples
    ///
    /// ```
    /// use deep_causality_num_complex::Quaternion;
    ///
    /// let q = Quaternion::<f64>::new(1.0, 2.0, 3.0, 4.0);
    /// assert_eq!(q.norm(), (1.0f64*1.0f64 + 2.0f64*2.0f64 + 3.0f64*3.0f64 + 4.0f64*4.0f64).sqrt());
    /// ```
    pub fn norm(&self) -> T {
        euclidean_norm([self.w, self.x, self.y, self.z])
    }

    /// Returns a normalized quaternion (unit quaternion).
    ///
    /// A unit quaternion has a norm of 1. If the quaternion is a zero quaternion,
    /// it returns itself to avoid division by zero.
    ///
    /// # Examples
    ///
    /// ```
    /// use deep_causality_num_complex::Quaternion;
    ///
    /// let q = Quaternion::<f64>::new(1.0, 2.0, 3.0, 4.0);
    /// let normalized_q = q.normalize();
    /// assert!((normalized_q.norm() - 1.0).abs() < 1e-9);
    ///
    /// let zero_q = Quaternion::<f64>::new(0.0, 0.0, 0.0, 0.0);
    /// assert_eq!(zero_q.normalize(), zero_q);
    /// ```
    pub fn normalize(&self) -> Self {
        if self.is_zero() {
            return *self;
        }
        let n_sqr = self._norm_sqr_impl();
        if is_safe_square(n_sqr) {
            return *self / n_sqr.sqrt();
        }
        let unit = *self / max_abs([self.w, self.x, self.y, self.z]);
        unit / unit.norm()
    }

    /// Computes the dot product with another quaternion.
    ///
    /// For two quaternions `q1 = w1 + x1i + y1j + z1k` and `q2 = w2 + x2i + y2j + z2k`,
    /// their dot product is `w1*w2 + x1*x2 + y1*y2 + z1*z2`.
    ///
    /// # Arguments
    ///
    /// * `other` - The other quaternion.
    ///
    /// # Examples
    ///
    /// ```
    /// use deep_causality_num_complex::Quaternion;
    ///
    /// let q1 = Quaternion::new(1.0, 2.0, 3.0, 4.0);
    /// let q2 = Quaternion::new(5.0, 6.0, 7.0, 8.0);
    /// assert_eq!(q1.dot(&q2), 1.0*5.0 + 2.0*6.0 + 3.0*7.0 + 4.0*8.0);
    /// ```
    pub fn dot(&self, other: &Self) -> T {
        self.w * other.w + self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// Converts the quaternion to an axis-angle representation.
    ///
    /// Returns a tuple containing a 3-element array representing the rotation axis
    /// and the rotation angle in radians.
    ///
    /// The angle is in `[0, π]`. If the vector part is zero, the angle is 0 and the axis is the
    /// arbitrary unit vector `[1.0, 0.0, 0.0]`.
    /// A `NaN` scalar part gives a `NaN` angle.
    ///
    /// # Examples
    ///
    /// ```
    /// use deep_causality_num_complex::Quaternion;
    /// use std::f64::consts::FRAC_PI_2;
    ///
    /// let q = Quaternion::from_axis_angle([1.0, 0.0, 0.0], FRAC_PI_2);
    /// let (axis, angle) = q.to_axis_angle();
    ///
    /// assert!((axis[0] - 1.0).abs() < 1e-9);
    /// assert!((axis[1] - 0.0).abs() < 1e-9);
    /// assert!((axis[2] - 0.0).abs() < 1e-9);
    /// assert!((angle - FRAC_PI_2).abs() < 1e-9);
    /// ```
    pub fn to_axis_angle(&self) -> (Vector3<T>, T) {
        let two = T::one() + T::one();
        let mut q = *self;

        // Ensure w is non-negative to get angle in [0, PI]
        if q.w < T::zero() {
            q = -q;
        }

        let mut s = euclidean_norm([q.x, q.y, q.z]);
        if s.is_infinite() {
            // The rotation does not depend on |q|, and a quarter of the vector part has a finite norm.
            q = q / four::<T>();
            s = euclidean_norm([q.x, q.y, q.z]);
        }
        if s.is_zero() && !q.w.is_nan() {
            return ([T::one(), T::zero(), T::zero()], T::zero());
        }

        // The arc tangent resolves small angles, where w differs from one by less than an ulp.
        let angle = two * s.atan2(q.w);
        ([q.x / s, q.y / s, q.z / s], angle)
    }

    /// Converts the quaternion to a 3x3 rotation matrix.
    ///
    /// The resulting matrix can be used to rotate 3D vectors.
    ///
    /// # Examples
    ///
    /// ```
    /// use deep_causality_num_complex::Quaternion;
    /// use std::f64::consts::FRAC_PI_2;
    ///
    /// // 90 degrees around the X-axis
    /// let q = Quaternion::from_axis_angle([1.0, 0.0, 0.0], FRAC_PI_2);
    /// let mat = q.to_rotation_matrix();
    ///
    /// // Expected rotation matrix for 90 degrees around X-axis
    /// // [ 1,  0,  0 ]
    /// // [ 0,  0, -1 ]
    /// // [ 0,  1,  0 ]
    /// assert!((mat[0][0] - 1.0).abs() < 1e-9);
    /// assert!((mat[1][1] - 0.0).abs() < 1e-9);
    /// assert!((mat[1][2] - (-1.0)).abs() < 1e-9);
    /// assert!((mat[2][1] - 1.0).abs() < 1e-9);
    /// ```
    pub fn to_rotation_matrix(&self) -> Matrix3<T> {
        let two = T::one() + T::one();
        let x2 = self.x * two;
        let y2 = self.y * two;
        let z2 = self.z * two;

        let xx = self.x * x2;
        let xy = self.x * y2;
        let xz = self.x * z2;
        let yy = self.y * y2;
        let yz = self.y * z2;
        let zz = self.z * z2;
        let wx = self.w * x2;
        let wy = self.w * y2;
        let wz = self.w * z2;

        [
            [T::one() - (yy + zz), xy - wz, xz + wy],
            [xy + wz, T::one() - (xx + zz), yz - wx],
            [xz - wy, yz + wx, T::one() - (xx + yy)],
        ]
    }

    /// Performs spherical linear interpolation (SLERP) between two quaternions.
    ///
    /// SLERP interpolates along the shortest arc on the unit sphere between two quaternions.
    /// The parameter `t` is typically in the range `[0, 1]`.
    ///
    /// # Arguments
    ///
    /// * `other` - The target quaternion for interpolation.
    /// * `t` - The interpolation parameter, where `t=0` returns `self` and `t=1` returns `other`.
    ///
    /// # Examples
    ///
    /// ```
    /// use deep_causality_num_complex::Quaternion;
    /// use std::f64::consts::FRAC_PI_2;
    ///
    /// let q1 = Quaternion::<f64>::identity();
    /// let q2 = Quaternion::from_axis_angle([1.0, 0.0, 0.0], FRAC_PI_2);
    ///
    /// // Interpolate halfway between q1 and q2
    /// let slerp_q = q1.slerp(&q2, 0.5);
    /// let expected_q = Quaternion::from_axis_angle([1.0, 0.0, 0.0], FRAC_PI_2 / 2.0);
    ///
    /// assert!((slerp_q.w - expected_q.w).abs() < 1e-9);
    /// assert!((slerp_q.x - expected_q.x).abs() < 1e-9);
    /// assert!((slerp_q.y - expected_q.y).abs() < 1e-9);
    /// assert!((slerp_q.z - expected_q.z).abs() < 1e-9);
    /// ```
    pub fn slerp(&self, other: &Self, t: T) -> Self {
        let q1 = *self;
        let mut q2 = *other;

        let mut dot = q1.dot(&q2);

        // We can negate one of the quaternions to take the short way.
        if dot < T::zero() {
            q2 = -q2;
            dot = -dot;
        }

        // If the quaternions are very close, use linear interpolation to avoid division by zero.
        if dot > T::one() - T::epsilon() {
            return (q1 * (T::one() - t) + q2 * t).normalize();
        }
        // Clamp dot to avoid NaN from acos due to floating point inaccuracies
        dot = dot.clamp(-T::one(), T::one());
        let theta = dot.acos();
        let sin_theta = theta.sin();

        let s1 = ((T::one() - t) * theta).sin() / sin_theta;
        let s2 = (t * theta).sin() / sin_theta;

        (q1 * s1) + (q2 * s2)
    }

    /// Applies a complex analytic function `f` in the complex plane this quaternion spans.
    ///
    /// `q = w + v` lies in the plane of `1` and `v/|v|`, which is a copy of ℂ with `v/|v|` in the
    /// role of `i`. So `f(q) = re(f(w + i|v|)) + v/|v| · im(f(w + i|v|))`. A real quaternion lies in
    /// every such plane, and the `i` axis stands in for the undetermined direction.
    #[inline]
    fn map_complex_plane<F>(self, f: F) -> Self
    where
        F: FnOnce(Complex<T>) -> Complex<T>,
    {
        let v_norm = euclidean_norm([self.x, self.y, self.z]);
        self.map_plane_at(v_norm, v_norm, f)
    }

    /// `re(f(w + iθ)) + v/|v| · im(f(w + iθ))`, for `v_norm = |v|` and `angle = θ`.
    #[inline]
    fn map_plane_at<F>(self, v_norm: T, angle: T, f: F) -> Self
    where
        F: FnOnce(Complex<T>) -> Complex<T>,
    {
        let r = f(Complex::new(self.w, angle));
        if v_norm.is_zero() {
            return Self::new(r.re, r.im, T::zero(), T::zero());
        }
        let [x, y, z] = direction([self.x, self.y, self.z], v_norm);
        Self::new(r.re, x * r.im, y * r.im, z * r.im)
    }

    /// [`map_complex_plane`](Self::map_complex_plane) for an `f` with the period `2πi`.
    ///
    /// Such an `f` depends on `|v|` through its sine and cosine only, which exist also where `|v|`
    /// overflows. An angle in `[-π, π]` with the same sine and cosine then stands in for `|v|`.
    #[inline]
    fn map_periodic<F>(self, f: F) -> Self
    where
        F: FnOnce(Complex<T>) -> Complex<T>,
    {
        let v_norm = euclidean_norm([self.x, self.y, self.z]);
        let angle = if v_norm.is_infinite() {
            self.reduced_vector_norm()
        } else {
            v_norm
        };
        self.map_plane_at(v_norm, angle, f)
    }

    /// `|v|` modulo `2π`, from the sine and cosine of `|v|/4` and two doublings of the angle.
    #[cold]
    fn reduced_vector_norm(self) -> T {
        let quarter = euclidean_norm([self.x, self.y, self.z].map(|c| c / four()));
        let double = |(sin, cos): (T, T)| {
            let sin_cos = sin * cos;
            (sin_cos + sin_cos, (cos - sin) * (cos + sin))
        };
        let (sin, cos) = double(double((quarter.sin(), quarter.cos())));
        sin.atan2(cos)
    }

    /// Computes the sine of the quaternion.
    pub fn sin(self) -> Self {
        self.map_complex_plane(Complex::sin)
    }

    /// Computes the cosine of the quaternion.
    pub fn cos(self) -> Self {
        self.map_complex_plane(Complex::cos)
    }

    /// Computes the tangent of the quaternion.
    pub fn tan(self) -> Self {
        self.map_complex_plane(Complex::tan)
    }

    /// Computes the hyperbolic sine of the quaternion.
    pub fn sinh(self) -> Self {
        self.map_periodic(Complex::sinh)
    }

    /// Computes the hyperbolic cosine of the quaternion.
    pub fn cosh(self) -> Self {
        self.map_periodic(Complex::cosh)
    }

    /// Computes the hyperbolic tangent of the quaternion.
    pub fn tanh(self) -> Self {
        self.map_periodic(Complex::tanh)
    }

    /// Computes the principal arc cosine of the quaternion, so `q.acos().cos()` is `q`.
    ///
    /// A real quaternion outside `[-1, 1]` gives `NaN` in the scalar part: its arc cosine is not
    /// real and has no distinguished vector direction.
    pub fn acos(self) -> Self {
        let direct = self.map_complex_plane(|z| {
            if z.im.is_zero() {
                Complex::new(z.re.acos(), T::zero())
            } else {
                z._acos_impl()
            }
        });
        if direct.x.is_finite() {
            return direct;
        }
        // |v| overflows, which leaves no component of the vector part finite. For a large z in the
        // upper half plane, acos(4z) = acos(z) - i·ln 4.
        (self / four::<T>()).map_complex_plane(|z| {
            let r = z._acos_impl();
            Complex::new(r.re, r.im - four::<T>().ln())
        })
    }

    /// Computes the principal natural logarithm of the quaternion.
    ///
    /// The vector part has a length in `[0, π]`. For a negative real quaternion it is `π` along
    /// the `i` axis.
    pub fn ln(self) -> Self {
        let direct = self.map_complex_plane(Complex::ln);
        if direct.w.is_finite() {
            return direct;
        }
        // Either q is zero or not finite, or |v| overflows: ln(4q) = ln(q) + ln 4.
        let r = (self / four::<T>()).map_complex_plane(Complex::ln);
        Self::new(r.w + four::<T>().ln(), r.x, r.y, r.z)
    }

    /// Computes `e^(self)`.
    ///
    /// `exp(a + b) = exp(a) · exp(b)` holds only for `a` and `b` that commute.
    pub fn exp(self) -> Self {
        self.map_periodic(Complex::exp)
    }

    /// Raises to an integer power.
    ///
    /// `q.powi(0)` is one for every `q`. A negative power of zero is `NaN`.
    pub fn powi(&self, n: i32) -> Self {
        // Inverting the base keeps a small result representable where `q^|n|` overflows.
        let mut base = if n < 0 { self._inverse_impl() } else { *self };
        let mut res = Self::one();
        let mut n_abs = n.unsigned_abs();

        while n_abs > 0 {
            if n_abs % 2 == 1 {
                res *= base;
            }
            base = base * base;
            n_abs /= 2;
        }
        res
    }

    /// Raises to a real (scalar) power, `exp(n · ln(q))`.
    ///
    /// `q.powf(0)` is one for every `q`.
    pub fn powf(&self, n: T) -> Self {
        if n.is_zero() {
            return Self::one();
        }
        (self.ln() * n).exp()
    }

    /// Raises to a quaternion power, `exp(p · ln(q))`, with the exponent as the left factor.
    ///
    /// `q.powc(0)` is one for every `q`.
    pub fn powc(&self, p: Self) -> Self {
        if p.is_zero() {
            return Self::one();
        }
        (p * self.ln()).exp()
    }
}
