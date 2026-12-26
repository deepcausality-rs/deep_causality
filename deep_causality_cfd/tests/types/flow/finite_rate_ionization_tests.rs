/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The finite-rate ionization network stage: two-way relaxation toward the
//! uncalibrated network fixed point, the measured gap between that fixed
//! point and Saha equilibrium, the recombination exit mechanism, the frozen
//! limit, per-cell evolved inputs, and the renewal toggle.

use deep_causality_cfd::{
    Ambient, CfdScalar, CoupledField, FiniteRateIonizationStage, PhysicsStage, StepContext,
};
use deep_causality_num::{BFloat16, Float106};
use deep_causality_physics::{Temperature, park2t_ionization_surrogate_kernel};

fn ctx(step: usize) -> StepContext<'static, 2, f64> {
    StepContext::<2, f64>::qtt(2.0e-5, step)
}

fn field_at(t_tr: f64, t_ve: f64) -> CoupledField<f64> {
    let mut f = CoupledField::new(Ambient::new(0.01_f64, 0.0, None));
    f.set_scalar("T_tr", vec![t_tr]);
    f.set_scalar("T_ve", vec![t_ve]);
    f
}

const N_PEAK: f64 = 2.645e22;

#[test]
fn stage_is_a_noop_without_the_controller_field() {
    let stage = FiniteRateIonizationStage::new(N_PEAK);
    let mut f = CoupledField::new(Ambient::new(0.01_f64, 0.0, None));
    stage.apply(&ctx(1), &mut f).expect("applies");
    assert!(f.scalar("n_e").is_none());
}

#[test]
fn the_fixed_point_is_approached_from_both_sides() {
    // Relax an under-ionized and an over-ionized carried fraction at the same
    // hot state: both must move toward the same network fixed point.
    let stage = FiniteRateIonizationStage::new(N_PEAK);

    let mut low = field_at(6_000.0, 6_000.0);
    low.set_scalar("alpha", vec![0.0_f64]);
    let mut high = field_at(6_000.0, 6_000.0);
    high.set_scalar("alpha", vec![0.9_f64]);

    // March both for many steps so they converge.
    for s in 0..20_000 {
        stage.apply(&ctx(s + 1), &mut low).expect("applies");
        stage.apply(&ctx(s + 1), &mut high).expect("applies");
    }
    let a_low = low.scalar("alpha").unwrap()[0];
    let a_high = high.scalar("alpha").unwrap()[0];
    assert!(a_low > 0.0, "under-ionized grew: {a_low}");
    assert!(a_high < 0.9, "over-ionized decayed: {a_high}");
    assert!(
        (a_low - a_high).abs() / a_low < 0.05,
        "both sides converge to one fixed point: {a_low} vs {a_high}"
    );
}

#[test]
fn the_fixed_point_sits_a_stated_gap_below_saha_equilibrium() {
    // Where the fixed point of the previous test actually lands, measured
    // against the Saha equation. The reference is
    // `park2t_ionization_surrogate_kernel`, the same full-equilibrium target
    // `FittedNormalShock::stagnation_blackout` uses.
    //
    // Saha is the pathway-independent equilibrium of every ionization
    // channel. This stage carries three (associative ionization, its
    // dissociative-recombination reverse, thresholded electron impact) on a
    // lagged atom pool and calibrates against none of them, so its fixed
    // point is a partial equilibrium that sits below Saha. The band pinned
    // here is the size of that gap, not agreement.
    let t = 8_000.0_f64;
    let stage = FiniteRateIonizationStage::new(N_PEAK);
    let mut f = field_at(t, t);
    f.set_scalar("alpha", vec![0.0_f64]);
    // The fixed point is reached well inside this ladder: alpha is unchanged
    // to every printed digit between 5_000 and 80_000 steps of 2e-5 s.
    for s in 0..5_000 {
        stage.apply(&ctx(s + 1), &mut f).expect("applies");
    }
    let alpha_network = f.scalar("alpha").unwrap()[0];
    let alpha_saha = park2t_ionization_surrogate_kernel(Temperature::new(t).unwrap(), N_PEAK)
        .unwrap()
        .value();

    assert!(
        alpha_network < alpha_saha,
        "a three-channel network cannot reach full equilibrium: {alpha_network:e} vs {alpha_saha:e}"
    );
    // Measured at T_tr = T_ve = 8000 K, n_tot = 2.645e22 m^-3: the network
    // fixed point is 2.08e-3 against Saha's 1.96e-1, so 1.06 % of full
    // equilibrium. The band is one decade either side of that ratio. Over
    // 6000-10000 K and 1e21-1e24 m^-3 the ratio runs from 0.32 % to 10 %.
    // The band catches a rate-constant or unit regression that moves the
    // fixed point by an order of magnitude; it does not certify the tier.
    let ratio = alpha_network / alpha_saha;
    assert!(
        (1.0e-3..1.0e-1).contains(&ratio),
        "the uncalibrated gap to Saha left its stated band: alpha {alpha_network:e}, \
         Saha {alpha_saha:e}, ratio {ratio:e}"
    );
}

