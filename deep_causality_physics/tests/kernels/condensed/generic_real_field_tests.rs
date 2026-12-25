/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Generic real-field coverage for the condensed-matter kernels.
//!
//! Runs the constant accessors and the kernels with a scalar closed form at `f32` and `f64`.
//! `moire_tests` and `qgt_tests` check their kernels at several scalar types themselves.

use deep_causality_algebra::RealField;
use deep_causality_haft::Functor;
use deep_causality_multivector::{CausalMultiVector, CausalMultiVectorWitness, Metric};
use deep_causality_num::FromPrimitive;
use deep_causality_num_complex::Complex;
use deep_causality_physics::{
    Concentration, Energy, GRAPHENE_LATTICE_CONST, Length, Mobility, OrderParameter, QuantumMetric,
    REDUCED_PLANCK_CONSTANT, cahn_hilliard_flux_kernel, effective_band_drude_weight_kernel,
    ginzburg_landau_free_energy_kernel, graphene_lattice_const, real_from_f64,
    reduced_planck_constant,
};
use deep_causality_tensor::CausalTensor;

// ---------------------------------------------------------------------------
// Constant accessors
// ---------------------------------------------------------------------------

fn check_constants<R: RealField + FromPrimitive + core::fmt::Debug>() {
    // The typed accessor agrees with the raw `f64` constant cast through the
    // shared primitive.
    assert_eq!(
        graphene_lattice_const::<R>(),
        real_from_f64::<R>(GRAPHENE_LATTICE_CONST)
    );
    assert_eq!(
        reduced_planck_constant::<R>(),
        real_from_f64::<R>(REDUCED_PLANCK_CONSTANT)
    );
    // Both are strictly positive physical scales.
    assert!(graphene_lattice_const::<R>() > R::zero());
    assert!(reduced_planck_constant::<R>() > R::zero());
}

#[test]
fn constants_accessors_f32() {
    check_constants::<f32>();
}

#[test]
fn constants_accessors_f64() {
    check_constants::<f64>();
}

#[test]
fn real_from_f64_round_trips_both_precisions() {
    assert_eq!(real_from_f64::<f32>(2.5), 2.5_f32);
    assert_eq!(real_from_f64::<f64>(2.5), 2.5_f64);
}

// ---------------------------------------------------------------------------
// Ginzburg–Landau free energy
// ---------------------------------------------------------------------------

fn run_ginzburg<R: RealField + FromPrimitive + core::iter::Sum>() {
    let psi = OrderParameter::new(Complex::new(real_from_f64::<R>(1.0), R::zero()));
    let alpha = real_from_f64::<R>(1.0);
    let beta = real_from_f64::<R>(2.0);
    let grad = CausalMultiVector::new(vec![R::zero(); 4], Metric::Euclidean(2)).unwrap();
    let grad_c = CausalMultiVectorWitness::fmap(grad, |x| Complex::new(x, R::zero()));

    let res = ginzburg_landau_free_energy_kernel::<R>(psi, alpha, beta, &grad_c, None);
    assert!(res.is_ok());
    // F = α|ψ|² + (β/2)|ψ|⁴ = 1·1 + 1·1 = 2.
    let f = res.unwrap().value();
    let tol = real_from_f64::<R>(1.0e-4);
    assert!((f - real_from_f64::<R>(2.0)).abs() < tol);
}

#[test]
fn ginzburg_f32() {
    run_ginzburg::<f32>();
}

#[test]
fn ginzburg_f64() {
    run_ginzburg::<f64>();
}

// ---------------------------------------------------------------------------
// Cahn–Hilliard flux
// ---------------------------------------------------------------------------

fn run_cahn<R: RealField + FromPrimitive>() {
    let conc =
        Concentration::new(CausalTensor::new(vec![real_from_f64::<R>(0.5)], vec![1]).unwrap())
            .unwrap();
    let m = Mobility::new(real_from_f64::<R>(2.0)).unwrap();
    let grad = deep_causality_physics::ChemicalPotentialGradient::new(
        CausalTensor::new(vec![real_from_f64::<R>(10.0)], vec![1]).unwrap(),
    );

    let res = cahn_hilliard_flux_kernel::<R>(&conc, m, &grad);
    assert!(res.is_ok());
    // M(c) = 2·0.5·0.5 = 0.5, J = -0.5·10 = -5.
    let j = res.unwrap().data()[0];
    let tol = real_from_f64::<R>(1.0e-4);
    assert!((j - real_from_f64::<R>(-5.0)).abs() < tol);
}

#[test]
fn cahn_f32() {
    run_cahn::<f32>();
}

#[test]
fn cahn_f64() {
    run_cahn::<f64>();
}

// ---------------------------------------------------------------------------
// Drude weight
// ---------------------------------------------------------------------------

fn run_drude<R: RealField + FromPrimitive>() {
    let en = Energy::new(real_from_f64::<R>(1.0)).unwrap();
    let e0 = Energy::new(real_from_f64::<R>(0.5)).unwrap();
    let curv = real_from_f64::<R>(0.3);
    let g = QuantumMetric::new(real_from_f64::<R>(0.2)).unwrap();
    let a = Length::new(real_from_f64::<R>(1.0)).unwrap();

    let res = effective_band_drude_weight_kernel::<R>(en, e0, curv, g, a);
    assert!(res.is_ok());
    // (curvature + band gap * metric) a^2 = 0.3 + 0.5 * 0.2 = 0.4.
    let d = res.unwrap().value();
    assert!((d - real_from_f64::<R>(0.4)).abs() < real_from_f64::<R>(1.0e-6));
}

#[test]
fn drude_f32() {
    run_drude::<f32>();
}

#[test]
fn drude_f64() {
    run_drude::<f64>();
}
