/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Curvature tensor for RiemannMap HKT trait.
//!
//! The curvature tensor R^d_cab measures the holonomy of parallel transport
//! around infinitesimal loops in a manifold.
//!
//! # Index convention
//!
//! The four slots of the component tensor are `(d, c, a, b)`, the order of Misner, Thorne &
//! Wheeler, *Gravitation* (1973), eq. 8.44:
//!
//! ```text
//! R^d_cab = ∂_a Γ^d_cb − ∂_b Γ^d_ca + Γ^d_ea Γ^e_cb − Γ^d_eb Γ^e_ca
//! ```
//!
//! `d` is the component of the result, `c` belongs to the transported vector, and the last pair
//! `(a, b)` spans the loop, so `(R(u,v)w)^d = R^d_cab w^c u^a v^b`. The Ricci tensor contracts the
//! first slot with the third, `R_cb = R^d_cdb`, and is positive on a sphere.

use deep_causality_algebra::Field;
use deep_causality_metric::Metric;
use deep_causality_num::{Float, FromPrimitive, lift};
use deep_causality_tensor::{CausalTensor, Tensor};

/// Symmetry properties of curvature tensors.
///
/// Different curvature tensors have different symmetry properties
/// that can be exploited for storage and computation efficiency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CurvatureSymmetry {
    /// Riemann curvature tensor symmetries:
    /// - R_abcd = -R_bacd (antisymmetric in first pair)
    /// - R_abcd = -R_abdc (antisymmetric in second pair)
    /// - R_abcd = R_cdab (pair exchange)
    /// - `R_d[cab] = 0` (first Bianchi identity)
    Riemann,

    /// Weyl tensor (traceless part of Riemann).
    /// Satisfies all Riemann symmetries plus tracelessness.
    Weyl,

    /// Ricci tensor (contraction of Riemann).
    /// Symmetric rank-2 tensor: R_μν = R^ρ_μρν
    Ricci,

    /// No special symmetry.
    None,
}

/// Type alias for generic curvature tensor
/// Retained spelling for the curvature tensor over `TensorVector<T>`.
///
/// An alias rather than a distinct type: `CurvatureTensor` is generic over one parameter.
pub type CurvatureTensorVector<T> = CurvatureTensor<T>;

/// A rank-4 curvature tensor for RiemannMap operations.
///
/// This type represents curvature tensors like the Riemann tensor R^d_cab,
/// which measures how vectors rotate when parallel transported around loops.
///
/// # Type Parameters
///
/// * `T` - Scalar type (e.g., f64, DoubleFloat)
///
/// # Mathematical Definition
///
/// The Riemann curvature tensor measures parallel transport holonomy:
/// R(u,v)w = ∇_u∇_v w - ∇_v∇_u w - `∇_[u,v] w`
///
/// In components: (R(u,v)w)^d = R^d_cab w^c u^a v^b. The module documentation states the order
/// of the slots.
#[derive(Debug, Clone)]
pub struct CurvatureTensor<T> {
    /// Tensor components R^d_cab, in the slot order `(d, c, a, b)`.
    /// Shape: [dim, dim, dim, dim]
    components: CausalTensor<T>,

    /// Spacetime metric for index raising/lowering.
    metric: Metric,

    /// Symmetry information for optimization.
    symmetry: CurvatureSymmetry,

    /// Spacetime dimension.
    dim: usize,
}

// ============================================================================
// Constructors
// ============================================================================

impl<T> CurvatureTensor<T>
where
    T: Field + Copy + PartialOrd,
{
    /// Creates a new curvature tensor from components.
    ///
    /// # Arguments
    ///
    /// * `components` - Tensor components R^d_cab, shape [dim, dim, dim, dim]
    /// * `metric` - Spacetime metric signature
    /// * `symmetry` - Symmetry properties of the tensor
    /// * `dim` - Spacetime dimension
    ///
    /// # Panics
    ///
    /// Panics if component shape doesn't match [dim, dim, dim, dim].
    pub fn new(
        components: CausalTensor<T>,
        metric: Metric,
        symmetry: CurvatureSymmetry,
        dim: usize,
    ) -> Self {
        let shape = components.shape();
        assert_eq!(
            shape,
            [dim, dim, dim, dim],
            "CurvatureTensor components must have shape [{d}, {d}, {d}, {d}], got {:?}",
            shape,
            d = dim
        );

        Self {
            // `get` indexes the row-major buffer, which a tensor returned by `permute_axes` does
            // not hold until it is copied out in the order of its shape.
            components: CausalTensor::from_vec(
                components.ravel().into_vec(),
                &[dim, dim, dim, dim],
            ),
            metric,
            symmetry,
            dim,
        }
    }
}

