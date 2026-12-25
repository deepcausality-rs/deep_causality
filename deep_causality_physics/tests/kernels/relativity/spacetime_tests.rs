/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_multivector::{CausalMultiVector, Metric};
use deep_causality_physics::{
    PhysicsErrorEnum, chronometric_volume_kernel, spacetime_interval_kernel,
    time_dilation_angle_kernel,
};

/// A Minkowski (+---) vector. Blades are bitmask-indexed, so the axes sit at 1, 2, 4 and 8.
fn vector(t: f64, x: f64, y: f64, z: f64) -> CausalMultiVector<f64> {
    let mut data = vec![0.0; 16];
    (data[1], data[2], data[4], data[8]) = (t, x, y, z);
    CausalMultiVector::new(data, Metric::Minkowski(4)).unwrap()
}

/// The unit timelike vector with rapidity `eta` along the x axis.
fn observer(eta: f64) -> CausalMultiVector<f64> {
    vector(eta.cosh(), eta.sinh(), 0.0, 0.0)
}

// =============================================================================
// spacetime_interval_kernel Tests
// =============================================================================

#[test]
fn test_spacetime_interval_is_time_squared_minus_length_squared() {
    let interval = |v| spacetime_interval_kernel(&v, &Metric::Minkowski(4)).unwrap();
    // 36 - (4 + 9 + 1) = 22.
    assert_eq!(interval(vector(6.0, 2.0, 3.0, 1.0)), 22.0);
    // A light ray: 9 = 1 + 4 + 4.
    assert_eq!(interval(vector(3.0, 1.0, 2.0, 2.0)), 0.0);
}

#[test]
fn test_spacetime_interval_is_invariant_under_a_boost() {
    let (t, x, y, z) = (6.0, 2.0, 3.0, 1.0);
    // β = 0.6, γ = 1.25.
    let (g, gb) = (1.25, 0.75);
    let boosted = vector(g * t - gb * x, g * x - gb * t, y, z);
    let s2 = spacetime_interval_kernel(&boosted, &Metric::Minkowski(4)).unwrap();
    assert!((s2 - 22.0).abs() < 1e-13, "got {s2}");
}

#[test]
fn test_spacetime_interval_kernel_metric_mismatch() {
    let mv = CausalMultiVector::new(
        vec![0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let metric = Metric::Minkowski(4);

    let result = spacetime_interval_kernel(&mv, &metric);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::MetricSingularity { .. }
        ),
        "expected a MetricSingularity refusal"
    );
}

// =============================================================================
// time_dilation_angle_kernel Tests
// =============================================================================

#[test]
fn test_time_dilation_angle_of_a_boost_is_its_rapidity() {
    // β = 0.6 has γ = 1.25 and rapidity artanh(0.6) = ln 2, whatever the lengths of the vectors.
    let eta = time_dilation_angle_kernel(&vector(2.0, 0.0, 0.0, 0.0), &vector(5.0, 0.0, 3.0, 0.0))
        .unwrap();
    assert!((eta.value() - std::f64::consts::LN_2).abs() < 1e-15);
}

#[test]
fn test_rapidities_along_one_axis_add() {
    let angle = |a: f64, b: f64| {
        time_dilation_angle_kernel(&observer(a), &observer(b))
            .unwrap()
            .value()
    };
    assert!((angle(-0.4, 0.3) - 0.7).abs() < 1e-14);
    assert!((angle(0.3, 1.5) - 1.2).abs() < 1e-14);
    assert!((angle(-0.4, 1.5) - angle(-0.4, 0.3) - angle(0.3, 1.5)).abs() < 1e-14);
}

#[test]
fn test_grade_test_is_relative_to_the_vector_lengths() {
    // t2 has a bivector part as large as its vector part. Scaling both inputs down must not make
    // the non-scalar part of the inner product negligible.
    for scale in [1.0, 1e-6] {
        let t1 = vector(scale, 0.0, 0.0, 0.0);
        let mut data = vector(2.0 * scale, 0.0, 0.0, 0.0).data().clone();
        data[3] = scale; // e0 ∧ e1
        let t2 = CausalMultiVector::new(data, Metric::Minkowski(4)).unwrap();
        let err = time_dilation_angle_kernel(&t1, &t2).unwrap_err();
        assert!(
            matches!(err.0, PhysicsErrorEnum::PhysicalInvariantBroken(_)),
            "scale {scale}: {err}"
        );
    }
}

