/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Pointwise validation of the finite-rate ionization network kernels:
//! detailed balance through the RP-1232 Table II pairs, equilibrium recovery
//! from both sides, frozen limits at low temperature, and purity.

use deep_causality_physics::{
    ElectronTemperature, EquilibriumConstant, PhysicsErrorEnum, RP1232_NO_DR_EXPONENT,
    RP1232_NO_DR_PREFACTOR, Temperature, arrhenius_rate_kernel,
    dissociation_equilibrium_fraction_kernel, electron_impact_ionization_n_rate_kernel,
    electron_impact_ionization_o_rate_kernel, finite_rate_ionization_fixed_point_kernel,
    n2_dissociation_equilibrium_kernel, no_associative_ionization_rate_kernel,
    no_dissociative_recombination_rate_kernel, o2_dissociation_equilibrium_kernel,
    park_controlling_temperature_kernel, zeldovich_exchange_rate_kernel,
};

// ── Dissociative recombination (Table II, reaction 7 backward) ────────────

#[test]
fn dr_rate_matches_the_table_form_and_is_barrier_free() {
    // k_b = 1.80e19 · T⁻¹, no activation barrier: the rate *rises* as the
    // electrons cool, which is what makes it the exit mechanism.
    let cold =
        no_dissociative_recombination_rate_kernel(ElectronTemperature::new(2_000.0_f64).unwrap())
            .unwrap()
            .value();
    let hot =
        no_dissociative_recombination_rate_kernel(ElectronTemperature::new(8_000.0_f64).unwrap())
            .unwrap()
            .value();
    assert!(cold > hot, "barrier-free DR grows as T_e falls");
    let expected = RP1232_NO_DR_PREFACTOR * 2_000.0_f64.powf(RP1232_NO_DR_EXPONENT);
    assert!((cold - expected).abs() / expected < 1e-12);
}

#[test]
fn dr_pairs_with_the_forward_rate_as_a_finite_equilibrium_constant() {
    // K_eq = k_f / k_b from the same table row (RP-1232 eq. 5a) must be
    // finite and positive across the tabulated range.
    for t in [2_000.0_f64, 4_000.0, 6_000.0, 8_000.0, 12_000.0] {
        let kf = arrhenius_rate_kernel(Temperature::new(t).unwrap(), 9.03e9_f64, 0.5, 32_400.0)
            .unwrap()
            .value();
        let kb = no_dissociative_recombination_rate_kernel(ElectronTemperature::new(t).unwrap())
            .unwrap()
            .value();
        let k_eq = kf / kb;
        assert!(k_eq.is_finite() && k_eq > 0.0, "K_eq at {t} K: {k_eq}");
    }
}

// ── Electron impact (Table II, reactions 8 and 9 forward) ─────────────────

#[test]
fn electron_impact_is_thresholded_and_frozen_when_cold() {
    // The 1.58e5 / 1.69e5 K activation temperatures freeze both channels at
    // sheath electron temperatures of a few thousand kelvin.
    let n_cold =
        electron_impact_ionization_n_rate_kernel(ElectronTemperature::new(2_000.0_f64).unwrap())
            .unwrap()
            .value();
    let o_cold =
        electron_impact_ionization_o_rate_kernel(ElectronTemperature::new(2_000.0_f64).unwrap())
            .unwrap()
            .value();
    // Frozen in the operational sense: at sheath concentrations (~1e-6
    // mol/cm³) these rates give per-electron ionization frequencies below
    // 1e-18 s⁻¹, nothing over a 2e-5 s residence time.
    assert!(n_cold < 1e-12, "N impact frozen at 2000 K: {n_cold}");
    assert!(o_cold < 1e-12, "O impact frozen at 2000 K: {o_cold}");

    let n_hot =
        electron_impact_ionization_n_rate_kernel(ElectronTemperature::new(15_000.0_f64).unwrap())
            .unwrap()
            .value();
    assert!(n_hot > n_cold * 1e6, "the threshold opens with T_e");
}

// ── Dissociation equilibria (Table II, reactions 1 and 2 pairs) ───────────

