/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{PhysicsErrorEnum, kalman_filter_linear_kernel};
use deep_causality_tensor::CausalTensor;

#[test]
fn test_kalman_filter_linear_kernel_identity() {
    // 1D Kalman filter test with proper 2D tensor shapes for matmul
    // State x = [[10]] (1x1 column vector)
    // P = [[1]] (1x1 covariance matrix)
    // Measurement z = [[12]] (1x1)
    // H = [[1]] (1x1 measurement matrix)
    // R = [[1]] (1x1 measurement noise)

    // All tensors must be 2D for matmul operations
    let x_pred = CausalTensor::new(vec![10.0], vec![1, 1]).unwrap();
    let p_pred = CausalTensor::new(vec![1.0], vec![1, 1]).unwrap();
    let measurement = CausalTensor::new(vec![12.0], vec![1, 1]).unwrap();
    let h = CausalTensor::new(vec![1.0], vec![1, 1]).unwrap(); // Measurement matrix
    let r = CausalTensor::new(vec![1.0], vec![1, 1]).unwrap(); // Measurement noise
    let q = CausalTensor::new(vec![0.0], vec![1, 1]).unwrap(); // Process noise (unused)

    let result = kalman_filter_linear_kernel::<f64>(&x_pred, &p_pred, &measurement, &h, &r, &q);

    assert!(result.is_ok(), "Kalman filter failed: {:?}", result.err());

    let (x_new, p_new) = result.unwrap();

    // Manual Calc:
    // y = z - Hx = 12 - 10 = 2
    // S = HPH' + R = 1*1*1 + 1 = 2
    // K = PH'S^-1 = 1*1*0.5 = 0.5
    // x_new = x + Ky = 10 + 0.5*2 = 11
    // P_new = (I - KH)P = (1 - 0.5*1)*1 = 0.5

    assert!(
        (x_new.data()[0] - 11.0).abs() < 1e-10,
        "Expected new state 11.0, got {:?}",
        x_new.data()[0]
    );
    assert!(
        (p_new.data()[0] - 0.5).abs() < 1e-10,
        "Expected new cov 0.5, got {:?}",
        p_new.data()[0]
    );
}

#[test]
fn test_kalman_filter_singular_error() {
    // Test case where S is non-invertible (S=0).
    // This happens if R=0 and P=0, or specific cancellations.
    // Let P=0, R=0, H=1
    // Then S = 0 + 0 = 0. Inverse should fail.

    let x_pred = CausalTensor::new(vec![10.0], vec![1, 1]).unwrap();
    let p_pred = CausalTensor::new(vec![0.0], vec![1, 1]).unwrap();
    let measurement = CausalTensor::new(vec![12.0], vec![1, 1]).unwrap();
    let h = CausalTensor::new(vec![1.0], vec![1, 1]).unwrap();
    let r = CausalTensor::new(vec![0.0], vec![1, 1]).unwrap(); // Zero noise -> singularity
    let q = CausalTensor::new(vec![0.0], vec![1, 1]).unwrap();

    let result = kalman_filter_linear_kernel::<f64>(&x_pred, &p_pred, &measurement, &h, &r, &q);

    // Attempting to invert singular matrix S should return error
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
}

#[test]
fn test_kalman_filter_innovation_covariance_shape_mismatch() {
    // Line 76: if hph_t.shape() != measurement_noise.shape()
    // hph_t shape depends on H (MxN) and P (NxN). H*P*H^T -> MxM.
    // If we make R have wrong shape, it triggers this.
    // Let H be 1x1, P be 1x1. Then HPH' is 1x1.
    // Set R to 2x2.

    let x_pred = CausalTensor::new(vec![10.0], vec![1, 1]).unwrap();
    let p_pred = CausalTensor::new(vec![1.0], vec![1, 1]).unwrap();
    let measurement = CausalTensor::new(vec![12.0], vec![1, 1]).unwrap();
    let h = CausalTensor::new(vec![1.0], vec![1, 1]).unwrap();
    // R is 2x2, but HPH' is 1x1
    let r = CausalTensor::new(vec![1.0, 0.0, 0.0, 1.0], vec![2, 2]).unwrap();
    let q = CausalTensor::new(vec![0.0], vec![1, 1]).unwrap();

    let result = kalman_filter_linear_kernel::<f64>(&x_pred, &p_pred, &measurement, &h, &r, &q);

    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
    let err = result.unwrap_err();
    match err.0 {
        deep_causality_physics::PhysicsErrorEnum::DimensionMismatch(msg) => {
            assert!(msg.contains("Innovation covariance shape"));
        }
        _ => panic!("Expected DimensionMismatch, got {:?}", err),
    }
}