#[test]
fn test_time_dilation_angle_zero_magnitude_error() {
    let t1 = CausalMultiVector::new(
        vec![
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        Metric::Minkowski(4),
    )
    .unwrap();
    let t2 = CausalMultiVector::new(
        vec![
            0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        Metric::Minkowski(4),
    )
    .unwrap();

    let result = time_dilation_angle_kernel(&t1, &t2);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::CausalityViolation { .. }
        ),
        "expected a CausalityViolation refusal"
    );
}

#[test]
fn test_time_dilation_angle_metric_mismatch() {
    let t1 = CausalMultiVector::new(vec![0.0; 16], Metric::Minkowski(4)).unwrap();
    let t2 = CausalMultiVector::new(vec![0.0; 8], Metric::Euclidean(3)).unwrap();
    let result = time_dilation_angle_kernel(&t1, &t2);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::MetricSingularity { .. }
        ),
        "expected a MetricSingularity refusal"
    );
}

#[test]
fn test_time_dilation_angle_not_minkowski() {
    let t1 = CausalMultiVector::new(vec![1.0, 0.0, 0.0, 0.0], Metric::Euclidean(2)).unwrap();
    let t2 = CausalMultiVector::new(vec![1.0, 0.0, 0.0, 0.0], Metric::Euclidean(2)).unwrap();
    let result = time_dilation_angle_kernel(&t1, &t2);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::MetricSingularity { .. }
        ),
        "expected a MetricSingularity refusal"
    );
}

#[test]
fn test_time_dilation_angle_causality_violation() {
    // Test CausalityViolation where gamma < 1.0.
    // This occurs if vectors are in opposite light cones (one future, one past),
    // resulting in negative dot product for timelike vectors in (+---) metric.
    // Or if they are spacelike separated in a way that violates assumptions.

    // Two timelike vectors pointing into opposite light cones: slot 1 carries +1 in one and -1
    // in the other, so their Minkowski product is negative and gamma falls below 1.
    let mut data1 = vec![0.0; 16];
    data1[1] = 1.0;
    let t1 = CausalMultiVector::new(data1, Metric::Minkowski(4)).unwrap();

    // t2: [..., -1.0, ...] (Opposite direction)
    let mut data2 = vec![0.0; 16];
    data2[1] = -1.0;
    let t2 = CausalMultiVector::new(data2, Metric::Minkowski(4)).unwrap();

    let result = time_dilation_angle_kernel(&t1, &t2);

    // dot = -1. mag1 = 1. mag2 = 1. gamma = -1.
    // -1 < 1.0 -> Error.
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::CausalityViolation { .. }
        ),
        "expected a CausalityViolation refusal"
    );
    let err = result.unwrap_err();
    match err.0 {
        deep_causality_physics::PhysicsErrorEnum::CausalityViolation(msg) => {
            assert!(msg.contains("Invalid Lorentz factor"));
        }
        _ => panic!("Expected CausalityViolation, got {:?}", err),
    }
}

// =============================================================================
// chronometric_volume_kernel Tests
// =============================================================================

#[test]
fn test_chronometric_volume_is_the_determinant_on_its_blade() {
    // In the t, x, y subspace a ∧ b ∧ c = det[a, b, c] e0 ∧ e1 ∧ e2, and that blade is index 7.
    // det [[1, 2, 0], [0, 1, 3], [2, 0, 1]] = 1*(1 - 0) - 2*(0 - 6) = 13.
    let (a, b, c) = (
        vector(1.0, 2.0, 0.0, 0.0),
        vector(0.0, 1.0, 3.0, 0.0),
        vector(2.0, 0.0, 1.0, 0.0),
    );
    let volume = chronometric_volume_kernel(&a, &b, &c).unwrap();
    for (i, v) in volume.0.data().iter().enumerate() {
        assert_eq!(*v, if i == 7 { 13.0 } else { 0.0 }, "blade {i}");
    }
    let swapped = chronometric_volume_kernel(&b, &a, &c).unwrap();
    assert_eq!(swapped.0.data()[7], -13.0);
}

#[test]
fn test_chronometric_volume_kernel_metric_mismatch() {
    let a = CausalMultiVector::new(vec![0.0; 16], Metric::Minkowski(4)).unwrap();
    let b = CausalMultiVector::new(vec![0.0; 16], Metric::Minkowski(4)).unwrap();
    let c = CausalMultiVector::new(vec![0.0; 8], Metric::Euclidean(3)).unwrap();
    let result = chronometric_volume_kernel(&a, &b, &c);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::MetricSingularity { .. }
        ),
        "expected a MetricSingularity refusal"
    );
}

