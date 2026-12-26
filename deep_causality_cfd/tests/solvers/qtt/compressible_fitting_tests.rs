/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tier-B Stage 4 gates: the fitted normal shock (`FittedNormalShock`) — exact Rankine–Hugoniot jump, the
//! nonequilibrium ionization lag, and the `O(1)`-rank post-shock relaxation profile.

use deep_causality_cfd::{
    FittedNormalShock, Park2tClosure, PostShockState, RAMC_II_NE_ANCHOR, REDUCED_MASS_AMU,
    reduced_mass_amu,
};
use deep_causality_physics::{
    AVOGADRO_CONSTANT, BOLTZMANN_CONSTANT, MOLAR_GAS_CONSTANT, PhysicsErrorEnum,
};
use deep_causality_tensor::Truncation;

fn tr() -> Truncation<f64> {
    Truncation::by_tol(1e-10).unwrap()
}

/// A free-stream condition: static temperature (K), heavy-particle number density (m⁻³), Mach
/// number and velocity (m/s).
struct Freestream {
    t_inf: f64,
    n_inf: f64,
    mach: f64,
    v: f64,
}

/// The cited RAM-C II 71 km freestream (Parent, Thoguluva Rajendran & Omprakas, arXiv:2111.09432:
/// Mach 25.9, 217.9 K, q = 2.28 kPa), with velocity and number density derived as the
/// `qtt_ramc_stagline` harness derives them, from γ∞ = 1.4 and the US-1976 air molar mass.
fn ramc_71km() -> Freestream {
    const AIR_MOLAR_MASS: f64 = 28.9644e-3;
    let (mach, t_inf, q) = (25.9, 217.9, 2_280.0);
    let v = mach * (1.4 * MOLAR_GAS_CONSTANT / AIR_MOLAR_MASS * t_inf).sqrt();
    let n_inf = 2.0 * q / (v * v) * AVOGADRO_CONSTANT / AIR_MOLAR_MASS;
    Freestream {
        t_inf,
        n_inf,
        mach,
        v,
    }
}

/// The RAM-C Park-2T closure built from a post-shock state: free-stream `T_ve(0)`, post-shock pressure
/// (atm), the N₂–N₂ reduced mass (the single crate definition, not a restated literal), and `θ_v(N₂)`.
fn ramc_closure(post: &PostShockState<f64>) -> Park2tClosure<f64> {
    const ATM: f64 = 101_325.0;
    Park2tClosure {
        t_ve_initial: ramc_71km().t_inf,
        pressure_atm: post.n_tot2 * BOLTZMANN_CONSTANT * post.t2 / ATM,
        reduced_mass_amu: REDUCED_MASS_AMU,
        theta_vib: 3_393.0,
    }
}

#[test]
fn rejects_gamma_at_or_below_one() {
    assert!(FittedNormalShock::<f64>::new(1.0).is_err());
    assert!(FittedNormalShock::<f64>::new(0.9).is_err());
    assert!(FittedNormalShock::<f64>::new(f64::NAN).is_err());
    assert!(FittedNormalShock::<f64>::new(f64::INFINITY).is_err());
    assert!(FittedNormalShock::<f64>::new(1.4).is_ok());
}

#[test]
fn post_shock_ratios_match_exact_rh() {
    // Exact normal-shock ratios for γ = 1.4 from the jump conditions, as fractions:
    // M = 2 gives p₂/p₁ = 9/2, ρ₂/ρ₁ = 8/3, T₂/T₁ = 27/16; M = 5 gives 29, 5 and 29/5.
    let shock = FittedNormalShock::<f64>::new(1.4).unwrap();
    for (mach, p, rho, t) in [
        (2.0, 4.5, 8.0 / 3.0, 1.6875),
        (5.0, 29.0, 5.0, 5.8),
        (1.0, 1.0, 1.0, 1.0),
    ] {
        let post = shock.post_shock(250.0, 1.0e22, mach).unwrap();
        assert!(
            (post.p_ratio - p).abs() < 1e-12,
            "p at M = {mach}: {}",
            post.p_ratio
        );
        assert!(
            (post.rho_ratio - rho).abs() < 1e-12,
            "rho at M = {mach}: {}",
            post.rho_ratio
        );
        assert!(
            (post.u_ratio - 1.0 / rho).abs() < 1e-12,
            "u at M = {mach}: {}",
            post.u_ratio
        );
        assert!(
            (post.t2 / 250.0 - t).abs() < 1e-12,
            "T at M = {mach}: {}",
            post.t2
        );
        assert!(
            (post.n_tot2 / (1.0e22 * rho) - 1.0).abs() < 1e-12,
            "n at M = {mach}"
        );
    }
}

