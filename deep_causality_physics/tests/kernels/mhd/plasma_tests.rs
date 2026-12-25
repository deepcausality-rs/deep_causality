/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::fmt::Debug;
use deep_causality_algebra::RealField;
use deep_causality_multivector::{CausalMultiVector, Metric};
use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_physics::{
    Density, ElectronDensity, Mass, PhysicalField, PhysicsError, PhysicsErrorEnum, Speed,
    Temperature, alfven_speed_kernel, debye_length_kernel, larmor_radius_kernel,
    magnetic_pressure_kernel, plasma_frequency_kernel,
};

#[test]
fn test_plasma_frequency_matches_reference() {
    // ω_p = √(n_e e²/(ε₀ m_e)).
    //
    // Provenance: evaluated from the CODATA 2022 values of e, ε₀ and m_e at n_e = 1e18 m⁻³.
    // This kernel reads its constants internally, so pinning the full-precision value checks
    // the constants as well as the formula — a fixture that left them at 1 could not.
    //
    // Cross-checked against the NRL Plasma Formulary's practical form,
    // ω_pe = 5.64e4 · √(n_cm⁻³) rad/s, which gives 5.64e10 for n = 1e12 cm⁻³. The two agree to
    // 2.6e-4, which is the rounding of NRL's three-digit coefficient; the assertion below uses
    // the CODATA value because it is the more precise of the two.
    const OMEGA_P_1E18: f64 = 56_414_602_254.294_99;

    let n_e = ElectronDensity::<f64>::new(1.0e18).unwrap();
    let w = plasma_frequency_kernel(n_e).unwrap();
    assert!(
        (w.value() - OMEGA_P_1E18).abs() / OMEGA_P_1E18 < 1e-12,
        "omega_p = {}, expected {OMEGA_P_1E18}",
        w.value()
    );

    // ω_p ∝ √n_e: a millionfold drop in density lowers the frequency by exactly a thousand.
    // The exponent is what this pins; the absolute value above cannot distinguish √n from n.
    let sparse = plasma_frequency_kernel(ElectronDensity::<f64>::new(1.0e12).unwrap()).unwrap();
    assert!(
        (sparse.value() * 1000.0 - w.value()).abs() / w.value() < 1e-12,
        "omega_p(1e12) * 1000 = {}, expected {}",
        sparse.value() * 1000.0,
        w.value()
    );
}

#[test]
fn test_plasma_frequency_matches_the_published_coefficient() {
    // Gibbon, arXiv:1705.10529, Eq. 11: 5.6e4 (n_e / cm^-3)^(1/2) s^-1, given to two digits.
    let density = ElectronDensity::<f64>::new(1.0e6).unwrap();
    let omega = plasma_frequency_kernel(density).unwrap().value();
    assert!((omega - 5.6e4).abs() < 0.05e4, "{omega}");
}

fn check_plasma_frequency<R: RealField + FromPrimitive + Debug>(tolerance: f64) {
    // The CODATA 2022 value above, scaled by √n_e to the densities of a re-entry plasma.
    for (n_e, want) in [
        (1.0e16, 5.641_460_225_429_499e9),
        (1.0e18, 5.641_460_225_429_499e10),
        (1.0e20, 5.641_460_225_429_5e11),
    ] {
        let density = ElectronDensity::new(R::from_f64(n_e).unwrap()).unwrap();
        let got = plasma_frequency_kernel(density).unwrap().value();
        let error = (got.to_f64().unwrap() - want).abs() / want;
        assert!(error <= tolerance, "n_e = {n_e}: {got:?}, expected {want}");
    }
}

#[test]
fn test_plasma_frequency_at_each_scalar_type() {
    // Four units of rounding. The reference and the constants are f64 literals, which bounds
    // the agreement at Float106.
    check_plasma_frequency::<BFloat16>(4.0 * 2.0_f64.powi(-8));
    check_plasma_frequency::<f32>(4.0 * 2.0_f64.powi(-24));
    check_plasma_frequency::<f64>(4.0 * 2.0_f64.powi(-53));
    check_plasma_frequency::<Float106>(4.0 * 2.0_f64.powi(-53));
}