#[test]
fn recombination_decays_a_hot_fraction_in_a_cold_cell() {
    // The exit mechanism: a carried electron population entering cold dense
    // air must decay, which the forward-only surrogate could never do.
    let stage = FiniteRateIonizationStage::new(2.0e24);
    let mut f = field_at(2_500.0, 2_500.0);
    f.set_scalar("alpha", vec![1.0e-4_f64]);
    let a0 = 1.0e-4_f64;
    for s in 0..200 {
        stage.apply(&ctx(s + 1), &mut f).expect("applies");
    }
    let a = f.scalar("alpha").unwrap()[0];
    assert!(a < a0 * 0.5, "the carried fraction decays in the cold: {a}");
}

#[test]
fn the_frozen_limit_leaves_an_empty_population_untouched() {
    // Cold, thin, and nothing carried: every channel is frozen and the
    // fraction stays at zero (the LER frozen-chemistry contract).
    let stage = FiniteRateIonizationStage::new(1.0e19);
    let mut f = field_at(300.0, 300.0);
    for s in 0..50 {
        stage.apply(&ctx(s + 1), &mut f).expect("applies");
    }
    let a = f.scalar("alpha").unwrap()[0];
    assert!(a < 1.0e-30, "frozen and empty stays empty: {a}");
}

#[test]
fn per_cell_density_and_temperature_drive_per_cell_electrons() {
    let stage = FiniteRateIonizationStage::new(1.0_f64)
        .with_density_field("n_tot")
        .with_sheath_renewal(2.0e-5);
    let mut f = CoupledField::new(Ambient::new(0.01_f64, 0.0, None));
    f.set_scalar("T_tr", vec![6_000.0_f64, 6_000.0, 3_000.0]);
    f.set_scalar("T_ve", vec![6_000.0_f64, 6_000.0, 3_000.0]);
    f.set_scalar("n_tot", vec![1.0e20_f64, N_PEAK, N_PEAK]);
    stage.apply(&ctx(1), &mut f).expect("applies");
    let ne = f.scalar("n_e").unwrap();
    assert_eq!(ne.len(), 3);
    assert!(
        ne[1] > ne[0],
        "denser cell ionizes more: {} vs {}",
        ne[1],
        ne[0]
    );
    assert!(
        ne[1] > ne[2],
        "hotter cell ionizes more: {} vs {}",
        ne[1],
        ne[2]
    );
}

#[test]
fn a_mismatched_density_field_length_is_a_dimension_error() {
    // Length n is per-cell, length 1 broadcasts; anything else is a shape
    // bug that must surface instead of silently reading cell 0.
    let stage = FiniteRateIonizationStage::new(1.0_f64).with_density_field("n_tot");
    let mut f = CoupledField::new(Ambient::new(0.01_f64, 0.0, None));
    f.set_scalar("T_tr", vec![6_000.0_f64, 6_000.0, 3_000.0]);
    f.set_scalar("T_ve", vec![6_000.0_f64, 6_000.0, 3_000.0]);
    f.set_scalar("n_tot", vec![1.0e20_f64, N_PEAK]);
    let result = stage.apply(&ctx(1), &mut f);
    let err = result.expect_err("a length-2 field against 3 cells is a shape bug");
    let msg = err.to_string();
    assert!(msg.contains("n_tot"), "the error names the field: {msg}");
}

