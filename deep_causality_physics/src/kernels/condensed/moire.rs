/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use crate::kernels::finite::{require_finite, require_finite_complex};
use crate::{Displacement, Energy, Momentum, PhysicsError, Ratio, Speed, Stiffness, TwistAngle};
use alloc::{format, vec, vec::Vec};
#[cfg(feature = "topology")]
use core::fmt::Debug;

use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;
use deep_causality_num_complex::Complex;
#[cfg(feature = "topology")]
use deep_causality_par::MaybeParallel;
use deep_causality_tensor::{CausalTensor, Tensor};

use crate::constants::{graphene_lattice_const, real_from_f64, reduced_planck_constant};
#[cfg(feature = "topology")]
use deep_causality_topology::SimplicialManifold;

/// Constructs the Bistritzer-MacDonald Continuum Hamiltonian for Twisted Bilayer Graphene (TBG).
///
/// This kernel implements the continuum model for TBG at small twist angles, constructing the
/// Moiré Hamiltonian in a plane-wave basis. It captures the interplay between the intralayer
/// Dirac cones and the spatially modulated interlayer tunneling potential.
///
/// # Physical Model
/// The Hamiltonian is constructed in the basis of Dirac spinors from the two layers, coupled by
/// interlayer tunneling matrices $T_j$.
///
/// $$ H = \begin{pmatrix} H_1(\mathbf{k}) & U(\mathbf{r}) \\ U^\dagger(\mathbf{r}) & H_2(\mathbf{k}) \end{pmatrix} $$
///
/// In momentum space, the tunneling potential $U(\mathbf{r})$ scatters states between Moiré
/// momentum shells.
///
/// # Implementation Details
/// *   **Basis Structure**: The Hamiltonian is returned as a block matrix.
///     *   Block (0,0): Layer 1 Dirac cone at the input $\mathbf{k}$.
///     *   Block (j,j): Layer 2 Dirac cones shifted by the Moiré reciprocal vectors $\mathbf{q}_j$.
///     *   Off-diagonal Blocks: Constant tunneling matrices $T_j$ connecting the shells.
/// *   **Cutoff**: Currently supports `shell_cutoff = 1`, which includes the central cone and
///     the first shell of 3 nearest-neighbor cones in the Moiré Brillouin Zone.
/// *   **Conventions**: The Dirac cones are $\hbar v_F \boldsymbol{\sigma} \cdot \mathbf{k}$ and
///     $T_{2,3}$ the complex conjugates of the published matrices, up to a phase. The rotation of
///     each cone by $\pm \theta / 2$ is neglected.
/// *   **Dimensions**: Returns an $8 \times 8$ complex tensor (matrix) representing the
///     coupled spinor states.
///
/// # Arguments
/// *   `twist_angle` - Moiré twist angle $\theta$ (in radians).
/// *   `interlayer_coupling` - Tunneling energy amplitude $w$ in Joules, the unit of $\hbar v_F k$.
/// *   `fermi_velocity` - Monolayer graphene Fermi velocity $v_F$ (in m/s).
/// *   `k_point` - Wavevector $\mathbf{k}$ in m⁻¹, measured from the Dirac point of layer 1. Its $x$ and $y$
///     components are read at the indices 1 and 2 of the multivector; an absent component is zero.
/// *   `shell_cutoff` - Number of shells to include in the basis expansion (Must be 1).
///
/// # Returns
/// *   `Result<CausalTensor<Complex<R>>, PhysicsError>` - The Hamiltonian matrix in Joules.
///
/// # Errors
/// *   `CalculationError` - If `shell_cutoff` is not 1.
/// *   `NumericalInstability` - If a component of `k_point`, including those the model does not read,
///     or an entry of the matrix is not finite.
///
/// # References
/// * Bistritzer, R., and MacDonald, A. H., "Moire bands in twisted double-layer graphene,"
///   Proceedings of the National Academy of Sciences 108(30), 12233-12237 (2011), arXiv:1009.4203,
///   Eqs. 1-3.
pub fn bistritzer_macdonald_kernel<R>(
    twist_angle: TwistAngle<R>,
    interlayer_coupling: Energy<R>,
    fermi_velocity: Speed<R>,
    k_point: Momentum<R>,
    shell_cutoff: usize,
) -> Result<CausalTensor<Complex<R>>, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    if shell_cutoff != 1 {
        return Err(PhysicsError::CalculationError(
            "Only shell_cutoff=1 is currently supported".into(),
        ));
    }

    let zero = R::zero();
    let two = real_from_f64::<R>(2.0);
    let three = real_from_f64::<R>(3.0);
    let eight = real_from_f64::<R>(8.0);
    let half = real_from_f64::<R>(0.5);
    let pi = R::pi();

    let theta = twist_angle.value();
    let w = interlayer_coupling.value();
    let vf = fermi_velocity.value();

    // Energy scale: hbar * vf
    // Assuming standard units (SI).
    let hbar = reduced_planck_constant::<R>();
    let scale = hbar * vf;

    // Moiré momentum scale: k_theta = 8*pi / (3*a) * sin(theta/2)
    // This defines the size of the Moiré Brillouin Zone.
    let a = graphene_lattice_const::<R>();
    let k_theta = (eight * pi / (three * a)) * (theta / two).sin();

    // Extract input momentum components (assuming Euclidean 3D metric layout: [scalar, x, y, z])
    let k_vec = k_point.inner().data();
    require_finite(
        k_vec,
        "Non-finite wavevector in the Bistritzer-MacDonald Hamiltonian",
    )?;
    let kx = k_vec.get(1).copied().unwrap_or(zero);
    let ky = k_vec.get(2).copied().unwrap_or(zero);

    // Q vectors (Momentum shifts for Layer 2 shells)
    // q1 = (0, -k_theta)
    // q2 = (sqrt(3)/2 k_theta, 1/2 k_theta)
    // q3 = (-sqrt(3)/2 k_theta, 1/2 k_theta)
    let sqrt3 = real_from_f64::<R>(3.0).sqrt();
    let q_vectors = [
        (zero, -k_theta),
        (sqrt3 * half * k_theta, half * k_theta),
        (-sqrt3 * half * k_theta, half * k_theta),
    ];

    // Helper to construct Tunnelling Matrices T_j
    // Form: T = w * [[1, z*], [z, 1]] where z = exp(i*phi)
    fn t_matrix<R: RealField>(w: R, phi: R) -> [[Complex<R>; 2]; 2] {
        let z = Complex::new(R::zero(), phi).exp(); // e^{i phi}
        let z_conj = Complex::new(z.re, -z.im);
        [
            [
                Complex::new(w, R::zero()),
                Complex::new(w, R::zero()) * z_conj,
            ],
            [Complex::new(w, R::zero()) * z, Complex::new(w, R::zero())],
        ]
    }

    // Tunneling matrices with phase shifts 0, 2pi/3, -2pi/3
    let t1 = t_matrix(w, zero);
    let t2 = t_matrix(w, two * pi / three);
    let t3 = t_matrix(w, -(two * pi / three));
    let ts = [t1, t2, t3];

    // Dirac Hamiltonian helper: H(k) = hbar * vf * (sigma . k)
    // Uses standard Pauli matrices sigma_x and sigma_y.
    let dirac = |kx: R, ky: R| -> [[Complex<R>; 2]; 2] {
        let k_plus = Complex::new(kx, ky);
        let k_minus = Complex::new(kx, -ky);
        [
            [Complex::new(zero, zero), k_minus * scale],
            [k_plus * scale, Complex::new(zero, zero)],
        ]
    };

    // Initialize 8x8 zero matrix
    // Layout: 4 blocks of 2x2 on diagonal (1 central + 3 shells)
    let mut data = vec![Complex::new(zero, zero); 64];

    // Helper to set a 2x2 block in the 8x8 flattened matrix
    let set_block =
        |d: &mut Vec<Complex<R>>, row_blk: usize, col_blk: usize, mat: [[Complex<R>; 2]; 2]| {
            for (r, row) in mat.iter().enumerate() {
                for (c, &val) in row.iter().enumerate() {
                    let gr = row_blk * 2 + r;
                    let gc = col_blk * 2 + c;
                    d[gr * 8 + gc] = val;
                }
            }
        };

    // Block 0 (Central): Layer 1 Dirac cone at k
    set_block(&mut data, 0, 0, dirac(kx, ky));

    // Blocks 1..3 (Shells): Layer 2 Dirac cones at k + q_j
    // Also set off-diagonal tunneling blocks connecting Center <-> Shells
    for j in 0..3 {
        let blk_idx = j + 1;

        // Diagonal: H2(k + qj)
        let (qx, qy) = q_vectors[j];
        let kx2 = kx + qx;
        let ky2 = ky + qy;
        set_block(&mut data, blk_idx, blk_idx, dirac(kx2, ky2));

        // Off-diagonal: Tunneling
        // Block (blk_idx, 0): T_j (Layer 1 -> Layer 2)
        let t = ts[j];
        set_block(&mut data, blk_idx, 0, t);

        // Block (0, blk_idx): T_j^dagger (Layer 2 -> Layer 1)
        let t_dag = [
            [
                Complex::new(t[0][0].re, -t[0][0].im),
                Complex::new(t[1][0].re, -t[1][0].im),
            ],
            [
                Complex::new(t[0][1].re, -t[0][1].im),
                Complex::new(t[1][1].re, -t[1][1].im),
            ],
        ];
        set_block(&mut data, 0, blk_idx, t_dag);
    }

    require_finite_complex(
        &data,
        "Non-finite entry in the Bistritzer-MacDonald Hamiltonian",
    )?;

    CausalTensor::new(data, vec![8, 8]).map_err(PhysicsError::from)
}

