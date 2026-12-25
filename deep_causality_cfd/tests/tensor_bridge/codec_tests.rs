/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_cfd::{
    dequantize, dequantize_2d, dequantize_3d, quantize, quantize_2d, quantize_3d,
};
use deep_causality_physics::PhysicsErrorEnum;
use deep_causality_tensor::{CausalTensor, Truncation};

const TOL: f64 = 1e-12;

fn field(data: Vec<f64>) -> CausalTensor<f64> {
    let n = data.len();
    CausalTensor::new(data, vec![n]).unwrap()
}

#[test]
fn round_trips_to_tolerance() {
    let u = field(vec![1.0, -2.0, 3.5, 0.0, 4.0, -1.5, 2.0, 7.0]); // N = 8, L = 3
    let exact = Truncation::<f64>::by_bond(4096).unwrap();
    let q = quantize(&u, &exact).unwrap();
    let back = dequantize(&q).unwrap();
    assert_eq!(back.shape(), &[8]);
    for (a, b) in back.as_slice().iter().zip(u.as_slice()) {
        assert!((a - b).abs() <= TOL, "round-trip differs: {a} vs {b}");
    }
}

#[test]
fn smooth_field_compresses() {
    // A single sine over N = 64 is QTT-rank 2 — the bond is far below the dense size.
    let n = 64usize;
    let data: Vec<f64> = (0..n)
        .map(|i| (core::f64::consts::TAU * i as f64 / n as f64).sin())
        .collect();
    let u = field(data);
    let q = quantize(&u, &Truncation::<f64>::by_tol(1e-10).unwrap()).unwrap();
    let max_bond = q.cores().iter().map(|c| c.shape()[2]).max().unwrap();
    assert!(
        max_bond < n,
        "expected compression, max bond {max_bond} vs N {n}"
    );
    let back = dequantize(&q).unwrap();
    for (a, b) in back.as_slice().iter().zip(u.as_slice()) {
        assert!(
            (a - b).abs() <= 1e-9,
            "compressed round-trip differs: {a} vs {b}"
        );
    }
}

#[test]
fn non_power_of_two_is_rejected() {
    let u = field(vec![1.0; 6]);
    assert!(quantize(&u, &Truncation::<f64>::by_bond(16).unwrap()).is_err());
}

#[test]
fn quantize_2d_rejects_non_2d_field() {
    // A 1-D (or any non-rank-2) field must be rejected before the extent check.
    let one_d = field(vec![1.0; 8]);
    let err = quantize_2d(&one_d, &Truncation::<f64>::by_bond(16).unwrap()).unwrap_err();
    match err.0 {
        PhysicsErrorEnum::DimensionMismatch(msg) => {
            assert!(msg.contains("2-D"), "unexpected message: {msg}");
        }
        other => panic!("expected DimensionMismatch, got {other:?}"),
    }
}

#[test]
fn quantize_2d_rejects_non_power_of_two_extents() {
    // A 2-D field whose extents are not both powers of two hits the second guard.
    let bad = CausalTensor::new(vec![0.0; 4 * 3], vec![4, 3]).unwrap();
    let err = quantize_2d(&bad, &Truncation::<f64>::by_bond(16).unwrap()).unwrap_err();
    match err.0 {
        PhysicsErrorEnum::DimensionMismatch(msg) => {
            assert!(msg.contains("power-of-two"), "unexpected message: {msg}");
        }
        other => panic!("expected DimensionMismatch, got {other:?}"),
    }
}

#[test]
fn non_square_fields_round_trip_with_their_shape() {
    // Distinct integers on unequal extents: a swapped axis or mode order moves a value.
    let exact = Truncation::<f64>::by_bond(4096).unwrap();
    let data = |n: usize| (0..n).map(|i| (i * i) as f64).collect::<Vec<_>>();

    let u = CausalTensor::new(data(32), vec![4, 8]).unwrap();
    let back = dequantize_2d(&quantize_2d(&u, &exact).unwrap(), 2, 3).unwrap();
    assert_eq!(back.shape(), &[4, 8]);
    let v = CausalTensor::new(data(64), vec![2, 8, 4]).unwrap();
    let back3 = dequantize_3d(&quantize_3d(&v, &exact).unwrap(), 1, 3, 2).unwrap();
    assert_eq!(back3.shape(), &[2, 8, 4]);
    for (got, want) in [(back, u), (back3, v)] {
        for (a, b) in got.as_slice().iter().zip(want.as_slice()) {
            assert!((a - b).abs() < 1e-8, "{a} vs {b}");
        }
    }
}

#[test]
fn a_bad_extent_is_rejected_on_every_axis() {
    let exact = Truncation::<f64>::by_bond(16).unwrap();
    let zeros = |shape: &[usize]| {
        CausalTensor::new(vec![0.0; shape.iter().product()], shape.to_vec()).unwrap()
    };
    for shape in [[3, 4], [4, 3]] {
        assert!(quantize_2d(&zeros(&shape), &exact).is_err(), "{shape:?}");
    }
    for shape in [[3, 4, 4], [4, 3, 4], [4, 4, 3]] {
        assert!(quantize_3d(&zeros(&shape), &exact).is_err(), "{shape:?}");
    }
}
