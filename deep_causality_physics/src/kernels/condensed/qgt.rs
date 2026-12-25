/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::kernels::finite::{require_finite, require_finite_complex};
use crate::{
    BandDrudeWeight, Energy, Length, PhysicsError, QuantumEigenvector, QuantumMetric,
    QuantumVelocity,
};
use alloc::format;
use deep_causality_algebra::RealField;
use deep_causality_num_complex::Complex;
use deep_causality_tensor::CausalTensor;

/// Calculates the Quantum Geometric Tensor (QGT) component $Q_{ij}^n(\mathbf{k})$ for band $n$.
///
/// The QGT is a fundamental object in the geometry of quantum states, encapsulating both the
/// distance (metric) and curvature (Berry curvature) in the parameter space (Brillouin zone).
///
/// # Physical Model
/// Uses the sum-over-states (perturbative) formula derived from the Fubini-Study metric
/// (see, e.g., Kang et al., arXiv:2412.17809 for recent experimental applications):
///
/// $$ Q_{ij}^n = \sum_{m \neq n} \frac{\langle n | v_i | m \rangle \langle m | v_j | n \rangle}{(E_n - E_m)^2 + \epsilon} $$
///
/// where:
/// *   $|n\rangle, |m\rangle$: Eigenstates of the Hamiltonian.
/// *   $v_i = \partial_{k_i} H$: Velocity operator components.
/// *   $E_n, E_m$: Eigenenergies.
///
/// # Returns
/// A complex scalar $Q_{ij}$.
/// *   **Real Part**: Quantum Metric $g_{ij}$ (Symmetric).
/// *   **Imaginary Part**: $-\frac{1}{2} \Omega_{ij}$ (Berry Curvature, Antisymmetric).
///
/// # Arguments
/// *   `eigenvalues` - Energy eigenvalues $E_n$ (Rank 1 Tensor).
/// *   `eigenvectors` - Matrix of eigenstates $U$ (Rank 2 Tensor [basis, states]).
/// *   `velocity_i` - The product $v_i U$: column $m$ is $v_i |m\rangle$ in the basis of `eigenvectors` (Rank 2 Tensor [basis, states]).
/// *   `velocity_j` - The product $v_j U$, in the same layout.
/// *   `band_n` - The target band index $n$.
/// *   `regularization` - Small $\epsilon$ parameter to regularize the denominator at band crossing points (degeneracies). Must be finite and not negative.
///
/// # Errors
/// *   `DimensionMismatch` - If input tensor shapes are inconsistent or `band_n` is out of bounds.
/// *   `PhysicalInvariantBroken` - If `regularization` is negative or not finite.
/// *   `Singularity` - If another band is degenerate with band $n$ and `regularization` is zero.
/// *   `NumericalInstability` - If an entry of the arguments, a regularized gap or the result is not
///     finite.
///
/// # References
/// * Kang, M., et al., "Measurements of the quantum geometric tensor in solids," Nature Physics 21,
///   110-117 (2025), arXiv:2412.17809, Eqs. 1-3.
pub fn quantum_geometric_tensor_kernel<R>(
    eigenvalues: &CausalTensor<R>,
    eigenvectors: &QuantumEigenvector<R>,
    velocity_i: &QuantumVelocity<R>,
    velocity_j: &QuantumVelocity<R>,
    band_n: usize,
    regularization: R,
) -> Result<Complex<R>, PhysicsError>
where
    R: RealField,
{
    sum_over_states(
        eigenvalues,
        eigenvectors,
        [velocity_i, velocity_j],
        band_n,
        regularization,
        |_| R::one(),
    )
}

