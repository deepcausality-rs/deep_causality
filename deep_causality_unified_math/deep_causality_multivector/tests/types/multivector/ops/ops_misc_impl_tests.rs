/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_multivector::{CausalMultiVector, CausalMultiVectorError, Metric, MultiVector};

/// Coefficients `1, 2, 3, ...`: non-zero and distinct on every blade.
fn ramp(metric: Metric) -> CausalMultiVector<f64> {
    let data = (1..=1_u32 << metric.dimension()).map(f64::from).collect();
    CausalMultiVector::new(data, metric).unwrap()
}

#[test]
fn test_grade_projection() {
    let m = Metric::Euclidean(2);
    let v = CausalMultiVector::new(vec![1.0, 2.0, 3.0, 4.0], m).unwrap();
    // 1 (gr0) + 2e1 (gr1) + 3e2 (gr1) + 4e12 (gr2)

    let g0 = v.grade_projection(0);
    assert_eq!(g0.data()[0], 1.0);
    assert_eq!(g0.data()[1], 0.0);

    let g1 = v.grade_projection(1);
    assert_eq!(g1.data()[1], 2.0);
    assert_eq!(g1.data()[2], 3.0);
    assert_eq!(g1.data()[0], 0.0);
}

#[test]
fn test_reversion() {
    let m = Metric::Euclidean(2);
    // A = 1 + 2e1 + 3e2 + 4e12
    // ~A = 1 + 2e1 + 3e2 - 4e12 (bivectors reverse sign)
    let v = CausalMultiVector::new(vec![1.0, 2.0, 3.0, 4.0], m).unwrap();
    let rev = v.reversion();
    assert_eq!(rev.data(), &vec![1.0, 2.0, 3.0, -4.0]);
}

#[test]
fn test_squared_magnitude() {
    let m = Metric::Euclidean(2);
    // e1 -> mag^2 = 1
    let e1 = CausalMultiVector::new(vec![0.0, 1.0, 0.0, 0.0], m).unwrap();
    assert_eq!(e1.squared_magnitude(), 1.0);

    // e1 + e2 -> (e1+e2)(e1+e2) = 1 + e1e2 + e2e1 + 1 = 2
    let v = CausalMultiVector::new(vec![0.0, 1.0, 1.0, 0.0], m).unwrap();
    assert_eq!(v.squared_magnitude(), 2.0);
}

#[test]
fn test_inverse() {
    let m = Metric::Euclidean(2);
    // e1^-1 = e1 (since e1^2 = 1)
    let e1 = CausalMultiVector::new(vec![0.0, 1.0, 0.0, 0.0], m).unwrap();
    let inv = e1.inverse().unwrap();
    assert_eq!(inv.data(), e1.data());

    // Zero vector -> error
    let zero = CausalMultiVector::scalar(0.0, m);
    assert_eq!(
        zero.inverse().unwrap_err(),
        CausalMultiVectorError::zero_magnitude()
    );
}

/// `A* = A I^-1`, so multiplying by the pseudoscalar undoes the dual.
#[test]
fn test_dual_is_undone_by_the_pseudoscalar() {
    for m in [
        Metric::Euclidean(1),
        Metric::Euclidean(2),
        Metric::Euclidean(3),
        Metric::NonEuclidean(3),
        Metric::Minkowski(4),
        Metric::Lorentzian(5),
    ] {
        let a = ramp(m);
        let dual = a.dual().unwrap();
        assert_ne!(dual, a, "{m:?}");
        assert_eq!(
            dual.geometric_product(&CausalMultiVector::pseudoscalar(m)),
            a,
            "{m:?}"
        );
    }
}

/// In Cl(3) the dual of a bivector `a ^ b` is the cross product `a x b`.
#[test]
fn test_dual_of_a_wedge_is_the_cross_product_in_three_dimensions() {
    let m = Metric::Euclidean(3);
    let vector = |x: f64, y: f64, z: f64| {
        CausalMultiVector::new(vec![0.0, x, y, 0.0, z, 0.0, 0.0, 0.0], m).unwrap()
    };
    let wedge = vector(1.0, 2.0, 3.0).outer_product(&vector(-4.0, 5.0, 7.0));
    // (2*7 - 3*5, 3*(-4) - 1*7, 1*5 - 2*(-4))
    assert_eq!(wedge.dual().unwrap(), vector(-1.0, -19.0, 13.0));
}

