/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{
    PhysicsErrorEnum, Pressure, SpecificEnthalpy, Temperature, Velocity3, VelocityGradient,
    ViscousStress, area_mach_ratio_kernel, entropy_production_rate_kernel,
    isentropic_density_ratio_kernel, isentropic_pressure_ratio_kernel,
    isentropic_temperature_ratio_kernel, specific_enthalpy_kernel, speed_of_sound_ideal_gas_kernel,
    total_enthalpy_kernel, total_pressure_isentropic_kernel, total_temperature_isentropic_kernel,
};

const TOL: f64 = 1e-6;

// =============================================================================
// speed_of_sound_ideal_gas_kernel
// =============================================================================

#[test]
fn test_speed_of_sound_air_at_room_temperature() {
    // Air at 20°C: γ ≈ 1.4, R_s ≈ 287.05 J/(kg·K), T = 293.15 K.
    // a = sqrt(1.4 · 287.05 · 293.15) = sqrt(117808.1905) = 343.23198 m/s.
    let t = Temperature::<f64>::new(293.15).unwrap();
    let a = speed_of_sound_ideal_gas_kernel(1.4, 287.05, &t).unwrap();
    assert!((a.value() - 343.231_98).abs() < 1e-5, "{}", a.value());
}

#[test]
fn test_speed_of_sound_errors_on_zero_temperature() {
    let t = Temperature::<f64>::new(0.0).unwrap();
    assert!(
        matches!(
            speed_of_sound_ideal_gas_kernel(1.4, 287.0, &t)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_speed_of_sound_errors_on_negative_gamma() {
    let t = Temperature::<f64>::new(293.15).unwrap();
    assert!(
        matches!(
            speed_of_sound_ideal_gas_kernel(-1.0, 287.0, &t)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

// =============================================================================
// specific_enthalpy_kernel
// =============================================================================

#[test]
fn test_specific_enthalpy_known_value() {
    let t = Temperature::<f64>::new(300.0).unwrap();
    let h = specific_enthalpy_kernel(1005.0_f64, &t);
    // h = 1005 · 300 = 301_500 J/kg
    assert!((h.value() - 301_500.0).abs() < TOL);
}

#[test]
fn test_specific_enthalpy_zero_at_zero_kelvin() {
    let t = Temperature::<f64>::new(0.0).unwrap();
    let h = specific_enthalpy_kernel(1005.0_f64, &t);
    assert_eq!(h.value(), 0.0);
}

// =============================================================================
// total_enthalpy_kernel
// =============================================================================

#[test]
fn test_total_enthalpy_at_rest_equals_static() {
    let h = SpecificEnthalpy::<f64>::new(3.0e5).unwrap();
    let u = Velocity3::<f64>::default();
    let h0 = total_enthalpy_kernel(&h, &u).unwrap();
    assert_eq!(h0.value(), h.value());
}

#[test]
fn test_total_enthalpy_kinetic_contribution() {
    let h = SpecificEnthalpy::<f64>::new(3.0e5).unwrap();
    let u = Velocity3::<f64>::new([100.0, 0.0, 0.0]).unwrap();
    // h_0 = 3e5 + 0.5 · 100² = 3e5 + 5000
    let h0 = total_enthalpy_kernel(&h, &u).unwrap();
    assert!((h0.value() - (3.0e5 + 5_000.0)).abs() < TOL);
}

// =============================================================================
// total_temperature_isentropic_kernel  (spec scenario)
// =============================================================================

#[test]
fn test_total_temperature_at_zero_mach_equals_static() {
    // Spec scenario: T_0 = T at M = 0.
    let t = Temperature::<f64>::new(293.15).unwrap();
    let t0 = total_temperature_isentropic_kernel(&t, 0.0, 1.4).unwrap();
    assert!((t0.value() - t.value()).abs() < TOL);
}

#[test]
fn test_total_temperature_at_mach_one_for_air() {
    // For air (γ = 1.4) at M = 1: T_0/T = 1 + 0.4/2 · 1 = 1.2.
    let t = Temperature::<f64>::new(300.0).unwrap();
    let t0 = total_temperature_isentropic_kernel(&t, 1.0, 1.4).unwrap();
    assert!((t0.value() - 360.0).abs() < TOL);
}

#[test]
fn test_total_temperature_errors_on_gamma_le_1() {
    let t = Temperature::<f64>::new(300.0).unwrap();
    assert!(
        matches!(
            total_temperature_isentropic_kernel(&t, 1.0, 1.0_f64)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            total_temperature_isentropic_kernel(&t, 1.0, 0.5_f64)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

// =============================================================================
// total_pressure_isentropic_kernel
// =============================================================================

#[test]
fn test_total_pressure_at_zero_mach_equals_static() {
    let p = Pressure::<f64>::new(101_325.0).unwrap();
    let p0 = total_pressure_isentropic_kernel(&p, 0.0, 1.4).unwrap();
    assert!((p0.value() - p.value()).abs() < 1e-6);
}

#[test]
fn test_total_pressure_at_mach_one_for_air() {
    // For air (γ = 1.4) at M = 1: p_0/p = 1.2^(1.4/0.4) = 1.2^3.5 ≈ 1.8929
    let p = Pressure::<f64>::new(101_325.0).unwrap();
    let p0 = total_pressure_isentropic_kernel(&p, 1.0, 1.4).unwrap();
    let ratio = p0.value() / p.value();
    let expected = 1.2_f64.powf(3.5);
    assert!((ratio - expected).abs() < TOL);
}

#[test]
fn test_total_pressure_errors_on_gamma_le_1() {
    let p = Pressure::<f64>::new(101_325.0).unwrap();
    assert!(
        matches!(
            total_pressure_isentropic_kernel(&p, 1.0, 1.0_f64)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

// =============================================================================
// entropy_production_rate_kernel  (spec scenario)
// =============================================================================

#[test]
fn test_entropy_production_nonneg_for_newtonian_inputs() {
    // For a Newtonian fluid, both Φ/T and κ‖∇T‖²/T² are non-negative.
    // Take τ = 2μS for a simple shear flow.
    let mu = 0.01;
    let gamma_dot = 2.0;
    // S = [[0, γ̇/2, 0], [γ̇/2, 0, 0], [0, 0, 0]]
    // τ = 2μS = [[0, μγ̇, 0], [μγ̇, 0, 0], [0, 0, 0]]
    let tau = ViscousStress::<f64>::new([
        [0.0, mu * gamma_dot, 0.0],
        [mu * gamma_dot, 0.0, 0.0],
        [0.0, 0.0, 0.0],
    ])
    .unwrap();
    let grad_u =
        VelocityGradient::<f64>::new([[0.0, gamma_dot, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]])
            .unwrap();
    let t = Temperature::<f64>::new(300.0).unwrap();
    let sigma = entropy_production_rate_kernel(&t, &tau, &grad_u, 0.0, &[0.0; 3]).unwrap();
    assert!(sigma >= 0.0);
    // Φ = τ:∇u = μγ̇·γ̇ = μ·γ̇² = 0.01·4 = 0.04. σ = 0.04/300 ≈ 1.333e-4
    assert!((sigma - 0.04 / 300.0).abs() < TOL);
}

#[test]
fn test_entropy_production_includes_heat_conduction_term() {
    // Quiescent fluid (no viscous dissipation), but with a temperature gradient
    // ⇒ entropy production via heat conduction only.
    let tau = ViscousStress::<f64>::default();
    let grad_u = VelocityGradient::<f64>::default();
    let t = Temperature::<f64>::new(300.0).unwrap();
    let kappa = 0.0257_f64; // air thermal conductivity
    let grad_t = [10.0_f64, 0.0, 0.0]; // K/m
    let sigma = entropy_production_rate_kernel(&t, &tau, &grad_u, kappa, &grad_t).unwrap();
    // σ = κ·|∇T|²/T² = 0.0257·100/90000
    let expected = 0.0257 * 100.0 / (300.0 * 300.0);
    assert!((sigma - expected).abs() < TOL);
    assert!(sigma > 0.0);
}

#[test]
fn test_entropy_production_errors_on_zero_temperature() {
    let tau = ViscousStress::<f64>::default();
    let grad_u = VelocityGradient::<f64>::default();
    let t = Temperature::<f64>::new(0.0).unwrap();
    let r = entropy_production_rate_kernel(&t, &tau, &grad_u, 1.0_f64, &[0.0; 3]);
    assert!(
        matches!(
            r.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_entropy_production_errors_on_negative_thermal_conductivity() {
    // κ < 0 would make σ < 0 (via the +κ‖∇T‖²/T² term) and break the
    // non-negativity contract advertised in the docstring.
    let tau = ViscousStress::<f64>::default();
    let grad_u = VelocityGradient::<f64>::default();
    let t = Temperature::<f64>::new(300.0).unwrap();
    let r = entropy_production_rate_kernel(&t, &tau, &grad_u, -1.0_f64, &[1.0, 0.0, 0.0]);
    assert!(
        matches!(
            r.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_entropy_production_accepts_zero_thermal_conductivity() {
    // κ = 0 is the adiabatic limit and is physically realisable.
    let tau = ViscousStress::<f64>::default();
    let grad_u = VelocityGradient::<f64>::default();
    let t = Temperature::<f64>::new(300.0).unwrap();
    let sigma =
        entropy_production_rate_kernel(&t, &tau, &grad_u, 0.0_f64, &[1.0, 0.0, 0.0]).unwrap();
    assert_eq!(sigma, 0.0);
}

// =============================================================================
// f32 precision sweep
// =============================================================================

#[test]
fn test_speed_of_sound_f32() {
    let t = Temperature::<f32>::new(293.15).unwrap();
    let a = speed_of_sound_ideal_gas_kernel(1.4_f32, 287.05, &t).unwrap();
    assert!((a.value() - 343.232_f32).abs() < 1e-3);
}

#[test]
fn test_total_temperature_f32() {
    let t = Temperature::<f32>::new(300.0).unwrap();
    let t0 = total_temperature_isentropic_kernel(&t, 1.0_f32, 1.4).unwrap();
    assert!((t0.value() - 360.0_f32).abs() < 1e-3);
}

// =============================================================================
// isentropic ratio kernels (Anderson, Modern Compressible Flow, Ch. 3)
// =============================================================================

#[test]
fn test_isentropic_ratios_at_rest_are_unity() {
    assert!((isentropic_pressure_ratio_kernel(0.0_f64, 1.4).unwrap() - 1.0).abs() < TOL);
    assert!((isentropic_temperature_ratio_kernel(0.0_f64, 1.4).unwrap() - 1.0).abs() < TOL);
    assert!((isentropic_density_ratio_kernel(0.0_f64, 1.4).unwrap() - 1.0).abs() < TOL);
}

#[test]
fn test_isentropic_temperature_ratio_known_values() {
    // T0/T = 1 + 0.2·M²: M = 1 → 1.2; M = 2 → 1.8 (γ = 1.4).
    assert!((isentropic_temperature_ratio_kernel(1.0_f64, 1.4).unwrap() - 1.2).abs() < TOL);
    assert!((isentropic_temperature_ratio_kernel(2.0_f64, 1.4).unwrap() - 1.8).abs() < TOL);
}

#[test]
fn test_isentropic_pressure_ratio_known_values() {
    // p0/p = (1 + 0.2·M²)^3.5: M = 1 → 1.2^3.5 ≈ 1.892929; M = 2 → 1.8^3.5 ≈ 7.824449.
    let p_m1 = isentropic_pressure_ratio_kernel(1.0_f64, 1.4).unwrap();
    assert!((p_m1 - 1.2_f64.powf(3.5)).abs() < TOL);
    let p_m2 = isentropic_pressure_ratio_kernel(2.0_f64, 1.4).unwrap();
    assert!((p_m2 - 1.8_f64.powf(3.5)).abs() < TOL);
    assert!((p_m2 - 7.824449).abs() < 1e-5);
}

#[test]
fn test_isentropic_density_ratio_known_value() {
    // ρ0/ρ = (1 + 0.2·M²)^2.5: M = 1 → 1.2^2.5 ≈ 1.577441.
    let d = isentropic_density_ratio_kernel(1.0_f64, 1.4).unwrap();
    assert!((d - 1.2_f64.powf(2.5)).abs() < TOL);
}

#[test]
fn test_isentropic_ratio_identity_p_equals_rho_times_t() {
    // Ideal gas: p0/p = (ρ0/ρ)·(T0/T) at every Mach.
    for &m in &[0.3_f64, 0.9, 1.0, 1.7, 3.2] {
        let p = isentropic_pressure_ratio_kernel(m, 1.4_f64).unwrap();
        let d = isentropic_density_ratio_kernel(m, 1.4_f64).unwrap();
        let t = isentropic_temperature_ratio_kernel(m, 1.4_f64).unwrap();
        assert!((p - d * t).abs() < 1e-9 * p);
    }
}

#[test]
fn test_isentropic_ratio_guards() {
    // NaN and negative Mach; γ ≤ 1 and NaN γ — all rejected on every kernel.
    assert!(
        matches!(
            isentropic_pressure_ratio_kernel(f64::NAN, 1.4)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            isentropic_pressure_ratio_kernel(-0.5_f64, 1.4)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            isentropic_pressure_ratio_kernel(1.0_f64, 1.0)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            isentropic_pressure_ratio_kernel(1.0_f64, f64::NAN)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            isentropic_temperature_ratio_kernel(f64::NAN, 1.4)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            isentropic_temperature_ratio_kernel(1.0_f64, 0.9)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            isentropic_density_ratio_kernel(f64::INFINITY, 1.4)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            isentropic_density_ratio_kernel(1.0_f64, f64::INFINITY)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_isentropic_pressure_ratio_rises_monotonically_with_mach() {
    // p0/p = (1 + (gamma-1)/2 M^2)^(gamma/(gamma-1)) is 1 at rest and strictly increasing in M,
    // because the base grows with M^2 and the exponent is positive for gamma > 1. The calls below
    // take different Mach numbers; two calls with identical arguments cannot fail for any
    // deterministic implementation.
    let at_rest = isentropic_pressure_ratio_kernel(0.0_f64, 1.4).unwrap();
    assert!((at_rest - 1.0).abs() < TOL, "p0/p must be 1 at M = 0");

    let machs = [0.0_f64, 0.3, 0.9, 1.0, 1.37, 2.5, 4.0];
    for pair in machs.windows(2) {
        let lo = isentropic_pressure_ratio_kernel(pair[0], 1.4).unwrap();
        let hi = isentropic_pressure_ratio_kernel(pair[1], 1.4).unwrap();
        assert!(
            hi > lo,
            "p0/p must increase with M: {} at M = {} against {} at M = {}",
            hi,
            pair[1],
            lo,
            pair[0]
        );
        assert!(lo >= 1.0 - TOL, "p0/p must never fall below 1");
    }
}

// =============================================================================
// area_mach_ratio_kernel (Anderson, Modern Compressible Flow, Ch. 5)
// =============================================================================

#[test]
fn test_area_mach_ratio_is_unity_at_throat() {
    // A/A* = 1 exactly at M = 1.
    let r = area_mach_ratio_kernel(1.0_f64, 1.4).unwrap();
    assert!((r - 1.0).abs() < TOL);
}

#[test]
fn test_area_mach_ratio_known_values() {
    // γ = 1.4 closed-form checks: M = 0.5 → 1.339844; M = 2 → 1.6875 (exact: 27/16).
    let sub = area_mach_ratio_kernel(0.5_f64, 1.4).unwrap();
    assert!((sub - 1.339_844).abs() < 1e-5);
    let sup = area_mach_ratio_kernel(2.0_f64, 1.4).unwrap();
    assert!((sup - 1.6875).abs() < 1e-9);
}

#[test]
fn test_area_mach_ratio_monotone_on_each_branch() {
    // Strictly decreasing on the subsonic branch, strictly increasing on the
    // supersonic branch, with the minimum A/A* = 1 at the throat.
    let subsonic = [0.1_f64, 0.3, 0.5, 0.7, 0.9];
    for w in subsonic.windows(2) {
        let a = area_mach_ratio_kernel(w[0], 1.4_f64).unwrap();
        let b = area_mach_ratio_kernel(w[1], 1.4_f64).unwrap();
        assert!(a > b, "subsonic branch must decrease toward the throat");
        assert!(b > 1.0);
    }
    let supersonic = [1.1_f64, 1.5, 2.0, 3.0, 4.0];
    for w in supersonic.windows(2) {
        let a = area_mach_ratio_kernel(w[0], 1.4_f64).unwrap();
        let b = area_mach_ratio_kernel(w[1], 1.4_f64).unwrap();
        assert!(
            b > a,
            "supersonic branch must increase away from the throat"
        );
        assert!(a > 1.0);
    }
}

#[test]
fn test_area_mach_ratio_guards() {
    // M = 0 diverges (division by M); NaN/negative M and γ ≤ 1 are rejected.
    assert!(
        matches!(
            area_mach_ratio_kernel(0.0_f64, 1.4).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            area_mach_ratio_kernel(-1.0_f64, 1.4).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            area_mach_ratio_kernel(f64::NAN, 1.4).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            area_mach_ratio_kernel(2.0_f64, 1.0).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            area_mach_ratio_kernel(2.0_f64, f64::NAN).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_area_mach_ratio_has_its_minimum_at_the_throat() {
    // A/A* >= 1 everywhere with equality only at M = 1. That is a property of the function;
    // calling it twice with identical arguments is a property of Rust.
    for m in [0.2_f64, 0.5, 0.9, 1.0, 1.5, 2.5, 4.0] {
        let ratio = area_mach_ratio_kernel(m, 1.4).unwrap();
        assert!(ratio >= 1.0 - 1e-12, "A/A* = {ratio} at M = {m} is below 1");
        if (m - 1.0).abs() > 1e-9 {
            assert!(
                ratio > 1.0 + 1e-9,
                "A/A* must exceed 1 away from the throat"
            );
        }
    }
}

// =============================================================================
// Values away from M = 1 and γ = 1.4, and refusals
// =============================================================================

#[test]
fn test_isentropic_relations_at_mach_three_and_gamma_six_fifths() {
    // The stagnation factor is 1 + 0.1·9 = 1.9. The exponents are 6 for pressure and 5 for
    // density: 1.9⁶ = 47.045881 and 1.9⁵ = 24.76099. A/A* = (1.9/1.1)^5.5/3.
    let (m, gamma) = (3.0_f64, 1.2);
    let close = |got: f64, want: f64| assert!((got - want).abs() < 1e-12 * want, "{got} vs {want}");
    close(isentropic_temperature_ratio_kernel(m, gamma).unwrap(), 1.9);
    close(
        isentropic_pressure_ratio_kernel(m, gamma).unwrap(),
        47.045_881,
    );
    close(
        isentropic_density_ratio_kernel(m, gamma).unwrap(),
        24.760_99,
    );
    close(
        area_mach_ratio_kernel(m, gamma).unwrap(),
        6.735_406_041_776_027,
    );
    let p0 = total_pressure_isentropic_kernel(&Pressure::new(1.0e4).unwrap(), m, gamma).unwrap();
    close(p0.value(), 470_458.81);
    let t0 = total_temperature_isentropic_kernel(&Temperature::new(200.0).unwrap(), m, gamma);
    close(t0.unwrap().value(), 380.0);
}

#[test]
fn test_total_enthalpy_counts_every_velocity_component() {
    let h = SpecificEnthalpy::<f64>::new(1.5).unwrap();
    let u = Velocity3::<f64>::new([3.0, 4.0, 12.0]).unwrap();
    assert_eq!(total_enthalpy_kernel(&h, &u).unwrap().value(), 86.0);
}

#[test]
fn test_entropy_production_on_full_inputs() {
    // τ:∇u = 59 and |∇T|² = 9: 59/2 + 0.5·9/4.
    let tau = ViscousStress::new([[2.0, 1.0, 0.0], [1.0, 3.0, -1.0], [0.0, -1.0, 5.0]]).unwrap();
    let g = VelocityGradient::new([[1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0, 10.0]]).unwrap();
    let t = Temperature::<f64>::new(2.0).unwrap();
    let sigma = entropy_production_rate_kernel(&t, &tau, &g, 0.5, &[1.0, 2.0, 2.0]).unwrap();
    assert_eq!(sigma, 30.625);
}

#[test]
fn test_total_state_kernels_refuse_a_mach_number_or_gamma_outside_the_domain() {
    let p = Pressure::<f64>::new(1.0e5).unwrap();
    let t = Temperature::<f64>::new(300.0).unwrap();
    for (mach, gamma, message) in [
        (-0.5, 1.4, "Mach number"),
        (f64::NAN, 1.4, "Mach number"),
        (f64::INFINITY, 1.4, "Mach number"),
        (2.0, f64::NAN, "γ must be"),
        (2.0, f64::INFINITY, "γ must be"),
    ] {
        for err in [
            total_pressure_isentropic_kernel(&p, mach, gamma).unwrap_err(),
            total_temperature_isentropic_kernel(&t, mach, gamma).unwrap_err(),
        ] {
            assert!(
                matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m) if m.contains(message)),
                "M = {mach}, γ = {gamma}: {err:?}"
            );
        }
    }
}

#[test]
fn test_speed_of_sound_refuses_two_negative_factors() {
    let t = Temperature::<f64>::new(293.15).unwrap();
    let err = speed_of_sound_ideal_gas_kernel(-1.4, -287.0, &t).unwrap_err();
    assert!(
        matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m) if m.contains("must be positive")),
        "{err:?}"
    );
}

#[test]
fn test_entropy_production_refuses_non_finite_inputs() {
    let tau = ViscousStress::<f64>::default();
    let g = VelocityGradient::<f64>::default();
    let t = Temperature::<f64>::new(300.0).unwrap();
    for bad in [f64::NAN, f64::INFINITY] {
        let err = entropy_production_rate_kernel(&t, &tau, &g, bad, &[1.0, 0.0, 0.0]).unwrap_err();
        assert!(
            matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m)
                if m.contains("thermal_conductivity")),
            "{err:?}"
        );
        let err = entropy_production_rate_kernel(&t, &tau, &g, 1.0, &[bad, 0.0, 0.0]).unwrap_err();
        assert!(
            matches!(&err.0, PhysicsErrorEnum::NumericalInstability(m) if m.contains("finite")),
            "{err:?}"
        );
    }
}

#[test]
fn test_total_enthalpy_refuses_an_overflowing_kinetic_term() {
    let h = SpecificEnthalpy::<f32>::new(0.0).unwrap();
    let u = Velocity3::<f32>::new([1.0e20, 0.0, 0.0]).unwrap();
    let err = total_enthalpy_kernel(&h, &u).unwrap_err();
    assert!(
        matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m) if m.contains("finite")),
        "{err:?}"
    );
}

#[test]
fn test_isentropic_relations_match_naca_report_1135() {
    // NACA Report 1135 (1953), γ = 7/5: M, p/p_t, ρ/ρ_t, T/T_t, A/A*, and half a unit of the last
    // printed digit of A/A*. Table I (subsonic) and Table II (supersonic).
    for (mach, p, rho, t, area, area_tol) in [
        (0.5_f64, 0.8430, 0.8852, 0.9524, 1.3398, 5.1e-5),
        (0.8, 0.6560, 0.7400, 0.8865, 1.0382, 5.1e-5),
        (2.2, 0.09352, 0.1841, 0.5081, 2.005, 5.1e-4),
        (2.5, 0.05853, 0.1317, 0.4444, 2.637, 5.1e-4),
    ] {
        let p_ratio = isentropic_pressure_ratio_kernel(mach, 1.4).unwrap();
        let rho_ratio = isentropic_density_ratio_kernel(mach, 1.4).unwrap();
        let t_ratio = isentropic_temperature_ratio_kernel(mach, 1.4).unwrap();
        let a_ratio = area_mach_ratio_kernel(mach, 1.4).unwrap();
        assert!((1.0 / p_ratio - p).abs() < 5.1e-5, "p/p_t at M = {mach}");
        assert!((1.0 / rho_ratio - rho).abs() < 5.1e-5, "rho at M = {mach}");
        assert!((1.0 / t_ratio - t).abs() < 5.1e-5, "T/T_t at M = {mach}");
        assert!((a_ratio - area).abs() < area_tol, "A/A* at M = {mach}");
    }
}

#[test]
fn test_entropy_production_refuses_a_non_finite_temperature() {
    let tau = ViscousStress::<f64>::default();
    let g = VelocityGradient::<f64>::default();
    for bad in [f64::NAN, f64::INFINITY] {
        let t = Temperature::new_unchecked(bad);
        let err = entropy_production_rate_kernel(&t, &tau, &g, 1.0, &[1.0, 0.0, 0.0]).unwrap_err();
        assert!(
            matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m) if m.contains("temperature")),
            "{err:?}"
        );
    }
}

#[test]
fn test_isentropic_ratios_refuse_an_overflowing_result() {
    // At γ = 1.4 and M = 1e15 the pressure, density and area ratios are about 4e102, 2e73 and 5e72. At M = 1e20, M²
    // itself is above the range of f32.
    for err in [
        isentropic_pressure_ratio_kernel(1.0e15_f32, 1.4).unwrap_err(),
        isentropic_density_ratio_kernel(1.0e15_f32, 1.4).unwrap_err(),
        area_mach_ratio_kernel(1.0e15_f32, 1.4).unwrap_err(),
        isentropic_temperature_ratio_kernel(1.0e20_f32, 1.4).unwrap_err(),
    ] {
        assert!(
            matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m) if m.contains("finite")),
            "{err:?}"
        );
    }
}
