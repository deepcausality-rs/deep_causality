/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::{BaseTopology, GaugeField, GaugeGroup, TopologyError};
use deep_causality_algebra::Field;
use deep_causality_algebra::RealField;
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
    /// This is the exterior derivative of the connection 1-form: F = dA.
    ///
    /// # Implementation
    ///
    /// Uses finite differences to approximate derivatives between adjacent
    /// spacetime points. For single-point fields, uses the connection values
    /// directly to construct the antisymmetric field strength tensor.
    ///
    /// # Returns
    ///
    /// - `Some(F_μν)` for abelian gauge groups
    /// - `None` for non-abelian groups (require additional A∧A term)
    pub fn compute_field_strength_abelian<G, R>(
        field: &GaugeField<G, T, R>,
    ) -> Option<CausalTensor<T>>
    where
        G: GaugeGroup,
        T: Field + Copy + Default + PartialOrd, // T is from impl bounds
        R: RealField,
    {
        if !G::IS_ABELIAN {
            return None;
        }

        // For abelian: F_μν = ∂_μA_ν - ∂_νA_μ
        let connection = field.connection();
        let dim = G::SPACETIME_DIM;
        let lie_dim = G::LIE_ALGEBRA_DIM;

        // `GaugeField::new` guarantees num_points * spacetime_dim * lie_dim connection elements,
        // whatever shape the tensor states them in.
        let num_points = field.base().len().max(1);

        // F has shape [num_points, dim, dim, lie_dim]
        let total = num_points * dim * dim * lie_dim;
        let mut fs_data = vec![T::zero(); total];

        let conn_data = row_major(connection);

        // Compute antisymmetric field strength F_μν = ∂_μA_ν - ∂_νA_μ
        // For each point, each Lie algebra index
        for p in 0..num_points {
            for a in 0..lie_dim {
                for mu in 0..dim {
                    for nu in 0..dim {
                        // F_μν^a = ∂_μ A_ν^a - ∂_ν A_μ^a
                        // For discrete manifold, approximate derivative using
                        // the connection values at the current point.

                        // Connection index: A_μ^a at point p
                        // Shape [num_points, spacetime_dim, lie_dim]
                        // Linear index: p * (dim * lie_dim) + mu * lie_dim + a
                        let a_mu_idx = p * (dim * lie_dim) + mu * lie_dim + a;
                        let a_nu_idx = p * (dim * lie_dim) + nu * lie_dim + a;

                        let a_mu = conn_data[a_mu_idx];
                        let a_nu = conn_data[a_nu_idx];

                        // For a single-point field, we construct the antisymmetric
                        // part from the connection components.
                        // F_μν = A_ν - A_μ (simplified for uniform grid with unit spacing)
                        // This gives F_μν = -F_νμ automatically.

                        // More accurate: use finite difference if multiple points exist
                        let f_mu_nu = if p + 1 < num_points {
                            // Forward difference approximation
                            let next_a_nu_idx = (p + 1) * (dim * lie_dim) + nu * lie_dim + a;
                            let next_a_mu_idx = (p + 1) * (dim * lie_dim) + mu * lie_dim + a;

                            let next_a_nu = conn_data[next_a_nu_idx];
                            let next_a_mu = conn_data[next_a_mu_idx];

                            // ∂_μ A_ν ≈ (A_ν(x+Δx_μ) - A_ν(x)) / Δx
                            // Assuming unit spacing Δx = 1
                            let d_mu_a_nu = next_a_nu - a_nu;
                            let d_nu_a_mu = next_a_mu - a_mu;

                            d_mu_a_nu - d_nu_a_mu
                        } else {
                            // For single point: antisymmetrize the connection components
                            // This gives 0 on diagonal and A_ν - A_μ off-diagonal
                            a_nu - a_mu
                        };

                        // Field strength index: F_μν^a at point p
                        // Shape [num_points, dim, dim, lie_dim]
                        // Linear index: p * (dim * dim * lie_dim) + mu * (dim * lie_dim) + nu * lie_dim + a
                        let fs_idx =
                            p * (dim * dim * lie_dim) + mu * (dim * lie_dim) + nu * lie_dim + a;

                        fs_data[fs_idx] = f_mu_nu;
                    }
                }
            }
        }

        Some(CausalTensor::from_vec(
            fs_data,
            &[num_points, dim, dim, lie_dim],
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
    /// - First two terms: Abelian derivative part
    /// - Third term: Non-abelian self-interaction (commutator)
    /// - g: Coupling constant
    /// - f^{bca}: Structure constants of the Lie algebra, the component of `[T^b, T^c]` along `T^a`.
    ///   For a compact group in an orthonormal basis it equals f^{abc}; for SO(3,1) it does not.
    ///
    /// # Arguments
    ///
    /// * `field` - The non-abelian gauge field
    /// * `coupling` - The coupling constant g
    ///
    /// # Returns
    ///
    /// - The computed field strength tensor F_μν^a
    pub fn compute_field_strength_non_abelian<G, R>(
        field: &GaugeField<G, T, R>,
        coupling: T,
    ) -> CausalTensor<T>
    where
        G: GaugeGroup,
        T: Field + Copy + PartialOrd,
        R: deep_causality_algebra::RealField,
    {
        let connection = field.connection();
        let dim = G::SPACETIME_DIM;
        let lie_dim = G::LIE_ALGEBRA_DIM;

        let num_points = field.base().len().max(1);

        let total = num_points * dim * dim * lie_dim;
        let mut fs_data = vec![T::zero(); total];
        let conn_data = row_major(connection);

        for p in 0..num_points {
            for a in 0..lie_dim {
                for mu in 0..dim {
                    for nu in 0..dim {
                        // 1. Abelian part: ∂_μ A_ν^a - ∂_ν A_μ^a
                        // -----------------------------------------
                        let a_mu_idx = p * (dim * lie_dim) + mu * lie_dim + a;
                        let a_nu_idx = p * (dim * lie_dim) + nu * lie_dim + a;

                        let a_mu_val = conn_data[a_mu_idx];
                        let a_nu_val = conn_data[a_nu_idx];

                        let abelian_term = if p + 1 < num_points {
                            // Forward difference approximation
                            let next_pt_offset = dim * lie_dim;
                            let a_nu_next = conn_data[a_nu_idx + next_pt_offset];
                            let a_mu_next = conn_data[a_mu_idx + next_pt_offset];

                            let d_mu_a_nu = a_nu_next - a_nu_val;
                            let d_nu_a_mu = a_mu_next - a_mu_val;
                            d_mu_a_nu - d_nu_a_mu
                        } else {
                            // Single point approx (commutator-like)
                            a_nu_val - a_mu_val
                        };

                        // 2. Non-Abelian part: g f^{bca} A_μ^b A_ν^c
                        // ------------------------------------------
                        let mut non_abelian_term = T::zero();
                        if coupling != T::zero() {
                            for b in 0..lie_dim {
                                for c in 0..lie_dim {
                                    // `GaugeGroup::structure_constant` returns `f64`, so this
                                    // is a real crossing into the working type. Its last
                                    // index names the generator the bracket produces.
                                    let f_abc: T = lift(G::structure_constant(b, c, a));

                                    if f_abc != T::zero() {
                                        let a_mu_b =
                                            conn_data[p * (dim * lie_dim) + mu * lie_dim + b];
                                        let a_nu_c =
                                            conn_data[p * (dim * lie_dim) + nu * lie_dim + c];

                                        non_abelian_term =
                                            non_abelian_term + (coupling * f_abc * a_mu_b * a_nu_c);
                                    }
                                }
                            }
                        }

                        let f_val = abelian_term + non_abelian_term;
                        let idx =
                            p * (dim * dim * lie_dim) + mu * (dim * lie_dim) + nu * lie_dim + a;
                        fs_data[idx] = f_val;
                    }
                }
            }
        }

        CausalTensor::from_vec(fs_data, &[num_points, dim, dim, lie_dim])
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