#[test]
fn a_single_cell_density_field_broadcasts() {
    // A length-1 field is the documented broadcast form: it must match the
    // scalar config value cell for cell.
    let broadcast_stage = FiniteRateIonizationStage::new(1.0_f64)
        .with_density_field("n_tot")
        .with_sheath_renewal(2.0e-5);
    let mut broadcast = CoupledField::new(Ambient::new(0.01_f64, 0.0, None));
    broadcast.set_scalar("T_tr", vec![6_000.0_f64, 6_000.0]);
    broadcast.set_scalar("T_ve", vec![6_000.0_f64, 6_000.0]);
    broadcast.set_scalar("n_tot", vec![N_PEAK]);
    broadcast_stage
        .apply(&ctx(1), &mut broadcast)
        .expect("applies");

    let config_stage = FiniteRateIonizationStage::new(N_PEAK).with_sheath_renewal(2.0e-5);
    let mut config = CoupledField::new(Ambient::new(0.01_f64, 0.0, None));
    config.set_scalar("T_tr", vec![6_000.0_f64, 6_000.0]);
    config.set_scalar("T_ve", vec![6_000.0_f64, 6_000.0]);
    config_stage.apply(&ctx(1), &mut config).expect("applies");

    let ne_broadcast = broadcast.scalar("n_e").unwrap();
    let ne_config = config.scalar("n_e").unwrap();
    assert!(ne_broadcast[0] > 0.0, "the broadcast field still ionizes");
    for i in 0..2 {
        assert_eq!(
            ne_broadcast[i], ne_config[i],
            "the broadcast field reproduces the scalar config"
        );
    }
}

#[test]
fn the_lagged_pool_sits_below_its_equilibrium() {
    // The atom pool must lag its dissociation equilibrium over one residence
    // time (the D3 amendment): the pool fractions are far below equilibrium
    // at post-shock conditions, not at it.
    let stage = FiniteRateIonizationStage::new(N_PEAK).with_sheath_renewal(2.0e-5);
    let mut f = field_at(8_000.0, 4_000.0);
    stage.apply(&ctx(1), &mut f).expect("applies");
    let x_n = f.scalar("atom_frac_n").unwrap()[0];
    let x_o = f.scalar("atom_frac_o").unwrap()[0];
    assert!((0.0..=1.0).contains(&x_n));
    assert!(x_o > x_n, "O2 dissociates ahead of N2: {x_o} vs {x_n}");
    // N2 dissociation at 8000 K is slow against a 2e-5 s residence: the lag
    // must hold the pool visibly below the equilibrium fraction.
    assert!(x_n < 0.5, "the N pool lags its equilibrium: {x_n}");
}

#[test]
fn renewal_mode_is_stateless_per_step() {
    let renewed = FiniteRateIonizationStage::new(N_PEAK).with_sheath_renewal(2.0e-5);
    let mut f = field_at(7_000.0, 4_000.0);
    let mut first = 0.0;
    for s in 0..50 {
        renewed.apply(&ctx(s + 1), &mut f).expect("applies");
        if s == 0 {
            first = f.scalar("n_e").unwrap()[0];
        }
    }
    let last = f.scalar("n_e").unwrap()[0];
    assert_eq!(
        first, last,
        "renewal caps the exposure at one residence time"
    );
    assert!(last > 0.0, "one residence time still ionizes");
}

#[test]
fn electron_temperature_field_falls_back_to_the_controller() {
    let stage = FiniteRateIonizationStage::new(N_PEAK)
        .with_electron_temperature_field("missing_te")
        .with_sheath_renewal(2.0e-5);
    let mut with_fallback = field_at(6_000.0, 4_000.0);
    stage.apply(&ctx(1), &mut with_fallback).expect("applies");

    let explicit = FiniteRateIonizationStage::new(N_PEAK)
        .with_electron_temperature_field("T_e_same")
        .with_sheath_renewal(2.0e-5);
    let mut same = field_at(6_000.0, 4_000.0);
    same.set_scalar("T_e_same", vec![6_000.0_f64]);
    explicit.apply(&ctx(1), &mut same).expect("applies");

    assert_eq!(
        with_fallback.scalar("n_e").unwrap()[0],
        same.scalar("n_e").unwrap()[0],
        "an absent electron-temperature field means the controller value"
    );
}

#[test]
fn a_residence_time_that_is_not_one_is_refused() {
    for t_res in [f64::NAN, f64::INFINITY, -2.0e-5] {
        let stage = FiniteRateIonizationStage::new(N_PEAK).with_sheath_renewal(t_res);
        let mut f = field_at(8_000.0, 7_000.0);
        assert!(stage.apply(&ctx(1), &mut f).is_err(), "t_res = {t_res}");
        assert!(f.scalar("n_e").is_none());
    }
}

#[test]
fn an_invalid_density_is_refused() {
    for n in [f64::NAN, -1.0e22, 0.0] {
        let mut f = field_at(8_000.0, 7_000.0);
        let result = FiniteRateIonizationStage::new(n).apply(&ctx(1), &mut f);
        assert!(result.is_err(), "n = {n}: {:?}", f.scalar("n_e"));
    }
}