#[test]
fn reacting_gamma_lands_t2_in_the_10k_band() {
    // Effective reacting-air γ ≈ 1.1 lands T₂ in the realistic ~10⁴ K post-shock band at M ≈ 25.
    let shock = FittedNormalShock::<f64>::new(1.1).unwrap();
    let Freestream {
        t_inf, n_inf, mach, ..
    } = ramc_71km();
    let post = shock.post_shock(t_inf, n_inf, mach).unwrap();
    assert!(
        post.t2 > 5_000.0 && post.t2 < 15_000.0,
        "T2 should be ~10^4 K, got {}",
        post.t2
    );
}

#[test]
fn nonequilibrium_lag_sits_below_saha_equilibrium() {
    // The grounded ionization lag must pull the peak n_e below the Saha-equilibrium upper bound.
    let shock = FittedNormalShock::<f64>::new(1.1).unwrap();
    let Freestream {
        t_inf, n_inf, mach, ..
    } = ramc_71km();
    let post = shock.post_shock(t_inf, n_inf, mach).unwrap();
    let comms = 9.4e9;
    let residence_time = 2.0e-5;

    let equilibrium = shock.stagnation_blackout(&post, comms).unwrap();
    let lagged = shock
        .stagnation_line_blackout(&post, residence_time, comms)
        .unwrap();

    assert!(
        lagged.electron_density < equilibrium.electron_density,
        "the lag must reduce n_e below equilibrium: lagged {:.3e} vs eq {:.3e}",
        lagged.electron_density,
        equilibrium.electron_density
    );
    assert!(lagged.electron_density > 0.0);
    // Both ionize enough to black out the comms band at this flight condition.
    assert!(lagged.blackout && equilibrium.blackout);
}

#[test]
fn ramc_peak_ne_in_order_of_magnitude_band() {
    // The single-temperature surrogate at the cited 71 km freestream lands within ~2 decades of the
    // station-1 Ka-band datum (it ionizes at the hot T₂ and over-predicts: ~4.3e19).
    let shock = FittedNormalShock::<f64>::new(1.1).unwrap();
    let Freestream {
        t_inf,
        n_inf,
        mach,
        v: v_inf,
    } = ramc_71km();
    let post = shock.post_shock(t_inf, n_inf, mach).unwrap();
    let u2 = v_inf * post.u_ratio;
    let residence_time = 0.0076 / u2;
    let out = shock
        .stagnation_line_blackout(&post, residence_time, 9.4e9)
        .unwrap();
    assert!(
        out.electron_density > RAMC_II_NE_ANCHOR / 100.0
            && out.electron_density < RAMC_II_NE_ANCHOR * 100.0,
        "peak n_e {:.3e} should be within ~2 decades of the RAM-C II station-1 datum",
        out.electron_density
    );
}

#[test]
fn park2t_controller_lands_below_ramc_at_the_cited_freestream() {
    // Under the corrected N₂–N₂ reduced mass (μ = 14.00) at the cited RAM-C II 71 km freestream, the
    // Park-2T controller lands ~5.35e16, 2.27 decades below the station-1 Ka-band datum. This is a
    // regression pin on the corrected value, not an agreement band: the offset is the result.
    let shock = FittedNormalShock::<f64>::new(1.1).unwrap();
    let Freestream {
        t_inf,
        n_inf,
        mach,
        v: v_inf,
    } = ramc_71km();
    let post = shock.post_shock(t_inf, n_inf, mach).unwrap();
    let u2 = v_inf * post.u_ratio;
    let residence_time = 0.0076 / u2;
    let closure = ramc_closure(&post);
    let out = shock
        .stagnation_line_blackout_2t(&post, residence_time, &closure, 9.4e9)
        .unwrap();
    // ~5.35e16, pinned within about ±0.27 decade for regression. Not presented as agreement with RAM-C II.
    assert!(
        out.electron_density > 3.0e16 && out.electron_density < 1.0e17,
        "corrected Park-2T peak n_e {:.3e} should land ~5.35e16 (2.27 dec below the RAM-C II datum)",
        out.electron_density
    );
    let decades = (out.electron_density / RAMC_II_NE_ANCHOR).log10();
    assert!(
        (-2.4..=-2.1).contains(&decades),
        "the offset should be about -2.27 decades, got {decades:.2}"
    );
    assert!(
        out.blackout,
        "the controller must still black out the comms band"
    );
}

