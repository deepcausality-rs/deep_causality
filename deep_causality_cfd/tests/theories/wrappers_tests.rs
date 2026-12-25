/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for the theory-layer causal wrappers (the NS-regime `PropagatingEffect`
//! wrappers), migrated out of `deep_causality_physics`'s `wrappers_tests.rs`.

use deep_causality_cfd::{
    AccelerationVector, CfdScalar, Density, KinematicViscosity, Velocity3, VelocityGradient,
    compressible_ns_continuity_rhs_effect, compressible_ns_energy_rhs_effect,
    compressible_ns_momentum_rhs, compressible_ns_momentum_rhs_effect, euler_momentum_rhs,
    euler_momentum_rhs_effect, incompressible_ns_rhs, incompressible_ns_rhs_effect,
    stokes_momentum_rhs, stokes_momentum_rhs_effect,
};
use deep_causality_core::{CausalityError, PropagatingEffect};
use deep_causality_num::Float106;
use deep_causality_physics::PhysicsError;

#[test]
fn test_incompressible_ns_rhs_effect_wrapper() {
    let u = Velocity3::<f64>::new([1.0, 0.0, 0.0]).unwrap();
    let g = VelocityGradient::<f64>::new([[0.0; 3]; 3]).unwrap();
    let lap = [0.0_f64; 3];
    let gp = [10.0_f64, 0.0, 0.0];
    let r = Density::<f64>::new(2.0).unwrap();
    let n = KinematicViscosity::<f64>::new(0.0).unwrap();
    let b = AccelerationVector::<f64>::new([0.0, -9.81, 0.0]).unwrap();
    let effect = incompressible_ns_rhs_effect(&u, &g, &lap, &gp, &r, &n, &b);
    assert!(effect.is_ok());
    let v = effect.value_cloned().unwrap().into_inner();
    assert!((v[0] - (-5.0)).abs() < 1e-12);
    assert!((v[1] - (-9.81)).abs() < 1e-12);
    assert!(v[2].abs() < 1e-12);
}

#[test]
fn test_euler_momentum_rhs_effect_wrapper() {
    let u = Velocity3::<f64>::new([1.0, 0.0, 0.0]).unwrap();
    let g = VelocityGradient::<f64>::new([[0.0; 3]; 3]).unwrap();
    let gp = [10.0_f64, 0.0, 0.0];
    let r = Density::<f64>::new(2.0).unwrap();
    let b = AccelerationVector::<f64>::new([0.0, -9.81, 0.0]).unwrap();
    let effect = euler_momentum_rhs_effect(&u, &g, &gp, &r, &b);
    assert!(effect.is_ok());
    let v = effect.value_cloned().unwrap().into_inner();
    assert!((v[0] - (-5.0)).abs() < 1e-12);
    assert!((v[1] - (-9.81)).abs() < 1e-12);
}

#[test]
fn test_euler_momentum_rhs_effect_wrapper_error_path() {
    let u = Velocity3::<f64>::new([1.0, 0.0, 0.0]).unwrap();
    let g = VelocityGradient::<f64>::new([[0.0; 3]; 3]).unwrap();
    let gp = [1.0_f64, 0.0, 0.0];
    let r = Density::<f64>::new(0.0).unwrap();
    let b = AccelerationVector::<f64>::new([0.0; 3]).unwrap();
    let effect = euler_momentum_rhs_effect(&u, &g, &gp, &r, &b);
    assert!(!effect.is_ok());
}

#[test]
fn test_compressible_ns_continuity_rhs_effect_wrapper() {
    let rho = Density::<f64>::new(2.0).unwrap();
    let u = Velocity3::<f64>::new([1.0, 0.0, 0.0]).unwrap();
    let effect = compressible_ns_continuity_rhs_effect(&rho, &u, &[3.0, 0.0, 0.0], 0.5);
    assert!(effect.is_ok());
    assert!((effect.value_cloned().unwrap() - (-4.0)).abs() < 1e-12);
}

#[test]
fn test_compressible_ns_momentum_rhs_effect_wrapper_error_path() {
    let u = Velocity3::<f64>::new([1.0, 0.0, 0.0]).unwrap();
    let g = VelocityGradient::<f64>::new([[0.0; 3]; 3]).unwrap();
    let gp = [1.0_f64, 0.0, 0.0];
    let div_tau = [0.0_f64; 3];
    let r = Density::<f64>::new(0.0).unwrap();
    let b = AccelerationVector::<f64>::new([0.0; 3]).unwrap();
    let effect = compressible_ns_momentum_rhs_effect(&u, &g, &gp, &div_tau, &r, &b);
    assert!(!effect.is_ok());
}

#[test]
fn test_compressible_ns_energy_rhs_effect_wrapper() {
    let rho = Density::<f64>::new(1.0).unwrap();
    let u = Velocity3::<f64>::new([1.0, 0.0, 0.0]).unwrap();
    let b = AccelerationVector::<f64>::new([6.0, 0.0, 0.0]).unwrap();
    let effect = compressible_ns_energy_rhs_effect(&rho, &u, 2.0, 3.0, 4.0, 5.0, &b);
    assert!(effect.is_ok());
    assert!(effect.value_cloned().unwrap().abs() < 1e-12);
}

#[test]
fn test_stokes_momentum_rhs_effect_wrapper() {
    let lap = [4.0_f64, 0.0, 0.0];
    let gp = [10.0_f64, 0.0, 0.0];
    let r = Density::<f64>::new(2.0).unwrap();
    let n = KinematicViscosity::<f64>::new(0.5).unwrap();
    let b = AccelerationVector::<f64>::new([0.0, -9.81, 0.0]).unwrap();
    let effect = stokes_momentum_rhs_effect(&lap, &gp, &r, &n, &b);
    assert!(effect.is_ok());
    let v = effect.value_cloned().unwrap().into_inner();
    assert!((v[0] - (-3.0)).abs() < 1e-12);
    assert!((v[1] - (-9.81)).abs() < 1e-12);
}

#[test]
fn test_stokes_momentum_rhs_effect_wrapper_error_path() {
    let lap = [0.0_f64; 3];
    let gp = [1.0_f64, 0.0, 0.0];
    let r = Density::<f64>::new(0.0).unwrap();
    let n = KinematicViscosity::<f64>::new(0.0).unwrap();
    let b = AccelerationVector::<f64>::new([0.0; 3]).unwrap();
    let effect = stokes_momentum_rhs_effect(&lap, &gp, &r, &n, &b);
    assert!(!effect.is_ok());
}

#[test]
fn test_incompressible_ns_rhs_effect_wrapper_error_path() {
    let u = Velocity3::<f64>::new([1.0, 0.0, 0.0]).unwrap();
    let g = VelocityGradient::<f64>::new([[0.0; 3]; 3]).unwrap();
    let lap = [0.0_f64; 3];
    let gp = [1.0_f64, 0.0, 0.0];
    let r = Density::<f64>::new(0.0).unwrap();
    let n = KinematicViscosity::<f64>::new(0.0).unwrap();
    let b = AccelerationVector::<f64>::new([0.0; 3]).unwrap();
    let effect = incompressible_ns_rhs_effect(&u, &g, &lap, &gp, &r, &n, &b);
    assert!(!effect.is_ok());
}

// =============================================================================
// Hand-computed values and error identity
// =============================================================================

/// One sample point with every component non-zero and different, so a swapped index, sign or argument
/// changes a result.
struct Point<R: CfdScalar> {
    u: Velocity3<R>,
    grad_u: VelocityGradient<R>,
    lap: [R; 3],
    grad_p: [R; 3],
    div_tau: [R; 3],
    rho: Density<R>,
    nu: KinematicViscosity<R>,
    g: AccelerationVector<R>,
}

fn lift<R: CfdScalar>(v: f64) -> R {
    R::from_f64(v).expect("a small constant lifts into R")
}

/// `u = (1, 2, 3)`, `∇u = [[1, 2, 3], [4, 5, 6], [7, 8, 10]]`, so `(u·∇)u = (14, 32, 53)`.
fn point<R: CfdScalar>(rho: f64) -> Point<R> {
    let v = |a: [f64; 3]| a.map(lift::<R>);
    Point {
        u: Velocity3::new(v([1.0, 2.0, 3.0])).unwrap(),
        grad_u: VelocityGradient::new([
            v([1.0, 2.0, 3.0]),
            v([4.0, 5.0, 6.0]),
            v([7.0, 8.0, 10.0]),
        ])
        .unwrap(),
        lap: v([4.0, -8.0, 12.0]),
        grad_p: v([2.0, 4.0, -6.0]),
        div_tau: v([8.0, -4.0, 2.0]),
        rho: Density::new(lift(rho)).unwrap(),
        nu: KinematicViscosity::new(lift(0.5)).unwrap(),
        g: AccelerationVector::new(v([10.0, 20.0, 30.0])).unwrap(),
    }
}

fn momentum_effects<R: CfdScalar + 'static>(
    p: &Point<R>,
) -> [PropagatingEffect<AccelerationVector<R>>; 4] {
    [
        incompressible_ns_rhs_effect(&p.u, &p.grad_u, &p.lap, &p.grad_p, &p.rho, &p.nu, &p.g),
        euler_momentum_rhs_effect(&p.u, &p.grad_u, &p.grad_p, &p.rho, &p.g),
        stokes_momentum_rhs_effect(&p.lap, &p.grad_p, &p.rho, &p.nu, &p.g),
        compressible_ns_momentum_rhs_effect(&p.u, &p.grad_u, &p.grad_p, &p.div_tau, &p.rho, &p.g),
    ]
}

