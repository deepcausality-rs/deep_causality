/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::RealField;
use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_physics::{
    IonizationFraction, NO_IONIZATION_ENERGY_EV, PhysicsErrorEnum, Temperature,
    electron_density_kernel, park2t_ionization_surrogate_kernel, saha_ionization_fraction_kernel,
};

#[test]
fn test_saha_fraction_matches_the_saha_equation() {
    // α²/(1−α) = g·(2π·m_e·k_B·T/h²)^(3/2)·exp(−E/(k_B·T))/n, solved in 40-digit decimal
    // arithmetic. The rows span weak ionization, the transition and full ionization.
    for (t, n, e_ion, g, want) in [
        (6_000.0, 1.0e20, 13.6, 1.0, 6.484_585_172_479_33e-3),
        (8_000.0, 1.0e22, 9.26, 2.0, 5.023_088_951_733_157e-1),
        (12_000.0, 1.0e20, 9.26, 2.0, 9.998_780_277_920_478e-1),
        (20_000.0, 1.0e14, 9.26, 2.0, 9.999_999_999_984_225e-1),
    ] {
        let alpha =
            saha_ionization_fraction_kernel(Temperature::<f64>::new(t).unwrap(), n, e_ion, g)
                .unwrap()
                .value();
        assert!(
            (alpha - want).abs() < 1e-13 * want,
            "T = {t}: {alpha:e} vs {want:e}"
        );

        let (t, n, e_ion, g) = (t as f32, n as f32, e_ion as f32, g as f32);
        let alpha =
            saha_ionization_fraction_kernel(Temperature::<f32>::new(t).unwrap(), n, e_ion, g)
                .unwrap()
                .value();
        assert!(
            (alpha as f64 - want).abs() < 2e-5 * want,
            "f32, T = {t}: {alpha:e} vs {want:e}"
        );
    }
}

#[test]
fn test_saha_fraction_in_bfloat16() {
    // Eight significant bits: the exponent E/(k_B·T) = 13.4 carries a rounding error of about
    // 0.05, so α is known to about 5 %.
    let lift = |x: f64| BFloat16::round_from_f64(x);
    let alpha = saha_ionization_fraction_kernel(
        Temperature::new(lift(8_000.0)).unwrap(),
        lift(1.0e22),
        lift(NO_IONIZATION_ENERGY_EV),
        lift(2.0),
    )
    .unwrap()
    .value()
    .to_f64();
    assert!((alpha - 0.5023).abs() < 0.05, "{alpha}");
}

#[test]
fn test_saha_fraction_of_a_cold_gas_is_zero() {
    // exp(−E/(k_B·T)) = exp(−1.07e5) is below the smallest f64.
    let alpha = saha_ionization_fraction_kernel(
        Temperature::<f64>::new(1.0).unwrap(),
        1.0e22,
        NO_IONIZATION_ENERGY_EV,
        2.0,
    )
    .unwrap();
    assert_eq!(alpha.value(), 0.0);
}

#[test]
fn test_saha_fraction_monotonic_in_temperature() {
    // Higher temperature ⇒ more ionization at fixed density.
    let lo = saha_ionization_fraction_kernel(
        Temperature::<f64>::new(6000.0).unwrap(),
        1.0e22,
        NO_IONIZATION_ENERGY_EV,
        2.0,
    )
    .unwrap();
    let hi = saha_ionization_fraction_kernel(
        Temperature::<f64>::new(10000.0).unwrap(),
        1.0e22,
        NO_IONIZATION_ENERGY_EV,
        2.0,
    )
    .unwrap();
    assert!(hi.value() > lo.value());
}

#[test]
#[cfg_attr(miri, ignore)] // Miri's soft-float emulation yields a 1-ULP difference between the two paths, breaking the exact assert_eq!; test is correct under normal CI.
fn test_surrogate_is_saha_for_no_channel() {
    // The Tier-A surrogate is the Saha equilibrium for the NO channel (E ≈ 9.26 eV, g = 2·1/4).
    let t = Temperature::<f64>::new(8000.0).unwrap();
    let surrogate = park2t_ionization_surrogate_kernel(t, 1.0e22).unwrap();
    let saha = saha_ionization_fraction_kernel(t, 1.0e22, NO_IONIZATION_ENERGY_EV, 0.5).unwrap();
    assert_eq!(surrogate.value(), saha.value());
}

