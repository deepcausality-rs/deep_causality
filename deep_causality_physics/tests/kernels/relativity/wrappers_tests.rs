/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_multivector::{CausalMultiVector, Metric};
use deep_causality_physics::{
    chronometric_volume, chronometric_volume_kernel, einstein_tensor, einstein_tensor_kernel,
    geodesic_deviation, geodesic_deviation_kernel, spacetime_interval, spacetime_interval_kernel,
    time_dilation_angle, time_dilation_angle_kernel,
};
use deep_causality_tensor::CausalTensor;

#[test]
fn test_einstein_tensor_wrapper_success() {
    let ricci = CausalTensor::new(vec![1.0, 0.0, 0.0, 1.0], vec![2, 2]).unwrap();
    let metric = CausalTensor::new(vec![1.0, 0.0, 0.0, 1.0], vec![2, 2]).unwrap();
    let scalar_r = 2.0;

    // Delegation, not merely success: `assert!(effect.is_ok())` alone passed even when a wrapper
    // discarded its kernel's answer and returned a constant.
    let effect = einstein_tensor(&ricci, scalar_r, &metric);
    let carried = effect.value_cloned().unwrap();
    let direct = einstein_tensor_kernel(&ricci, scalar_r, &metric).unwrap();
    assert_eq!(
        carried.as_slice(),
        direct.as_slice(),
        "einstein_tensor must carry the value its kernel produced"
    );
}

#[test]
fn test_geodesic_deviation_wrapper_success() {
    // Riemann tensor [4, 4, 4, 4]
    let riemann = CausalTensor::new((0..256).map(f64::from).collect(), vec![4, 4, 4, 4]).unwrap();
    // Velocity and separation as slices
    let velocity: [f64; 4] = [1.0, 0.5, 0.0, 0.0];
    let separation: [f64; 4] = [0.0, 1.0, 0.0, 2.0];

    // Delegation, not merely success.
    let effect = geodesic_deviation(&riemann, &velocity, &separation);
    assert_eq!(
        effect.value_cloned().unwrap(),
        geodesic_deviation_kernel(&riemann, &velocity, &separation).unwrap(),
        "geodesic_deviation must carry the value its kernel produced"
    );
}

#[test]
fn test_geodesic_deviation_wrapper_error() {
    // Wrong Riemann rank should propagate error
    let riemann = CausalTensor::new(vec![1.0f64; 4], vec![2, 2]).unwrap(); // Rank 2
    let velocity: [f64; 4] = [1.0, 0.0, 0.0, 0.0];
    let separation: [f64; 4] = [0.0, 1.0, 0.0, 0.0];

    let effect = geodesic_deviation(&riemann, &velocity, &separation);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = effect.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Dimension Mismatch"),
        "expected a Dimension Mismatch refusal, got {err}"
    );
}

#[test]
fn test_spacetime_interval_wrapper_success() {
    let mv = CausalMultiVector::new(
        vec![
            0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        Metric::Minkowski(4),
    )
    .unwrap();
    let metric = Metric::Minkowski(4);

    // Delegation, not merely success.
    let effect = spacetime_interval(&mv, &metric);
    assert_eq!(
        effect.value_cloned().unwrap(),
        spacetime_interval_kernel(&mv, &metric).unwrap(),
        "spacetime_interval must carry the value its kernel produced"
    );
}

#[test]
fn test_spacetime_interval_wrapper_metric_mismatch_error() {
    let mv = CausalMultiVector::new(
        vec![0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        Metric::Euclidean(3),
    )
    .unwrap();
    let metric = Metric::Minkowski(4);

    let effect = spacetime_interval(&mv, &metric);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = effect.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Metric Singularity"),
        "expected a Metric Singularity refusal, got {err}"
    );
}

#[test]
fn test_time_dilation_angle_wrapper_success() {
    let t1 = CausalMultiVector::new(
        vec![
            0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        Metric::Minkowski(4),
    )
    .unwrap();
    let t2 = CausalMultiVector::new(
        vec![
            0.0, 2.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        Metric::Minkowski(4),
    )
    .unwrap();

    // Delegation, not merely success.
    let effect = time_dilation_angle(&t1, &t2);
    assert_eq!(
        effect.value_cloned().unwrap(),
        time_dilation_angle_kernel(&t1, &t2).unwrap(),
        "time_dilation_angle must carry the value its kernel produced"
    );
}

#[test]
fn test_einstein_tensor_wrapper_error() {
    // Mismatched ricci/metric shapes make the kernel error, exercising the
    // wrapper's `Err => from_error` branch.
    let ricci = CausalTensor::new(vec![1.0, 0.0, 0.0, 1.0], vec![2, 2]).unwrap();
    let metric = CausalTensor::new(vec![1.0; 9], vec![3, 3]).unwrap();

    let effect = einstein_tensor(&ricci, 2.0, &metric);
    // The refusal must name its cause: a wrapper forwards the kernel's `PhysicsError`
    // text through a `CausalityError`, and asserting it keeps the *reason* pinned.
    assert!(
        effect
            .error()
            .expect("the call must fail")
            .to_string()
            .contains("Ricci and metric shapes must match"),
        "unexpected refusal: {:?}",
        effect.error()
    );

    assert!(
        effect.is_err(),
        "Shape mismatch must propagate as error effect"
    );
}

#[test]
fn test_time_dilation_angle_wrapper_error() {
    // Metric mismatch between the two vectors makes the kernel error, hitting
    // the wrapper's error branch.
    let t1 = CausalMultiVector::new(vec![0.0; 16], Metric::Minkowski(4)).unwrap();
    let t2 = CausalMultiVector::new(vec![0.0; 8], Metric::Euclidean(3)).unwrap();

    let effect = time_dilation_angle(&t1, &t2);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = effect.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Metric Singularity"),
        "expected a Metric Singularity refusal, got {err}"
    );
}

#[test]
fn test_chronometric_volume_wrapper_error() {
    // One vector with a different metric makes the kernel error, exercising the
    // wrapper's error branch.
    let a = CausalMultiVector::new(vec![0.0; 16], Metric::Minkowski(4)).unwrap();
    let b = CausalMultiVector::new(vec![0.0; 16], Metric::Minkowski(4)).unwrap();
    let c = CausalMultiVector::new(vec![0.0; 8], Metric::Euclidean(3)).unwrap();

    let effect = chronometric_volume(&a, &b, &c);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = effect.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Metric Singularity"),
        "expected a Metric Singularity refusal, got {err}"
    );
}

#[test]
fn test_chronometric_volume_wrapper_success() {
    let a = CausalMultiVector::new(
        vec![
            0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        Metric::Minkowski(4),
    )
    .unwrap();
    let b = CausalMultiVector::new(
        vec![
            0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        Metric::Minkowski(4),
    )
    .unwrap();
    let c = CausalMultiVector::new(
        vec![
            0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        Metric::Minkowski(4),
    )
    .unwrap();

    let effect = chronometric_volume(&a, &b, &c);
    // Delegation, not merely success: `assert!(effect.is_ok())` alone passed even when
    // a wrapper discarded its kernel's answer and returned a constant.
    assert_eq!(
        effect.value_cloned().unwrap(),
        chronometric_volume_kernel(&a, &b, &c).unwrap(),
        "chronometric_volume must carry the value its kernel produced"
    );
}