#[test]
fn a_zero_step_leaves_a_frozen_cell_unchanged() {
    // At 1 K every rate vanishes and no time passes.
    let frozen = StepContext::<2, f64>::qtt(0.0, 1);
    let mut f = field_at(1.0, 1.0);
    f.set_scalar("atom_frac_o", vec![0.5]);
    f.set_scalar("atom_frac_n", vec![0.25]);
    FiniteRateIonizationStage::new(N_PEAK)
        .apply(&frozen, &mut f)
        .expect("applies");
    assert_eq!(f.scalar("atom_frac_o"), Some(&[0.5][..]));
    assert_eq!(f.scalar("atom_frac_n"), Some(&[0.25][..]));
}

/// A Table II rate `C T^n exp(-theta / T)`.
fn rate(c: f64, power: f64, theta: f64, t: f64) -> f64 {
    c * t.powf(power) * (-theta / t).exp()
}

// NASA RP-1232 (1990), Table II, reactions 1 and 2 (cm³, mol, s): dissociation and recombination.
fn split_o2(t: f64) -> f64 {
    rate(3.61e18, -1.0, 5.94e4, t)
}
fn join_o2(t: f64) -> f64 {
    rate(3.01e15, -0.5, 0.0, t)
}
fn split_n2(t: f64) -> f64 {
    rate(1.92e17, -0.5, 1.131e5, t)
}
fn join_n2(t: f64) -> f64 {
    rate(1.09e16, -0.5, 0.0, t)
}

#[test]
fn the_pool_settles_where_the_two_temperature_rates_balance() {
    // NASA RP-1232 (1990): the forward dissociation rate runs at the controlling temperature
    // (eq. 6b, here Park's T_tr^0.7 * T_ve^0.3) and the backward rate at T_tr (eq. 6c). The net rate
    // is zero where [A]^2 / [A2] = k_f(T_d) / k_b(T_tr). Rates from Table II, reactions 1 and 2.
    for (t_tr, t_ve) in [
        (6_000.0_f64, 4_000.0_f64),
        (3_500.0, 2_500.0),
        (6_000.0, 6_000.0),
    ] {
        let mut f = field_at(t_tr, t_ve);
        // A step of 1e12 s exceeds every pool clock, so each pool lands on its fixed point.
        FiniteRateIonizationStage::new(N_PEAK)
            .apply(&StepContext::<2, f64>::qtt(1.0e12, 1), &mut f)
            .expect("applies");
        let t_d = t_tr.powf(0.7) * t_ve.powf(0.3);
        let conc = N_PEAK / 6.022_140_76e29;
        let pools = [
            ("atom_frac_n", 0.79, split_n2(t_d) / join_n2(t_tr)),
            ("atom_frac_o", 0.21, split_o2(t_d) / join_o2(t_tr)),
        ];
        for (name, mole_fraction, want) in pools {
            let x = f.scalar(name).expect("pool")[0];
            let nuclei = 2.0 * mole_fraction * conc;
            let got = (x * nuclei).powi(2) / (0.5 * (1.0 - x) * nuclei);
            assert!(
                (got / want - 1.0).abs() < 1e-6,
                "{name} at ({t_tr}, {t_ve}): {got:e} vs {want:e}"
            );
        }
    }
}

/// The renewed electron density of one hot cell in the scalar type `R`, as `f64`.
fn renewed_density<R: CfdScalar + Into<f64>>() -> f64 {
    let lift = |x: f64| R::from_f64(x).expect("lifts");
    let mut f = CoupledField::new(Ambient::new(lift(0.01), R::zero(), None));
    f.set_scalar("T_tr", vec![lift(9_000.0)]);
    f.set_scalar("T_ve", vec![lift(7_000.0)]);
    let stage = FiniteRateIonizationStage::new(lift(N_PEAK)).with_sheath_renewal(lift(2.0e-5));
    stage
        .apply(&StepContext::<2, R>::qtt(lift(2.0e-5), 1), &mut f)
        .expect("applies");
    f.scalar("n_e").expect("n_e")[0].into()
}

#[test]
fn every_scalar_type_agrees_on_the_renewed_density() {
    let reference = renewed_density::<Float106>();
    let gap = |x: f64| ((x - reference) / reference).abs();
    assert!(reference > 0.0);
    assert!(gap(renewed_density::<f64>()) < 1e-12);
    assert!(gap(renewed_density::<f32>()) < 1e-4);
    // BFloat16 carries 8 significant bits and the rate exponents reach -E/T of about 14.
    assert!(gap(renewed_density::<BFloat16>()) < 0.5);
}

