/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Physics verification tests for LatticeGaugeField.
//!
//! These tests verify the implementation against known analytical results
//! from lattice gauge theory.
//!
//! ## Reference
//! M. Creutz, *Quarks, Gluons and Lattices*, Cambridge University Press (1983)

use deep_causality_num::Float106;
use deep_causality_num_complex::Complex;
use deep_causality_stats::Xoshiro256;
use deep_causality_topology::{ActionCoeffs, LatticeComplex, LatticeGaugeField, U1};
use std::sync::Arc;

/// Tolerance for f64 comparisons (~15-16 significant digits)
const EPSILON: f64 = 1e-12;

/// Compute I₀(x) using series expansion.
/// I₀(x) = Σ_{k=0}^∞ (x/2)^{2k} / (k!)²
fn bessel_i0(x: f64) -> f64 {
    let half_x = x / 2.0;
    let half_x_sq = half_x * half_x;

    let mut sum = 1.0;
    let mut term = 1.0;

    for k in 1..=80 {
        let k_f = k as f64;
        term = term * half_x_sq / (k_f * k_f);
        sum += term;
        if term.abs() < 1e-16 * sum.abs() {
            break;
        }
    }
    sum
}

/// Compute I₁(x) using series expansion.
/// I₁(x) = Σ_{k=0}^∞ (x/2)^{2k+1} / (k! (k+1)!)
fn bessel_i1(x: f64) -> f64 {
    let half_x = x / 2.0;
    let half_x_sq = half_x * half_x;

    let mut sum = half_x;
    let mut term = half_x;

    for k in 1..=80 {
        let k_f = k as f64;
        let k_plus_1 = (k + 1) as f64;
        term = term * half_x_sq / (k_f * k_plus_1);
        sum += term;
        if term.abs() < 1e-16 * sum.abs() {
            break;
        }
    }
    sum
}

/// Compute I₁(β) / I₀(β) - the exact average plaquette for 2D U(1)
fn bessel_ratio(x: f64) -> f64 {
    bessel_i1(x) / bessel_i0(x)
}

/// The mean plaquette of a thermalized 8x8 U(1) field, over `sweeps` sweeps after as many
/// discarded ones as a quarter of them.
fn thermalized_plaquette(beta: f64, width: f64, sweeps: u32) -> f64 {
    let lattice = Arc::new(LatticeComplex::new([8, 8], [true, true]));
    let mut rng = Xoshiro256::from_seed(61);
    let mut field: LatticeGaugeField<U1, 2, Complex<f64>, f64> =
        LatticeGaugeField::identity(lattice, beta);
    for _ in 0..sweeps / 4 {
        field.try_metropolis_sweep(width, &mut rng).unwrap();
    }
    let mut sum = 0.0;
    for _ in 0..sweeps {
        field.try_metropolis_sweep(width, &mut rng).unwrap();
        sum += field.try_average_plaquette().unwrap();
    }
    sum / f64::from(sweeps)
}

/// Strong coupling: `<P> = β/2 - β³/16 + O(β⁵)` for U(1).
#[test]
fn test_strong_coupling_expansion() {
    let beta = 0.4;
    let expansion = beta / 2.0 - beta * beta * beta / 16.0;
    assert!((bessel_ratio(beta) - expansion).abs() < 2e-4);
    let measured = thermalized_plaquette(beta, 3.0, 2000);
    // The standard error of 2000 sweeps over 64 plaquettes is about 0.003 with autocorrelation.
    assert!(
        (measured - expansion).abs() < 0.01,
        "{measured}, {expansion}"
    );
}

/// Weak coupling: `<P> = 1 - 1/(2β) - 1/(8β²) + O(1/β³)` for U(1).
#[test]
fn test_weak_coupling_limit() {
    let beta = 20.0;
    let expansion = 1.0 - 1.0 / (2.0 * beta) - 1.0 / (8.0 * beta * beta);
    assert!((bessel_ratio(beta) - expansion).abs() < 2e-5);
    let measured = thermalized_plaquette(beta, 0.4, 1000);
    // The torus fixes the total flux, which removes one of 64 modes: 1/(2β) shrinks by 1/64.
    assert!(
        (measured - expansion).abs() < 0.0015,
        "{measured}, {expansion}"
    );
}

/// The equilibrium plaquette is `I₁(β)/I₀(β)`.
#[test]
fn test_thermalization_to_bessel_ratio() {
    let beta = 2.0;
    let measured = thermalized_plaquette(beta, 1.2, 1000);
    let exact = bessel_ratio(beta);
    assert!((measured - exact).abs() < 0.01, "{measured}, {exact}");
}

