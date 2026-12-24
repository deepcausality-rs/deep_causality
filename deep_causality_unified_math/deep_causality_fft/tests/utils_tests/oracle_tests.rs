/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::Real;
use deep_causality_fft::DctType;
use deep_causality_fft::utils_tests::oracle::{
    Precision, complex_signal, dct, dft, error_in_eps, idft, norm, real_error_in_eps, real_signal,
    root, samples, widen, widen_real,
};
use deep_causality_num::Float106;
use deep_causality_num_complex::Complex;

fn q(x: f64) -> Float106 {
    Float106::from(x)
}

fn c(re: f64, im: f64) -> Complex<Float106> {
    Complex::new(q(re), q(im))
}

fn assert_near(got: Complex<Float106>, re: Float106, im: Float106, what: &str) {
    let d = [(got.re - re).hi().abs(), (got.im - im).hi().abs()];
    assert!(d[0] < 1e-30 && d[1] < 1e-30, "{what}: off by {d:?}");
}

#[test]
fn root_has_the_constructible_values() {
    let sqrt = |x: f64| Real::sqrt(q(x));
    let (r2, r3, r5) = (sqrt(2.0), sqrt(3.0), sqrt(5.0));
    // cos(2π/5) = (√5 − 1)/4, cos(4π/5) = −(√5 + 1)/4.
    let (c1, c2) = ((r5 - q(1.0)) / q(4.0), -(r5 + q(1.0)) / q(4.0));
    let s1 = Real::sqrt(q(1.0) - c1 * c1);
    let s2 = Real::sqrt(q(1.0) - c2 * c2);
    let half = q(0.5);
    let table = [
        (1, 5, c1, -s1),
        (2, 5, c2, -s2),
        (3, 5, c2, s2),
        (4, 5, c1, s1),
        (1, 8, r2 * half, -r2 * half),
        (3, 8, -r2 * half, -r2 * half),
        (5, 8, -r2 * half, r2 * half),
        (7, 8, r2 * half, r2 * half),
        (1, 12, r3 * half, -half),
        (2, 12, half, -r3 * half),
        (4, 12, -half, -r3 * half),
        (7, 12, -r3 * half, half),
        (11, 12, r3 * half, half),
    ];
    for (k, n, re, im) in table {
        assert_near(root(k, n), re, im, &format!("root({k}, {n})"));
        assert_eq!(root(k + 3 * n, n), root(k, n), "period of root({k}, {n})");
    }
    for n in [4, 12, 64] {
        assert_eq!(root(0, n), c(1.0, 0.0));
        assert_eq!(root(n / 4, n), c(0.0, -1.0));
        assert_eq!(root(n / 2, n), c(-1.0, 0.0));
        assert_eq!(root(3 * n / 4, n), c(0.0, 1.0));
    }
}

#[test]
fn roots_multiply_by_adding_their_indices() {
    for n in [7, 24, 101] {
        for a in 0..n {
            let product = root(a, n) * root(5, n);
            let sum = root(a + 5, n);
            assert_near(product, sum.re, sum.im, &format!("n={n}, a={a}"));
        }
    }
}

#[test]
fn dft_of_four_points_by_hand() {
    // W_4 = −i, so X_1 = x0 − i·x1 − x2 + i·x3, and so on.
    let x = [c(1.0, 2.0), c(3.0, -1.0), c(0.0, 5.0), c(-2.0, 4.0)];
    let spectrum = [c(2.0, 10.0), c(-4.0, -8.0), c(0.0, 4.0), c(6.0, 2.0)];
    assert_eq!(dft(&x, &[4]), spectrum);
    assert_eq!(idft(&spectrum, &[4]), x);
}

#[test]
fn dft_of_a_two_by_three_array_transforms_rows_then_columns() {
    // Rows (3, 0, 0) and (0, 1, 0) have the row spectra (3, 3, 3) and (1, w, w²), w = e^{-2πi/3}.
    // The columns of length two are then a sum and a difference.
    let x = [
        c(3.0, 0.0),
        c(0.0, 0.0),
        c(0.0, 0.0),
        c(0.0, 0.0),
        c(1.0, 0.0),
        c(0.0, 0.0),
    ];
    let s = Real::sqrt(q(3.0)) * q(0.5);
    let expected = [
        (q(4.0), q(0.0)),
        (q(2.5), -s),
        (q(2.5), s),
        (q(2.0), q(0.0)),
        (q(3.5), s),
        (q(3.5), -s),
    ];
    let got = dft(&x, &[2, 3]);
    for (k, (g, (re, im))) in got.iter().zip(expected).enumerate() {
        assert_near(*g, re, im, &format!("bin {k}"));
    }
    for (g, e) in idft(&got, &[2, 3]).iter().zip(x) {
        assert_near(*g, e.re, e.im, "inverse");
    }
}

#[test]
#[should_panic(expected = "data length must match the shape")]
fn dft_rejects_a_shape_of_another_size() {
    dft(&[c(1.0, 0.0); 5], &[2, 3]);
}

