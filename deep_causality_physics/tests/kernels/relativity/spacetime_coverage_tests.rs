/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_multivector::{CausalMultiVector, Metric};
use deep_causality_physics::time_dilation_angle_kernel;

#[test]
fn test_rapidity_of_nearly_parallel_vectors() {
    // Velocities ±ε give a rapidity of 2 artanh ε ≈ 2ε. Close to 1 the Lorentz factor resolves
    // rapidities down to about √eps = 1.5e-8, and it may round to just below 1.
    for k in 1..40 {
        let eps = (k as f64) * 1e-9;
        let observer = |v: f64| {
            let mut data = vec![0.0f64; 16];
            data[1] = 1.0;
            data[2] = v;
            CausalMultiVector::new(data, Metric::Minkowski(4)).unwrap()
        };
        let angle = time_dilation_angle_kernel(&observer(eps), &observer(-eps)).unwrap();
        assert!(
            (angle.value() - 2.0 * eps).abs() < 4e-8,
            "k = {k}: got {}",
            angle.value()
        );
    }
}

#[test]
fn test_gamma_clamp_identical_vectors() {
    // Identical vectors have γ = 1 and rapidity 0. `γ = s / (√s·√s)` can round to just below 1,
    // where the kernel clamps instead of refusing. The grid contains such pairs.
    let mut clamped_ok = 0;
    for ai in 1..20u64 {
        for bi in 1..20u64 {
            let a = ai as f64;
            let b = bi as f64;
            let mut d = vec![0.0f64; 16];
            d[1] = a;
            d[2] = b;
            let v = CausalMultiVector::new(d, Metric::Minkowski(4)).unwrap();

            let r = time_dilation_angle_kernel(&v, &v);
            // The vector is timelike exactly for a > b.
            assert_eq!(r.is_ok(), a > b, "a = {a}, b = {b}: {r:?}");
            if let Ok(angle) = r {
                // Clamped gamma == 1 ⇒ acosh(1) == 0.
                assert!(
                    angle.value().abs() < 1e-6,
                    "clamped rapidity should be ~0, got {}",
                    angle.value()
                );
                clamped_ok += 1;
            }
        }
    }
    assert!(
        clamped_ok > 0,
        "expected at least one identical-vector pair to exercise the gamma clamp"
    );
}

// NOTE on two defensively-unreachable guards in `time_dilation_angle_kernel`:
//   * spacetime.rs:79-81 — "Inner product did not yield any data". For two
//     dense `CausalMultiVector`s of equal metric, `inner_product` always
//     returns a non-empty multivector (at least the grade-0 scalar slot), so
//     `inner.data()` is never empty.
//   * spacetime.rs:126-128 — "Invalid normalization in gamma computation"
//     (`denom == 0 || !denom.is_finite()`). `denom = |t1|·|t2|` where both
//     magnitudes are `sqrt` of strictly-positive squared magnitudes (the
//     timelike check at lines 116-120 already required `s1 > 0 && s2 > 0`), so
//     `denom` is strictly positive and finite. The guard never fires.