#[test]
fn test_plasma_frequency_zero_density_errors() {
    // PlasmaFrequency requires a strictly positive value, so n_e = 0 (no plasma)
    // surfaces as an error; the blackout trigger treats that as link-available.
    let n_e = ElectronDensity::<f64>::new(0.0).unwrap();
    assert!(
        matches!(
            plasma_frequency_kernel(n_e).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_plasma_frequency_monotonic() {
    let lo = plasma_frequency_kernel(ElectronDensity::<f64>::new(1.0e17).unwrap()).unwrap();
    let hi = plasma_frequency_kernel(ElectronDensity::<f64>::new(1.0e19).unwrap()).unwrap();
    assert!(hi.value() > lo.value());
}

#[test]
fn test_debye_length() {
    // Provenance: λ_D = √(ε₀ k_B T_e / (n_e e²)) evaluated at the fixture's own constants,
    // ε₀ = 8.854e-12 F/m and e = 1.602e-19 C, with T = 100 K and n = 1e18 m⁻³.
    const LAMBDA_D_100K: f64 = 6.901_585_751_398_446e-7;

    let t = Temperature::new(100.0).unwrap();
    let n = 1e18;
    let eps0 = 8.854e-12;
    let e = 1.602e-19;

    let lambda = debye_length_kernel(t, n, eps0, e).unwrap();
    assert!(
        (lambda.value() - LAMBDA_D_100K).abs() / LAMBDA_D_100K < 1e-12,
        "lambda_D = {}, expected {LAMBDA_D_100K}",
        lambda.value()
    );
}

#[test]
fn test_debye_length_matches_codata_reference_at_one_electronvolt() {
    // The standard plasma-physics reference point: a 1 eV electron temperature.
    //
    // Provenance: λ_D = √(ε₀ k_B T_e / (n_e e²)) evaluated from CODATA 2022 ε₀, e and k_B at
    // T_e = 1 eV (= e/k_B = 11604.518121550082 K) and n_e = 1e18 m⁻³.
    //
    // Cross-checked against the NRL Plasma Formulary's practical form,
    // λ_D = 7.43e2 · √(T_eV / n_cm⁻³) cm, which gives 7.43e-6 m for these inputs. The two agree
    // to 5.3e-4, the rounding of NRL's three-digit coefficient.
    const T_ONE_EV_KELVIN: f64 = 11_604.518_121_550_082;
    const LAMBDA_D_1EV: f64 = 7.433_941_997_219_252e-6;

    let t = Temperature::new(T_ONE_EV_KELVIN).unwrap();
    let lambda = debye_length_kernel(t, 1.0e18, 8.854_187_818_8e-12, 1.602_176_634e-19).unwrap();
    assert!(
        (lambda.value() - LAMBDA_D_1EV).abs() / LAMBDA_D_1EV < 1e-12,
        "lambda_D = {}, expected {LAMBDA_D_1EV}",
        lambda.value()
    );
}

#[test]
fn test_debye_length_scales_as_sqrt_temperature_over_density() {
    // λ_D ∝ √(T/n). Quadrupling T doubles it; quadrupling n halves it. The pinned values above
    // fix one point; these fix the two exponents, which a single point cannot.
    let eps0 = 8.854_187_818_8e-12_f64;
    let e = 1.602_176_634e-19_f64;
    let base = debye_length_kernel(Temperature::<f64>::new(1000.0).unwrap(), 1.0e18, eps0, e)
        .unwrap()
        .value();

    let hot = debye_length_kernel(Temperature::<f64>::new(4000.0).unwrap(), 1.0e18, eps0, e)
        .unwrap()
        .value();
    assert!(
        (hot - 2.0 * base).abs() / base < 1e-12,
        "4x temperature gave {hot}, expected {}",
        2.0 * base
    );

    let dense = debye_length_kernel(Temperature::<f64>::new(1000.0).unwrap(), 4.0e18, eps0, e)
        .unwrap()
        .value();
    assert!(
        (dense - 0.5 * base).abs() / base < 1e-12,
        "4x density gave {dense}, expected {}",
        0.5 * base
    );
}

#[test]
fn test_debye_length_zero_density_error() {
    // density_n <= 0 -> Singularity (plasma.rs:31-33).
    let t = Temperature::new(100.0).unwrap();
    assert!(
        matches!(
            debye_length_kernel(t, 0.0, 8.854e-12, 1.602e-19)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
    let t2 = Temperature::new(100.0).unwrap();
    assert!(
        matches!(
            debye_length_kernel(t2, -1.0, 8.854e-12, 1.602e-19)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
}

#[test]
fn test_debye_length_non_positive_permittivity_error() {
    // epsilon_0 <= 0 -> PhysicalInvariantBroken (plasma.rs:34-38).
    let t = Temperature::new(100.0).unwrap();
    assert!(
        matches!(
            debye_length_kernel(t, 1e18, 0.0, 1.602e-19).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    let t2 = Temperature::new(100.0).unwrap();
    assert!(
        matches!(
            debye_length_kernel(t2, 1e18, -1.0, 1.602e-19)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

// NOTE on plasma.rs:41-42 — the `ok_or_else` closure body for
// `R::from_f64(BOLTZMANN_CONSTANT)`. `from_f64` is infallible for every
// concrete `RealField` used by this crate (f32/f64 always return `Some`), so
// the closure can never run. It is a defensive guard with no reachable input
// and is therefore left uncovered by design.

#[test]
fn test_larmor_radius() {
    let m = Mass::new(1.0).unwrap();
    let v = Speed::new(10.0).unwrap();
    let q = 1.0;

    let b_vec = CausalMultiVector::new(vec![0.0, 5.0, 0.0, 0.0], Metric::Euclidean(2)).unwrap();
    let b = PhysicalField::<f64>::new(b_vec);

    let res = larmor_radius_kernel(m, v, q, &b);
    assert!(res.is_ok());
    // r = mv/qB = 1*10 / 1*5 = 2
    assert!((res.unwrap().value() - 2.0).abs() < 1e-10);
}

#[test]
fn test_larmor_radius_matches_codata_reference_for_electron_and_proton() {
    // The fixture above sets m = q = 1, where the particle's identity cannot influence the
    // answer. These use the real masses and charge, so a formula that dropped or misplaced
    // either is visible.
    //
    // Provenance: r_L = m v_⊥ / (|q| B) evaluated from CODATA 2022 m_e, m_p and e at
    // v_⊥ = 1e6 m/s and B = 1 T.
    const R_L_ELECTRON: f64 = 5.685_630_111_305_193_5e-6;
    const R_L_PROTON: f64 = 1.043_968_492_895_896_3e-2;

    let e = 1.602_176_634e-19;
    let b_vec = CausalMultiVector::new(vec![0.0, 1.0, 0.0, 0.0], Metric::Euclidean(2)).unwrap();
    let b = PhysicalField::<f64>::new(b_vec);
    let v = Speed::new(1.0e6).unwrap();

    let electron = larmor_radius_kernel(
        Mass::new(9.109_383_713_9e-31).unwrap(),
        v,
        -e, // the kernel takes |q|, so the electron's negative charge must not flip the sign
        &b,
    )
    .unwrap();
    assert!(
        (electron.value() - R_L_ELECTRON).abs() / R_L_ELECTRON < 1e-12,
        "electron r_L = {}, expected {R_L_ELECTRON}",
        electron.value()
    );

    let proton = larmor_radius_kernel(Mass::new(1.672_621_925_95e-27).unwrap(), v, e, &b).unwrap();
    assert!(
        (proton.value() - R_L_PROTON).abs() / R_L_PROTON < 1e-12,
        "proton r_L = {}, expected {R_L_PROTON}",
        proton.value()
    );

    // The proton is heavier by exactly the CODATA mass ratio, and r_L is linear in m, so the
    // radii must stand in that same ratio. This pins the linearity independently of either value.
    const PROTON_ELECTRON_MASS_RATIO: f64 = 1_836.152_673_426;
    assert!(
        (proton.value() / electron.value() - PROTON_ELECTRON_MASS_RATIO).abs()
            / PROTON_ELECTRON_MASS_RATIO
            < 1e-9,
        "mass ratio from radii = {}, expected {PROTON_ELECTRON_MASS_RATIO}",
        proton.value() / electron.value()
    );
}

fn check_plasma_lengths<R: RealField + FromPrimitive + Debug>() {
    // The CODATA references above, at the precision of R.
    let r = |x: f64| R::from_f64(x).unwrap();
    let close = |got: R, want: f64| {
        assert!(
            (got - r(want)).abs() <= r(want) * R::epsilon() * r(8.0),
            "{got:?}, expected {want}"
        );
    };
    let (eps0, e) = (r(8.854_187_818_8e-12), r(1.602_176_634e-19));
    let t = Temperature::new(r(11_604.518_121_550_082)).unwrap();
    let lambda = debye_length_kernel(t, r(1.0e18), eps0, e).unwrap();
    close(lambda.value(), 7.433_941_997_219_252e-6);

    let b = CausalMultiVector::new(vec![r(0.0), r(0.6), r(0.8), r(0.0)], Metric::Euclidean(2));
    let electron = larmor_radius_kernel(
        Mass::new(r(9.109_383_713_9e-31)).unwrap(),
        Speed::new(r(1.0e6)).unwrap(),
        -e,
        &PhysicalField::new(b.unwrap()),
    )
    .unwrap();
    close(electron.value(), 5.685_630_111_305_193_5e-6);
}

#[test]
fn test_debye_length_and_larmor_radius_at_each_scalar_type() {
    check_plasma_lengths::<BFloat16>();
    check_plasma_lengths::<f32>();
    check_plasma_lengths::<f64>();
}

#[test]
fn test_field_magnitude_kernels_refuse_a_field_of_negative_square() {
    // In the west-coast metric a spatial vector squares to -|B|^2, which has no real magnitude.
    let mut data = vec![0.0; 16];
    data[2] = 1.0;
    let b = PhysicalField::<f64>::new(CausalMultiVector::new(data, Metric::Minkowski(4)).unwrap());
    let one = Speed::new(1.0).unwrap();
    assert!(larmor_radius_kernel(Mass::new(1.0).unwrap(), one, 1.0, &b).is_err());
    assert!(alfven_speed_kernel(&b, &Density::new(1.0).unwrap(), 1.0).is_err());
    assert!(magnetic_pressure_kernel(&b, 1.0).is_err());
}

fn is_unstable<T>(result: Result<T, PhysicsError>) -> bool {
    matches!(
        result.map(|_| ()).unwrap_err().0,
        PhysicsErrorEnum::NumericalInstability { .. }
    )
}

fn field_along_x(b: f64) -> PhysicalField<f64> {
    let data = vec![0.0, b, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    PhysicalField::new(CausalMultiVector::new(data, Metric::Euclidean(3)).unwrap())
}

#[test]
fn test_debye_length_refuses_non_finite_values() {
    let debye = |t: f64, n: f64, eps: f64, q: f64| {
        debye_length_kernel(Temperature::new_unchecked(t), n, eps, q)
    };
    assert!(debye(1e4, 1e18, 8.8e-12, 1.6e-19).is_ok());
    for bad in [f64::NAN, f64::INFINITY] {
        assert!(is_unstable(debye(bad, 1e18, 8.8e-12, 1.6e-19)));
        assert!(is_unstable(debye(1e4, bad, 8.8e-12, 1.6e-19)));
        assert!(is_unstable(debye(1e4, 1e18, bad, 1.6e-19)));
        assert!(is_unstable(debye(1e4, 1e18, 8.8e-12, bad)));
    }
    // n e^2 overflows although both are finite.
    assert!(is_unstable(debye(1e4, 1e18, 8.8e-12, 1e200)));
}

#[test]
fn test_larmor_radius_refuses_non_finite_values() {
    let larmor = |m: f64, v: f64, q: f64, b: f64| {
        let (m, v) = (Mass::new_unchecked(m), Speed::new_unchecked(v));
        larmor_radius_kernel(m, v, q, &field_along_x(b))
    };
    assert!(larmor(1.0, 1.0, 1.0, 1.0).is_ok());
    for bad in [f64::NAN, f64::INFINITY] {
        assert!(is_unstable(larmor(bad, 1.0, 1.0, 1.0)));
        assert!(is_unstable(larmor(1.0, bad, 1.0, 1.0)));
        assert!(is_unstable(larmor(1.0, 1.0, bad, 1.0)));
        assert!(is_unstable(larmor(1.0, 1.0, 1.0, bad)));
        // The input is checked before a zero field or a zero charge.
        assert!(is_unstable(larmor(bad, 1.0, 1.0, 0.0)));
        assert!(is_unstable(larmor(1.0, bad, 0.0, 1.0)));
    }
    // |q| B overflows although both are finite.
    assert!(is_unstable(larmor(1.0, 1.0, 1e200, 1e150)));
}

#[test]
fn test_alfven_speed_and_magnetic_pressure_refuse_non_finite_values() {
    let alfven = |b: f64, rho: f64, mu: f64| {
        alfven_speed_kernel(&field_along_x(b), &Density::new_unchecked(rho), mu)
    };
    let pressure = |b: f64, mu: f64| magnetic_pressure_kernel(&field_along_x(b), mu);
    assert!(alfven(1.0, 1.0, 1.0).is_ok() && pressure(1.0, 1.0).is_ok());
    for bad in [f64::NAN, f64::INFINITY] {
        assert!(is_unstable(alfven(bad, 1.0, 1.0)));
        assert!(is_unstable(alfven(1.0, bad, 1.0)));
        assert!(is_unstable(alfven(1.0, 1.0, bad)));
        assert!(is_unstable(pressure(bad, 1.0)));
        assert!(is_unstable(pressure(1.0, bad)));
    }
    // The denominators mu rho and 2 mu overflow although the arguments are finite.
    assert!(is_unstable(alfven(1.0, 1e200, 1e200)));
    assert!(is_unstable(pressure(1.0, 1.7e308)));
}