// =============================================================================
// generate_schwarzschild_metric Tests
// =============================================================================

#[test]
fn test_schwarzschild_metric_success() {
    let result = deep_causality_physics::generate_schwarzschild_metric(-0.5, 2.0, 10.0, 5.0);
    assert!(result.is_ok());

    let metric = result.unwrap();
    let shape = metric.shape();
    assert_eq!(shape, vec![4, 4]);

    let data = metric.data();
    // Check diagonal elements
    // Index 0 (0,0) = g_00 = -0.5
    assert!((data[0] - (-0.5f64)).abs() < 1e-9);
    // Index 5 (1,1) = g_11 = 2.0
    assert!((data[5] - 2.0).abs() < 1e-9);
    // Index 10 (2,2) = g_22 = 10.0
    assert!((data[10] - 10.0).abs() < 1e-9);
    // Index 15 (3,3) = g_33 = 5.0
    assert!((data[15] - 5.0).abs() < 1e-9);

    // Check off-diagonal (e.g., index 1)
    assert_eq!(data[1], 0.0);
}

#[test]
fn test_schwarzschild_metric_rejects_non_finite_components() {
    for slot in 0..4 {
        for bad in [f64::NAN, f64::NEG_INFINITY] {
            let mut g = [-0.5, 2.0, 10.0, 5.0];
            g[slot] = bad;
            let err = deep_causality_physics::generate_schwarzschild_metric(g[0], g[1], g[2], g[3])
                .unwrap_err();
            assert!(matches!(err.0, PhysicsErrorEnum::NumericalInstability(_)));
        }
    }
}

#[test]
fn test_schwarzschild_metric_values_check() {
    // Ensure that inputs are exactly propagated
    let result =
        deep_causality_physics::generate_schwarzschild_metric(-1.0 + 1e-10, 1.0, 1.0, 1.0).unwrap();
    let val = result.data()[0];
    assert!((val - (-1.0 + 1e-10f64)).abs() < 1e-15);
}

// =============================================================================
// parallel_transport_kernel Tests
// =============================================================================

use deep_causality_physics::{parallel_transport_kernel, proper_time_kernel};
use deep_causality_tensor::{CausalTensor, Tensor};

#[test]
fn test_parallel_transport_flat_space() {
    // In flat space (Γ = 0), parallel transport preserves the vector
    let initial_vector = vec![1.0, 0.0, 0.0, 0.0];
    let path = vec![
        vec![0.0, 0.0, 0.0, 0.0],
        vec![1.0, 0.0, 0.0, 0.0],
        vec![2.0, 0.0, 0.0, 0.0],
    ];
    let christoffel = CausalTensor::new(vec![0.0; 64], vec![4, 4, 4]).unwrap();

    let result = parallel_transport_kernel(&initial_vector, &path, &christoffel);
    assert!(result.is_ok());

    let final_vector = result.unwrap();
    assert!((final_vector[0] - 1.0f64).abs() < 1e-10);
    assert!((final_vector[1] - 0.0f64).abs() < 1e-10);
}

// The transport tests above all set Gamma = 0, where `dv = -Gamma dx v` vanishes identically and
// transport is the identity for any implementation. The three below give it a real connection.

#[test]
fn test_parallel_transport_against_hand_computed_schwarzschild_components() {
    // The connection comes from `schwarzschild_christoffel_at`, whose components are checked
    // against their closed forms in theories/general_relativity/metrics_tests.rs. At M = 1,
    // r = 10: f = 0.8, f' = 0.02, so Gamma^t_{rt} = f'/(2f) = 0.0125 and
    // Gamma^r_{rr} = -f'/(2f) = -0.0125.
    //
    // A single radial step dx = (0, h, 0, 0) contracts against exactly one of them at a time,
    // so the expected answer is one product rather than a sum:
    //   v = (1,0,0,0):  dv^t = -Gamma^t_{rt} h v^t = -0.0125 h
    //   v = (0,1,0,0):  dv^r = -Gamma^r_{rr} h v^r = +0.0125 h
    use deep_causality_physics::theories::general_relativity::schwarzschild_christoffel_at;

    let christoffel = schwarzschild_christoffel_at(1.0_f64, 10.0).expect("a valid connection");
    let h = 1.0e-3_f64;
    let path = vec![vec![0.0, 10.0, 0.0, 0.0], vec![0.0, 10.0 + h, 0.0, 0.0]];

    let timelike = parallel_transport_kernel(&[1.0, 0.0, 0.0, 0.0], &path, &christoffel).unwrap();
    assert!(
        (timelike[0] - (1.0 - 0.0125 * h)).abs() < 1e-15,
        "v^t = {}, expected {}",
        timelike[0],
        1.0 - 0.0125 * h
    );
    for (mu, component) in timelike.iter().enumerate().skip(1) {
        assert!(component.abs() < 1e-15, "v^{mu} = {component}");
    }

    let radial = parallel_transport_kernel(&[0.0, 1.0, 0.0, 0.0], &path, &christoffel).unwrap();
    assert!(
        (radial[1] - (1.0 + 0.0125 * h)).abs() < 1e-15,
        "v^r = {}, expected {}",
        radial[1],
        1.0 + 0.0125 * h
    );
    assert!(radial[0].abs() < 1e-15, "v^t = {}", radial[0]);
}