/// The sum over the bands $m \neq n$ of
/// $w(E_m - E_n) \langle n | v_i | m \rangle \langle m | v_j | n \rangle / ((E_n - E_m)^2 + \epsilon)$ with the
/// weight $w$.
///
/// # Errors
/// As [`quantum_geometric_tensor_kernel`].
fn sum_over_states<R>(
    eigenvalues: &CausalTensor<R>,
    eigenvectors: &QuantumEigenvector<R>,
    [velocity_i, velocity_j]: [&QuantumVelocity<R>; 2],
    band_n: usize,
    regularization: R,
    weight: impl Fn(R) -> R,
) -> Result<Complex<R>, PhysicsError>
where
    R: RealField,
{
    let ev_data = eigenvectors.inner().as_slice();
    let vi_data = velocity_i.inner().as_slice();
    let vj_data = velocity_j.inner().as_slice();
    let energies = eigenvalues.as_slice();

    let shape = eigenvectors.inner().shape();
    if shape.len() != 2 {
        return Err(PhysicsError::DimensionMismatch(
            "Eigenvectors must be Rank 2".into(),
        ));
    }
    let basis_size = shape[0];
    let num_states = shape[1];

    if band_n >= num_states {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Band index {band_n} out of bounds ({num_states} bands)"
        )));
    }

    if energies.len() != num_states {
        return Err(PhysicsError::DimensionMismatch(
            "Eigenvalues length mismatch".into(),
        ));
    }

    // An infinite gap would drop the band from the sum.
    require_finite(
        energies,
        "Non-finite eigenvalue in the quantum geometric tensor",
    )?;
    for entries in [ev_data, vi_data, vj_data] {
        require_finite_complex(
            entries,
            "Non-finite eigenvector or velocity in the quantum geometric tensor",
        )?;
    }

    if velocity_i.inner().shape() != shape || velocity_j.inner().shape() != shape {
        return Err(PhysicsError::DimensionMismatch(format!(
            "Velocity shapes {:?} and {:?} differ from the eigenvector shape {:?}",
            velocity_i.inner().shape(),
            velocity_j.inner().shape(),
            shape
        )));
    }

    if !regularization.is_finite() || regularization < R::zero() {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Regularization must be finite and not negative".into(),
        ));
    }

    // The matrix element <u_n| V |u_m>: the dot product of the conjugated <u_n| with the
    // velocity vector column V|u_m>, which is what `velocity_i` stores.
    let inner_prod = |col_u: usize, col_v_matrix: &[Complex<R>], col_v_idx: usize| -> Complex<R> {
        let mut sum = Complex::new(R::zero(), R::zero());
        // Iterate over basis elements
        for b in 0..basis_size {
            let idx_u = b * num_states + col_u;
            let idx_v = b * num_states + col_v_idx;
            let u_val = ev_data[idx_u];
            let v_val = col_v_matrix[idx_v];
            // <u | v> = sum( u_k* * v_k )
            sum += Complex::new(u_val.re, -u_val.im) * v_val;
        }
        sum
    };

    let e_n = energies[band_n];
    let mut q_sum = Complex::new(R::zero(), R::zero());

    for (m, &e_m) in energies.iter().enumerate() {
        if m == band_n {
            continue;
        }

        let diff = e_n - e_m;
        // The square root of the regularized denominator (E_n - E_m)^2 + epsilon. Each matrix element
        // is divided by it: the square of a gap given in Joules lies below the range of `f32`.
        let gap = if regularization == R::zero() {
            diff.abs()
        } else {
            (diff * diff + regularization).sqrt()
        };
        // An infinite gap would drop the band from the sum.
        require_finite(
            &[gap],
            "Non-finite band gap in the quantum geometric tensor",
        )?;
        if gap == R::zero() {
            return Err(PhysicsError::Singularity(format!(
                "Bands {band_n} and {m} are degenerate and the regularization is zero"
            )));
        }

        // <n | v_i | m>
        let term1 = inner_prod(band_n, vi_data, m);
        // <m | v_j | n>
        let term2 = inner_prod(m, vj_data, band_n);

        q_sum += (term1 / gap) * (term2 / gap) * weight(e_m - e_n);
    }

    require_finite_complex(&[q_sum], "Non-finite quantum geometric tensor")?;

    Ok(q_sum)
}