/// The plane-stress prefactor $E / (1 - \nu^2)$, defined for $-1 < \nu < 1$.
fn plane_stress_modulus<R>(e: R, nu: R) -> Result<R, PhysicsError>
where
    R: RealField,
{
    if nu.is_nan() || nu.abs() >= R::one() {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Poisson's ratio must lie strictly between -1 and 1".into(),
        ));
    }
    Ok(e / (R::one() - nu * nu))
}

/// Refuses a stress with an entry that is not finite.
fn finite_stress<R>(sigma: CausalTensor<R>) -> Result<CausalTensor<R>, PhysicsError>
where
    R: RealField,
{
    require_finite(sigma.as_slice(), "Non-finite Föppl-von Kármán stress")?;
    Ok(sigma)
}

/// Calculates the Föppl-von Kármán stress tensor (Simplified / Local).
///
/// This kernel implements the linear elastic constitutive relation for a 2D membrane
/// under plane stress conditions. It assumes the strain tensor $\epsilon$ is already known.
///
/// $$ \sigma_{ij} = \frac{E}{1-\nu^2} \left[ (1-\nu)\epsilon_{ij} + \nu \delta_{ij} \text{Tr}(\boldsymbol{\epsilon}) \right] $$
///
/// # Arguments
/// *   `displacement_u` - Input Strain Tensor $\boldsymbol{\epsilon}$ (shape $2 \times 2$).
///     *Note*: Despite the name `displacement`, this argument expects the computed strain tensor in this simplified kernel.
/// *   `youngs_modulus` - Young's Modulus $E$ (Stiffness).
/// *   `poisson_ratio` - Poisson's Ratio $\nu$.
///
/// # Returns
/// *   `Result<CausalTensor<R>, PhysicsError>` - Stress Tensor $\boldsymbol{\sigma}$.
///
/// # Errors
/// *   `DimensionMismatch` - If the strain is not a $2 \times 2$ tensor.
/// *   `PhysicalInvariantBroken` - If $|\nu| \ge 1$.
/// *   `NumericalInstability` - If the stress is not finite.
///
/// # References
/// * Patricio da Silva, P., and Krauth, W., "Numerical Solutions of the Von Karman Equations for a
///   Thin Plate," International Journal of Modern Physics C 8(2), 427-434 (1997),
///   arXiv:cond-mat/9612156, Eq. 1.
pub fn foppl_von_karman_strain_simple_kernel<R>(
    displacement_u: &Displacement<R>,
    youngs_modulus: Stiffness<R>,
    poisson_ratio: Ratio<R>,
) -> Result<CausalTensor<R>, PhysicsError>
where
    R: RealField + FromPrimitive + Default,
{
    let one = R::one();
    let epsilon = displacement_u.inner();
    let e = youngs_modulus.value();
    let nu = poisson_ratio.value();

    if epsilon.shape() != [2, 2] {
        return Err(PhysicsError::DimensionMismatch(format!(
            "The plane-stress strain tensor must have shape [2, 2], got {:?}",
            epsilon.shape()
        )));
    }
    let prefactor = plane_stress_modulus(e, nu)?;

    // Calculate Trace: Tr(epsilon) = eps_xx + eps_yy
    let trace_op = deep_causality_tensor::EinSumOp::<R>::trace(epsilon.clone(), 0, 1);
    let trace_tensor = CausalTensor::ein_sum(&trace_op)?;
    let tr_eps: R = trace_tensor.data()[0];

    // Identity Tensor (delta_ij)
    let shape = epsilon.shape();
    let identity = CausalTensor::identity(shape)?;

    // Term 1: (1 - nu) * epsilon
    let term1 = epsilon.clone() * (one - nu);

    // Term 2: nu * Tr(eps) * I
    let term2: CausalTensor<R> = identity * (nu * tr_eps);

    // Sum terms
    let sum = term1 + term2;

    // Apply Prefactor: E / (1 - nu^2)
    finite_stress(sum * prefactor)
}