/// The surrogate at `(T, n)` as an `f64`, computed in the scalar type `R`.
fn surrogate_in<R: RealField + FromPrimitive + Into<f64>>(t: f64, n: f64) -> f64 {
    let lift = |x: f64| R::from_f64(x).unwrap();
    park2t_ionization_surrogate_kernel(Temperature::new(lift(t)).unwrap(), lift(n))
        .unwrap()
        .value()
        .into()
}

#[test]
fn test_surrogate_uses_the_ground_term_weights_of_no() {
    // NO⁺ X¹Σ⁺ has 1 state, NO X²Π has 2·2 = 4, the free electron 2: g = 2·1/4 = 1/2.
    // By hand at T = 8000 K, n = 1e22 m⁻³:
    //   (2π·m_e·k_B·T/h²)^(3/2) = 1.7278e27 m⁻³,  exp(−9.26 eV/(k_B·T)) = exp(−13.432) = 1.4671e−6,
    //   x = 0.5 · 1.7278e27 · 1.4671e−6 / 1e22 = 0.12674,  α = (−x + √(x² + 4x))/2 = 0.29823.
    // The rows hold the same expression in 60-digit decimal arithmetic, from weak ionization to
    // near-full ionization. The weight 2 gives 8.86e−3, 0.502 and 0.988.
    for (t, want) in [
        (5_000.0, 4.439_578_948_945_994e-3),
        (8_000.0, 2.982_339_671_991_079e-1),
        (12_000.0, 9.554_504_646_270_064e-1),
    ] {
        for (scalar, alpha, tol) in [
            ("f32", surrogate_in::<f32>(t, 1.0e22), 2e-5),
            ("f64", surrogate_in::<f64>(t, 1.0e22), 1e-13),
            ("Float106", surrogate_in::<Float106>(t, 1.0e22), 1e-13),
            // Eight significant bits: the exponent E/(2·k_B·T) carries a rounding error of up to
            // 0.05, so α is known to about 6 %.
            ("BFloat16", surrogate_in::<BFloat16>(t, 1.0e22), 6e-2),
        ] {
            assert!(
                (alpha - want).abs() < tol * want,
                "{scalar}, T = {t}: {alpha:e} vs {want:e}"
            );
        }
    }
}

#[test]
fn test_surrogate_against_the_rp1232_equilibrium_constant() {
    // NASA RP-1232 (1990), Table III, reaction 15, NO + M ⇌ NO⁺ + e⁻ + M (page 50): a fit of the
    // equilibrium constant computed from tabulated partition functions, with no input from the Saha
    // kernel. ln K = A·Z⁵ + B·Z⁴ + C·Z³ + D·Z² + E·Z + F with Z = ln(10⁴/T), K in mol/cm³.
    let fit = [
        -0.167618,
        -0.576804,
        -1.52748,
        -4.80246,
        -12.7771,
        -17.4947_f64,
    ];
    let n = 1.0e22;
    for t in [3_000.0, 5_000.0, 7_000.0, 9_000.0, 12_000.0_f64] {
        let z = (1.0e4 / t).ln();
        let published = fit.iter().fold(0.0, |s, c| s * z + c).exp() * 6.022_140_76e23 * 1.0e6;
        let alpha = surrogate_in::<f64>(t, n);
        let surrogate = alpha * alpha * n / (1.0 - alpha);
        // NO⁺ has the larger rotational constant and vibrational frequency, so the full partition
        // functions put K below the ground-term value. The ratio to the fit is 1.35 to 1.90 here.
        let ratio = surrogate / published;
        assert!((1.0..2.0).contains(&ratio), "T = {t}: ratio {ratio}");
    }
}

#[test]
fn test_surrogate_produces_electrons_at_reentry() {
    // Gate (vi): the ionized-species target is strictly positive at reentry conditions.
    let t = Temperature::<f64>::new(8000.0).unwrap();
    let alpha = park2t_ionization_surrogate_kernel(t, 1.0e22).unwrap();
    assert!(alpha.value() > 0.0);
    let n_e = electron_density_kernel(alpha, 1.0e22).unwrap();
    assert!(n_e.value() > 0.0);
}

