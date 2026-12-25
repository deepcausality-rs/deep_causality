/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_multivector::{
    CausalMultiVector, CausalMultiVectorError, HilbertState, KET_COLUMN, Metric, MultiVector,
    MultiVectorL2Norm,
};
use deep_causality_num_complex::Complex;
use deep_causality_tensor::{CausalTensor, Tensor};

type C = Complex<f64>;

fn unit_ket(d: usize, hot: usize) -> CausalTensor<C> {
    let mut v = vec![Complex::new(0.0, 0.0); d];
    v[hot] = Complex::new(1.0, 0.0);
    CausalTensor::new(v, vec![d, 1]).unwrap()
}

fn pseudo_random_ket(d: usize) -> CausalTensor<C> {
    let v: Vec<C> = (0..d)
        .map(|i| {
            let x = ((i * 2654435761) % 1000) as f64 / 500.0 - 1.0;
            let y = ((i * 40503 + 12345) % 1000) as f64 / 500.0 - 1.0;
            Complex::new(x, y)
        })
        .collect();
    CausalTensor::new(v, vec![d, 1]).unwrap()
}

fn max_col_diff(a: &CausalTensor<C>, b: &CausalTensor<C>) -> f64 {
    a.as_slice()
        .iter()
        .zip(b.as_slice())
        .map(|(x, y)| ((x.re - y.re).powi(2) + (x.im - y.im).powi(2)).sqrt())
        .fold(0.0, f64::max)
}

#[test]
fn test_ket_column_convention() {
    assert_eq!(KET_COLUMN, 0);
}

#[test]
fn test_to_ket_from_ket_round_trip_cl02() {
    let metric = Metric::NonEuclidean(2); // Cl(0,2), D = 2
    let v = pseudo_random_ket(2);
    let psi = HilbertState::<f64>::from_ket(&v, metric).unwrap();
    let back = psi.to_ket().unwrap();
    assert!(max_col_diff(&v, &back) < 1e-12, "to_ket(from_ket(v)) != v");
}

#[test]
// Ignored under Miri: Cl(0,10) has 2^10 = 1024 blades and the D=32 matrix-rep
// round-trip is ~9 s natively -> hours under Miri. The from_ket/to_ket UB path
// is covered under Miri by the small Cl(0,2) case; full check runs in normal CI.
#[cfg_attr(miri, ignore)]
fn test_to_ket_from_ket_round_trip_cl010() {
    let metric = Metric::NonEuclidean(10); // Cl(0,10), D = 32
    let v = pseudo_random_ket(32);
    let psi = HilbertState::<f64>::from_ket(&v, metric).unwrap();
    let back = psi.to_ket().unwrap();
    assert!(
        max_col_diff(&v, &back) < 1e-10,
        "Cl(0,10) round trip drifted: {}",
        max_col_diff(&v, &back)
    );
}

#[test]
fn test_from_ket_to_ket_idempotent_on_mli() {
    // A state built by from_ket lies in the minimal left ideal; the bridge is
    // the identity on it.
    let metric = Metric::NonEuclidean(4); // D = 4
    let v = pseudo_random_ket(4);
    let psi = HilbertState::<f64>::from_ket(&v, metric).unwrap();
    let psi2 = HilbertState::<f64>::from_ket(&psi.to_ket().unwrap(), metric).unwrap();
    let d = psi
        .mv()
        .data()
        .iter()
        .zip(psi2.mv().data())
        .map(|(a, b)| ((a.re - b.re).powi(2) + (a.im - b.im).powi(2)).sqrt())
        .fold(0.0, f64::max);
    assert!(
        d < 1e-12,
        "from_ket∘to_ket not idempotent on the MLI: {}",
        d
    );
}

