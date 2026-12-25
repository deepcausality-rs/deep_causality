/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::fmt::Debug;
use deep_causality_algebra::RealField;
use deep_causality_num::{BFloat16, FromPrimitive};
use deep_causality_num_complex::Complex;
use deep_causality_physics::{
    Energy, Length, PhysicsErrorEnum, QuantumEigenvector, QuantumMetric, QuantumVelocity,
    effective_band_drude_weight_kernel, quantum_geometric_tensor_kernel, quasi_qgt_kernel,
};
use deep_causality_tensor::CausalTensor;

#[test]
fn test_qgt_massive_dirac_k0() {
    // Massive Dirac Hamiltonian at k=0: H = m * sigma_z
    // Eigenstates: |0> (down, E=-m) = [0, 1]^T
    //              |1> (up, E=+m)   = [1, 0]^T
    // Velocities: vx = sigma_x, vy = sigma_y

    let m = 1.0;
    let energies = CausalTensor::new(vec![-m, m], vec![2]).unwrap();

    // Eigenvectors U = [[0, 1], [1, 0]]
    // Col 0: [0, 1], Col 1: [1, 0]
    // Layout [2, 2]: r0c0, r0c1, r1c0, r1c1
    // r0=[0, 1], r1=[1, 0]
    let u_data = vec![
        Complex::new(0.0, 0.0),
        Complex::new(1.0, 0.0),
        Complex::new(1.0, 0.0),
        Complex::new(0.0, 0.0),
    ];
    let u = QuantumEigenvector::new(CausalTensor::new(u_data, vec![2, 2]).unwrap());

    // Vx |0> = sigma_x [0, 1]^T = [1, 0]^T
    // Vx |1> = sigma_x [1, 0]^T = [0, 1]^T
    // Matrix cols: [[1, 0], [0, 1]]
    // Data: 1, 0, 0, 1
    let vx_data = vec![
        Complex::new(1.0, 0.0),
        Complex::new(0.0, 0.0),
        Complex::new(0.0, 0.0),
        Complex::new(1.0, 0.0),
    ];
    let vx = QuantumVelocity::new(CausalTensor::new(vx_data, vec![2, 2]).unwrap());

    // Vy |0> = sigma_y [0, 1]^T = [-i, 0]^T
    // Vy |1> = sigma_y [1, 0]^T = [0, i]^T
    // Matrix cols: [[-i, 0], [0, i]]
    // Data: -i, 0, 0, i
    let vy_data = vec![
        Complex::new(0.0, -1.0),
        Complex::new(0.0, 0.0),
        Complex::new(0.0, 0.0),
        Complex::new(0.0, 1.0),
    ];
    let vy = QuantumVelocity::new(CausalTensor::new(vy_data, vec![2, 2]).unwrap());

    // Calculate Q_xy for band 0
    let res = quantum_geometric_tensor_kernel::<f64>(&energies, &u, &vx, &vy, 0, 1e-12);

    assert!(res.is_ok());
    let q = res.unwrap();

    // Expected: -0.25 i (Standard result for massive Dirac)
    // Formula check: ( <0|vx|1><1|vy|0> ) / (E0 - E1)^2
    // |0> = [0, 1]. vx|1> = [0, 1]. <0|vx|1> = 1.
    // |1> = [1, 0]. vy|0> = [-i, 0]. <1|vy|0> = -i.
    // Num = 1 * -i = -i.
    // Denom = (-m - m)^2 = (-2)^2 = 4.
    // Result = -i / 4 = -0.25i.

    assert!((q.re - 0.0).abs() < 1e-10);
    assert!((q.im - (-0.25)).abs() < 1e-10);
}