#[test]
fn test_electron_density_is_alpha_times_density() {
    let alpha = IonizationFraction::<f64>::new(0.01).unwrap();
    let n_e = electron_density_kernel(alpha, 1.0e22).unwrap();
    assert!((n_e.value() - 1.0e20).abs() / 1.0e20 < 1e-12);
}

#[test]
fn test_saha_rejects_bad_inputs() {
    let t = Temperature::<f64>::new(8000.0).unwrap();
    assert!(
        matches!(
            saha_ionization_fraction_kernel(t, 0.0, NO_IONIZATION_ENERGY_EV, 2.0)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
    assert!(
        matches!(
            saha_ionization_fraction_kernel(t, 1.0e22, 0.0, 2.0)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            saha_ionization_fraction_kernel(t, 1.0e22, NO_IONIZATION_ENERGY_EV, 0.0)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_electron_density_rejects_negative_density() {
    let alpha = IonizationFraction::<f64>::new(0.01).unwrap();
    assert!(
        matches!(
            electron_density_kernel(alpha, -1.0).unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_ionization_kernels_reject_non_finite_inputs() {
    let t = Temperature::<f64>::new(8000.0).unwrap();
    let alpha = IonizationFraction::<f64>::new(0.01).unwrap();
    for bad in [f64::NAN, f64::INFINITY] {
        let err = saha_ionization_fraction_kernel(t, bad, 9.26, 2.0).unwrap_err();
        assert!(
            matches!(&err.0, PhysicsErrorEnum::Singularity(m) if m.contains("number density")),
            "{err:?}"
        );
        for result in [
            saha_ionization_fraction_kernel(t, 1.0e22, bad, 2.0),
            saha_ionization_fraction_kernel(t, 1.0e22, 9.26, bad),
        ] {
            let err = result.unwrap_err();
            assert!(
                matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m)
                    if m.contains("Ionization energy and partition ratio")),
                "{err:?}"
            );
        }
        let err = electron_density_kernel(alpha, bad).unwrap_err();
        assert!(
            matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m)
                if m.contains("Total number density")),
            "{err:?}"
        );
    }
}

#[test]
fn test_saha_rejects_zero_temperature() {
    let zero = Temperature::<f64>::new(0.0).unwrap();
    let err = saha_ionization_fraction_kernel(zero, 1.0e22, 9.26, 2.0).unwrap_err();
    assert!(
        matches!(&err.0, PhysicsErrorEnum::Singularity(m) if m.contains("Temperature")),
        "{err:?}"
    );
}

#[test]
fn test_electron_density_of_an_empty_gas_is_zero() {
    let alpha = IonizationFraction::<f64>::new(0.01).unwrap();
    assert_eq!(electron_density_kernel(alpha, 0.0).unwrap().value(), 0.0);
}

#[test]
fn test_saha_fraction_of_a_weakly_ionized_gas() {
    // The equation of the test above, solved in 50-digit decimal arithmetic. x = K/n is 5.5e-12,
    // 1.7e-39 and 1.3e-53 in the three rows, so in f32 only the first x is a normal number.
    for (t, n, want) in [
        (3_000.0, 1.0e22, 2.347_998_599_861_845e-6),
        (1_100.0, 1.0e22, 4.065_135_616_297_099e-20),
        (800.0, 1.0e20, 3.552_354_600_345_64e-27),
    ] {
        let alpha =
            park2t_ionization_surrogate_kernel(Temperature::<f64>::new(t).unwrap(), n).unwrap();
        assert!(
            (alpha.value() - want).abs() < 1e-13 * want,
            "T = {t}: {alpha:?} vs {want:e}"
        );
        let alpha = park2t_ionization_surrogate_kernel(
            Temperature::<f32>::new(t as f32).unwrap(),
            n as f32,
        )
        .unwrap();
        assert!(
            (alpha.value() as f64 - want).abs() < 5e-5 * want,
            "f32, T = {t}: {alpha:?} vs {want:e}"
        );
    }
}