#[test]
fn park2t_controller_suppresses_below_single_temperature_surrogate() {
    // The two-temperature controller must sit *below* the single-temperature surrogate (which ionizes at the
    // hot T₂ and over-predicts) and below Saha equilibrium — the cold electron bath suppresses ionization.
    let shock = FittedNormalShock::<f64>::new(1.1).unwrap();
    let Freestream {
        t_inf,
        n_inf,
        mach,
        v: v_inf,
    } = ramc_71km();
    let post = shock.post_shock(t_inf, n_inf, mach).unwrap();
    let u2 = v_inf * post.u_ratio;
    let residence_time = 0.0076 / u2;
    let comms = 9.4e9;

    let single_t = shock
        .stagnation_line_blackout(&post, residence_time, comms)
        .unwrap();
    let two_t = shock
        .stagnation_line_blackout_2t(&post, residence_time, &ramc_closure(&post), comms)
        .unwrap();

    assert!(
        two_t.electron_density < single_t.electron_density,
        "2-T controller {:.3e} must suppress below the single-T surrogate {:.3e}",
        two_t.electron_density,
        single_t.electron_density
    );
    assert!(two_t.electron_density > 0.0 && two_t.ionization_fraction > 0.0);
}

#[test]
fn park2t_recovers_single_temperature_when_fully_relaxed() {
    // Inverse/scaling check: with a long residence time the vibrational bath fully relaxes (T_ve → T₂), so
    // Tₐ → T₂ and the 2-T target approaches the single-temperature Saha equilibrium target. The controller
    // degrades gracefully to the one-temperature model in the equilibrium limit (no spurious suppression).
    let shock = FittedNormalShock::<f64>::new(1.1).unwrap();
    let Freestream {
        t_inf, n_inf, mach, ..
    } = ramc_71km();
    let post = shock.post_shock(t_inf, n_inf, mach).unwrap();
    let comms = 9.4e9;
    // A huge residence time saturates both the vibrational relaxation and the ionization lag.
    let long = 1.0e3;
    let eq = shock.stagnation_blackout(&post, comms).unwrap();
    let two_t = shock
        .stagnation_line_blackout_2t(&post, long, &ramc_closure(&post), comms)
        .unwrap();
    // Within ~10% of the single-temperature Saha equilibrium once fully relaxed.
    assert!(
        (two_t.electron_density - eq.electron_density).abs() / eq.electron_density < 0.1,
        "fully-relaxed 2-T n_e {:.3e} should approach single-T Saha equilibrium {:.3e}",
        two_t.electron_density,
        eq.electron_density
    );
}

#[test]
fn relaxation_profile_is_low_rank() {
    let shock = FittedNormalShock::<f64>::new(1.1).unwrap();
    let Freestream {
        t_inf, n_inf, mach, ..
    } = ramc_71km();
    let post = shock.post_shock(t_inf, n_inf, mach).unwrap();
    let (bond, peak) = shock
        .relaxation_profile_bond(&post, 10, 0.2, &tr())
        .unwrap();
    assert!(
        bond <= 4,
        "smooth post-shock profile should be O(1) rank, got {bond}"
    );
    assert!(peak > 0.0);
}

#[test]
fn park2t_propagates_relaxation_kernel_error_on_non_positive_pressure() {
    // The 2-T controller drives the vibrational-relaxation kernel, which requires a positive
    // Millikan–White pressure. A closure with pressure_atm = 0 must make that kernel error and the
    // `?` in `stagnation_line_blackout_2t` propagate a `Singularity`.
    let shock = FittedNormalShock::<f64>::new(1.1).unwrap();
    let Freestream {
        t_inf, n_inf, mach, ..
    } = ramc_71km();
    let post = shock.post_shock(t_inf, n_inf, mach).unwrap();
    let bad_closure = Park2tClosure {
        t_ve_initial: 250.0,
        pressure_atm: 0.0, // non-physical: trips the Millikan–White pressure guard
        reduced_mass_amu: REDUCED_MASS_AMU,
        theta_vib: 3_393.0,
    };
    let err = shock
        .stagnation_line_blackout_2t(&post, 2.0e-5, &bad_closure, 9.4e9)
        .unwrap_err();
    assert!(
        matches!(err.0, PhysicsErrorEnum::Singularity(_)),
        "non-positive relaxation pressure must propagate a Singularity: {err:?}"
    );
}