/// Calculates the Quasi-QGT $q_{ij}^n(\mathbf{k})$, whose parts are experimentally accessible.
///
/// $$ q_{ij}^n = \langle \partial_i n | H - E_n | \partial_j n \rangle = \sum_{m \neq n} \frac{\langle n | v_i | m \rangle \langle m | v_j | n \rangle}{E_m - E_n} $$
///
/// It differs from the quantum geometric tensor by one power of the gap: with two bands,
/// $q_{ij} = (E_m - E_n) Q_{ij}$. For `regularization` $\epsilon > 0$ the factor $1 / (E_m - E_n)$ is
/// $(E_m - E_n) / ((E_m - E_n)^2 + \epsilon)$.
///
/// *   $\text{Re}(q_{ij})$ is the interband contribution to the band Drude weight (BDW).
/// *   $\text{Im}(q_{ij})$ is the intrinsic orbital angular momentum (OAM).
///
/// The arguments are those of [`quantum_geometric_tensor_kernel`].
///
/// # Errors
/// As [`quantum_geometric_tensor_kernel`].
///
/// # References
/// * Kang, M., et al., "Measurements of the quantum geometric tensor in solids," Nature Physics 21,
///   110-117 (2025), arXiv:2412.17809, Eqs. 4-6.
pub fn quasi_qgt_kernel<R>(
    eigenvalues: &CausalTensor<R>,
    eigenvectors: &QuantumEigenvector<R>,
    velocity_i: &QuantumVelocity<R>,
    velocity_j: &QuantumVelocity<R>,
    band_n: usize,
    regularization: R,
) -> Result<Complex<R>, PhysicsError>
where
    R: RealField,
{
    sum_over_states(
        eigenvalues,
        eigenvectors,
        [velocity_i, velocity_j],
        band_n,
        regularization,
        |gap| gap,
    )
}

/// Approximates the Effective Band Drude Weight ($D$) using band curvature and quantum geometry.
///
/// This kernel calculates the transport weight relevant for flat-band systems (like TBG)
/// where the geometric contribution is dominant.
///
/// $$ D \approx (D_{\text{conv}} + D_{\text{geom}}) \cdot a^2 $$
///
/// # Components
/// *   **Conventional ($D_{\text{conv}}$)**: $\partial^2 E / \partial \tilde{k}^2$. Proportional to the inverse effective mass.
///     Standard transport theory.
/// *   **Geometric ($D_{\text{geom}}$)**: $\tilde{g}_{ii} \cdot E_{\text{gap}}$. arises from the quantum metric of the wavefunction.
///     This "geometric lower bound" ensures transport even when the band is perfectly flat ($D_{\text{conv}} \approx 0$).
///
/// # Arguments
/// *   `energy_n` - Energy of the target band $E_n$.
/// *   `energy_0` - Reference energy (e.g., adjacent remote band) to define the gap $E_{\text{gap}} = |E_n - E_0|$.
/// *   `curvature_ii` - Band curvature $\partial^2 E / \partial \tilde{k}^2$ in the dimensionless momentum $\tilde{k} = k a$, in the units of energy of $E_n$.
/// *   `quantum_metric` - Dimensionless Quantum Metric component $\tilde{g}_{ii}$.
/// *   `lattice_const` - Lattice constant $a$. Scales the result to physical units ($D \sim \text{Energy} \cdot \text{Length}^2$).
///     *   If inputs are already physical, pass $a=1.0$.
///
/// # Returns
/// *   `Result<BandDrudeWeight<R>, PhysicsError>` - The physical Drude Weight.
///
/// # Errors
/// *   `PhysicalInvariantBroken` - If the lattice constant is not positive.
/// *   `NumericalInstability` - If the curvature or the result is not finite.
pub fn effective_band_drude_weight_kernel<R>(
    energy_n: Energy<R>,
    energy_0: Energy<R>,
    curvature_ii: R,
    quantum_metric: QuantumMetric<R>,
    lattice_const: Length<R>,
) -> Result<BandDrudeWeight<R>, PhysicsError>
where
    R: RealField,
{
    require_finite(&[curvature_ii], "Band curvature is not finite")?;

    let a = lattice_const.value();
    if a <= R::zero() {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "Lattice constant must be positive".into(),
        ));
    }

    // Energy gap scale
    let gap = (energy_n.value() - energy_0.value()).abs();

    // Geometric contribution
    let geom_term = gap * quantum_metric.value();

    // Total weight per unit cell area, in units of energy
    let energy_weight = curvature_ii + geom_term;

    // Scale to physical units
    let scale_factor = a * a;
    let physical_weight = energy_weight * scale_factor;

    require_finite(&[physical_weight], "Resulting Drude Weight is not finite")?;

    BandDrudeWeight::new(physical_weight)
}