impl<T> CurvatureTensor<T>
where
    T: Field + Copy + Default + PartialOrd + Float + FromPrimitive,
{
    /// Creates a flat (zero curvature) tensor with Minkowski metric.
    pub fn flat(dim: usize) -> Self {
        Self::flat_with_metric(dim, Metric::Minkowski(dim))
    }

    /// Creates a flat (zero curvature) tensor with specified metric.
    pub fn flat_with_metric(dim: usize, metric: Metric) -> Self {
        let shape = vec![dim, dim, dim, dim];
        let total = dim * dim * dim * dim;
        let data: Vec<T> = (0..total).map(|_| lift::<T>(0.0)).collect();
        let components = CausalTensor::from_vec(data, &shape);

        Self {
            components,
            metric,
            symmetry: CurvatureSymmetry::Riemann,
            dim,
        }
    }

    /// Creates a curvature tensor from a closure that generates components.
    ///
    /// # Arguments
    ///
    /// * `dim` - Spacetime dimension
    /// * `metric` - Spacetime metric
    /// * `symmetry` - Symmetry type
    /// * `generator` - Function (d, c, a, b) -> R^d_cab
    pub fn from_generator<F>(
        dim: usize,
        metric: Metric,
        symmetry: CurvatureSymmetry,
        mut generator: F,
    ) -> Self
    where
        F: FnMut(usize, usize, usize, usize) -> T,
    {
        let total = dim * dim * dim * dim;
        let mut data = Vec::with_capacity(total);

        for d in 0..dim {
            for c in 0..dim {
                for a in 0..dim {
                    for b in 0..dim {
                        data.push(generator(d, c, a, b));
                    }
                }
            }
        }

        let components = CausalTensor::from_vec(data, &[dim, dim, dim, dim]);
        Self::new(components, metric, symmetry, dim)
    }
}

// ============================================================================
// Getters
// ============================================================================

impl<T> CurvatureTensor<T>
where
    T: Field + Copy + PartialOrd + Clone,
{
    /// Returns a reference to the tensor components.
    #[inline]
    pub fn components(&self) -> &CausalTensor<T> {
        &self.components
    }

    /// Returns the metric.
    #[inline]
    pub fn metric(&self) -> Metric {
        self.metric
    }

    /// Returns the symmetry type.
    #[inline]
    pub fn symmetry(&self) -> CurvatureSymmetry {
        self.symmetry
    }

    /// Returns the spacetime dimension.
    #[inline]
    pub fn dim(&self) -> usize {
        self.dim
    }
}

impl<T> CurvatureTensor<T>
where
    T: Field + Copy + PartialOrd + Float + FromPrimitive,
{
    /// Checks if the tensor is flat: every component is zero.
    ///
    /// Curvature has the dimension of an inverse squared length, so its numerical size depends on
    /// the unit of length and no fixed threshold separates a curved space from a flat one. Use
    /// [`is_flat_within`](Self::is_flat_within) for components that carry rounding errors.
    pub fn is_flat(&self) -> bool {
        self.is_flat_within(lift::<T>(0.0))
    }

    /// Checks if every component is at most `tolerance` in magnitude.
    ///
    /// `tolerance` has the unit of the components. For components computed as differences of terms
    /// of magnitude `s`, a few `s · ε` is the size of their rounding errors. A NaN component is
    /// never flat.
    pub fn is_flat_within(&self, tolerance: T) -> bool {
        self.components
            .as_slice()
            .iter()
            .all(|x| Float::abs(*x) <= tolerance)
    }

    /// Gets component R^d_cab using row-major indexing.
    ///
    /// # Panics
    ///
    /// Panics if an index is not less than the dimension.
    #[inline]
    pub fn get(&self, d: usize, c: usize, a: usize, b: usize) -> T {
        assert!(
            d < self.dim && c < self.dim && a < self.dim && b < self.dim,
            "CurvatureTensor: index out of range"
        );
        let idx = d * self.dim * self.dim * self.dim + c * self.dim * self.dim + a * self.dim + b;
        self.components.as_slice()[idx]
    }
}

