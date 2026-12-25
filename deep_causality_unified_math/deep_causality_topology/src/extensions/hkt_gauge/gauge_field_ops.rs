/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::{BaseTopology, GaugeField, GaugeGroup, LatticeComplex, TopologyError};
use deep_causality_algebra::{Field, Module, RealField};
use deep_causality_num::{FromPrimitive, lift};
use deep_causality_tensor::{CausalTensor, Tensor};
use std::marker::PhantomData;

/// Typed gauge-field operations, as a zero-sized namespace.
///
/// Carries the field-strength, coupling and gauge-transformation operators as inherent methods,
/// each naming the bounds it needs. It implements no `deep_causality_haft` trait and is not a
/// witness; see the module note for why.
///
#[derive(Debug, Clone, Copy, Default)]
pub struct GaugeFieldOps<T>(PhantomData<T>);

/// The elements in the row-major order of the tensor's shape.
///
/// `CausalTensor::as_slice` returns the storage order, which differs from this one for a tensor
/// returned by `permute_axes`.
fn row_major<M: Clone>(tensor: &CausalTensor<M>) -> Vec<M> {
    tensor
        .reshape(tensor.shape())
        .expect("a tensor reshapes to its own shape")
        .into_vec()
}

/// The number of vertices of the base manifold, and one for an empty base.
///
/// The first index of the connection runs over the simplices of the base in order of their
/// dimension, so the vertices are its leading entries.
fn num_vertices<G: GaugeGroup, M: Field, R: RealField>(field: &GaugeField<G, M, R>) -> usize {
    field.base().num_elements_at_grade(0).unwrap_or(0).max(1)
}

/// The finite difference for the first derivative at `position` on an axis with `extent` points and
/// spacing `h`, as pairs of a position on the axis and its weight.
///
/// See [`GaugeFieldOps::compute_field_strength_abelian`] for the choice of the difference.
fn derivative_stencil<R: RealField>(
    position: usize,
    extent: usize,
    periodic: bool,
    h: R,
) -> Vec<(usize, R)> {
    let one = R::one();
    let two = one + one;
    // One rounding, and finite for every normal `h`: `two * h` overflows at a large one.
    let half = one / two / h;
    let last = extent - 1;

    if extent == 1 {
        Vec::new()
    } else if periodic {
        vec![
            ((position + 1) % extent, half),
            ((position + last) % extent, -half),
        ]
    } else if extent == 2 {
        vec![(1, one / h), (0, -one / h)]
    } else if position == 0 {
        let three = two + one;
        vec![(0, -three * half), (1, two / h), (2, -half)]
    } else if position == last {
        let three = two + one;
        vec![(last, three * half), (last - 1, -two / h), (last - 2, half)]
    } else {
        vec![(position + 1, half), (position - 1, -half)]
    }
}

// ============================================================================
//  Operations (Type-Safe)
// ============================================================================