#[test]
fn test_parallel_transport_pins_the_lower_index_order() {
    // A real Christoffel symbol is symmetric in its lower indices, so a Schwarzschild fixture
    // cannot tell `Gamma^mu_{nu rho}` from `Gamma^mu_{rho nu}`. The kernel accepts any rank-3
    // tensor, so an asymmetric one settles it.
    //
    // Gamma^0_{1 0} = 1 and nothing else. With dx = (0, 1) and v = (1, 0):
    //   dv^0 = -Gamma^0_{1 0} dx^1 v^0 = -1   =>  v_new = (0, 0)
    // Reading the lower indices the other way round picks up Gamma^0_{0 1} = 0 and leaves
    // v_new = (1, 0).
    let mut gamma = vec![0.0f64; 8]; // [2, 2, 2]; index mu*4 + nu*2 + rho
    gamma[2] = 1.0; // mu = 0, nu = 1, rho = 0 -> 0*4 + 1*2 + 0
    let christoffel = CausalTensor::new(gamma, vec![2, 2, 2]).unwrap();
    let path = vec![vec![0.0, 0.0], vec![0.0, 1.0]];

    let v = parallel_transport_kernel(&[1.0, 0.0], &path, &christoffel).unwrap();
    assert!((v[0] - 0.0).abs() < 1e-15, "v^0 = {}", v[0]);
    assert!((v[1] - 0.0).abs() < 1e-15, "v^1 = {}", v[1]);
}

#[test]
fn test_parallel_transport_is_linear_in_the_initial_vector() {
    // `dv = -Gamma dx v` is linear in v, so transporting k*v must give k times the transport of
    // v. Holds for any connection and needs no oracle.
    use deep_causality_physics::theories::general_relativity::schwarzschild_christoffel_at;

    let christoffel = schwarzschild_christoffel_at(1.0_f64, 10.0).expect("a valid connection");
    let path = vec![
        vec![0.0, 10.0, 0.0, 0.0],
        vec![0.1, 10.5, 0.0, 0.0],
        vec![0.2, 11.0, 0.3, 0.0],
    ];
    let v0 = [1.0_f64, 0.5, -0.25, 2.0];

    let base = parallel_transport_kernel(&v0, &path, &christoffel).unwrap();
    for k in [0.5_f64, 2.0, -3.0] {
        let scaled_v0: Vec<f64> = v0.iter().map(|x| x * k).collect();
        let scaled = parallel_transport_kernel(&scaled_v0, &path, &christoffel).unwrap();
        for mu in 0..4 {
            assert!(
                (scaled[mu] - k * base[mu]).abs() < 1e-12,
                "k = {k}, component {mu}: {} vs {}",
                scaled[mu],
                k * base[mu]
            );
        }
    }
}