// ============================================================================
// Tensor Operations
// ============================================================================

impl<T> CurvatureTensor<T>
where
    T: Field + Copy + PartialOrd + Float + FromPrimitive,
{
    /// Contracts the curvature tensor with three vectors: R(u,v)w.
    ///
    /// Computes (R(u,v)w)^d = R^d_cab w^c u^a v^b
    ///
    /// # Arguments
    ///
    /// * `u` - First loop direction (contracts with index a)
    /// * `v` - Second loop direction (contracts with index b)
    /// * `w` - Vector being transported (contracts with index c)
    ///
    /// # Returns
    ///
    /// The vector R(u,v)w. The geodesic deviation of the separation `n` along the velocity `v` is
    /// `-R(n,v)v`.
    pub fn contract(&self, u: &[T], v: &[T], w: &[T]) -> Vec<T> {
        assert_eq!(u.len(), self.dim, "u dimension mismatch");
        assert_eq!(v.len(), self.dim, "v dimension mismatch");
        assert_eq!(w.len(), self.dim, "w dimension mismatch");

        let mut result: Vec<T> = (0..self.dim).map(|_| lift::<T>(0.0)).collect();

        // (R(u,v)w)^d = R^d_cab w^c u^a v^b
        for (d, res_val) in result.iter_mut().enumerate() {
            let mut sum = lift::<T>(0.0);
            for (a, u_val) in u.iter().enumerate() {
                for (b, v_val) in v.iter().enumerate() {
                    for (c, w_val) in w.iter().enumerate() {
                        let r = self.get(d, c, a, b);
                        sum += product_in_range(r, [*u_val, *v_val, *w_val]);
                    }
                }
            }
            *res_val = sum;
        }

        result
    }

    /// Computes the Ricci tensor by contraction: R_μν = R^ρ_μρν.
    ///
    /// Returns a dim×dim matrix as a flat vector in row-major order.
    pub fn ricci_tensor(&self) -> Vec<T> {
        let mut ricci: Vec<T> = (0..self.dim * self.dim).map(|_| lift::<T>(0.0)).collect();

        for mu in 0..self.dim {
            for nu in 0..self.dim {
                let mut sum = lift::<T>(0.0);
                for rho in 0..self.dim {
                    // R_μν = R^ρ_μρν
                    sum += self.get(rho, mu, rho, nu);
                }
                ricci[mu * self.dim + nu] = sum;
            }
        }

        ricci
    }

    /// Computes the Ricci scalar R = g^μν R_μν.
    pub fn ricci_scalar(&self) -> T {
        let ricci = self.ricci_tensor();
        let mut scalar = lift::<T>(0.0);

        for mu in 0..self.dim {
            // Get metric component g^μμ (inverse metric diagonal for Minkowski-like)
            let g_inv = lift::<T>(self.metric.sign_of_sq(mu) as f64);
            scalar += g_inv * ricci[mu * self.dim + mu];
        }

        scalar
    }

    /// Computes the Kretschmann scalar K = R_abcd R^abcd in an orthonormal frame.
    ///
    /// The metric signature lowers the first index and raises the other three, so
    /// `K = Σ g_dd g^aa g^bb g^cc (R^d_abc)²`. In a Lorentzian signature a component with an odd
    /// number of time indices contributes negatively. Use
    /// [`kretschmann_scalar_with_metric`](Self::kretschmann_scalar_with_metric) for components in
    /// a coordinate basis.
    ///
    /// This is a curvature invariant useful for detecting singularities.
    pub fn kretschmann_scalar(&self) -> T {
        let mut k = lift::<T>(0.0);
        let sign = |i: usize| self.metric.sign_of_sq(i);

        for a in 0..self.dim {
            for b in 0..self.dim {
                for c in 0..self.dim {
                    for d in 0..self.dim {
                        let r = self.get(d, a, b, c);
                        let signature = lift::<T>((sign(d) * sign(a) * sign(b) * sign(c)) as f64);
                        k += signature * r * r;
                    }
                }
            }
        }

        k
    }

    /// Computes the Kretschmann scalar K = R_abcd R^abcd with full metric index raising.
    ///
    /// The upper index is lowered with the metric `g_de`, which is the matrix inverse of
    /// `inverse_metric`, and the three lower indices are raised with `inverse_metric`:
    /// ```text
    /// K = g_de R^e_abc g^am g^bn g^cp R^d_mnp
    /// ```
    /// The metric signature stored in the tensor takes no part, so the components may refer to any
    /// basis, coordinate bases included, and K does not depend on that choice.
    ///
    /// # Arguments
    ///
    /// * `inverse_metric` - The inverse metric tensor g^μν as a flat [dim × dim] array
    ///
    /// # Returns
    ///
    /// The Kretschmann scalar invariant. Zero when `inverse_metric` does not hold `dim × dim`
    /// entries, and NaN when it is singular, because no metric lowers the index then.
    ///
    /// # Note
    ///
    /// For Schwarzschild spacetime: K = 48M²/r⁶
    pub fn kretschmann_scalar_with_metric(&self, inverse_metric: &[T]) -> T {
        let dim = self.dim;
        let zero = lift::<T>(0.0);

        // Validate inverse metric size
        if inverse_metric.len() != dim * dim {
            return zero;
        }

        if dim == 0 {
            return zero;
        }

        // Each axis is rescaled so that the entries of the inverse metric are of order one. K does not
        // depend on the basis, while a product of three entries `1/r²` underflows `f32` from about
        // `r = 1e8`. The scales are powers of two, so the rescaling itself does not round.
        let scales: Vec<T> = inverse_metric.chunks(dim).map(axis_scale).collect();
        let inverse_metric: Vec<T> = (0..dim * dim)
            .map(|t| inverse_metric[t] / scales[t / dim] / scales[t % dim])
            .collect();

        let Some(metric) = invert_square(&inverse_metric, dim) else {
            return <T as Float>::nan();
        };

        // Helper to index flat 4D array: R[a,b,c,d]
        let idx4 = |a: usize, b: usize, c: usize, d: usize| -> usize {
            ((a * dim + b) * dim + c) * dim + d
        };

        // Helper to get inverse metric component g^{ij}
        let g_inv = |i: usize, j: usize| -> T { inverse_metric[i * dim + j] };

        let total = dim * dim * dim * dim;

        // R^d_mnp on the rescaled axes
        let riemann: Vec<T> = (0..total)
            .map(|t| {
                let (d, m, n, p) = (
                    t / (dim * dim * dim),
                    t / (dim * dim) % dim,
                    t / dim % dim,
                    t % dim,
                );
                let factors = [scales[m], scales[n], scales[p], T::one() / scales[d]];
                scale_in_range(self.get(d, m, n, p), factors)
            })
            .collect();

        let mut r_up = vec![zero; total];

        // Raise the three lower indices: R^abcd = g^am g^bn g^cp R^d_mnp
        for a in 0..dim {
            for b in 0..dim {
                for c in 0..dim {
                    for d in 0..dim {
                        let mut sum = zero;
                        for m in 0..dim {
                            for n in 0..dim {
                                for p in 0..dim {
                                    // R^d_mnp from stored format
                                    let r_d_mnp = riemann[idx4(d, m, n, p)];
                                    sum += g_inv(a, m) * g_inv(b, n) * g_inv(c, p) * r_d_mnp;
                                }
                            }
                        }
                        r_up[idx4(a, b, c, d)] = sum;
                    }
                }
            }
        }

        // Lower the upper index: R_abcd = g_de R^e_abc
        let mut r_down = vec![zero; total];
        for a in 0..dim {
            for b in 0..dim {
                for c in 0..dim {
                    for d in 0..dim {
                        let mut sum = zero;
                        for e in 0..dim {
                            sum += metric[d * dim + e] * riemann[idx4(e, a, b, c)];
                        }
                        r_down[idx4(a, b, c, d)] = sum;
                    }
                }
            }
        }

        // Contract: K = R_abcd × R^abcd
        let mut k = zero;
        for i in 0..total {
            k += r_down[i] * r_up[i];
        }

        k
    }

    /// Computes the Einstein tensor G_μν = R_μν - (1/2) g_μν R.
    ///
    /// Returns a dim×dim matrix as a flat vector in row-major order.
    pub fn einstein_tensor(&self) -> Vec<T> {
        let ricci = self.ricci_tensor();
        let r = self.ricci_scalar();
        let half = lift::<T>(0.5);
        let mut einstein: Vec<T> = (0..self.dim * self.dim).map(|_| lift::<T>(0.0)).collect();

        for mu in 0..self.dim {
            for nu in 0..self.dim {
                // g_μν for Minkowski-like metrics
                let g_munu = if mu == nu {
                    lift::<T>(self.metric.sign_of_sq(mu) as f64)
                } else {
                    lift::<T>(0.0)
                };
                einstein[mu * self.dim + nu] = ricci[mu * self.dim + nu] - half * g_munu * r;
            }
        }

        einstein
    }

    /// Computes the Weyl conformal curvature tensor.
    ///
    /// The Weyl tensor is the traceless part of the Riemann tensor,
    /// representing the purely gravitational degrees of freedom (tidal forces).
    ///
    /// C_abcd = R_abcd - (2/(n-2))(g_a[c R_d]b - g_b[c R_d]a)
    ///        + (2/((n-1)(n-2))) R g_a[c g_d]b
    ///
    /// where n is the dimension (must be >= 3).
    ///
    /// Returns a rank-4 tensor [dim, dim, dim, dim] representing C^a_bcd: the first index of the
    /// subtracted terms is raised with the metric signature, matching the stored R^a_bcd.
    pub fn weyl_tensor(&self) -> Vec<T> {
        let n = self.dim;
        if n < 3 {
            // Weyl tensor is identically zero in dimensions < 3
            return (0..n * n * n * n).map(|_| lift::<T>(0.0)).collect();
        }

        let ricci = self.ricci_tensor();
        let r = self.ricci_scalar();

        let mut weyl: Vec<T> = (0..n * n * n * n).map(|_| lift::<T>(0.0)).collect();

        // Prefactors
        let factor1 = lift::<T>(2.0 / (n as f64 - 2.0));
        let factor2 = lift::<T>(2.0 / ((n as f64 - 1.0) * (n as f64 - 2.0)));
        let half = lift::<T>(0.5);

        for a in 0..n {
            for b in 0..n {
                for c in 0..n {
                    for d in 0..n {
                        // R^a_bcd component (in the convention where first index is up)
                        let r_abcd = self.get(a, b, c, d);

                        // Metric components (using our stored metric for diagonal)
                        let g_ac = if a == c {
                            lift::<T>(self.metric.sign_of_sq(a) as f64)
                        } else {
                            lift::<T>(0.0)
                        };
                        let g_bd = if b == d {
                            lift::<T>(self.metric.sign_of_sq(b) as f64)
                        } else {
                            lift::<T>(0.0)
                        };
                        let g_ad = if a == d {
                            lift::<T>(self.metric.sign_of_sq(a) as f64)
                        } else {
                            lift::<T>(0.0)
                        };
                        let g_bc = if b == c {
                            lift::<T>(self.metric.sign_of_sq(b) as f64)
                        } else {
                            lift::<T>(0.0)
                        };

                        // Ricci components
                        let r_ac = ricci[a * n + c];
                        let r_bd = ricci[b * n + d];
                        let r_ad = ricci[a * n + d];
                        let r_bc = ricci[b * n + c];

                        // Weyl formula. The subtracted terms carry a lower first index, which
                        // g^aa raises to match R^a_bcd.
                        let g_inv_aa = lift::<T>(self.metric.sign_of_sq(a) as f64);
                        let term1 = r_abcd;
                        let term2 = factor1
                            * half
                            * (g_ac * r_bd - g_ad * r_bc - g_bc * r_ad + g_bd * r_ac);
                        let term3 = factor2 * half * r * (g_ac * g_bd - g_ad * g_bc);

                        weyl[a * n * n * n + b * n * n + c * n + d] =
                            term1 - g_inv_aa * (term2 - term3);
                    }
                }
            }
        }

        weyl
    }

    /// Verifies the first Bianchi identity: the cyclic sum over the three lower indices,
    /// R^d_cab + R^d_abc + R^d_bca, is zero.
    ///
    /// Returns the maximum violation (should be ~0 for valid Riemann tensors), or NaN if a
    /// component is NaN.
    pub fn check_bianchi_identity(&self) -> T {
        let mut max_violation = lift::<T>(0.0);

        for a in 0..self.dim {
            for b in 0..self.dim {
                for c in 0..self.dim {
                    for d in 0..self.dim {
                        // R^d_abc + R^d_bca + R^d_cab should = 0
                        let sum =
                            self.get(d, a, b, c) + self.get(d, b, c, a) + self.get(d, c, a, b);
                        let abs_sum = <T as Float>::abs(sum);
                        if abs_sum.is_nan() {
                            return abs_sum;
                        }
                        if abs_sum > max_violation {
                            max_violation = abs_sum;
                        }
                    }
                }
            }
        }

        max_violation
    }
}