#[test]
fn dissociation_equilibrium_constants_grow_with_temperature() {
    let k_n2_cold = n2_dissociation_equilibrium_kernel(Temperature::new(4_000.0_f64).unwrap())
        .unwrap()
        .value();
    let k_n2_hot = n2_dissociation_equilibrium_kernel(Temperature::new(8_000.0_f64).unwrap())
        .unwrap()
        .value();
    assert!(k_n2_hot > k_n2_cold, "hotter air dissociates more");

    // O2 dissociates far more readily than N2 at the same temperature
    // (activation 5.94e4 K vs 1.131e5 K).
    let k_o2 = o2_dissociation_equilibrium_kernel(Temperature::new(4_000.0_f64).unwrap())
        .unwrap()
        .value();
    assert!(k_o2 > k_n2_cold, "O2 leads N2 in dissociation");
}

#[test]
fn dissociation_fraction_recovers_both_limits() {
    let n_nuclei = 1.0e-6_f64; // mol/cm³ basis
    // K >> n: fully dissociated.
    let full = dissociation_equilibrium_fraction_kernel(
        EquilibriumConstant::new(1.0e3_f64).unwrap(),
        n_nuclei,
    )
    .unwrap()
    .value();
    assert!(full > 0.999, "K >> n dissociates fully: {full}");
    // K << n: bound.
    let bound = dissociation_equilibrium_fraction_kernel(
        EquilibriumConstant::new(1.0e-20_f64).unwrap(),
        n_nuclei,
    )
    .unwrap()
    .value();
    assert!(bound < 1e-3, "K << n stays molecular: {bound}");
    // The exact quadratic: [A]²/[A2] = K must hold at the returned fraction.
    let k = 1.0e-7_f64;
    let x =
        dissociation_equilibrium_fraction_kernel(EquilibriumConstant::new(k).unwrap(), n_nuclei)
            .unwrap()
            .value();
    let atoms = x * n_nuclei;
    let molecules = (n_nuclei - atoms) / 2.0;
    assert!(
        ((atoms * atoms / molecules) - k).abs() / k < 1e-9,
        "the closed form satisfies the equilibrium it solves"
    );
}