// --- The reduced mass is derived from a named pair (fix-ramc-vibrational-relaxation-pair) -----------
//
// μ_sr was a bare literal 7.0 with a prose derivation nothing checked; 7.00 amu is the N–N pair — two
// nitrogen *atoms*, which have no vibrational mode and cannot relax. These pin the value to its named
// constituent masses and exercise the monatomic-rejection guard that would have caught the original slip.

#[test]
fn reduced_mass_is_derived_from_the_named_n2_n2_pair() {
    // Pin μ_sr against the constituent masses stated independently here (N₂ = 28.014 amu, two nitrogen
    // atoms at the 14.007 standard atomic weight). If the crate constant ever drifts from the named
    // pair, the exact failure that let the N–N slip 7.0 survive, this fails: the expected value is
    // recomputed from the pair, not copied from the constant.
    const M_N2_AMU: f64 = 28.014; // the diatomic that relaxes: two nitrogen atoms
    let expected = M_N2_AMU * M_N2_AMU / (M_N2_AMU + M_N2_AMU); // μ = m(N₂)/2 = 14.007
    assert!(
        (REDUCED_MASS_AMU - expected).abs() < 1e-9,
        "μ must equal the N₂–N₂ reduced mass {expected}, got {REDUCED_MASS_AMU}"
    );
    // It must also equal the checked constructor fed the same diatomic pair.
    let via_ctor = reduced_mass_amu(M_N2_AMU, M_N2_AMU, true).unwrap();
    assert!(
        (REDUCED_MASS_AMU - via_ctor).abs() < 1e-12,
        "the constant and the constructor must agree: {REDUCED_MASS_AMU} vs {via_ctor}"
    );
    // Regression against the superseded slip: μ is not the meaningless 7.0.
    assert!(
        (REDUCED_MASS_AMU - 7.0).abs() > 1.0,
        "μ must not be the N–N atomic slip 7.0, got {REDUCED_MASS_AMU}"
    );
}

#[test]
fn a_monatomic_relaxing_species_is_rejected() {
    // The relaxing species must carry a vibrational mode. Atomic nitrogen (monatomic) does not, so the
    // N–N pair, whose reduced mass is the meaningless ~7.0 amu the committed value carried, must be
    // refused rather than assigned a μ. The masses would compute 14.007·14.007/28.014 = 7.0 if not
    // rejected.
    const M_N_AMU: f64 = 14.007; // atomic nitrogen, monatomic
    let rejected = reduced_mass_amu(M_N_AMU, M_N_AMU, false);
    assert!(
        matches!(
            rejected,
            Err(ref e) if matches!(e.0, PhysicsErrorEnum::PhysicalInvariantBroken(_))
        ),
        "a monatomic relaxing species (would give μ = 7.0) must be rejected, got {rejected:?}"
    );
    // The guard is on molecularity, not mass: the same masses with a diatomic relaxing species compute.
    assert!(
        reduced_mass_amu(M_N_AMU, M_N_AMU, true).is_ok(),
        "a diatomic relaxing species must be accepted"
    );
    // N₂–O: 28.014·15.999/44.013 = 10.18326 amu.
    assert!((reduced_mass_amu(28.014, 15.999, true).unwrap() - 10.183_263_717_5).abs() < 1e-9);
    // A mass that is not finite and positive is also refused, on either side.
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(
            reduced_mass_amu(bad, 28.0, true).is_err(),
            "relaxing mass {bad}"
        );
        assert!(
            reduced_mass_amu(28.0, bad, true).is_err(),
            "partner mass {bad}"
        );
    }
}