#[test]
fn test_operator_action_commutes_with_bridge_euclidean() {
    // For a Euclidean metric of dimension at most 3, to_matrix is an algebra homomorphism, so left
    // multiplication intertwines with the bridge:
    // to_ket(g·ψ) == to_matrix(g)·to_ket(ψ).
    let metric = Metric::Euclidean(2);
    let v = pseudo_random_ket(2);
    let psi = HilbertState::<f64>::from_ket(&v, metric).unwrap();

    // An arbitrary multivector g (not in the ideal).
    let g_data: Vec<C> = (0..4)
        .map(|i| Complex::new(0.3 * (i as f64) - 0.5, 0.1 * (i as f64 * i as f64) - 0.2))
        .collect();
    let g = CausalMultiVector::new(g_data, metric).unwrap();

    let lhs = HilbertState::<f64>::from_multivector(g.geometric_product(psi.mv()))
        .to_ket()
        .unwrap();
    let rhs = g
        .to_matrix()
        .unwrap()
        .matmul(&psi.to_ket().unwrap())
        .unwrap();
    assert!(
        max_col_diff(&lhs, &rhs) < 1e-12,
        "bridge does not intertwine the operator action: {}",
        max_col_diff(&lhs, &rhs)
    );
}

/// For a negative signature the bridge is a linear map that does not preserve products. A gate acts
/// by the geometric product, and `to_matrix` returns an error.
#[test]
fn test_negative_signature_has_kets_but_no_operator_matrices() {
    let metric = Metric::NonEuclidean(2);
    let v = pseudo_random_ket(2);
    let psi = HilbertState::<f64>::from_ket(&v, metric).unwrap();

    let mut e0_data = vec![Complex::new(0.0, 0.0); 4];
    e0_data[1] = Complex::new(1.0, 0.0);
    let e0 = CausalMultiVector::new(e0_data, metric).unwrap();
    assert_eq!(
        e0.to_matrix(),
        Err(CausalMultiVectorError::unsupported_matrix_metric(metric))
    );

    // The geometric product acts correctly: applying the generator twice negates the ket.
    let twice = e0.geometric_product(&e0.geometric_product(psi.mv()));
    let ket = HilbertState::<f64>::from_multivector(twice)
        .to_ket()
        .unwrap();
    let negated = CausalTensor::from_slice(
        &v.as_slice().iter().map(|c| -*c).collect::<Vec<_>>(),
        &[2, 1],
    );
    assert!(max_col_diff(&ket, &negated) < 1e-14);
}

/// A null generator has no matrix, so the blades that contain it would be lost.
#[test]
fn test_null_generators_are_rejected() {
    let metric = Metric::PGA(4);
    let expected = CausalMultiVectorError::unsupported_matrix_metric(metric);
    let psi = HilbertState::<f64>::new(vec![Complex::new(1.0, 0.0); 16], metric).unwrap();
    assert_eq!(psi.to_ket().unwrap_err(), expected);
    assert_eq!(
        HilbertState::<f64>::from_ket(&unit_ket(4, 0), metric).unwrap_err(),
        expected
    );
}

#[test]
fn test_density_matrix_from_unit_ket_is_valid_state() {
    // ρ = k·kᴴ for a normalized ket: Hermitian, unit trace, idempotent (purity).
    let metric = Metric::NonEuclidean(4); // D = 4
    let k = unit_ket(4, 1);
    let psi = HilbertState::<f64>::from_ket(&k, metric).unwrap();
    let ket = psi.to_ket().unwrap();

    let rho = ket.matmul(&ket.dagger().unwrap()).unwrap();
    let r = rho.as_slice();
    let d = 4usize;

    // Hermitian
    for i in 0..d {
        for j in 0..d {
            let a = r[i * d + j];
            let b = r[j * d + i];
            assert!((a.re - b.re).abs() < 1e-12 && (a.im + b.im).abs() < 1e-12);
        }
    }
    // Unit trace
    let tr: f64 = (0..d).map(|i| r[i * d + i].re).sum();
    assert!((tr - 1.0).abs() < 1e-12, "trace = {}", tr);
    // Idempotent (rank-1 purity): ρ² = ρ
    let rho2 = rho.matmul(&rho).unwrap();
    for (a, b) in rho2.as_slice().iter().zip(r) {
        assert!((a.re - b.re).abs() < 1e-12 && (a.im - b.im).abs() < 1e-12);
    }
}