/// Two bands with the gap 2 and `<0|vx|1><1|vy|0> = -i`: `q = -i / (E_m - E_n)`, which is `-i/2` for
/// the lower band. The upper band has the conjugated numerator and the opposite gap.
#[test]
fn test_quasi_qgt_massive_dirac_k0() {
    let (energies, u, vx, vy) = massive_dirac_k0();
    for band in [0, 1] {
        let q = quasi_qgt_kernel(&energies, &u, &vx, &vy, band, 0.0).unwrap();
        assert!(q.re.abs() < 1e-15 && (q.im + 0.5).abs() < 1e-15, "{q:?}");
    }
    let diagonal = |band| quasi_qgt_kernel(&energies, &u, &vx, &vx, band, 0.0).unwrap();
    assert!((diagonal(0).re - 0.5).abs() < 1e-15);
    assert!((diagonal(1).re + 0.5).abs() < 1e-15);
    // ε = 4 doubles the squared gap.
    let q = quasi_qgt_kernel(&energies, &u, &vx, &vy, 0, 4.0).unwrap();
    assert!((q.im + 0.25).abs() < 1e-15, "{q:?}");
}

/// Three bands at the energies 0, 1 and 4 with `<0|v|1> = 2` and `<0|v|2> = 3i`:
/// `q_00 = 4/1 + 9/4`, while the quantum metric is `4/1 + 9/16`.
#[test]
fn test_quasi_qgt_weights_each_band_with_its_own_gap() {
    let z = |re: f64, im: f64| Complex::new(re, im);
    let matrix = |d: Vec<Complex<f64>>| CausalTensor::new(d, vec![3, 3]).unwrap();
    let (o, l) = (z(0.0, 0.0), z(1.0, 0.0));
    let energies = CausalTensor::new(vec![0.0, 1.0, 4.0], vec![3]).unwrap();
    let u = QuantumEigenvector::new(matrix(vec![l, o, o, o, l, o, o, o, l]));
    let v = QuantumVelocity::new(matrix(vec![
        o,
        z(2.0, 0.0),
        z(0.0, 3.0),
        z(2.0, 0.0),
        o,
        o,
        z(0.0, -3.0),
        o,
        o,
    ]));
    let quasi = quasi_qgt_kernel(&energies, &u, &v, &v, 0, 0.0).unwrap();
    assert!(
        (quasi.re - 6.25).abs() < 1e-14 && quasi.im.abs() < 1e-14,
        "{quasi:?}"
    );
    let metric = quantum_geometric_tensor_kernel(&energies, &u, &v, &v, 0, 0.0).unwrap();
    assert!((metric.re - 4.5625).abs() < 1e-14, "{metric:?}");
}

/// The massive Dirac fixture at k = 0: `H = m sigma_z` with `m = 1`, velocities
/// `vx = sigma_x` and `vy = sigma_y`, eigenvectors `|0> = [0, 1]` and `|1> = [1, 0]`.
///
/// Shared with `test_qgt_massive_dirac_k0`, which derives the band-0 answer by hand.
fn massive_dirac_k0() -> (
    CausalTensor<f64>,
    QuantumEigenvector<f64>,
    QuantumVelocity<f64>,
    QuantumVelocity<f64>,
) {
    let m = 1.0;
    let energies = CausalTensor::new(vec![-m, m], vec![2]).unwrap();
    let u = QuantumEigenvector::new(
        CausalTensor::new(
            vec![
                Complex::new(0.0, 0.0),
                Complex::new(1.0, 0.0),
                Complex::new(1.0, 0.0),
                Complex::new(0.0, 0.0),
            ],
            vec![2, 2],
        )
        .unwrap(),
    );
    let vx = QuantumVelocity::new(
        CausalTensor::new(
            vec![
                Complex::new(1.0, 0.0),
                Complex::new(0.0, 0.0),
                Complex::new(0.0, 0.0),
                Complex::new(1.0, 0.0),
            ],
            vec![2, 2],
        )
        .unwrap(),
    );
    let vy = QuantumVelocity::new(
        CausalTensor::new(
            vec![
                Complex::new(0.0, -1.0),
                Complex::new(0.0, 0.0),
                Complex::new(0.0, 0.0),
                Complex::new(0.0, 1.0),
            ],
            vec![2, 2],
        )
        .unwrap(),
    );
    (energies, u, vx, vy)
}