fn momentum_kernels<R: CfdScalar>(
    p: &Point<R>,
) -> [Result<AccelerationVector<R>, PhysicsError>; 4] {
    [
        incompressible_ns_rhs(&p.u, &p.grad_u, &p.lap, &p.grad_p, &p.rho, &p.nu, &p.g),
        euler_momentum_rhs(&p.u, &p.grad_u, &p.grad_p, &p.rho, &p.g),
        stokes_momentum_rhs(&p.lap, &p.grad_p, &p.rho, &p.nu, &p.g),
        compressible_ns_momentum_rhs(&p.u, &p.grad_u, &p.grad_p, &p.div_tau, &p.rho, &p.g),
    ]
}

fn check_values<R: CfdScalar + 'static>() {
    // With ρ = 2 and ν = ½: −∇p/ρ = (−1, −2, 3), ν∇²u = (2, −4, 6), ∇·τ/ρ = (4, −2, 1). Every
    // intermediate is a small integer, so the results are exact.
    let p = point::<R>(2.0);
    let expected = [
        [-3.0, -18.0, -14.0],
        [-5.0, -14.0, -20.0],
        [11.0, 14.0, 39.0],
        [-1.0, -16.0, -19.0],
    ];
    for (effect, want) in momentum_effects(&p).into_iter().zip(expected) {
        let got = effect.value_cloned().expect("a finite result").into_inner();
        assert_eq!(got, want.map(lift::<R>));
    }

    // −(u·∇ρ + ρ∇·u) = −(0.5 − 2 + 6 + 2·1.5) = −7.5.
    let grad_rho = [0.5, -1.0, 2.0].map(lift::<R>);
    let rate = compressible_ns_continuity_rhs_effect(&p.rho, &p.u, &grad_rho, lift(1.5));
    assert_eq!(rate.value_cloned().expect("a value"), lift(-7.5));

    // −1 − 20 + 300 − 4000 + 2·(10 + 40 + 90) = −3441.
    let rate = compressible_ns_energy_rhs_effect(
        &p.rho,
        &p.u,
        lift(1.0),
        lift(20.0),
        lift(300.0),
        lift(4000.0),
        &p.g,
    );
    assert_eq!(rate.value_cloned().expect("a value"), lift(-3441.0));
}