/// A hot start has independent uniform phases, so the plaquettes average to zero with a standard
/// deviation of `1/√(2V)`.
#[test]
fn test_hot_start_plaquette_averages_to_zero() {
    let lattice = Arc::new(LatticeComplex::new([32, 32], [true, true]));
    let field: LatticeGaugeField<U1, 2, Complex<f64>, f64> =
        LatticeGaugeField::random(lattice, 2.0, &mut Xoshiro256::from_seed(62));
    let average = field.try_average_plaquette().unwrap();
    assert!(average.abs() < 4.0 / 2048.0_f64.sqrt(), "{average}");
    // S = β V (1 - <P>)
    let action = field.try_wilson_action().unwrap();
    assert!((action - 2048.0 * (1.0 - average)).abs() < 1e-9);
}

/// `c₀ + 8c₁ = 1` and `12 c₁ = -1` hold at the working precision.
#[test]
fn test_coefficients_carry_the_working_precision() {
    let one = Float106::from(1.0);
    let eight = Float106::from(8.0);
    let symanzik = ActionCoeffs::<Float106>::try_symanzik().unwrap();
    let defect = symanzik.c1 * Float106::from(12.0) + one;
    assert!(defect.to_f64().abs() < 1e-30, "{defect:?}");
    for coeffs in [
        symanzik,
        ActionCoeffs::try_iwasaki().unwrap(),
        ActionCoeffs::try_dbw2().unwrap(),
    ] {
        let defect = coeffs.c0 + eight * coeffs.c1 - one;
        assert!(defect.to_f64().abs() < 1e-30, "{defect:?}");
    }
}

/// Test Symanzik action coefficients: c₁ = -1/12, c₀ + 8c₁ = 1
#[test]
fn test_symanzik_coefficients() {
    let coeffs: ActionCoeffs<f64> = ActionCoeffs::try_symanzik().unwrap();

    let expected_c1 = -1.0 / 12.0;
    let expected_c0 = 1.0 + 8.0 / 12.0; // = 1 - 8*c₁ = 1 - 8*(-1/12) = 5/3

    assert!(
        (coeffs.c1 - expected_c1).abs() < EPSILON,
        "Symanzik c₁ should be -1/12 = {}, got {}",
        expected_c1,
        coeffs.c1
    );
    assert!(
        (coeffs.c0 - expected_c0).abs() < EPSILON,
        "Symanzik c₀ should be {}, got {}",
        expected_c0,
        coeffs.c0
    );

    // Normalization: c₀ + 8c₁ = 1
    let normalization = coeffs.c0 + 8.0 * coeffs.c1;
    assert!(
        (normalization - 1.0).abs() < EPSILON,
        "Symanzik normalization c₀ + 8c₁ should be 1, got {}",
        normalization
    );
}

/// Test Iwasaki action coefficients: c₁ = -0.331
#[test]
fn test_iwasaki_coefficients() {
    let coeffs: ActionCoeffs<f64> = ActionCoeffs::try_iwasaki().unwrap();

    let expected_c1 = -0.331;
    assert!(
        (coeffs.c1 - expected_c1).abs() < EPSILON,
        "Iwasaki c₁ should be {}, got {}",
        expected_c1,
        coeffs.c1
    );

    // Normalization: c₀ + 8c₁ = 1
    let normalization = coeffs.c0 + 8.0 * coeffs.c1;
    assert!(
        (normalization - 1.0).abs() < EPSILON,
        "Iwasaki normalization c₀ + 8c₁ should be 1, got {}",
        normalization
    );
}

/// Test DBW2 action coefficients: c₁ = -1.4088
#[test]
fn test_dbw2_coefficients() {
    let coeffs: ActionCoeffs<f64> = ActionCoeffs::try_dbw2().unwrap();

    let expected_c1 = -1.4088;
    assert!(
        (coeffs.c1 - expected_c1).abs() < EPSILON,
        "DBW2 c₁ should be {}, got {}",
        expected_c1,
        coeffs.c1
    );

    // Normalization: c₀ + 8c₁ = 1
    let normalization = coeffs.c0 + 8.0 * coeffs.c1;
    assert!(
        (normalization - 1.0).abs() < EPSILON,
        "DBW2 normalization c₀ + 8c₁ should be 1, got {}",
        normalization
    );
}