#[test]
fn test_qgt_band_1_is_the_conjugate_of_band_0() {
    // The band index is what this test is named for, so the two bands have to be distinguishable.
    // An all-ones eigenvector matrix would not do: there the bands are identical and any band
    // index gives the same answer.
    //
    // For a two-level system the Berry curvature of the two bands is equal and opposite, so the
    // imaginary part of Q_xy flips sign:
    //   band 0: <0|vx|1><1|vy|0> / (E_0 - E_1)^2 = (1)(-i)/4 = -0.25i
    //   band 1: <1|vx|0><0|vy|1> / (E_1 - E_0)^2 = (1)(+i)/4 = +0.25i
    let (energies, u, vx, vy) = massive_dirac_k0();

    let band0 = quantum_geometric_tensor_kernel::<f64>(&energies, &u, &vx, &vy, 0, 1e-12).unwrap();
    let band1 = quantum_geometric_tensor_kernel::<f64>(&energies, &u, &vx, &vy, 1, 1e-12).unwrap();

    assert!((band1.re - 0.0).abs() < 1e-10, "Re Q_1 = {}", band1.re);
    assert!((band1.im - 0.25).abs() < 1e-10, "Im Q_1 = {}", band1.im);
    assert!(
        (band0.im + band1.im).abs() < 1e-10,
        "the two bands must carry equal and opposite curvature: {} and {}",
        band0.im,
        band1.im
    );
}

#[test]
fn test_effective_band_drude_weight_kernel_physical() {
    // Case 1: Physical units input (a=1.0)
    let energy_n = Energy::new(1.0).unwrap();
    let energy_0 = Energy::new(0.0).unwrap();
    let curvature = 0.5; // Physical units
    let metric = QuantumMetric::new(2.0).unwrap(); // Physical units
    let lattice = Length::new(1.0).unwrap(); // a=1

    let res =
        effective_band_drude_weight_kernel::<f64>(energy_n, energy_0, curvature, metric, lattice);

    assert!(res.is_ok());
    let bdw = res.unwrap();

    // Gap = 1.0
    // Geom = 1.0 * 2.0 = 2.0
    // Total = (0.5 + 2.0) * 1^2 = 2.5
    assert!((bdw.value() - 2.5).abs() < 1e-10);
}

#[test]
fn test_effective_band_drude_weight_kernel_dimensionless() {
    // Case 2: Dimensionless input scaled by lattice constant
    let energy_n = Energy::new(1.0).unwrap();
    let energy_0 = Energy::new(0.0).unwrap();
    let curvature = 0.5; // Dimensionless
    let metric = QuantumMetric::new(2.0).unwrap(); // Dimensionless
    let lattice = Length::new(2.0).unwrap(); // a=2

    let res =
        effective_band_drude_weight_kernel::<f64>(energy_n, energy_0, curvature, metric, lattice);

    assert!(res.is_ok());
    let bdw = res.unwrap();

    // Gap = 1.0
    // Geom = 1.0 * 2.0 = 2.0
    // Dimensionless Sum = 2.5
    // Physical = 2.5 * a^2 = 2.5 * 4.0 = 10.0
    assert!((bdw.value() - 10.0).abs() < 1e-10);
}

// ============================================================================
// Error Path Tests
// ============================================================================