impl<T> GaugeFieldOps<T>
where
    T: Field + Copy + std::cmp::PartialEq + FromPrimitive,
{
    /// Merges two gauge fields using a coupling function.
    ///
    /// This is the type-safe production version that enforces GaugeGroup bounds.
    ///
    /// # Arguments
    ///
    /// * `current` - The current density field
    /// * `potential` - The gauge potential field
    /// * `coupling` - Function combining current and potential values
    ///
    /// # Returns
    ///
    /// A new gauge field with coupled field strength, or error if shape validation fails.
    pub fn merge_fields<G, A, B, F2, R, Func>(
        current: &GaugeField<G, A, R>,
        potential: &GaugeField<G, B, R>,
        coupling: Func,
    ) -> Result<GaugeField<G, F2, R>, TopologyError>
    where
        G: GaugeGroup,
        A: Field + Copy + Default + PartialOrd + Clone,
        B: Field + Copy + Default + PartialOrd + Clone,
        F2: Field + Copy + Default + PartialOrd + Clone + Default, // Must serve as M
        R: RealField,
        Func: Fn(&A, &B) -> F2,
    {
        // Use the potential's base manifold and metric
        let base = potential.base().clone();
        let metric = potential.metric();

        // Combine the connections and the field strengths element-wise
        let connection = Self::couple(current.connection(), potential.connection(), &coupling)?;
        let field_strength = Self::couple(
            current.field_strength(),
            potential.field_strength(),
            &coupling,
        )?;

        GaugeField::new(base, metric, connection, field_strength)
    }

    /// Combines two tensors with the same number of elements, in row-major order. The result has
    /// the shape of `current`.
    fn couple<A, B, F2, Func>(
        current: &CausalTensor<A>,
        potential: &CausalTensor<B>,
        coupling: &Func,
    ) -> Result<CausalTensor<F2>, TopologyError>
    where
        A: Clone,
        B: Clone,
        Func: Fn(&A, &B) -> F2,
    {
        if current.len() != potential.len() {
            return Err(TopologyError::GaugeFieldError(format!(
                "Cannot merge fields of different sizes: {:?} vs {:?}",
                current.shape(),
                potential.shape()
            )));
        }

        let data = row_major(current)
            .iter()
            .zip(row_major(potential).iter())
            .map(|(a, b)| coupling(a, b))
            .collect();

        Ok(CausalTensor::from_vec(data, current.shape()))
    }

    /// Maps `transform` over every entry of the connection and of the field strength.
    ///
    /// Both tensors keep their shape. `transform` sees one entry at a time, so it can scale a
    /// field or convert its scalar. The conjugation `gAg⁻¹` mixes Lie algebra components, and the
    /// term `g(∂g⁻¹)` needs derivatives; this function computes neither.
    ///
    /// # Errors
    ///
    /// Returns `TopologyError::GaugeFieldError` if shape validation fails.
    pub fn gauge_transform<G, A, F2, R, Func>(
        field: &GaugeField<G, A, R>,
        transform: Func,
    ) -> Result<GaugeField<G, F2, R>, TopologyError>
    where
        G: GaugeGroup,
        A: Field + Copy + Default + PartialOrd + Clone,
        F2: Field + Copy + Default + PartialOrd + Clone + Default,
        R: RealField,
        Func: Fn(&A) -> F2,
    {
        let base = field.base().clone();
        let metric = field.metric();

        // Transform connection
        let conn_data: Vec<F2> = row_major(field.connection())
            .iter()
            .map(&transform)
            .collect();
        let connection = CausalTensor::from_vec(conn_data, field.connection().shape());

        // Transform field strength
        let fs_data: Vec<F2> = row_major(field.field_strength())
            .iter()
            .map(&transform)
            .collect();
        let field_strength = CausalTensor::from_vec(fs_data, field.field_strength().shape());

        GaugeField::new(base, metric, connection, field_strength)
    }

    /// Computes field strength from connection (for abelian gauge fields).
    ///
    /// # Mathematical Definition
    ///
    /// For abelian groups (U(1)):
    /// ```text
    /// F_μν = ∂_μ A_ν - ∂_ν A_μ
    /// ```
    ///
    /// This is the exterior derivative of the connection 1-form: F = dA. `A_μ` is the component
    /// with the lower index, and `∂_μ` differentiates along lattice axis `μ`.
    ///
    /// # Discretization
    ///
    /// Vertex `p` of the base manifold is vertex `p` of `lattice.cells(0)`, the order in which axis 0
    /// varies fastest. The entries of the connection on simplices of higher dimension do not enter.
    /// Along an axis with spacing `h` the derivative is
    ///
    /// - the central difference `(A(x+h) - A(x-h)) / 2h` inside the lattice, and at every point of
    ///   a periodic axis,
    /// - the one-sided three-point difference `±(-3 A(x) + 4 A(x±h) - A(x±2h)) / 2h` at the two
    ///   ends of an open axis,
    /// - the difference of the two values, over `h`, on an open axis with two points,
    /// - zero on an axis with one point: the field does not vary along it.
    ///
    /// The error is of second order in `h`, and of first order on an open axis with two points.
    /// Derivatives along different axes commute, so `A_μ → A_μ + ∂_μ χ` with the same difference
    /// `∂_μ` leaves `F` unchanged up to rounding.
    ///
    /// # Arguments
    ///
    /// * `field` - The abelian gauge field
    /// * `lattice` - Shape and boundary conditions of the grid the points lie on, one axis per
    ///   spacetime dimension
    /// * `spacing` - Distance of neighbouring points along each axis
    ///
    /// # Returns
    ///
    /// The field strength at the vertices, shape `[num_vertices, dim, dim, lie_dim]`.
    ///
    /// # Errors
    ///
    /// Returns `TopologyError::GaugeFieldError` if the group is not abelian, if `D` is not
    /// `G::SPACETIME_DIM`, if the lattice and the base manifold differ in the number of vertices, or
    /// if a spacing is not positive and finite.
    pub fn compute_field_strength_abelian<G, R, const D: usize>(
        field: &GaugeField<G, T, R>,
        lattice: &LatticeComplex<D, R>,
        spacing: &[R; D],
    ) -> Result<CausalTensor<T>, TopologyError>
    where
        G: GaugeGroup,
        T: Module<R>,
        R: RealField,
    {
        if !G::IS_ABELIAN {
            return Err(TopologyError::GaugeFieldError(format!(
                "{} is not abelian: its field strength has a self-interaction term",
                G::name()
            )));
        }

        let connection = row_major(field.connection());
        let num_points = num_vertices(field);
        let data = Self::exterior_derivative::<G, R, D>(&connection, num_points, lattice, spacing)?;
        Ok(CausalTensor::from_vec(
            data,
            &[num_points, D, D, G::LIE_ALGEBRA_DIM],
        ))
    }

    /// Computes field strength for non-abelian gauge fields (e.g. SU(2), SU(3)).
    ///
    /// # Mathematical Definition
    ///
    /// ```text
    /// F_μν^a = ∂_μ A_ν^a - ∂_ν A_μ^a + g f^{bca} A_μ^b A_ν^c
    /// ```
    ///
    /// - First two terms: Abelian derivative part, discretized as in
    ///   [`compute_field_strength_abelian`](Self::compute_field_strength_abelian)
    /// - Third term: Non-abelian self-interaction (commutator)
    /// - g: Coupling constant
    /// - f^{bca}: Structure constants of the Lie algebra, the component of `[T^b, T^c]` along `T^a`.
    ///   For a compact group in an orthonormal basis it equals f^{abc}; for SO(3,1) it does not.
    ///
    /// # Arguments
    ///
    /// * `field` - The non-abelian gauge field
    /// * `coupling` - The coupling constant g
    /// * `lattice` - Shape and boundary conditions of the grid the points lie on
    /// * `spacing` - Distance of neighbouring points along each axis
    ///
    /// # Returns
    ///
    /// The computed field strength tensor F_μν^a at the vertices, shape
    /// `[num_vertices, dim, dim, lie_dim]`.
    ///
    /// # Errors
    ///
    /// Returns `TopologyError::GaugeFieldError` if `D` is not `G::SPACETIME_DIM`, if the lattice
    /// and the base manifold differ in the number of vertices, or if a spacing is not positive and
    /// finite.
    pub fn compute_field_strength_non_abelian<G, R, const D: usize>(
        field: &GaugeField<G, T, R>,
        coupling: T,
        lattice: &LatticeComplex<D, R>,
        spacing: &[R; D],
    ) -> Result<CausalTensor<T>, TopologyError>
    where
        G: GaugeGroup,
        T: Module<R>,
        R: RealField,
    {
        let connection = row_major(field.connection());
        let num_points = num_vertices(field);
        let lie_dim = G::LIE_ALGEBRA_DIM;
        let mut data =
            Self::exterior_derivative::<G, R, D>(&connection, num_points, lattice, spacing)?;

        // The self-interaction g f^{bca} A_μ^b A_ν^c.
        if coupling != T::zero() {
            for b in 0..lie_dim {
                for c in 0..lie_dim {
                    for a in 0..lie_dim {
                        // `GaugeGroup::structure_constant` returns `f64`, so this is a real
                        // crossing into the working type. Its last index names the generator the
                        // bracket produces.
                        let f_bca: T = lift(G::structure_constant(b, c, a));
                        if f_bca == T::zero() {
                            continue;
                        }
                        for p in 0..num_points {
                            for mu in 0..D {
                                for nu in 0..D {
                                    let a_mu_b = connection[(p * D + mu) * lie_dim + b];
                                    let a_nu_c = connection[(p * D + nu) * lie_dim + c];
                                    let at = ((p * D + mu) * D + nu) * lie_dim + a;
                                    data[at] = data[at] + coupling * f_bca * a_mu_b * a_nu_c;
                                }
                            }
                        }
                    }
                }
            }
        }

        Ok(CausalTensor::from_vec(data, &[num_points, D, D, lie_dim]))
    }

    /// `∂_μ A_ν^a - ∂_ν A_μ^a` in the row-major order of `[num_points, D, D, lie_dim]`.
    ///
    /// `connection` starts with `A_μ^a(p)` in the row-major order of `[num_points, D, lie_dim]`.
    fn exterior_derivative<G, R, const D: usize>(
        connection: &[T],
        num_points: usize,
        lattice: &LatticeComplex<D, R>,
        spacing: &[R; D],
    ) -> Result<Vec<T>, TopologyError>
    where
        G: GaugeGroup,
        T: Module<R>,
        R: RealField,
    {
        if D != G::SPACETIME_DIM {
            return Err(TopologyError::GaugeFieldError(format!(
                "A {D}-dimensional lattice cannot carry a field in {} spacetime dimensions",
                G::SPACETIME_DIM
            )));
        }
        let shape = lattice.shape();
        if shape.iter().product::<usize>() != num_points {
            return Err(TopologyError::GaugeFieldError(format!(
                "A lattice of shape {shape:?} does not have the {num_points} vertices of the base manifold"
            )));
        }
        if spacing.iter().any(|h| !h.is_finite() || *h <= R::zero()) {
            return Err(TopologyError::GaugeFieldError(
                "Every lattice spacing must be positive and finite".to_string(),
            ));
        }

        let lie_dim = G::LIE_ALGEBRA_DIM;
        let mut data = vec![T::zero(); num_points * D * D * lie_dim];
        let mut stride = 1;
        for mu in 0..D {
            for p in 0..num_points {
                let position = (p / stride) % shape[mu];
                let first = p - position * stride;
                for (neighbour, weight) in
                    derivative_stencil(position, shape[mu], lattice.periodic()[mu], spacing[mu])
                {
                    let q = first + neighbour * stride;
                    for nu in (0..D).filter(|nu| *nu != mu) {
                        for a in 0..lie_dim {
                            // ∂_μ A_ν enters F_μν with a plus and F_νμ with a minus sign.
                            let term = connection[(q * D + nu) * lie_dim + a] * weight;
                            let forward = ((p * D + mu) * D + nu) * lie_dim + a;
                            let backward = ((p * D + nu) * D + mu) * lie_dim + a;
                            data[forward] = data[forward] + term;
                            data[backward] = data[backward] - term;
                        }
                    }
                }
            }
            stride *= shape[mu];
        }
        Ok(data)
    }

    /// Constructs the electromagnetic field strength tensor F_μν directly from E and B vectors.
    ///
    /// # Mathematical Definition
    ///
    /// The field strength tensor is constructed as:
    /// ```text
    ///        ⎛  0    E_x   E_y   E_z ⎞
    /// F_μν = ⎜-E_x   0    -B_z   B_y ⎟
    ///        ⎜-E_y  B_z    0    -B_x ⎟
    ///        ⎝-E_z -B_y   B_x    0   ⎠
    /// ```
    ///
    /// Uses West Coast (+---) signature convention.
    ///
    /// # Arguments
    ///
    /// * `e` - Electric field components [E_x, E_y, E_z]
    /// * `b` - Magnetic field components [B_x, B_y, B_z]
    /// * `num_points` - Number of spacetime points (default 1)
    ///
    /// # Returns
    ///
    /// Field strength tensor of shape [num_points, 4, 4, 1] for U(1).
    ///
    /// # Panics
    ///
    /// Panics if `e` or `b` do not have exactly 3 elements.
    pub fn field_strength_from_eb_vectors(e: &[T], b: &[T], num_points: usize) -> CausalTensor<T> {
        assert_eq!(e.len(), 3, "Electric field must have 3 components");
        assert_eq!(b.len(), 3, "Magnetic field must have 3 components");

        let dim = 4;
        let lie_dim = 1; // U(1)
        let n = num_points.max(1);
        let total = n * dim * dim * lie_dim;
        let mut fs_data = vec![T::zero(); total];

        let ex = e[0];
        let ey = e[1];
        let ez = e[2];
        let bx = b[0];
        let by = b[1];
        let bz = b[2];

        for p in 0..n {
            let offset = p * dim * dim * lie_dim;

            // F_01 = E_x, F_10 = -E_x
            fs_data[offset + 1] = ex;
            fs_data[offset + 4] = T::zero() - ex;

            // F_02 = E_y, F_20 = -E_y
            fs_data[offset + 2] = ey;
            fs_data[offset + 8] = T::zero() - ey;

            // F_03 = E_z, F_30 = -E_z
            fs_data[offset + 3] = ez;
            fs_data[offset + 12] = T::zero() - ez;

            // F_ij = -epsilon_ijk B_k
            // F_23 = -B_x, F_32 = B_x (index 23 = 2*4+3 = 11, index 32 = 3*4+2 = 14)
            fs_data[offset + 11] = T::zero() - bx;
            fs_data[offset + 14] = bx;

            // F_31 = -B_y, F_13 = B_y (index 31 = 3*4+1 = 13, index 13 = 1*4+3 = 7)
            fs_data[offset + 13] = T::zero() - by;
            fs_data[offset + 7] = by;

            // F_12 = -B_z, F_21 = B_z (index 12 = 1*4+2 = 6, index 21 = 2*4+1 = 9)
            fs_data[offset + 6] = T::zero() - bz;
            fs_data[offset + 9] = bz;
        }

        CausalTensor::from_vec(fs_data, &[n, dim, dim, lie_dim])
    }

    /// Performs a gauge rotation (Weinberg mixing) on a gauge field.
    ///
    /// # Mathematical Definition
    ///
    /// This implements the rotation that mixes gauge components:
    /// ```text
    /// A'_μ^a = R^a_b(θ) A_μ^b
    /// ```
    ///
    /// For electroweak symmetry breaking (Weinberg mixing):
    /// ```text
    /// A_μ = B_μ cos(θ_W) + W³_μ sin(θ_W)   (Photon)
    /// Z_μ = -B_μ sin(θ_W) + W³_μ cos(θ_W)  (Z boson)
    /// ```
    ///
    /// # Arguments
    ///
    /// * `connection` - The original connection tensor [num_points, dim, lie_dim]
    /// * `field_strength` - The original field strength tensor [num_points, dim, dim, lie_dim]
    /// * `index_a` - First Lie algebra index to mix
    /// * `index_b` - Second Lie algebra index to mix
    /// * `cos_angle` - Cosine of the mixing angle
    /// * `sin_angle` - Sine of the mixing angle
    ///
    /// # Returns
    ///
    /// Tuple of (rotated_connection, rotated_field_strength) for the mixed component
    /// `X^a sin(θ) + X^b cos(θ)`, where `a` is `index_a` and `b` is `index_b`.
    ///
    /// Both tensors are empty, of shape `[0]`, when the two shapes do not match each other or an
    /// index is not below `lie_dim`.
    ///
    /// # Example
    ///
    /// ```ignore
    /// // Extract photon from electroweak field (Weinberg mixing)
    /// let cos_w = 0.8768; // cos(θ_W)
    /// let sin_w = 0.4808; // sin(θ_W)
    /// let (photon_conn, photon_fs) = GaugeFieldOps::gauge_rotation(
    ///     ew_conn, ew_fs,
    ///     2, 3,  // W³ and B indices
    ///     cos_w, sin_w
    /// );
    /// ```
    pub fn gauge_rotation(
        connection: &CausalTensor<T>,
        field_strength: &CausalTensor<T>,
        index_a: usize,
        index_b: usize,
        cos_angle: T,
        sin_angle: T,
    ) -> (CausalTensor<T>, CausalTensor<T>) {
        let conn_shape = connection.shape();
        let fs_shape = field_strength.shape();

        // Validate shapes: [num_points, dim, lie_dim] against [num_points, dim, dim, lie_dim]
        let consistent = match (conn_shape, fs_shape) {
            (&[n, d, l], fs) => fs == [n, d, d, l],
            _ => false,
        };
        if !consistent {
            // Return empty tensors on invalid input
            return (
                CausalTensor::from_vec(vec![], &[0]),
                CausalTensor::from_vec(vec![], &[0]),
            );
        }

        let num_points = conn_shape[0];
        let dim = conn_shape[1];
        let lie_dim = conn_shape[2];

        // Validate indices
        if index_a >= lie_dim || index_b >= lie_dim {
            return (
                CausalTensor::from_vec(vec![], &[0]),
                CausalTensor::from_vec(vec![], &[0]),
            );
        }

        // New connection has lie_dim = 1 (single gauge component after mixing)
        let new_conn_total = num_points * dim;
        let mut new_conn_data = vec![T::zero(); new_conn_total];

        let conn_data = row_major(connection);

        // A'_μ = A_μ^a sin(θ) + A_μ^b cos(θ)
        for p in 0..num_points {
            for mu in 0..dim {
                let conn_a_idx = p * (dim * lie_dim) + mu * lie_dim + index_a;
                let conn_b_idx = p * (dim * lie_dim) + mu * lie_dim + index_b;

                let a_mu_a = conn_data[conn_a_idx];
                let a_mu_b = conn_data[conn_b_idx];

                // Mixed component: A' = A^a sin(θ) + A^b cos(θ)
                // For photon: A = W³ sin(θ_W) + B cos(θ_W)
                let mixed = a_mu_a * sin_angle + a_mu_b * cos_angle;

                let new_idx = p * dim + mu;
                new_conn_data[new_idx] = mixed;
            }
        }

        // New field strength has lie_dim = 1
        let new_fs_total = num_points * dim * dim;
        let mut new_fs_data = vec![T::zero(); new_fs_total];

        let fs_data = row_major(field_strength);

        // F'_μν = F_μν^a sin(θ) + F_μν^b cos(θ)
        for p in 0..num_points {
            for mu in 0..dim {
                for nu in 0..dim {
                    let fs_a_idx =
                        p * (dim * dim * lie_dim) + mu * (dim * lie_dim) + nu * lie_dim + index_a;
                    let fs_b_idx =
                        p * (dim * dim * lie_dim) + mu * (dim * lie_dim) + nu * lie_dim + index_b;

                    let f_a = fs_data[fs_a_idx];
                    let f_b = fs_data[fs_b_idx];

                    // Mixed component
                    let mixed = f_a * sin_angle + f_b * cos_angle;

                    let new_idx = p * (dim * dim) + mu * dim + nu;
                    new_fs_data[new_idx] = mixed;
                }
            }
        }

        let new_conn = CausalTensor::from_vec(new_conn_data, &[num_points, dim, 1]);
        let new_fs = CausalTensor::from_vec(new_fs_data, &[num_points, dim, dim, 1]);

        (new_conn, new_fs)
    }
}