#[test]
fn test_parallel_transport_short_path_error() {
    // Path with only 1 point should error
    let initial_vector = vec![1.0, 0.0];
    let path = vec![vec![0.0, 0.0]];
    let christoffel = CausalTensor::new(vec![0.0; 8], vec![2, 2, 2]).unwrap();

    let result = parallel_transport_kernel(&initial_vector, &path, &christoffel);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_parallel_transport_dimension_mismatch() {
    let initial_vector = vec![1.0, 0.0, 0.0]; // 3D
    let path = vec![vec![0.0, 0.0], vec![1.0, 0.0]]; // 2D path points
    let christoffel = CausalTensor::new(vec![0.0; 27], vec![3, 3, 3]).unwrap();

    let result = parallel_transport_kernel(&initial_vector, &path, &christoffel);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_parallel_transport_wrong_christoffel_rank() {
    let initial_vector = vec![1.0, 0.0];
    let path = vec![vec![0.0, 0.0], vec![1.0, 0.0]];
    let christoffel = CausalTensor::new(vec![0.0; 4], vec![2, 2]).unwrap(); // Rank 2

    let result = parallel_transport_kernel(&initial_vector, &path, &christoffel);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_parallel_transport_multiple_segments() {
    // Test with multiple path segments in flat space
    let initial_vector = vec![1.0, 2.0];
    let path = vec![
        vec![0.0, 0.0],
        vec![1.0, 0.0],
        vec![1.0, 1.0],
        vec![0.0, 1.0],
        vec![0.0, 0.0], // Back to start
    ];
    let christoffel = CausalTensor::new(vec![0.0; 8], vec![2, 2, 2]).unwrap();

    let result = parallel_transport_kernel(&initial_vector, &path, &christoffel);
    assert!(result.is_ok());

    // In flat space, vector should be unchanged
    let final_vector: Vec<f64> = result.unwrap();
    assert!((final_vector[0] - initial_vector[0]).abs() < 1e-10);
    assert!((final_vector[1] - initial_vector[1]).abs() < 1e-10);
}

// =============================================================================
// proper_time_kernel Tests
// =============================================================================

#[test]
fn test_proper_time_flat_minkowski() {
    // Timelike path in flat Minkowski space
    // Path along time axis: (t, 0, 0, 0) -> (t+1, 0, 0, 0)
    let path = vec![
        vec![0.0, 0.0, 0.0, 0.0],
        vec![1.0, 0.0, 0.0, 0.0],
        vec![2.0, 0.0, 0.0, 0.0],
    ];
    // Minkowski metric: diag(-1, 1, 1, 1)
    let metric = CausalTensor::new(
        vec![
            -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
        vec![4, 4],
    )
    .unwrap();

    let result = proper_time_kernel(&path, &metric);
    assert!(result.is_ok());

    let tau = result.unwrap();
    // ds² = -dt² for purely timelike motion
    // |ds²| = 1 for each step, so dτ = 1 per step, total = 2
    assert!(
        (tau - 2.0f64).abs() < 1e-10,
        "Expected τ = 2.0, got {}",
        tau
    );
}

#[test]
fn test_proper_time_empty_path() {
    let path: Vec<Vec<f64>> = vec![];
    let metric = CausalTensor::new(vec![1.0, 0.0, 0.0, 1.0], vec![2, 2]).unwrap();

    let result = proper_time_kernel(&path, &metric);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), 0.0);
}

#[test]
fn test_proper_time_single_point() {
    let path = vec![vec![0.0, 0.0]];
    let metric = CausalTensor::new(vec![1.0, 0.0, 0.0, 1.0], vec![2, 2]).unwrap();

    let result = proper_time_kernel(&path, &metric);
    assert!(result.is_ok());
    assert_eq!(result.unwrap(), 0.0);
}

#[test]
fn test_proper_time_spacelike_path() {
    // Spacelike path in Euclidean metric
    let path = vec![vec![0.0, 0.0], vec![3.0, 4.0]]; // Distance = 5
    let metric = CausalTensor::new(vec![1.0, 0.0, 0.0, 1.0], vec![2, 2]).unwrap();

    let result = proper_time_kernel(&path, &metric);
    assert!(result.is_ok());

    let tau: f64 = result.unwrap();
    assert!((tau - 5.0).abs() < 1e-10, "Expected τ = 5.0, got {}", tau);
}

/// The (-+++) Minkowski metric in the t-x plane.
fn minkowski_2d() -> CausalTensor<f64> {
    CausalTensor::new(vec![-1.0, 0.0, 0.0, 1.0], vec![2, 2]).unwrap()
}

#[test]
fn test_proper_time_of_a_moving_clock_is_shorter_by_the_lorentz_factor() {
    // The twin paradox: out and back at 0.6 c for 10 units of coordinate time ages the traveller
    // by 10/γ = 8.
    let path = [vec![0.0, 0.0], vec![5.0, 3.0], vec![10.0, 0.0]];
    let tau = proper_time_kernel(&path, &minkowski_2d()).unwrap();
    assert!((tau - 8.0).abs() < 1e-14, "got {tau}");
}

#[test]
fn test_proper_time_uses_the_off_diagonal_metric() {
    // ds² = -4 dt² + 2·(1/2) dt dx + dx² at (1, 1) is -2.
    let metric = CausalTensor::new(vec![-4.0, 0.5, 0.5, 1.0], vec![2, 2]).unwrap();
    let tau: f64 = proper_time_kernel(&[vec![0.0, 0.0], vec![1.0, 1.0]], &metric).unwrap();
    assert!((tau - 2.0f64.sqrt()).abs() < 1e-15, "got {tau}");
}

#[test]
fn test_proper_time_refuses_a_path_that_leaves_the_light_cone() {
    // Timelike, then spacelike. The length of the second segment is not a time.
    let path = [vec![0.0, 0.0], vec![1.0, 0.0], vec![2.0, 5.0]];
    let err = proper_time_kernel(&path, &minkowski_2d()).unwrap_err();
    assert!(
        matches!(err.0, PhysicsErrorEnum::CausalityViolation(_)),
        "{err}"
    );
    let reversed: Vec<_> = path.iter().rev().cloned().collect();
    assert!(proper_time_kernel(&reversed, &minkowski_2d()).is_err());
}

#[test]
fn test_proper_time_accepts_null_segments() {
    // A light ray adds no proper time, and the rounding of its ds² has no meaningful sign.
    let null = 0.1 + 0.2;
    let metric = CausalTensor::new(
        vec![-1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        vec![3, 3],
    )
    .unwrap();
    for k in 1..40 {
        let (x, y) = (null * k as f64, 0.7);
        let t = (x * x + y * y).sqrt();
        let path = [vec![0.0; 3], vec![1.0, 0.0, 0.0], vec![1.0 + t, x, y]];
        let tau = proper_time_kernel(&path, &metric).unwrap_or_else(|err| panic!("k = {k}: {err}"));
        assert!((tau - 1.0).abs() < 1e-6, "k = {k}: {tau}");
    }
}

#[test]
fn test_proper_time_validates_the_metric_for_a_short_path() {
    let metric = CausalTensor::new(vec![1.0, 0.0], vec![2]).unwrap();
    for path in [vec![], vec![vec![0.0, 0.0]]] {
        let err = proper_time_kernel(&path, &metric).unwrap_err();
        assert!(matches!(err.0, PhysicsErrorEnum::DimensionMismatch(_)));
    }
}

#[test]
fn test_tensors_are_read_in_index_order_after_a_permutation() {
    // `permute_axes` changes the strides and leaves the storage as it was. The permuted tensor
    // equals the one built element by element, so both must give the same answer.
    let storage: Vec<f64> = (1..=8).map(|i| 0.01 * (i * i) as f64).collect();
    let permuted = CausalTensor::new(storage.clone(), vec![2, 2, 2])
        .unwrap()
        .permute_axes(&[2, 0, 1])
        .unwrap();
    let mut direct = vec![0.0; 8];
    for (i, value) in storage.iter().enumerate() {
        let (a, b, c) = (i / 4, (i / 2) % 2, i % 2);
        direct[c * 4 + a * 2 + b] = *value;
    }
    let direct = CausalTensor::new(direct, vec![2, 2, 2]).unwrap();
    let path = [vec![0.0, 0.0], vec![1.0, 2.0]];
    assert_eq!(
        parallel_transport_kernel(&[1.0, -3.0], &path, &permuted).unwrap(),
        parallel_transport_kernel(&[1.0, -3.0], &path, &direct).unwrap()
    );
}

#[test]
fn test_proper_time_wrong_metric_rank() {
    let path = vec![vec![0.0, 0.0], vec![1.0, 0.0]];
    let metric = CausalTensor::new(vec![1.0, 0.0], vec![2]).unwrap(); // Rank 1

    let result = proper_time_kernel(&path, &metric);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_proper_time_non_square_metric_error() {
    let path = vec![vec![0.0, 0.0], vec![1.0, 0.0]];
    // Square check uses shape[1] != shape[0]. Build a [2, 3] rank-2 tensor.
    let metric = CausalTensor::new(vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0], vec![2, 3]).unwrap();
    let r = proper_time_kernel(&path, &metric);
    assert!(
        matches!(
            r.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_proper_time_nan_segment_error() {
    // A NaN coordinate yields a non-finite proper-time increment.
    let path = vec![vec![0.0, 0.0], vec![f64::NAN, 0.0]];
    let metric = CausalTensor::new(vec![-1.0, 0.0, 0.0, 1.0], vec![2, 2]).unwrap();
    let r = proper_time_kernel(&path, &metric);
    assert!(
        matches!(
            r.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_parallel_transport_nan_christoffel_error() {
    let initial_vector = vec![1.0, 0.0];
    let path = vec![vec![0.0, 0.0], vec![1.0, 0.0]];
    // Non-finite Christoffel produces non-finite transported vector.
    let mut data = vec![0.0; 8];
    data[0] = f64::NAN;
    let christoffel = CausalTensor::new(data, vec![2, 2, 2]).unwrap();
    let r = parallel_transport_kernel(&initial_vector, &path, &christoffel);
    assert!(
        matches!(
            r.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_time_dilation_angle_gamma_clamp_near_one() {
    // Identical vectors → gamma=1.0 exactly, exercises the clamp/sqrt(0) branch.
    let mut data = vec![0.0; 16];
    data[1] = 1.0;
    let t = CausalMultiVector::new(data, Metric::Minkowski(4)).unwrap();
    let eta = time_dilation_angle_kernel(&t, &t).unwrap();
    let val: f64 = eta.value();
    assert!(
        val.abs() < 1e-10,
        "Identical vectors give eta=0, got {}",
        val
    );
}

#[test]
fn test_proper_time_dimension_mismatch() {
    let path = vec![vec![0.0, 0.0, 0.0], vec![1.0, 0.0, 0.0]]; // 3D
    let metric = CausalTensor::new(vec![1.0, 0.0, 0.0, 1.0], vec![2, 2]).unwrap(); // 2D

    let result = proper_time_kernel(&path, &metric);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_time_dilation_angle_non_scalar_grade_error() {
    // Craft t1 = e0 (grade-1) and t2 = e0∧e1 (grade-2 bivector). The left
    // contraction e0 ⌋ (e0∧e1) = ±e1 is grade-1, so the inner product carries a
    // non-zero non-scalar component, triggering the "did not yield scalar grade"
    // branch.
    //
    // Binary blade indexing (Minkowski(4)): e0→idx 1, e1→idx 2, e0∧e1→idx 3.
    let mut d1 = vec![0.0f64; 16];
    d1[1] = 1.0; // e0
    let t1 = CausalMultiVector::<f64>::new(d1, Metric::Minkowski(4)).unwrap();

    let mut d2 = vec![0.0f64; 16];
    d2[3] = 1.0; // e0 ∧ e1 (bivector)
    let t2 = CausalMultiVector::<f64>::new(d2, Metric::Minkowski(4)).unwrap();

    let result = time_dilation_angle_kernel(&t1, &t2);
    match result.unwrap_err().0 {
        deep_causality_physics::PhysicsErrorEnum::PhysicalInvariantBroken(msg) => {
            assert!(msg.contains("scalar grade"), "unexpected message: {}", msg);
        }
        other => panic!("Expected PhysicalInvariantBroken, got {:?}", other),
    }
}

#[test]
fn test_time_dilation_angle_refuses_a_light_ray_in_either_place() {
    let (clock, light) = (observer(0.3), vector(1.0, 1.0, 0.0, 0.0));
    let metric = clock.metric();
    assert_eq!(metric, light.metric());
    for (a, b) in [(&clock, &light), (&light, &clock)] {
        let err = time_dilation_angle_kernel(a, b).unwrap_err();
        assert!(
            matches!(err.0, PhysicsErrorEnum::CausalityViolation(_)),
            "{err}"
        );
    }
}

#[test]
fn test_time_dilation_angle_refuses_lengths_that_overflow() {
    let long = vector(1e200, 0.0, 0.0, 0.0);
    let err = time_dilation_angle_kernel(&long, &long).unwrap_err();
    assert!(err.to_string().contains("Invalid normalization"), "{err}");
}

#[test]
fn test_parallel_transport_refuses_each_wrong_extent() {
    let path = [vec![0.0; 2], vec![1.0, 0.0]];
    for shape in [[3, 2, 2], [2, 3, 2], [2, 2, 3]] {
        let christoffel = CausalTensor::<f64>::zeros(&shape);
        let err = parallel_transport_kernel(&[1.0, 0.0], &path, &christoffel).unwrap_err();
        assert!(matches!(err.0, PhysicsErrorEnum::DimensionMismatch(_)));
    }
}

/// A clock that stays at one event adds nothing, in either sign convention.
#[test]
fn test_proper_time_accepts_a_repeated_point() {
    let path = [vec![0.0, 0.0], vec![0.0, 0.0], vec![2.0, 0.0]];
    let west = CausalTensor::new(vec![1.0, 0.0, 0.0, -1.0], vec![2, 2]).unwrap();
    for metric in [minkowski_2d(), west] {
        assert_eq!(proper_time_kernel(&path, &metric).unwrap(), 2.0);
    }
}

#[test]
fn test_proper_time_of_a_light_ray_far_from_the_origin() {
    // Each step is null up to the rounding of coordinates near 1e9.
    let metric = CausalTensor::from_vec(
        vec![
            -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
        &[4, 4],
    );
    for k in 1..200 {
        let step = 0.1 * f64::from(k);
        let path: Vec<Vec<f64>> = (0..4)
            .map(|i| {
                let d = step * f64::from(i);
                vec![1.0e9 + d, 0.6 * d, 0.8 * d, 0.0]
            })
            .collect();
        let tau = proper_time_kernel(&path, &metric).unwrap_or_else(|e| panic!("step {step}: {e}"));
        assert!(tau < 1e-2, "step {step}: {tau}");
    }
}

/// Coordinates of 1e21 m with steps of 1e19 m: `dx·x` overflows `f32` and `ds²` does not. The second
/// segment is spacelike.
#[test]
fn test_proper_time_refuses_a_path_that_leaves_the_light_cone_far_from_the_origin() {
    let metric = CausalTensor::from_vec(vec![-1.0f32, 0.0, 0.0, 1.0], &[2, 2]);
    let path = [vec![1.0e21, 0.0], vec![1.01e21, 0.0], vec![1.01e21, 1.0e19]];
    let err = proper_time_kernel(&path, &metric).unwrap_err();
    assert!(
        matches!(err.0, PhysicsErrorEnum::CausalityViolation(_)),
        "{err}"
    );
    // The timelike segment alone has the proper time 1e19 m.
    let tau = proper_time_kernel(&path[..2], &metric).unwrap();
    assert!((tau / 1.0e19 - 1.0).abs() < 1e-4, "{tau}");
}

#[test]
fn test_proper_time_refuses_inputs_and_totals_that_are_not_finite() {
    let refused = |path: &[Vec<f64>], metric: &CausalTensor<f64>| {
        let err = proper_time_kernel(path, metric).unwrap_err();
        assert!(
            matches!(err.0, PhysicsErrorEnum::NumericalInstability(_)),
            "{err}"
        );
    };
    // A path of one point has no segment that would show the value.
    refused(&[vec![0.0, f64::INFINITY]], &minkowski_2d());
    let metric = CausalTensor::from_vec(vec![-1.0, 0.0, 0.0, f64::NAN], &[2, 2]);
    refused(&[vec![0.0, 0.0]], &metric);
    // An increment that overflows.
    refused(&[vec![0.0, 0.0], vec![1e200, 0.0]], &minkowski_2d());
}

#[test]
fn test_vector_kernels_refuse_components_that_are_not_finite() {
    let unit = [
        vector(1.0, 0.0, 0.0, 0.0),
        vector(0.0, 1.0, 0.0, 0.0),
        vector(0.0, 0.0, 1.0, 0.0),
    ];
    // The last value is finite, and its square is not.
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e200] {
        let bad = vector(0.0, value, 0.0, 0.0);
        let err = spacetime_interval_kernel(&bad, &Metric::Minkowski(4)).unwrap_err();
        assert!(
            matches!(err.0, PhysicsErrorEnum::NumericalInstability(_)),
            "{value}: {err}"
        );
        for slot in 0..3 {
            let mut abc = [unit[0].clone(), unit[1].clone(), unit[2].clone()];
            abc[slot] = vector(value, value, value, 0.0);
            // Two such vectors take a product beyond the range for the finite value too.
            abc[(slot + 1) % 3] = vector(value, -value, value, 0.0);
            let err = chronometric_volume_kernel(&abc[0], &abc[1], &abc[2]).unwrap_err();
            assert!(
                matches!(err.0, PhysicsErrorEnum::NumericalInstability(_)),
                "slot {slot} = {value}: {err}"
            );
        }
    }
}

/// In the light-cone coordinates `ds² = 2 du dv` a ray along `u` is null. The last digit of `v` goes up
/// and down along the path, and the sign of `ds²` with it.
#[test]
fn test_proper_time_of_a_light_ray_in_light_cone_coordinates() {
    let metric = CausalTensor::from_vec(vec![0.0, 1.0, 1.0, 0.0], &[2, 2]);
    let v = 1.0e9f64;
    for path in [
        [vec![0.0, v], vec![1.0, v.next_up()], vec![2.0, v]],
        [vec![v, 0.0], vec![v.next_up(), 1.0], vec![v, 2.0]],
    ] {
        let tau = proper_time_kernel(&path, &metric).unwrap();
        assert!(tau < 1e-3, "{tau}");
    }
}