#[test]
fn the_ionization_lag_follows_the_gupta_rate() {
    // N + O → NO⁺ + e⁻ (Gupta et al. 1990, NASA RP-1232): k_f = 9.03e9·√T·exp(−32400/T) cm³/(mol·s).
    // The lag is n_e/n_e,eq = 1 − exp(−k_f·n₂·t), with k_f per particle.
    let shock = FittedNormalShock::<f64>::new(1.1).unwrap();
    let post = PostShockState {
        t2: 8_000.0,
        n_tot2: 2.0e22,
        rho_ratio: 5.0,
        u_ratio: 0.2,
        p_ratio: 29.0,
    };
    let t = 2.0e-3;
    let k = 9.03e9 * 8_000.0f64.sqrt() * (-32_400.0f64 / 8_000.0).exp() * 1.0e-6 / 6.022_140_76e23;
    let want = 1.0 - (-k * 2.0e22 * t).exp();
    assert!(
        (0.1..0.9).contains(&want),
        "the lag must be partial here: {want}"
    );
    let eq = shock.stagnation_blackout(&post, 9.4e9).unwrap();
    // The Saha fraction at 8000 K and 2e22 m⁻³ for g = 2·1/4 (NO⁺ X¹Σ⁺ over NO X²Π), solved in
    // 60-digit decimal arithmetic.
    assert!((eq.ionization_fraction / 2.220_370_252_648_882e-1 - 1.0).abs() < 1e-12);
    let lag = shock.stagnation_line_blackout(&post, t, 9.4e9).unwrap();
    for (a, b) in [
        (lag.electron_density, eq.electron_density),
        (lag.ionization_fraction, eq.ionization_fraction),
    ] {
        assert!((a / b - want).abs() < 1e-9, "{} vs {want}", a / b);
    }
    // ω_p ∝ √n_e, and n_e = α·n.
    let w = (lag.plasma_frequency / eq.plasma_frequency).powi(2);
    assert!((w - want).abs() < 1e-9, "{w} vs {want}");
    assert!((eq.electron_density / (eq.ionization_fraction * 2.0e22) - 1.0).abs() < 1e-12);

    // A vibrational bath already at T₂ leaves √(T_tr·T_ve) = T₂: the one-temperature result.
    let bath = Park2tClosure {
        t_ve_initial: 8_000.0,
        pressure_atm: 0.02,
        reduced_mass_amu: REDUCED_MASS_AMU,
        theta_vib: 3_393.0,
    };
    let two = shock
        .stagnation_line_blackout_2t(&post, t, &bath, 9.4e9)
        .unwrap();
    assert!((two.electron_density / lag.electron_density - 1.0).abs() < 1e-9);

    // The verdict is a comparison with the band.
    for (band, dark) in [
        (0.99 * lag.plasma_frequency, true),
        (1.01 * lag.plasma_frequency, false),
    ] {
        assert_eq!(
            shock
                .stagnation_line_blackout(&post, t, band)
                .unwrap()
                .blackout,
            dark
        );
    }
    // The profile peaks at the equilibrium density.
    let (_, peak) = shock.relaxation_profile_bond(&post, 4, 0.2, &tr()).unwrap();
    assert!((peak / eq.electron_density - 1.0).abs() < 1e-12);

    for band in [-1.0, f64::NAN, f64::INFINITY] {
        assert!(shock.stagnation_blackout(&post, band).is_err());
        assert!(shock.stagnation_line_blackout(&post, t, band).is_err());
        assert!(
            shock
                .stagnation_line_blackout_2t(&post, t, &bath, band)
                .is_err()
        );
    }
    for bad in [0.0, -0.2, f64::NAN] {
        assert!(shock.relaxation_profile_bond(&post, 4, bad, &tr()).is_err());
        assert!(shock.post_shock(250.0, bad, 5.0).is_err());
    }
}

#[test]
fn no_derived_quantity_overflows_silently() {
    // ρ₂/ρ₁ = 5 at M = 5: the freestream density is finite, the post-shock density is not.
    let shock = FittedNormalShock::<f64>::new(1.4).unwrap();
    assert!((shock.post_shock(250.0, 1e20, 5.0).unwrap().n_tot2 / 5e20 - 1.0).abs() < 1e-12);
    assert!(shock.post_shock(250.0, 1e308, 5.0).is_err());
    // M² overflows.
    assert!(shock.post_shock(250.0, 1e20, 1e200).is_err());
    // The product of the masses overflows or vanishes.
    assert!(reduced_mass_amu(1e200, 1e200, true).is_err());
    assert!(reduced_mass_amu(1e-200, 1e-200, true).is_err());
}