#[test]
fn dissociation_fraction_rejects_a_nonpositive_pool() {
    let err = dissociation_equilibrium_fraction_kernel(
        EquilibriumConstant::new(1.0_f64).unwrap(),
        0.0_f64,
    );
    assert!(
        matches!(
            err.as_ref().unwrap_err().0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
}

// ── The fixed point ────────────────────────────────────────────────────────

#[test]
fn fixed_point_balances_production_and_loss_exactly() {
    let (p, k_lin, beta) = (2.0e-9_f64, 3.0e2_f64, 5.0e11_f64);
    let x = finite_rate_ionization_fixed_point_kernel(p, k_lin, beta)
        .unwrap()
        .value();
    let residual = beta * x * x - k_lin * x - p;
    assert!(
        residual.abs() < 1e-9 * (beta * x * x),
        "quadratic residual vanishes at the fixed point"
    );
}

#[test]
fn fixed_point_is_approached_consistently_from_both_sides() {
    // Equilibrium recovery from both sides: an under-ionized and an
    // over-ionized population relax toward the same fixed point (here the
    // fixed point itself is closed-form; both sides bracket it).
    let (p, k_lin, beta) = (1.0e-10_f64, 0.0_f64, 1.0e12_f64);
    let x = finite_rate_ionization_fixed_point_kernel(p, k_lin, beta)
        .unwrap()
        .value();
    let below = x * 0.1;
    let above = x * 10.0;
    // Net rate sign: production − loss must push both toward x*.
    let net_below = p + k_lin * below - beta * below * below;
    let net_above = p + k_lin * above - beta * above * above;
    assert!(
        net_below > 0.0,
        "under-ionized grows toward the fixed point"
    );
    assert!(
        net_above < 0.0,
        "over-ionized decays toward the fixed point"
    );
}

#[test]
fn fixed_point_without_production_is_zero() {
    // Frozen forward channels with nothing carried: the fixed point is zero
    // and stays there (the LER frozen-chemistry contract upstream).
    let x = finite_rate_ionization_fixed_point_kernel(0.0_f64, 0.0, 1.0e12)
        .unwrap()
        .value();
    assert_eq!(x, 0.0);
}

#[test]
fn fixed_point_guards_its_domain() {
    assert!(
        matches!(
            finite_rate_ionization_fixed_point_kernel(-1.0_f64, 0.0, 1.0)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
    assert!(
        matches!(
            finite_rate_ionization_fixed_point_kernel(1.0_f64, 0.0, 0.0)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
}

// ── Purity (two states, two outputs) ──────────────────────────────────────

#[test]
fn kernels_are_pure_and_dynamic() {
    let a =
        no_dissociative_recombination_rate_kernel(ElectronTemperature::new(3_000.0_f64).unwrap())
            .unwrap()
            .value();
    let b =
        no_dissociative_recombination_rate_kernel(ElectronTemperature::new(6_000.0_f64).unwrap())
            .unwrap()
            .value();
    assert_ne!(a, b);
    let c = n2_dissociation_equilibrium_kernel(Temperature::new(5_000.0_f64).unwrap())
        .unwrap()
        .value();
    let d = n2_dissociation_equilibrium_kernel(Temperature::new(9_000.0_f64).unwrap())
        .unwrap()
        .value();
    assert_ne!(c, d);
}

// ── The revision channels (Zeldovich + the dissociation controller) ───────

#[test]
fn zeldovich_opens_three_decades_before_direct_dissociation() {
    use deep_causality_physics::{
        RP1232_N2_DISS_ACTIVATION_TEMP, RP1232_N2_DISS_EXPONENT, RP1232_N2_DISS_PREFACTOR,
    };
    let t = Temperature::new(6_000.0_f64).unwrap();
    let k_z = zeldovich_exchange_rate_kernel(t).unwrap().value();
    let k_d = arrhenius_rate_kernel(
        t,
        RP1232_N2_DISS_PREFACTOR,
        RP1232_N2_DISS_EXPONENT,
        RP1232_N2_DISS_ACTIVATION_TEMP,
    )
    .unwrap()
    .value();
    assert!(
        k_z > k_d * 1.0e3,
        "the 37,500 K barrier beats the 113,100 K one: {k_z} vs {k_d}"
    );
}

#[test]
fn the_dissociation_controller_sits_between_its_temperatures() {
    use deep_causality_physics::PARK_DISSOCIATION_Q;
    let t_tr = Temperature::new(8_044.0_f64).unwrap();
    let t_ve = Temperature::new(4_000.0_f64).unwrap();
    let t_q = park_controlling_temperature_kernel(t_tr, t_ve, PARK_DISSOCIATION_Q)
        .unwrap()
        .value();
    assert!(t_q > 4_000.0 && t_q < 8_044.0);
    // q = 0.7 weights translation harder than the geometric mean.
    let geo = (8_044.0_f64 * 4_000.0).sqrt();
    assert!(
        t_q > geo,
        "Park's classic exponent runs hotter: {t_q} vs {geo}"
    );
    // Domain guard.
    assert!(
        matches!(
            park_controlling_temperature_kernel(t_tr, t_ve, 1.5)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn a_nan_controlling_exponent_is_rejected() {
    let t_tr = Temperature::new(8_044.0_f64).unwrap();
    let t_ve = Temperature::new(4_000.0_f64).unwrap();
    // NaN fails both sides of an exclusion test (`q < 0 || q > 1`), so the
    // guard must be an inclusion test: a NaN exponent is an error, never an
    // Ok(NaN) controlling temperature.
    assert!(
        matches!(
            park_controlling_temperature_kernel(t_tr, t_ve, f64::NAN)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

// ── Values from RP-1232 Table II, and refusals ────────────────────────────

/// Asserts a relative error below `1e-12`.
#[track_caller]
fn assert_close(got: f64, want: f64, what: &str) {
    assert!(
        (got - want).abs() < 1e-12 * want,
        "{what}: {got:e} vs {want:e}"
    );
}

#[test]
fn rates_match_the_printed_table_rows() {
    // The coefficients of RP-1232 Table II, read from the printed page and evaluated in 40-digit
    // decimal arithmetic at 5000 K and 10000 K (cm³·mol⁻¹·s⁻¹).
    for (t, dr, ei_n, ei_o, assoc, zeldovich) in [
        (
            5_000.0_f64,
            3.6e15,
            5.590_792_619_969_733e5,
            1.171_100_482_764_942e7,
            9.793_648_429_632_261e8,
            3.733_319_498_497_877e10,
        ),
        (
            10_000.0,
            1.8e15,
            1.386_168_230_293_392e12,
            1.133_573_505_254_804e13,
            3.536_499_727_438_533e10,
            1.587_447_845_280_615e12,
        ),
    ] {
        let t_e = ElectronTemperature::new(t).unwrap();
        let t_h = Temperature::new(t).unwrap();
        let rate = no_dissociative_recombination_rate_kernel(t_e).unwrap();
        assert_close(rate.value(), dr, "reaction 7 backward");
        let rate = electron_impact_ionization_n_rate_kernel(t_e).unwrap();
        assert_close(rate.value(), ei_n, "reaction 9 forward");
        let rate = electron_impact_ionization_o_rate_kernel(t_e).unwrap();
        assert_close(rate.value(), ei_o, "reaction 8 forward");
        let rate = no_associative_ionization_rate_kernel(t_h).unwrap();
        assert_close(rate.value(), assoc, "reaction 7 forward");
        let rate = zeldovich_exchange_rate_kernel(t_h).unwrap();
        assert_close(rate.value(), zeldovich, "reaction 6 forward");
    }
}

#[test]
fn dissociation_constants_match_the_printed_table_rows() {
    // K = k_f/k_b (mol/cm³) of reactions 1 and 2, as above.
    for (t, o2, n2) in [
        (
            5_000.0_f64,
            1.174_998_356_455_898e-4,
            2.643_221_450_697_975e-9,
        ),
        (10_000.0, 3.156_686_724_304_867e-2, 2.157_764_980_557_707e-4),
    ] {
        let t = Temperature::new(t).unwrap();
        let k = o2_dissociation_equilibrium_kernel(t).unwrap();
        assert_close(k.value(), o2, "O2");
        let k = n2_dissociation_equilibrium_kernel(t).unwrap();
        assert_close(k.value(), n2, "N2");
    }
}

#[test]
fn dissociation_constants_agree_with_the_partition_function_fit() {
    // RP-1232 eq. 5d with the Table III coefficients B..F at 1e17 particles/cm³ (A = 0) fits the
    // constants computed from partition functions. The Table II rate pairs stay within a factor
    // of two of it from 4000 K to 10000 K.
    let fit = |c: [f64; 5], t: f64| {
        let z = (1.0e4 / t).ln();
        c.iter().fold(0.0, |acc, &a| acc * z + a).exp()
    };
    let o2_fit = [-0.538034, -1.76687, -0.214344, -6.55629, -3.94645];
    let n2_fit = [-1.11597, -2.60376, -1.81730, -12.8199, -8.90679];
    for t in [4_000.0, 5_000.0, 6_000.0, 8_000.0, 10_000.0] {
        let temp = Temperature::new(t).unwrap();
        let o2 = o2_dissociation_equilibrium_kernel(temp).unwrap().value() / fit(o2_fit, t);
        let n2 = n2_dissociation_equilibrium_kernel(temp).unwrap().value() / fit(n2_fit, t);
        for ratio in [o2, n2] {
            assert!((0.5..2.0).contains(&ratio), "T = {t}: O2 {o2}, N2 {n2}");
        }
    }
}

#[test]
fn dissociation_fraction_is_accurate_from_bound_to_fully_dissociated() {
    // The root of 2n·x² + K·x − K = 0 at n = 1e-6 mol/cm³, in 40-digit decimal arithmetic.
    // K/n runs from 1e-14 to 1e9.
    for (k, want) in [
        (0.0_f64, 0.0),
        (1.0e-20, 7.071_067_561_865_48e-8),
        (1.0e-7, 0.2),
        (1.0e-2, 9.998_000_799_600_224e-1),
        (1.0e3, 9.999_999_980_000_001e-1),
    ] {
        let x =
            dissociation_equilibrium_fraction_kernel(EquilibriumConstant::new(k).unwrap(), 1.0e-6)
                .unwrap()
                .value();
        assert!(
            (x - want).abs() <= 4e-16 * want,
            "K = {k:e}: {x:e} vs {want:e}"
        );
        let x = dissociation_equilibrium_fraction_kernel(
            EquilibriumConstant::new(k as f32).unwrap(),
            1.0e-6_f32,
        )
        .unwrap()
        .value();
        assert!(
            (x as f64 - want).abs() <= 4e-7 * want,
            "f32, K = {k:e}: {x:e} vs {want:e}"
        );
    }
}

#[test]
fn park_controlling_temperature_matches_its_definition() {
    // 8000^0.7 · 1000^0.3 in 40-digit decimal arithmetic. q = 1 and q = 0 select one temperature.
    let t_tr = Temperature::new(8_000.0_f64).unwrap();
    let t_ve = Temperature::new(1_000.0_f64).unwrap();
    for (q, want) in [(0.7, 4_287.093_850_145_173), (1.0, 8_000.0), (0.0, 1_000.0)] {
        let t = park_controlling_temperature_kernel(t_tr, t_ve, q).unwrap();
        assert_close(t.value(), want, "T_q");
    }
}

#[test]
fn finite_rate_kernels_refuse_non_finite_inputs() {
    let k = EquilibriumConstant::new(1.0_f64).unwrap();
    for bad in [f64::NAN, f64::INFINITY] {
        let err = dissociation_equilibrium_fraction_kernel(k, bad).unwrap_err();
        assert!(
            matches!(&err.0, PhysicsErrorEnum::Singularity(m) if m.contains("Nuclei density")),
            "{err:?}"
        );
        for result in [
            finite_rate_ionization_fixed_point_kernel(bad, 0.0, 1.0),
            finite_rate_ionization_fixed_point_kernel(1.0, bad, 1.0),
        ] {
            let err = result.unwrap_err();
            assert!(
                matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m)
                    if m.contains("Production terms")),
                "{err:?}"
            );
        }
        let err = finite_rate_ionization_fixed_point_kernel(1.0, 0.0, bad).unwrap_err();
        assert!(
            matches!(&err.0, PhysicsErrorEnum::Singularity(m) if m.contains("loss coefficient")),
            "{err:?}"
        );
    }
    let err = finite_rate_ionization_fixed_point_kernel(1.0_f64, -1.0, 1.0).unwrap_err();
    assert!(
        matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(_)),
        "{err:?}"
    );
}

#[test]
fn dissociation_fraction_of_a_bound_gas_resolves_in_f32() {
    // K = 1e-14 m⁻³ and n = 1e25 m⁻³: x = √(K/2n) = √5·1e-20, while 8n/K = 8e39 is above the range
    // of f32.
    let want = 5.0_f64.sqrt() * 1e-20;
    let x = dissociation_equilibrium_fraction_kernel(
        EquilibriumConstant::new(1.0e-14_f32).unwrap(),
        1.0e25,
    )
    .unwrap()
    .value();
    assert!((x as f64 - want).abs() < 4e-7 * want, "{x:e} vs {want:e}");
    // Without dissociation, K = 0 gives x = 0.
    let zero = EquilibriumConstant::new(0.0_f32).unwrap();
    let x = dissociation_equilibrium_fraction_kernel(zero, 1.0e25).unwrap();
    assert_eq!(x.value(), 0.0);
}

#[test]
fn finite_rate_kernels_refuse_an_infinite_intermediate() {
    let t = Temperature::new(1_000.0_f32).unwrap();
    let hot = Temperature::new_unchecked(f32::INFINITY);
    let k = EquilibriumConstant::new(1.0_f32).unwrap();
    for (err, message) in [
        // 8n and 2β are above the range of f32.
        (
            dissociation_equilibrium_fraction_kernel(k, 1.0e38).unwrap_err(),
            "K + 8n",
        ),
        (
            finite_rate_ionization_fixed_point_kernel(1.0e-9_f32, 0.0, 3.0e38).unwrap_err(),
            "2β",
        ),
        // ∞⁰ = 1, so the exponent alone would drop the infinite temperature.
        (
            park_controlling_temperature_kernel(hot, t, 0.0).unwrap_err(),
            "T_tr",
        ),
        (
            park_controlling_temperature_kernel(t, hot, 1.0).unwrap_err(),
            "T_v",
        ),
    ] {
        assert!(
            matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m) if m.contains(message)),
            "{err:?}"
        );
    }
}