#[test]
fn test_odd_metric_rejected() {
    // Cl(3) is odd-dimensional: to_matrix is not a bijection, the bridge errors.
    let data = vec![Complex::new(1.0, 0.0); 8];
    let psi =
        HilbertState::<f64>::new(data, Metric::Euclidean(3)).expect("state construction works");
    assert_eq!(
        psi.to_ket().unwrap_err(),
        CausalMultiVectorError::dimension_mismatch(4, 3)
    );

    let v = unit_ket(2, 0);
    assert_eq!(
        HilbertState::<f64>::from_ket(&v, Metric::Euclidean(3)).unwrap_err(),
        CausalMultiVectorError::dimension_mismatch(4, 3)
    );
}

#[test]
fn test_wrong_ket_shape_rejected() {
    let metric = Metric::NonEuclidean(4); // D = 4
    let too_short = unit_ket(2, 0); // D = 2 column against a D = 4 metric
    assert_eq!(
        HilbertState::<f64>::from_ket(&too_short, metric).unwrap_err(),
        CausalMultiVectorError::data_length_mismatch(4, 2)
    );

    let square = CausalTensor::new(vec![Complex::new(1.0, 0.0); 16], vec![4, 4]).unwrap();
    assert_eq!(
        HilbertState::<f64>::from_ket(&square, metric).unwrap_err(),
        CausalMultiVectorError::data_length_mismatch(4, 16)
    );
}

#[test]
fn test_flat_vector_shape_accepted() {
    // from_ket accepts both [D] and [D, 1].
    let metric = Metric::NonEuclidean(2);
    let flat = CausalTensor::new(
        vec![Complex::new(0.6, 0.0), Complex::new(0.0, 0.8)],
        vec![2],
    )
    .unwrap();
    let psi = HilbertState::<f64>::from_ket(&flat, metric).unwrap();
    let back = psi.to_ket().unwrap();
    assert_eq!(back.shape(), &[2, 1]);
    assert!((back.as_slice()[0].re - 0.6).abs() < 1e-12);
    assert!((back.as_slice()[1].im - 0.8).abs() < 1e-12);
}

/// The bridge is an isometry: the `1/sqrt(D)` gain makes the length of the column equal to the L2
/// norm of the coefficients it is embedded in. The round trip alone holds for any gain.
#[test]
fn test_bridge_preserves_the_norm() {
    for (n, d) in [(0, 1), (2, 2), (4, 4), (6, 8)] {
        let ket = pseudo_random_ket(d);
        let length = ket
            .as_slice()
            .iter()
            .map(|c| c.re * c.re + c.im * c.im)
            .sum::<f64>()
            .sqrt();
        let psi = HilbertState::<f64>::from_ket(&ket, Metric::Euclidean(n)).unwrap();
        assert!(
            (psi.mv().norm_l2() - length).abs() < 1e-14 * length,
            "Cl({n})"
        );
    }
}

/// A matrix of `D² = 2^n` entries is not addressable from the pointer width on, and `D` itself is
/// not from twice that.
#[test]
fn test_unaddressable_dimensions_are_rejected() {
    let bits = usize::BITS as usize;
    for n in [bits, 2 * bits, 2 * bits + 2] {
        let metric = Metric::Euclidean(n);
        let expected = CausalMultiVectorError::dimension_mismatch(n, n);
        let psi = HilbertState::<f64>::new_unchecked(vec![Complex::new(1.0, 0.0)], metric);
        assert_eq!(psi.to_ket().unwrap_err(), expected);
        assert_eq!(
            HilbertState::<f64>::from_ket(&unit_ket(1, 0), metric).unwrap_err(),
            expected
        );
    }
}