// `test_kalman_filter_state_update_shape_mismatch` and
// `test_kalman_filter_identity_shape_mismatch` were removed here. Both were named for a late
// shape guard, both conceded in their own comments that the guard cannot be reached, and both
// then asserted a bare `is_err()` satisfied by an unrelated earlier failure.
// `estimation_coverage_tests.rs` proves those two guards unreachable and covers the reachable
// path, so the pair added no discrimination.

#[test]
fn test_master_equation_zero_state_and_empty_history_stays_zero() {
    use deep_causality_physics::Probability;
    use deep_causality_physics::generalized_master_equation_kernel;

    let state = vec![Probability::<f64>::new(0.0).unwrap()];
    let history: Vec<Vec<Probability<f64>>> = vec![];
    let mk: Vec<CausalTensor<f64>> = vec![];

    let out = generalized_master_equation_kernel(&state, &history, None, &mk).unwrap();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].value(), 0.0);
}

#[test]
fn test_master_equation_markov_limit_is_the_transition_matrix_applied_once() {
    use deep_causality_physics::Probability;
    use deep_causality_physics::generalized_master_equation_kernel;

    // P = 0.5, T = 0.8, no memory: result is T P = 0.4.
    let state = vec![Probability::<f64>::new(0.5).unwrap()];
    let history: Vec<Vec<Probability<f64>>> = vec![];
    let mk: Vec<CausalTensor<f64>> = vec![];
    let t = CausalTensor::new(vec![0.8], vec![1, 1]).unwrap();

    let out = generalized_master_equation_kernel(&state, &history, Some(&t), &mk).unwrap();
    assert!(
        (out[0].value() - 0.4).abs() < 1e-10,
        "got {}",
        out[0].value()
    );
}

#[test]
fn test_master_equation_memory_kernel_alone_contributes_its_convolution() {
    use deep_causality_physics::Probability;
    use deep_causality_physics::generalized_master_equation_kernel;

    // History = 0.5, K = 0.1, no transition matrix: result is K * hist = 0.05.
    let state = vec![Probability::<f64>::new(0.0).unwrap()];
    let history = vec![vec![Probability::<f64>::new(0.5).unwrap()]];
    let mk = vec![CausalTensor::new(vec![0.1], vec![1, 1]).unwrap()];

    let out = generalized_master_equation_kernel(&state, &history, None, &mk).unwrap();
    assert!(
        (out[0].value() - 0.05).abs() < 1e-10,
        "got {}",
        out[0].value()
    );
}

#[test]
fn test_master_equation_sums_the_markov_and_memory_contributions() {
    use deep_causality_physics::Probability;
    use deep_causality_physics::generalized_master_equation_kernel;

    // 0.4 from the Markov term and 0.05 from the memory term add to 0.45. The three cases are
    // separate so that a failure in the Markov term cannot hide the memory term.
    let state = vec![Probability::<f64>::new(0.5).unwrap()];
    let history = vec![vec![Probability::<f64>::new(0.5).unwrap()]];
    let mk = vec![CausalTensor::new(vec![0.1], vec![1, 1]).unwrap()];
    let t = CausalTensor::new(vec![0.8], vec![1, 1]).unwrap();

    let out = generalized_master_equation_kernel(&state, &history, Some(&t), &mk).unwrap();
    assert!(
        (out[0].value() - 0.45).abs() < 1e-10,
        "got {}",
        out[0].value()
    );
}