/// The power of two `s` with `s² <= m < 4s²` for the largest magnitude `m` of a row, or one where
/// `m` is zero or not finite.
fn axis_scale<T>(row: &[T]) -> T
where
    T: Field + Copy + PartialOrd + Float + FromPrimitive,
{
    let (zero, one, two) = (lift::<T>(0.0), lift::<T>(1.0), lift::<T>(2.0));
    let largest = row.iter().fold(zero, |max, &x| {
        let size = Float::abs(x);
        if size > max { size } else { max }
    });
    let mut scale = one;
    if largest == zero || !Float::is_finite(largest) {
        return scale;
    }
    while largest / scale / scale < one {
        scale /= two;
    }
    while largest / scale / scale >= two * two {
        scale *= two;
    }
    scale
}

/// The product of `value` and `factors`, multiplied from left to right while the partial products
/// are normal numbers.
#[inline]
fn product_in_range<T>(value: T, factors: [T; 3]) -> T
where
    T: Field + Copy + PartialOrd + Float,
{
    let [u, v, w] = factors;
    let first = value * u;
    let second = first * v;
    let has_zero = [value, u, v, w].iter().any(|x| Float::abs(*x) == T::zero());
    if Float::is_normal(first) && Float::is_normal(second) || has_zero && !Float::is_nan(second * w)
    {
        second * w
    } else {
        scale_in_range(value, [u, v, w, T::one()])
    }
}