#[test]
fn dct_of_three_points_by_hand() {
    let x = [q(2.0), q(4.0), q(10.0)];
    let r3 = Real::sqrt(q(3.0));
    let half = q(0.5);
    let cases = [
        // Nodes 0, π/2 and π with halved ends.
        (DctType::I, [q(10.0), q(-4.0), q(2.0)]),
        // cos(π/6) = √3/2 on the ends for k = 1; (1/2, −1, 1/2) for k = 2.
        (DctType::II, [q(16.0), -q(4.0) * r3, q(2.0)]),
        // The transpose of type II with x_0 halved.
        (
            DctType::III,
            [
                q(1.0) + q(2.0) * r3 + q(5.0),
                q(1.0) - q(10.0),
                q(1.0) - q(2.0) * r3 + q(10.0) * half,
            ],
        ),
    ];
    for (ty, expected) in cases {
        for (k, (g, e)) in dct(ty, &x).iter().zip(expected).enumerate() {
            let d = (*g - e).hi().abs();
            assert!(d < 1e-30, "{ty:?} bin {k}: off by {d:e}");
        }
    }
}

#[test]
fn samples_are_generic_and_exact_at_every_precision() {
    let x = samples(4096, 3);
    for &v in &x {
        assert!((-1.0..1.0).contains(&v));
        assert_eq!(f64::from(v as f32), v);
        assert_eq!(f32::narrow(v).widen(), f64::narrow(v).widen());
        assert_eq!(Float106::narrow(v).widen(), q(v));
    }
    // A uniform law on [-1, 1) has mean 0 and variance 1/3; the bounds are five standard errors.
    let n = x.len() as f64;
    let mean = x.iter().sum::<f64>() / n;
    let square = x.iter().map(|v| v * v).sum::<f64>() / n;
    assert!(mean.abs() < 5.0 * (1.0 / 3.0 / n).sqrt(), "mean {mean}");
    assert!((square - 1.0 / 3.0).abs() < 5.0 * (4.0 / 45.0 / n).sqrt());

    let mut sorted = x.clone();
    sorted.sort_by(f64::total_cmp);
    sorted.dedup();
    assert!(sorted.len() > 4000, "samples repeat");
    assert_ne!(samples(8, 3), samples(8, 4));
    assert_eq!(samples(8, 3), x[..8]);
}

#[test]
fn precisions_state_their_rounding_unit() {
    assert_eq!(<f32 as Precision>::EPS, 2f64.powi(-23));
    assert_eq!(<f64 as Precision>::EPS, 2f64.powi(-52));
    assert_eq!(<Float106 as Precision>::EPS, 2f64.powi(-104));
}

#[test]
fn samples_with_seed_zero_follow_split_mix_64() {
    // The first outputs of the reference SplitMix64 (Vigna, splitmix64.c) from state 0. A sample
    // is the top 20 bits, moved to [-1, 1).
    let reference = [
        0xE220_A839_7B1D_CDAFu64,
        0x6E78_9E6A_A1B9_65F4,
        0x06C4_5D18_8009_454F,
    ];
    let expected = reference.map(|z| (z >> 44) as f64 / 2f64.powi(19) - 1.0);
    assert_eq!(samples(3, 0), expected);
}

#[test]
fn signals_hold_the_samples_in_order() {
    let s = samples(6, 1);
    assert_eq!(real_signal::<f64>(6, 1), s);
    let z = complex_signal::<f64>(3, 1);
    let expected: Vec<Complex<f64>> = (0..3)
        .map(|i| Complex::new(s[2 * i], s[2 * i + 1]))
        .collect();
    assert_eq!(z, expected);
    assert_eq!(widen(&z)[2], c(s[4], s[5]));
    assert_eq!(widen_real(&s)[4], c(s[4], 0.0));
}

#[test]
fn error_is_the_largest_component_in_units_of_the_scaled_epsilon() {
    let exact = [c(1.0, 2.0), c(-3.0, 0.5)];
    assert_eq!(norm(&exact[..1]), Real::sqrt(q(5.0)));
    assert_eq!(norm(&[c(2.0, 3.0), c(-6.0, 0.0)]), q(7.0));

    let mut got = [Complex::new(1.0, 2.0), Complex::new(-3.0, 0.5)];
    assert_eq!(error_in_eps(&got, &exact, q(2.0)), 0.0);
    got[0].re += 4.0 * f64::EPSILON;
    got[1].im -= 6.0 * f64::EPSILON;
    assert_eq!(error_in_eps(&got, &exact, q(2.0)), 3.0);
    assert_eq!(
        real_error_in_eps(&[1.0f32 + 4.0 * f32::EPSILON], &[q(1.0)], q(0.5)),
        8.0
    );
}

#[test]
#[should_panic(expected = "not a number")]
fn error_rejects_a_value_that_is_not_a_number() {
    error_in_eps(&[Complex::new(0.0, f64::NAN)], &[c(0.0, 0.0)], q(1.0));
}

#[test]
#[should_panic(expected = "lengths must match")]
fn error_rejects_a_truncated_result() {
    error_in_eps(&[Complex::new(0.0, 0.0)], &[c(0.0, 0.0); 2], q(1.0));
}
