/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::RealField;
use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_num_complex::Complex;
use deep_causality_physics::{
    JonesVector, PhysicsError, PhysicsErrorEnum, StokesVector, degree_of_polarization_kernel,
    stokes_from_jones_kernel,
};
use deep_causality_tensor::CausalTensor;

fn stokes<R: RealField>(s: [R; 4]) -> Result<StokesVector<R>, PhysicsError> {
    StokesVector::new(CausalTensor::new(s.to_vec(), vec![4]).unwrap())
}

fn refusal(s: [f64; 4]) -> String {
    match stokes(s).unwrap_err().0 {
        PhysicsErrorEnum::PhysicalInvariantBroken(msg) => msg,
        other => panic!("expected PhysicalInvariantBroken, got {other:?}"),
    }
}

#[test]
fn test_stokes_vector_default() {
    let s: StokesVector<f64> = Default::default();
    assert!(s.inner().is_empty());
}

/// A pure state is fully polarized, so it sits on the boundary of the constraint for every
/// polarization angle and phase.
fn assert_pure_states_are_accepted<R>(amplitude: f64)
where
    R: RealField + FromPrimitive + Default + core::fmt::Debug,
{
    let lift = |v: f64| R::from_f64(v).expect("lifts");
    let tolerance = lift(32.0) * R::epsilon();
    for i in 0..40 {
        for j in 0..40 {
            let (psi, delta) = (0.11 * i as f64, 0.17 * j as f64);
            let ex = Complex::new(lift(amplitude * psi.cos()), R::zero());
            let ey = Complex::new(
                lift(amplitude * psi.sin() * delta.cos()),
                lift(amplitude * psi.sin() * delta.sin()),
            );
            let jones = JonesVector::new(CausalTensor::new(vec![ex, ey], vec![2]).unwrap());
            let s = stokes_from_jones_kernel(&jones)
                .unwrap_or_else(|e| panic!("psi = {psi}, delta = {delta}: {e}"));
            let d = s.inner().data();
            let polarized = (d[1] * d[1] + d[2] * d[2] + d[3] * d[3]).sqrt();
            assert!(
                (polarized / d[0] - R::one()).abs() <= tolerance,
                "psi = {psi}, delta = {delta}: {d:?}"
            );
        }
    }
}

#[test]
fn test_pure_states_are_accepted_f64() {
    assert_pure_states_are_accepted::<f64>(1.0);
    assert_pure_states_are_accepted::<f64>(1.0e6);
    assert_pure_states_are_accepted::<f64>(1.0e-6);
}

#[test]
fn test_pure_states_are_accepted_f32() {
    assert_pure_states_are_accepted::<f32>(1.0);
    assert_pure_states_are_accepted::<f32>(1.0e3);
    assert_pure_states_are_accepted::<f32>(1.0e-3);
}

#[test]
fn test_pure_states_are_accepted_bfloat16() {
    assert_pure_states_are_accepted::<BFloat16>(1.0);
}

#[test]
fn test_pure_states_are_accepted_float106() {
    assert_pure_states_are_accepted::<Float106>(1.0);
}

#[test]
fn test_partially_polarized_state_is_carried_verbatim() {
    let s = stokes([4.0, 1.0, -2.0, 2.0]).unwrap();
    assert_eq!(s.inner().as_slice(), &[4.0, 1.0, -2.0, 2.0]);
    // DOP = sqrt(1 + 4 + 4) / 4.
    let dop: f64 = degree_of_polarization_kernel(&s).unwrap().value();
    assert!((dop - 0.75).abs() < 1e-15);
}

#[test]
fn test_each_component_counts_towards_the_constraint() {
    for index in 1..4 {
        for value in [1.001, -1.001] {
            let mut s = [1.0, 0.0, 0.0, 0.0];
            s[index] = value;
            assert!(
                refusal(s).contains("S0^2 < S1^2 + S2^2 + S3^2"),
                "S{index} = {value}"
            );
            // The constraint is scale-free.
            assert!(stokes(s.map(|v| v * 1.0e-9)).is_err());
            assert!(stokes(s.map(|v| v * 1.0e9)).is_err());
            // Zero intensity has no polarized part.
            s[0] = 0.0;
            assert!(refusal(s).contains("S0^2 < S1^2 + S2^2 + S3^2"));
        }
    }
}

#[test]
fn test_constraint_allows_sixteen_epsilon_of_rounding() {
    let excess = |n: f64| [1.0, (1.0 + n * f64::EPSILON).sqrt(), 0.0, 0.0];
    assert!(stokes(excess(12.0)).is_ok());
    assert!(stokes(excess(20.0)).is_err());
}

#[test]
fn test_zero_intensity_without_polarized_part_is_accepted() {
    let s = stokes([0.0, 0.0, 0.0, 0.0]).unwrap();
    assert_eq!(s.inner().as_slice(), &[0.0; 4]);
}

#[test]
fn test_non_finite_components_are_refused() {
    for index in 0..4 {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut s = [1.0, 0.0, 0.0, 0.0];
            s[index] = bad;
            assert!(refusal(s).contains("must be finite"), "S{index} = {bad}");
        }
    }
}