/// The product of `value` and `factors`. A partial product of one or more takes the smallest factor
/// left, a smaller value the largest, so an intermediate product leaves the range of `T` only if the
/// result does.
fn scale_in_range<T>(value: T, mut factors: [T; 4]) -> T
where
    T: Field + Copy + PartialOrd + Float,
{
    factors.sort_by(|a, b| {
        Float::abs(*a)
            .partial_cmp(&Float::abs(*b))
            .unwrap_or(core::cmp::Ordering::Equal)
    });
    let mut left = factors.as_slice();
    let mut product = value;
    while let [smallest, .., largest] = left {
        if Float::abs(product) >= T::one() {
            product *= *smallest;
            left = &left[1..];
        } else {
            product *= *largest;
            left = &left[..left.len() - 1];
        }
    }
    left.iter()
        .fold(product, |product, &factor| product * factor)
}

/// Inverts a row-major `dim × dim` matrix by Gauss-Jordan elimination with partial pivoting.
///
/// Returns `None` when a pivot column holds no entry other than zero.
fn invert_square<T>(matrix: &[T], dim: usize) -> Option<Vec<T>>
where
    T: Field + Copy + PartialOrd + Float + FromPrimitive,
{
    let zero = lift::<T>(0.0);
    let mut a = matrix.to_vec();
    let mut inverse = vec![zero; dim * dim];
    for i in 0..dim {
        inverse[i * dim + i] = lift::<T>(1.0);
    }

    for col in 0..dim {
        let pivot_row = (col..dim).fold(col, |best, row| {
            if Float::abs(a[row * dim + col]) > Float::abs(a[best * dim + col]) {
                row
            } else {
                best
            }
        });
        let pivot = a[pivot_row * dim + col];
        if pivot == zero {
            return None;
        }
        for j in 0..dim {
            a.swap(col * dim + j, pivot_row * dim + j);
            inverse.swap(col * dim + j, pivot_row * dim + j);
            a[col * dim + j] /= pivot;
            inverse[col * dim + j] /= pivot;
        }
        for row in (0..dim).filter(|&row| row != col) {
            let factor = a[row * dim + col];
            for j in 0..dim {
                let (x, y) = (a[col * dim + j], inverse[col * dim + j]);
                a[row * dim + j] -= factor * x;
                inverse[row * dim + j] -= factor * y;
            }
        }
    }

    Some(inverse)
}