/// Calculates the Föppl-von Kármán stress tensor using the complete theory (Field-based).
///
/// This kernel implements the large deflection plate theory, computing the strain field
/// from spatial derivatives of the in-plane ($\mathbf{u}$) and out-of-plane ($w$) displacement fields.
///
/// # Physical Model
/// *   **Strain-Displacement Relation**: Includes the non-linear geometric term for large deflections.
///     $$ \epsilon_{ij} = \frac{1}{2}(\partial_i u_j + \partial_j u_i) + \frac{1}{2}\partial_i w \partial_j w $$
/// *   **Constitutive Relation**: Linear isotropic elasticity (Hooke's Law for plane stress).
///     $$ \sigma_{ij} = \frac{E}{1-\nu^2} ((1-\nu)\epsilon_{ij} + \nu \delta_{ij} \text{Tr}(\epsilon)) $$
///
/// # Numerical Method
/// *   **Gradient Calculation**: Uses the `exterior_derivative` operator from the provided `Manifold`
///     to approximate the fields $\nabla \mathbf{u}$ and $\nabla w$.
/// *   **Approximations**:
///     *   The non-linear term $\partial_i w \partial_j w$ is approximated by the element-wise square
///         of the gradient field magnitudes if full tensor product fields are not supported by the Manifold.
///     *   The linear strain $\epsilon_{linear}$ is approximated by the 1-form derivative $d\mathbf{u}$.
///
/// # Arguments
/// *   `u_manifold` - Manifold containing the in-plane displacement field $\mathbf{u}$ (as 0-forms).
/// *   `w_manifold` - Manifold containing the out-of-plane deflection field $w$ (as 0-forms).
/// *   `youngs_modulus` - Stiffness $E$.
/// *   `poisson_ratio` - Poisson's Ratio $\nu$.
///
/// # Returns
/// *   `Result<CausalTensor<R>, PhysicsError>` - $\frac{E}{1-\nu^2} (du + \frac{1}{2} dw^2)$ on each edge, with
///     $du$ and $dw$ the differences of the fields across the edge. They are not divided by the
///     length of the edge, so the value is a stress only on a mesh whose edges have unit length.
///
/// # Errors
/// *   `DimensionMismatch` - If the two complexes differ in their number of edges.
/// *   `PhysicalInvariantBroken` - If $|\nu| \ge 1$.
/// *   `NumericalInstability` - If the stress is not finite.
///
/// # References
/// * Patricio da Silva, P., and Krauth, W., "Numerical Solutions of the Von Karman Equations for a
///   Thin Plate," International Journal of Modern Physics C 8(2), 427-434 (1997),
///   arXiv:cond-mat/9612156, Eq. 1 and the strain tensor below it.
#[cfg(feature = "topology")]
pub fn foppl_von_karman_strain_kernel<R>(
    u_manifold: &SimplicialManifold<R, R>,
    w_manifold: &SimplicialManifold<R, R>,
    youngs_modulus: Stiffness<R>,
    poisson_ratio: Ratio<R>,
) -> Result<CausalTensor<R>, PhysicsError>
where
    R: RealField + FromPrimitive + MaybeParallel + Default + Debug,
{
    let half = real_from_f64::<R>(0.5);
    let prefactor = plane_stress_modulus(youngs_modulus.value(), poisson_ratio.value())?;

    // 1. Non-linear term: 1/2 (grad w)^2
    // Calculate gradient dw (1-form) from w (0-form)
    let dw = w_manifold.exterior_derivative(0);

    // Approximate tensor product contraction as element-wise square for field magnitude
    let dw_sq = dw.clone() * dw.clone();
    let strain_nonlinear = dw_sq * half;

    // 2. Linear term: Strain(u) approx du
    // Calculate gradient du from u
    let du = u_manifold.exterior_derivative(0);
    let strain_linear = du;

    // 3. Total Strain Field
    if strain_linear.shape() != strain_nonlinear.shape() {
        return Err(PhysicsError::DimensionMismatch(
            "Strain term shape mismatch between linear and non-linear components".into(),
        ));
    }
    let epsilon = strain_linear + strain_nonlinear;

    // 4. Stress Calculation
    // For this field-based approximation, we treat epsilon as the effective strain magnitude/trace.
    // Full tensor reconstruction would require a tensor-valued manifold.
    finite_stress(epsilon * prefactor)
}