#[test]
fn every_wrapper_gives_the_hand_computed_value_in_every_scalar_type() {
    check_values::<f32>();
    check_values::<f64>();
    check_values::<Float106>();
}

/// Each momentum kernel refuses the point, and its wrapper carries the same error.
fn assert_refused(p: &Point<f64>, kernels: &[usize]) {
    for (i, (effect, kernel)) in momentum_effects(p)
        .into_iter()
        .zip(momentum_kernels(p))
        .enumerate()
    {
        if kernels.contains(&i) {
            let err = kernel.expect_err("the kernel refuses this point");
            assert_eq!(
                effect.error(),
                Some(&CausalityError::from(err)),
                "kernel {i}"
            );
        } else {
            assert!(kernel.is_ok() && effect.is_ok(), "kernel {i}");
        }
    }
}

#[test]
fn every_momentum_wrapper_passes_the_kernel_error_on() {
    assert_refused(&point(0.0), &[0, 1, 2, 3]);
}

#[test]
fn a_non_finite_or_overflowing_term_is_refused() {
    // 0 = incompressible, 1 = Euler, 2 = Stokes, 3 = compressible. Each term reaches only the regimes
    // that contain it.
    for bad in [f64::NAN, f64::INFINITY] {
        for axis in 0..3 {
            let mut p = point(2.0);
            p.lap[axis] = bad;
            assert_refused(&p, &[0, 2]);
            let mut p = point(2.0);
            p.div_tau[axis] = bad;
            assert_refused(&p, &[3]);
        }
    }
    // (u·∇)u overflows although u and ∇u are finite.
    let mut p = point(2.0);
    p.u = Velocity3::new([1e200; 3]).unwrap();
    p.grad_u = VelocityGradient::new([[1e200; 3]; 3]).unwrap();
    assert_refused(&p, &[0, 1, 3]);
}