#[test]
fn test_qgt_error_eigenvector_not_rank2() {
    let energies = CausalTensor::new(vec![0.0, 1.0], vec![2]).unwrap();
    // Wrong shape: 1D instead of 2D
    let u = QuantumEigenvector::new(
        CausalTensor::new(vec![Complex::new(1.0, 0.0); 4], vec![4]).unwrap(),
    );
    let v = QuantumVelocity::new(
        CausalTensor::new(vec![Complex::new(0.0, 0.0); 4], vec![2, 2]).unwrap(),
    );

    let res = quantum_geometric_tensor_kernel::<f64>(&energies, &u, &v, &v, 0, 1e-12);
    assert!(
        matches!(
            res.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_qgt_error_band_index_out_of_bounds() {
    let energies = CausalTensor::new(vec![0.0, 1.0], vec![2]).unwrap();
    let u = QuantumEigenvector::new(
        CausalTensor::new(vec![Complex::new(1.0, 0.0); 4], vec![2, 2]).unwrap(),
    );
    let v = QuantumVelocity::new(
        CausalTensor::new(vec![Complex::new(0.0, 0.0); 4], vec![2, 2]).unwrap(),
    );

    // Band index 5 is out of bounds for 2 bands
    let res = quantum_geometric_tensor_kernel::<f64>(&energies, &u, &v, &v, 5, 1e-12);
    assert!(
        matches!(
            res.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_qgt_error_eigenvalues_length_mismatch() {
    // 3 eigenvalues but 2 eigenvector columns
    let energies = CausalTensor::new(vec![0.0, 1.0, 2.0], vec![3]).unwrap();
    let u = QuantumEigenvector::new(
        CausalTensor::new(vec![Complex::new(1.0, 0.0); 4], vec![2, 2]).unwrap(),
    );
    let v = QuantumVelocity::new(
        CausalTensor::new(vec![Complex::new(0.0, 0.0); 4], vec![2, 2]).unwrap(),
    );

    let res = quantum_geometric_tensor_kernel::<f64>(&energies, &u, &v, &v, 0, 1e-12);
    assert!(
        matches!(
            res.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_effective_band_drude_weight_error_non_finite_curvature() {
    let energy_n = Energy::new(1.0).unwrap();
    let energy_0 = Energy::new(0.0).unwrap();
    let curvature = f64::INFINITY; // Non-finite
    let metric = QuantumMetric::new(1.0).unwrap();
    let lattice = Length::new(1.0).unwrap();

    let res =
        effective_band_drude_weight_kernel::<f64>(energy_n, energy_0, curvature, metric, lattice);
    assert!(
        matches!(
            res.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_effective_band_drude_weight_error_nan_curvature() {
    let energy_n = Energy::new(1.0).unwrap();
    let energy_0 = Energy::new(0.0).unwrap();
    let curvature = f64::NAN; // Non-finite
    let metric = QuantumMetric::new(1.0).unwrap();
    let lattice = Length::new(1.0).unwrap();

    let res =
        effective_band_drude_weight_kernel::<f64>(energy_n, energy_0, curvature, metric, lattice);
    assert!(
        matches!(
            res.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_effective_band_drude_weight_rejects_a_non_positive_lattice_constant() {
    // `Length::new` admits zero and rejects negatives, so the kernel owns the zero case and the
    // type owns the negative one. Both are exercised, because both must be refused.
    let energy_n = Energy::new(1.0).unwrap();
    let energy_0 = Energy::new(0.0).unwrap();
    let curvature = 0.5;
    let metric = QuantumMetric::new(1.0).unwrap();

    let zero = effective_band_drude_weight_kernel::<f64>(
        energy_n,
        energy_0,
        curvature,
        metric,
        Length::new(0.0).unwrap(),
    );
    assert!(
        matches!(
            zero.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );

    assert!(
        matches!(
            Length::<f64>::new(-1.0).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_effective_band_drude_weight_error_non_finite_result() {
    // Inputs individually pass the finite/positive guards, but their product
    // overflows f64 to +inf, tripping the final non-finite check on
    // physical_weight (qgt.rs:206-209).
    // gap = |MAX - (-MAX)| = inf? No: each Energy is finite, but their abs
    // difference can overflow. Use MAX and -MAX so gap -> inf, then geom -> inf.
    let energy_n = Energy::new(f64::MAX).unwrap();
    let energy_0 = Energy::new(-f64::MAX).unwrap();
    let curvature = 1.0;
    let metric = QuantumMetric::new(f64::MAX).unwrap();
    let lattice = Length::new(f64::MAX).unwrap();

    let res =
        effective_band_drude_weight_kernel::<f64>(energy_n, energy_0, curvature, metric, lattice);
    assert!(
        matches!(
            res.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_effective_band_drude_weight_zero_gap() {
    // Same energy → zero gap
    let energy_n = Energy::new(1.0).unwrap();
    let energy_0 = Energy::new(1.0).unwrap();
    let curvature = 0.5;
    let metric = QuantumMetric::new(2.0).unwrap();
    let lattice = Length::new(1.0).unwrap();

    let res =
        effective_band_drude_weight_kernel::<f64>(energy_n, energy_0, curvature, metric, lattice);
    assert!(res.is_ok());

    // Gap = 0, Geom = 0, Total = 0.5 * 1 = 0.5
    let bdw = res.unwrap();
    assert!((bdw.value() - 0.5).abs() < 1e-10);
}

type Bands<R> = (
    CausalTensor<R>,
    QuantumEigenvector<R>,
    [QuantumVelocity<R>; 2],
);

/// H = kx sigma_x + ky sigma_y + m sigma_z with (kx, ky, m) = (sin t cos p, sin t sin p, cos t),
/// so |d| = 1 and the energies are -1 and +1. The columns of the eigenvector matrix are
/// (-sin(t/2) e^(-ip), cos(t/2)) and (cos(t/2) e^(-ip), sin(t/2)). Energies and velocities are
/// multiplied by the energy `unit`.
fn dirac_bands<R: RealField + FromPrimitive>(t: f64, p: f64, unit: f64) -> Bands<R> {
    let c = |re: f64, im: f64| Complex::new(R::from_f64(re).unwrap(), R::from_f64(im).unwrap());
    let (s2, c2) = ((t / 2.0).sin(), (t / 2.0).cos());
    let u = [
        [(-s2 * p.cos(), s2 * p.sin()), (c2 * p.cos(), -c2 * p.sin())],
        [(c2, 0.0), (s2, 0.0)],
    ];
    let matrix = |rows: [[(f64, f64); 2]; 2]| {
        let data = rows.into_iter().flatten().map(|(a, b)| c(a, b)).collect();
        CausalTensor::new(data, vec![2, 2]).unwrap()
    };
    // sigma_x swaps the rows; sigma_y maps (a, b) to (-i b, i a).
    let scaled = |rows: [[(f64, f64); 2]; 2]| rows.map(|r| r.map(|(a, b)| (a * unit, b * unit)));
    let vx = scaled([u[1], u[0]]);
    let vy = scaled([
        u[1].map(|(re, im)| (im, -re)),
        u[0].map(|(re, im)| (-im, re)),
    ]);
    let e = |x: f64| R::from_f64(x).unwrap();
    (
        CausalTensor::new(vec![e(-unit), e(unit)], vec![2]).unwrap(),
        QuantumEigenvector::new(matrix(u)),
        [
            QuantumVelocity::new(matrix(vx)),
            QuantumVelocity::new(matrix(vy)),
        ],
    )
}

fn check_dirac_geometry<R: RealField + FromPrimitive + Debug>(tolerance: f64, unit: f64) {
    // Closed form of a two-level system with unit vector n(k) = d / |d|:
    //     g_ij = (1/4) d_i n . d_j n,   Omega_xy(lower band) = +m / (2 |d|^3)
    // and Q = g - (i/2) Omega. With |d| = 1, d_i n = e_i - n_i n, so
    //     g_ij = (delta_ij - n_i n_j) / 4.
    let r = |x: f64| R::from_f64(x).unwrap();
    let (t, p) = (0.7_f64, 0.4_f64);
    let n = [t.sin() * p.cos(), t.sin() * p.sin()];
    let (energies, u, v) = dirac_bands::<R>(t, p, unit);
    for i in 0..2 {
        for j in 0..2 {
            let q = |band: usize| {
                quantum_geometric_tensor_kernel(&energies, &u, &v[i], &v[j], band, R::zero())
                    .unwrap()
            };
            let delta = if i == j { 1.0 } else { 0.0 };
            let metric = (delta - n[i] * n[j]) / 4.0;
            let curvature = match (i, j) {
                (0, 1) => t.cos() / 2.0,
                (1, 0) => -t.cos() / 2.0,
                _ => 0.0,
            };
            for (band, sign) in [(0, 1.0), (1, -1.0)] {
                let got = q(band);
                assert!(
                    (got.re - r(metric)).abs() <= r(tolerance)
                        && (got.im - r(-0.5 * sign * curvature)).abs() <= r(tolerance),
                    "Q[{i}][{j}] of band {band} = {got:?}, metric {metric}, curvature {curvature}"
                );
            }
        }
    }
}

#[test]
fn test_qgt_of_the_massive_dirac_cone_matches_the_closed_form() {
    // 5 meV in Joules: the geometry does not depend on the unit of energy.
    for unit in [1.0, 8.0e-22] {
        check_dirac_geometry::<BFloat16>(0.02, unit);
        check_dirac_geometry::<f32>(1e-6, unit);
        check_dirac_geometry::<f64>(1e-15, unit);
    }
}

#[test]
fn test_qgt_adds_the_regularization_to_the_squared_gap() {
    // The gap is 2, so epsilon = 4 doubles the denominator and halves Q_xy = -0.25 i.
    let (energies, u, vx, vy) = massive_dirac_k0();
    let q = quantum_geometric_tensor_kernel::<f64>(&energies, &u, &vx, &vy, 0, 4.0).unwrap();
    assert_eq!(q.re, 0.0);
    assert!((q.im + 0.125).abs() < 1e-15, "{}", q.im);
}

#[test]
fn test_qgt_refuses_degenerate_bands_without_regularization() {
    let (_, u, vx, vy) = massive_dirac_k0();
    let flat = CausalTensor::new(vec![1.0, 1.0], vec![2]).unwrap();
    assert!(matches!(
        quantum_geometric_tensor_kernel::<f64>(&flat, &u, &vx, &vy, 0, 0.0)
            .unwrap_err()
            .0,
        PhysicsErrorEnum::Singularity { .. }
    ));
    assert!(quantum_geometric_tensor_kernel::<f64>(&flat, &u, &vx, &vy, 0, 0.5).is_ok());
}

#[test]
fn test_qgt_refuses_a_negative_or_non_finite_regularization() {
    let (energies, u, vx, vy) = massive_dirac_k0();
    for eps in [-1.0, f64::NAN, f64::INFINITY] {
        assert!(
            matches!(
                quantum_geometric_tensor_kernel(&energies, &u, &vx, &vy, 0, eps)
                    .unwrap_err()
                    .0,
                PhysicsErrorEnum::PhysicalInvariantBroken { .. }
            ),
            "regularization {eps}"
        );
    }
}

#[test]
fn test_qgt_refuses_shapes_that_do_not_match_the_eigenvectors() {
    let (energies, u, vx, vy) = massive_dirac_k0();
    let zeros = |shape: Vec<usize>| {
        let n = shape.iter().product();
        CausalTensor::new(vec![Complex::new(0.0, 0.0); n], shape).unwrap()
    };
    // Too few entries, and as many entries in another layout.
    for shape in [vec![1, 2], vec![4], vec![4, 1]] {
        let bad = QuantumVelocity::new(zeros(shape.clone()));
        for (vi, vj) in [(&bad, &vy), (&vx, &bad)] {
            assert!(
                matches!(
                    quantum_geometric_tensor_kernel(&energies, &u, vi, vj, 0, 0.0)
                        .unwrap_err()
                        .0,
                    PhysicsErrorEnum::DimensionMismatch { .. }
                ),
                "velocity shape {shape:?}"
            );
        }
    }
    let no_bands = QuantumEigenvector::new(zeros(vec![2, 0]));
    let none = CausalTensor::new(vec![], vec![0]).unwrap();
    assert!(matches!(
        quantum_geometric_tensor_kernel::<f64>(&none, &no_bands, &vx, &vy, 0, 0.0)
            .unwrap_err()
            .0,
        PhysicsErrorEnum::DimensionMismatch { .. }
    ));
}

#[test]
fn test_qgt_refuses_a_non_finite_eigenvalue() {
    let (_, u, vx, vy) = massive_dirac_k0();
    // An infinite gap gives a finite sum, so only the check on the eigenvalues can see it.
    for bands in [[f64::NAN, 1.0], [f64::INFINITY, 1.0], [0.0, f64::INFINITY]] {
        let energies = CausalTensor::new(bands.to_vec(), vec![2]).unwrap();
        assert!(matches!(
            quantum_geometric_tensor_kernel(&energies, &u, &vx, &vy, 0, 0.0)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ));
    }
}

#[test]
fn test_qgt_refuses_a_result_with_one_non_finite_component() {
    // <0|v|1> <1|v|0> = (1e200)^2 overflows in the real part and is 0 in the imaginary part.
    let z = |re: f64| Complex::new(re, 0.0);
    let tensor = |d: [f64; 4]| CausalTensor::new(d.map(z).to_vec(), vec![2, 2]).unwrap();
    let energies = CausalTensor::new(vec![0.0, 1.0], vec![2]).unwrap();
    let u = QuantumEigenvector::new(tensor([1.0, 0.0, 0.0, 1.0]));
    let v = QuantumVelocity::new(tensor([0.0, 1e200, 1e200, 0.0]));
    assert!(matches!(
        quantum_geometric_tensor_kernel(&energies, &u, &v, &v, 0, 0.0)
            .unwrap_err()
            .0,
        PhysicsErrorEnum::NumericalInstability { .. }
    ));
}

#[test]
fn test_effective_band_drude_weight_uses_the_size_of_the_gap() {
    // gap = |1 - 4| = 3, D = (0.5 + 3 * 2) * 2^2 = 26, whichever band lies above.
    for (a, b) in [(1.0, 4.0), (4.0, 1.0)] {
        let d = effective_band_drude_weight_kernel::<f64>(
            Energy::new(a).unwrap(),
            Energy::new(b).unwrap(),
            0.5,
            QuantumMetric::new(2.0).unwrap(),
            Length::new(2.0).unwrap(),
        );
        assert_eq!(d.unwrap().value(), 26.0);
    }
}

#[test]
fn test_qgt_refuses_non_finite_entries_that_do_not_enter_the_sum() {
    // The sum over the other bands is empty for a single band.
    let one = |x: f64| CausalTensor::new(vec![Complex::new(x, 0.0)], vec![1, 1]).unwrap();
    let energies = CausalTensor::new(vec![1.0], vec![1]).unwrap();
    let qgt = |u: f64, vi: f64, vj: f64| {
        quantum_geometric_tensor_kernel(
            &energies,
            &QuantumEigenvector::new(one(u)),
            &QuantumVelocity::new(one(vi)),
            &QuantumVelocity::new(one(vj)),
            0,
            0.0,
        )
    };
    let q = qgt(1.0, 1.0, 1.0).unwrap();
    assert_eq!((q.re, q.im), (0.0, 0.0));
    for bad in [f64::NAN, f64::INFINITY] {
        for result in [qgt(bad, 1.0, 1.0), qgt(1.0, bad, 1.0), qgt(1.0, 1.0, bad)] {
            assert!(matches!(
                result.unwrap_err().0,
                PhysicsErrorEnum::NumericalInstability { .. }
            ));
        }
    }
}

#[test]
fn test_qgt_refuses_a_gap_that_overflows() {
    let (_, u, vx, vy) = massive_dirac_k0();
    let far = CausalTensor::new(vec![-1.7e308, 1.7e308], vec![2]).unwrap();
    assert!(matches!(
        quantum_geometric_tensor_kernel(&far, &u, &vx, &vy, 0, 0.0)
            .unwrap_err()
            .0,
        PhysicsErrorEnum::NumericalInstability { .. }
    ));
}