/// The pseudoscalar of a degenerate algebra squares to zero and has no inverse.
#[test]
fn test_dual_in_a_degenerate_metric_is_an_error() {
    assert_eq!(
        ramp(Metric::PGA(4)).dual().unwrap_err(),
        CausalMultiVectorError::zero_magnitude()
    );
}

#[test]
fn test_basis_shift_no_shift() {
    let m = Metric::Euclidean(2);
    let v = CausalMultiVector::new(vec![1.0, 2.0, 3.0, 4.0], m).unwrap();
    let shifted = v.basis_shift(0);
    assert_eq!(shifted.data(), &vec![1.0, 2.0, 3.0, 4.0]);
}

#[test]
fn test_basis_shift_with_shift() {
    let m = Metric::Euclidean(2);
    let v = CausalMultiVector::new(vec![1.0, 2.0, 3.0, 4.0], m).unwrap();
    // Shift by 1: [1, 2, 3, 4] -> [2, 3, 4, 1]
    let shifted = v.basis_shift(1);
    assert_eq!(shifted.data(), &vec![2.0, 3.0, 4.0, 1.0]);

    // Shift by 2: [1, 2, 3, 4] -> [3, 4, 1, 2]
    let shifted = v.basis_shift(2);
    assert_eq!(shifted.data(), &vec![3.0, 4.0, 1.0, 2.0]);
}

#[test]
fn test_basis_shift_wrap_around() {
    let m = Metric::Euclidean(2);
    let v = CausalMultiVector::new(vec![1.0, 2.0, 3.0, 4.0], m).unwrap();
    // Shift by 4 (length of vector): [1, 2, 3, 4] -> [1, 2, 3, 4]
    let shifted = v.basis_shift(4);
    assert_eq!(shifted.data(), &vec![1.0, 2.0, 3.0, 4.0]);

    // Shift by 5: same as shift by 1
    let shifted = v.basis_shift(5);
    assert_eq!(shifted.data(), &vec![2.0, 3.0, 4.0, 1.0]);
}

/// The projections keep exactly the blades of one grade, add up to the multivector, and vanish
/// above the dimension.
#[test]
fn test_grade_projections_partition_the_multivector() {
    let m = Metric::Minkowski(5);
    let a = ramp(m);
    let mut sum = CausalMultiVector::zero(m);
    for (k, blades) in [1, 5, 10, 10, 5, 1].into_iter().enumerate() {
        let part = a.grade_projection(k as u32);
        let kept = part.data().iter().filter(|x| **x != 0.0).count();
        assert_eq!(kept, blades, "grade {k}");
        assert_eq!(part.grade_projection(k as u32), part, "grade {k}");
        sum += part;
    }
    assert_eq!(sum, a);
    assert_eq!(a.grade_projection(6), CausalMultiVector::zero(m));
}

/// Reversion scales grade `k` by `+ + - - + + -` for `k = 0..=6`.
#[test]
fn test_reversion_signs_by_grade() {
    let m = Metric::NonEuclidean(6);
    let a = ramp(m);
    let reversed = a.reversion();
    for (k, sign) in [1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0]
        .into_iter()
        .enumerate()
    {
        assert_eq!(
            reversed.grade_projection(k as u32),
            a.grade_projection(k as u32) * sign,
            "grade {k}"
        );
    }
    assert_eq!(reversed.reversion(), a);
}

/// `<A ~A>_0 = sum of a_I² times the squares of the generators in I`.
#[test]
fn test_squared_magnitude_weights_each_blade_by_its_signature() {
    // Coefficients 1..=8 on 1, e0, e1, e01, e2, e02, e12, e012.
    // Euclidean: the sum of the squares 1..=64 is 204.
    assert_eq!(ramp(Metric::Euclidean(3)).squared_magnitude(), 204.0);
    // All negative: odd grades (4, 9, 25, 64) are subtracted: 204 - 2 * 102.
    assert_eq!(ramp(Metric::NonEuclidean(3)).squared_magnitude(), 0.0);
    // (+ - -): 1 + 4 - 9 - 16 - 25 - 36 + 49 + 64
    assert_eq!(ramp(Metric::Minkowski(3)).squared_magnitude(), 32.0);
    // (- + +): 1 - 4 + 9 - 16 + 25 - 36 + 49 - 64
    assert_eq!(ramp(Metric::Lorentzian(3)).squared_magnitude(), -36.0);
    // (0 + +): 1 + 9 + 25 + 49
    assert_eq!(ramp(Metric::PGA(3)).squared_magnitude(), 84.0);
}