#[test]
fn test_master_equation_rejects_a_history_shorter_than_the_memory_kernel() {
    use deep_causality_physics::Probability;
    use deep_causality_physics::generalized_master_equation_kernel;

    let state = vec![Probability::<f64>::new(0.5).unwrap()];
    let history: Vec<Vec<Probability<f64>>> = vec![];
    let mk = vec![CausalTensor::new(vec![0.1], vec![1, 1]).unwrap()];

    assert!(
        matches!(
            generalized_master_equation_kernel(&state, &history, None, &mk)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_master_equation_rejects_a_history_entry_of_the_wrong_dimension() {
    use deep_causality_physics::Probability;
    use deep_causality_physics::generalized_master_equation_kernel;

    let state = vec![Probability::<f64>::new(0.5).unwrap()];
    let history = vec![vec![
        Probability::<f64>::new(0.5).unwrap(),
        Probability::<f64>::new(0.5).unwrap(),
    ]];
    let mk = vec![CausalTensor::new(vec![0.1], vec![1, 1]).unwrap()];

    assert!(
        matches!(
            generalized_master_equation_kernel(&state, &history, None, &mk)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

/// Checks `actual` against `expected` element by element, in row-major order.
fn assert_elements(actual: &CausalTensor<f64>, expected: &[f64]) {
    assert_eq!(actual.as_slice().len(), expected.len());
    for (i, (a, e)) in actual.as_slice().iter().zip(expected).enumerate() {
        assert!((a - e).abs() < 1e-14, "element {i}: {a}, expected {e}");
    }
}

#[test]
fn test_kalman_update_with_a_correlated_state_and_one_measurement() {
    // P = [[2, 1], [1, 3]], H = [1, 1], R = 1: S = 8, K = [3, 4]/8, y = 5 - 3 = 2.
    let x = CausalTensor::new(vec![1.0, 2.0], vec![2, 1]).unwrap();
    let p = CausalTensor::new(vec![2.0, 1.0, 1.0, 3.0], vec![2, 2]).unwrap();
    let z = CausalTensor::new(vec![5.0], vec![1, 1]).unwrap();
    let h = CausalTensor::new(vec![1.0, 1.0], vec![1, 2]).unwrap();
    let r = CausalTensor::new(vec![1.0], vec![1, 1]).unwrap();
    let q = CausalTensor::new(vec![0.0; 4], vec![2, 2]).unwrap();

    let (x_new, p_new) = kalman_filter_linear_kernel(&x, &p, &z, &h, &r, &q).unwrap();
    assert_elements(&x_new, &[1.75, 3.0]);
    assert_elements(&p_new, &[0.875, -0.5, -0.5, 1.0]);
}

#[test]
fn test_kalman_update_equals_the_information_form() {
    // The information form adds inverses instead of forming a gain:
    //   P_new^-1 = P^-1 + H^T R^-1 H,   P_new^-1 x_new = P^-1 x + H^T R^-1 z.
    // P = [[2, 1], [1, 1]], H = [[1, 0], [1, 1]], R = diag(1, 1/2) gives P_new^-1 = [[4, 1], [1, 4]]
    // and a right-hand side of [0, 1] for x = [1, 2], z = [3, -1].
    let x = CausalTensor::new(vec![1.0, 2.0], vec![2, 1]).unwrap();
    let p = CausalTensor::new(vec![2.0, 1.0, 1.0, 1.0], vec![2, 2]).unwrap();
    let z = CausalTensor::new(vec![3.0, -1.0], vec![2, 1]).unwrap();
    let h = CausalTensor::new(vec![1.0, 0.0, 1.0, 1.0], vec![2, 2]).unwrap();
    let r = CausalTensor::new(vec![1.0, 0.0, 0.0, 0.5], vec![2, 2]).unwrap();
    let q = CausalTensor::new(vec![0.0; 4], vec![2, 2]).unwrap();

    let (x_new, p_new) = kalman_filter_linear_kernel(&x, &p, &z, &h, &r, &q).unwrap();
    assert_elements(&x_new, &[-1.0 / 15.0, 4.0 / 15.0]);
    assert_elements(&p_new, &[4.0 / 15.0, -1.0 / 15.0, -1.0 / 15.0, 4.0 / 15.0]);
}

fn probabilities(values: &[f64]) -> Vec<deep_causality_physics::Probability<f64>> {
    values
        .iter()
        .map(|&v| deep_causality_physics::Probability::new(v).unwrap())
        .collect()
}

#[test]
fn test_master_equation_pairs_each_kernel_with_its_own_history_entry() {
    use deep_causality_physics::generalized_master_equation_kernel;
    // T P = [0.16, 0.18], K0 H0 = [0.06, 0.03], K1 H1 = [0.05, 0.11]. Every operator is asymmetric.
    let state = probabilities(&[0.2, 0.6]);
    let history = [probabilities(&[0.4, 0.1]), probabilities(&[0.3, 0.5])];
    let t = CausalTensor::new(vec![0.5, 0.1, 0.3, 0.2], vec![2, 2]).unwrap();
    let kernels = [
        CausalTensor::new(vec![0.1, 0.2, 0.0, 0.3], vec![2, 2]).unwrap(),
        CausalTensor::new(vec![0.0, 0.1, 0.2, 0.1], vec![2, 2]).unwrap(),
    ];
    let out = generalized_master_equation_kernel(&state, &history, Some(&t), &kernels).unwrap();
    for (got, want) in out.iter().zip([0.27, 0.32]) {
        assert!((got.value() - want).abs() < 1e-15, "got {}", got.value());
    }
}

#[test]
fn test_master_equation_clamps_to_the_unit_interval() {
    use deep_causality_physics::generalized_master_equation_kernel;
    let state = probabilities(&[0.5, 0.5]);
    let t = CausalTensor::new(vec![-1.0, 0.0, 0.0, 3.0], vec![2, 2]).unwrap();
    let out = generalized_master_equation_kernel(&state, &[], Some(&t), &[]).unwrap();
    assert_eq!((out[0].value(), out[1].value()), (0.0, 1.0));
}

#[test]
fn test_master_equation_rejects_operators_that_are_not_n_by_n() {
    use deep_causality_physics::generalized_master_equation_kernel;
    let state = probabilities(&[0.5, 0.5]);
    let history = [probabilities(&[0.5, 0.5])];
    for shape in [vec![1, 2], vec![3, 2], vec![2, 1], vec![4]] {
        let len = shape.iter().product();
        let bad = CausalTensor::new(vec![0.1; len], shape.clone()).unwrap();
        for result in [
            generalized_master_equation_kernel(&state, &[], Some(&bad), &[]),
            generalized_master_equation_kernel(&state, &history, None, std::slice::from_ref(&bad)),
        ] {
            assert!(
                matches!(
                    result.unwrap_err().0,
                    PhysicsErrorEnum::DimensionMismatch { .. }
                ),
                "shape {shape:?}"
            );
        }
    }
}

#[test]
fn test_master_equation_rejects_a_non_finite_result() {
    use deep_causality_physics::generalized_master_equation_kernel;
    let state = probabilities(&[0.5]);
    for bad in [f64::NAN, f64::INFINITY] {
        let t = CausalTensor::new(vec![bad], vec![1, 1]).unwrap();
        let err = generalized_master_equation_kernel(&state, &[], Some(&t), &[]).unwrap_err();
        assert!(matches!(
            err.0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ));
    }
}

#[test]
fn test_master_equation_rejects_non_finite_input() {
    use deep_causality_physics::{Probability, generalized_master_equation_kernel};
    let zero = CausalTensor::new(vec![0.0], vec![1, 1]).unwrap();
    for bad in [f64::NAN, f64::INFINITY] {
        let bad_state = [Probability::new_unchecked(bad)];
        let bad_operator = CausalTensor::new(vec![bad], vec![1, 1]).unwrap();
        let state = probabilities(&[0.5]);
        for result in [
            // Without an operator the result does not depend on the state.
            generalized_master_equation_kernel(&bad_state, &[], None, &[]),
            generalized_master_equation_kernel(&bad_state, &[], Some(&zero), &[]),
            generalized_master_equation_kernel(
                &state,
                &[bad_state.to_vec()],
                None,
                std::slice::from_ref(&zero),
            ),
            generalized_master_equation_kernel(
                &state,
                &[probabilities(&[0.0])],
                None,
                std::slice::from_ref(&bad_operator),
            ),
        ] {
            assert!(matches!(
                result.unwrap_err().0,
                PhysicsErrorEnum::NumericalInstability { .. }
            ));
        }
    }
}

#[test]
fn test_kalman_filter_refuses_an_innovation_covariance_that_overflows() {
    // H P Hᵀ = 1e400 is infinite. Its inverse is zero, which would leave the prediction unchanged.
    let scalar = |x: f64| CausalTensor::new(vec![x], vec![1, 1]).unwrap();
    let [x, p, z, h, r] = [10.0, 1.0, 12.0, 1e200, 1.0].map(scalar);
    let result = kalman_filter_linear_kernel(&x, &p, &z, &h, &r, &scalar(0.0));
    assert!(matches!(
        &result.unwrap_err().0,
        PhysicsErrorEnum::NumericalInstability(m) if m.contains("innovation covariance")
    ));
}

#[test]
fn test_kalman_filter_rejects_non_finite_values() {
    let scalar = |x: f64| CausalTensor::new(vec![x], vec![1, 1]).unwrap();
    let update = |a: [f64; 5]| {
        let [x, p, z, h, r] = a.map(scalar);
        kalman_filter_linear_kernel(&x, &p, &z, &h, &r, &scalar(0.0))
    };
    let good = [10.0, 1.0, 12.0, 1.0, 1.0];
    assert!(update(good).is_ok());
    for bad in [f64::NAN, f64::INFINITY] {
        for i in 0..good.len() {
            let mut args = good;
            args[i] = bad;
            assert!(
                matches!(
                    update(args).unwrap_err().0,
                    PhysicsErrorEnum::NumericalInstability { .. }
                ),
                "argument {i} = {bad}"
            );
        }
    }
    // The innovation -1e308 - 1e308 overflows.
    assert!(matches!(
        update([1e308, 1.0, -1e308, 1.0, 1.0]).unwrap_err().0,
        PhysicsErrorEnum::NumericalInstability { .. }
    ));
}