/// One cell of the network worked out from NASA RP-1232 Table II (cm³, mol, s) over the time `t`:
/// `[alpha, N share, O share]`. `carried` holds the three at the start, `None` for fresh gas.
fn table_two(t_tr: f64, t_ve: f64, n_tot: f64, t: f64, carried: Option<[f64; 3]>) -> [f64; 3] {
    let relax = |x: f64, target: f64, clock: f64| target + (x - target) * (-t * clock).exp();
    // The atom share x of a diatomic pool: 2 n x² + K x - K = 0.
    let share = |k: f64, n: f64| 2.0 * k / (k + (k * k + 8.0 * n * k).sqrt());
    let [alpha, x_n, x_o] = carried.unwrap_or([0.0; 3]);

    let m = n_tot / 6.022_140_76e29;
    let (nuclei_n, nuclei_o) = (1.58 * m, 0.42 * m);
    let t_q = t_tr.powf(0.7) * t_ve.powf(0.3);
    let share_o = share(split_o2(t_q) / join_o2(t_tr), nuclei_o);
    let share_n = share(split_n2(t_q) / join_n2(t_tr), nuclei_n);
    let x_o = relax(x_o, share_o, split_o2(t_q) * m);
    let o = x_o * nuclei_o;
    let exchange = rate(6.75e13, 0.0, 3.75e4, t_q);
    let x_n = relax(x_n, share_n, split_n2(t_q) * m + exchange * o);
    let n = x_n * nuclei_n;

    // Electrons: P + L e - B e² = 0, at most one per heavy particle.
    let k_f = rate(9.03e9, 0.5, 3.24e4, (t_tr * t_ve).sqrt());
    let l = rate(3.6e31, -2.91, 1.58e5, t_ve) * o + rate(1.1e32, -314.0 / 100.0, 1.69e5, t_ve) * n;
    let b = rate(1.80e19, -1.0, 0.0, t_ve);
    let e = (l + (l * l + 4.0 * b * k_f * n * o).sqrt()) / (2.0 * b);
    let target = (e / m).min(1.0);
    let e_clock = carried.map_or(target, |_| alpha) * m;
    [relax(alpha, target, k_f * m + b * e_clock), x_n, x_o]
}

fn assert_network(f: &CoupledField<f64>, expected: [f64; 3]) {
    let [alpha, x_n, x_o] = expected;
    let ne = alpha * N_PEAK;
    let named = [
        ("alpha", alpha),
        ("atom_frac_n", x_n),
        ("atom_frac_o", x_o),
        ("n_e", ne),
    ];
    for (name, want) in named {
        let got = f.scalar(name).unwrap()[0];
        assert!((got / want - 1.0).abs() < 1e-9, "{name}: {got} vs {want}");
    }
}

#[test]
fn the_renewed_cell_follows_the_table_two_rates() {
    // The second state is far above the range of the rates. There electron impact alone calls for
    // more electrons than heavy particles, which exercises the cap.
    for (t_tr, t_ve, t_res) in [(9_000.0, 7_000.0, 2.0e-5), (6.0e4, 6.0e4, 1.0e-7)] {
        let stage = FiniteRateIonizationStage::new(N_PEAK).with_sheath_renewal(t_res);
        let mut f = field_at(t_tr, t_ve);
        stage.apply(&ctx(1), &mut f).expect("applies");
        assert_network(&f, table_two(t_tr, t_ve, N_PEAK, t_res, None));
    }
}

#[test]
fn the_carried_cell_follows_the_table_two_rates() {
    let carried = [0.1, 0.3, 0.4];
    let mut f = field_at(9_000.0, 7_000.0);
    for (name, x) in ["alpha", "atom_frac_n", "atom_frac_o"].iter().zip(carried) {
        f.set_scalar(*name, vec![x]);
    }
    FiniteRateIonizationStage::new(N_PEAK)
        .apply(&StepContext::<2, f64>::qtt(1.0e-7, 1), &mut f)
        .expect("applies");
    let expected = table_two(9_000.0, 7_000.0, N_PEAK, 1.0e-7, Some(carried));
    assert!(expected[0] < 0.09, "the step must move alpha: {expected:?}");
    assert_network(&f, expected);
}

#[test]
fn a_carried_fraction_that_is_not_finite_is_refused() {
    for name in ["alpha", "atom_frac_n", "atom_frac_o"] {
        for value in [f64::NAN, f64::INFINITY] {
            let mut f = field_at(8_000.0, 7_000.0);
            f.set_scalar(name, vec![value]);
            let result = FiniteRateIonizationStage::new(N_PEAK).apply(&ctx(1), &mut f);
            assert!(result.is_err(), "{name} = {value}");
            assert!(f.scalar("n_e").is_none(), "{name} = {value}");
        }
    }
}
