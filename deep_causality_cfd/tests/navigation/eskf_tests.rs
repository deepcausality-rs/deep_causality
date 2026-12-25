/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The 17-state ESKF (`NavFilter`): the linearised transition matrix is consistent with the state
//! propagation, predict grows the position uncertainty (dead-reckoning through blackout), a measurement
//! shrinks it and pulls the estimate toward the fix, and the closed loop reacquires — the load-bearing
//! filter behaviour the navigation gate rests on.

use deep_causality_algebra::RealField;
use deep_causality_cfd::{InsErrorState, NAV_STATES, NavFilter, nav_transition_matrix};
use deep_causality_num::{Float, Float106, FromPrimitive};

#[test]
fn f_matrix_matches_propagate() {
    // F·x must equal the state propagation of x (one consistent linearisation for state + covariance).
    let dt = 0.02;
    let f = [3.0, -1.0, 9.81];
    // Every component is non-zero, so each coupling of the matrix contributes.
    let x = InsErrorState::from_array([
        5.0, -3.0, 2.0, 0.4, 0.7, -0.6, 0.01, -0.03, 0.02, 0.1, -0.2, 0.05, 1e-3, 2e-3, -1e-3, 0.3,
        4e-2,
    ]);
    let mat = nav_transition_matrix(dt, f);
    let xv = x.to_array();
    let fx: [f64; 17] = core::array::from_fn(|i| (0..17).fold(0.0, |s, j| s + mat[i][j] * xv[j]));
    let prop = x.propagate(dt, f).to_array();
    let max = fx
        .iter()
        .zip(prop.iter())
        .fold(0.0f64, |m, (a, b)| m.max((a - b).abs()));
    assert!(max < 1e-15, "F·x must equal propagate(x): max diff {max}");
}

#[test]
fn predict_grows_position_uncertainty() {
    let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), [1.0; 17]).unwrap();
    let before = filter.position_variance();
    let q = [1e-6; 17];
    for _ in 0..200 {
        filter.predict(0.01, [9.81, 0.0, 0.0], q).unwrap();
    }
    assert!(
        filter.position_variance() > before,
        "dead-reckoning grows the position uncertainty: {} -> {}",
        before,
        filter.position_variance()
    );
}

#[test]
fn measurement_reduces_uncertainty_and_pulls_the_estimate() {
    // Large initial position-error uncertainty; a precise 3-component fix (δp_x = 5.0, δp_y = δp_z = 0).
    let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), [100.0; 17]).unwrap();
    let before_var = filter.position_variance();
    for (i, &z) in [5.0, 0.0, 0.0].iter().enumerate() {
        let mut h = [0.0f64; 17];
        h[i] = 1.0;
        filter.update_scalar(h, z, 0.01).unwrap();
    }
    assert!(
        (filter.state().position_error()[0] - 5.0).abs() < 0.1,
        "the estimate is pulled to the fix: {}",
        filter.state().position_error()[0]
    );
    assert!(
        filter.position_variance() < before_var * 0.5,
        "the fix collapses the uncertainty: {before_var} -> {}",
        filter.position_variance()
    );
}

#[test]
fn covariance_trace_is_the_sum_of_the_diagonal_and_grows_under_predict() {
    // The full-covariance trace witnesses total filter uncertainty: it starts as the sum of the initial
    // diagonal and grows as predict adds process noise + propagates the covariance.
    let init = [2.0f64; 17];
    let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), init).unwrap();
    let expected: f64 = init.iter().sum();
    assert!(
        (filter.covariance_trace() - expected).abs() < 1e-12,
        "initial trace is the diagonal sum: {} vs {expected}",
        filter.covariance_trace()
    );
    let before = filter.covariance_trace();
    let q = [1e-3; 17];
    for _ in 0..50 {
        filter.predict(0.01, [9.81, 0.0, 0.0], q).unwrap();
    }
    assert!(
        filter.covariance_trace() > before,
        "predict grows the total uncertainty: {before} -> {}",
        filter.covariance_trace()
    );
    // The trace bounds the position-error variance (a subset of the diagonal).
    assert!(
        filter.covariance_trace() >= filter.position_variance(),
        "trace must dominate the position-block variance"
    );
}

#[test]
fn closed_loop_reacquires_after_a_blackout_coast() {
    // Predict-only through a "blackout" (uncertainty accumulates), then a returning GNSS position fix
    // (three scalar updates) collapses the position variance — the reacquisition the flagship needs.
    let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), [1.0; 17]).unwrap();
    let q = [1e-6; 17];
    for _ in 0..500 {
        filter.predict(0.01, [9.81, 0.0, 0.0], q).unwrap();
    }
    let var_blackout = filter.position_variance();
    assert!(
        var_blackout > 1.0,
        "uncertainty accumulated in the coast: {var_blackout}"
    );

    for i in 0..3 {
        let mut h = [0.0f64; 17];
        h[i] = 1.0;
        filter.update_scalar(h, 0.0, 0.01).unwrap(); // GNSS position fix (0.1 m std)
    }
    let var_reacq = filter.position_variance();
    assert!(
        var_blackout > 10.0 * var_reacq,
        "reacquisition collapses the position variance: {var_blackout} -> {var_reacq}"
    );
}

// ── Covariance validation at the entry points (design D3) ─────────────────────────────────────────

#[test]
fn new_rejects_a_negative_variance() {
    // A diagonal is a vector of variances; a negative one is not a covariance.
    let mut diag = [1.0f64; NAV_STATES];
    diag[5] = -1.0;
    assert!(
        NavFilter::new(InsErrorState::<f64>::zero(), diag).is_err(),
        "a negative variance must be refused at construction"
    );
}

#[test]
fn new_rejects_a_non_finite_variance() {
    let mut diag = [1.0f64; NAV_STATES];
    diag[0] = f64::NAN;
    assert!(NavFilter::new(InsErrorState::<f64>::zero(), diag).is_err());
    let mut diag = [1.0f64; NAV_STATES];
    diag[2] = f64::INFINITY;
    assert!(NavFilter::new(InsErrorState::<f64>::zero(), diag).is_err());
}

#[test]
fn new_accepts_a_zero_variance_on_the_boundary() {
    // Zero is a non-negative variance: PSD includes the boundary, so `new` admits it. The degenerate
    // *update* (s = 0) is what the guarded `update_scalar` refuses, not construction.
    let diag = [0.0f64; NAV_STATES];
    assert!(NavFilter::new(InsErrorState::<f64>::zero(), diag).is_ok());
}

#[test]
fn restore_rejects_an_asymmetric_covariance() {
    let mut cov = [[0.0f64; NAV_STATES]; NAV_STATES];
    for (i, row) in cov.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    // A single-sided cross-covariance: [0][3] set, [3][0] left zero — asymmetric beyond any tolerance.
    cov[0][3] = 10.0;
    assert!(
        NavFilter::restore(InsErrorState::<f64>::zero(), cov).is_err(),
        "an asymmetric matrix is not a covariance"
    );
}

#[test]
fn restore_rejects_a_negative_diagonal() {
    let mut cov = [[0.0f64; NAV_STATES]; NAV_STATES];
    for (i, row) in cov.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    cov[7][7] = -1.0;
    assert!(NavFilter::restore(InsErrorState::<f64>::zero(), cov).is_err());
}

#[test]
fn restore_rejects_a_non_finite_entry() {
    let mut cov = [[0.0f64; NAV_STATES]; NAV_STATES];
    for (i, row) in cov.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    cov[9][9] = f64::NAN;
    assert!(NavFilter::restore(InsErrorState::<f64>::zero(), cov).is_err());
}

#[test]
fn restore_admits_float_level_asymmetry_within_tolerance() {
    // A cross-covariance that is symmetric only to a float ULP must still restore: exact equality is
    // the wrong test for a matrix that has round-tripped through serialisation.
    let mut cov = [[0.0f64; NAV_STATES]; NAV_STATES];
    for (i, row) in cov.iter_mut().enumerate() {
        row[i] = 2500.0;
    }
    cov[0][3] = 300.0;
    cov[3][0] = 300.0 + 300.0 * f64::EPSILON; // one ULP of asymmetry at this scale
    assert!(
        NavFilter::restore(InsErrorState::<f64>::zero(), cov).is_ok(),
        "float-level asymmetry within √ε must be admitted"
    );
}

#[test]
fn a_valid_filter_snapshots_and_restores_exactly() {
    // Build a filter, evolve it (predict + a fold), snapshot its state and covariance, and restore:
    // the restored filter must be bit-identical to the suspended one.
    let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), [2500.0; NAV_STATES]).unwrap();
    let q = [1e-4; NAV_STATES];
    for _ in 0..25 {
        filter.predict(0.1, [9.81, 0.1, -0.2], q).unwrap();
    }
    for i in 0..3 {
        let mut h = [0.0f64; NAV_STATES];
        h[i] = 1.0;
        filter.update_scalar(h, 3.0, 1.0).unwrap();
    }
    let state = *filter.state();
    let cov = *filter.covariance();
    let restored = NavFilter::restore(state, cov).expect("a valid snapshot must restore");
    assert_eq!(
        restored.state(),
        filter.state(),
        "state must round-trip exactly"
    );
    assert_eq!(
        restored.covariance(),
        filter.covariance(),
        "covariance must round-trip exactly"
    );
}

// ── The guarded measurement update (design D2) ────────────────────────────────────────────────────

#[test]
fn a_degenerate_update_is_refused_and_leaves_the_filter_untouched() {
    // Reachable from the public API: a zero-variance position axis met with a zero-variance fix gives
    // s = P[0][0] + r = 0. The update must refuse and leave state + covariance exactly as they were.
    let mut diag = [1.0f64; NAV_STATES];
    diag[0] = 0.0; // zero variance on position axis x (admitted at the PSD boundary)
    let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), diag).unwrap();
    let state_before = *filter.state();
    let cov_before = *filter.covariance();
    let mut h = [0.0f64; NAV_STATES];
    h[0] = 1.0;
    let result = filter.update_scalar(h, 3.0, 0.0); // r = 0 with P[0][0] = 0 → s = 0 → NaN gain
    assert!(
        result.is_err(),
        "a degenerate update (s = 0) must be refused"
    );
    assert_eq!(
        filter.state(),
        &state_before,
        "state must be untouched after refusal"
    );
    assert_eq!(
        filter.covariance(),
        &cov_before,
        "covariance must be untouched after refusal"
    );
}

#[test]
fn a_non_finite_measurement_is_refused_and_leaves_the_filter_untouched() {
    // A garbage sensor fix (NaN or ∞) passes the r and s guards (neither reads z) and would write NaN
    // into every state component via k·(z − h·x) — including the zero-gain ones (0·NaN = NaN) — while
    // the covariance stays finite, an invisible poison. It must be refused atomically instead.
    for z in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), [4.0; NAV_STATES]).unwrap();
        let state_before = *filter.state();
        let cov_before = *filter.covariance();
        let mut h = [0.0f64; NAV_STATES];
        h[0] = 1.0;
        assert!(
            filter.update_scalar(h, z, 1.0).is_err(),
            "a non-finite measurement z = {z} must be refused"
        );
        assert_eq!(
            filter.state(),
            &state_before,
            "state untouched after refusal (z = {z})"
        );
        assert_eq!(
            filter.covariance(),
            &cov_before,
            "covariance untouched after refusal (z = {z})"
        );
    }
}

#[test]
fn update_scalar_refuses_a_negative_variance() {
    let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), [1.0; NAV_STATES]).unwrap();
    let state_before = *filter.state();
    let cov_before = *filter.covariance();
    let mut h = [0.0f64; NAV_STATES];
    h[0] = 1.0;
    assert!(
        filter.update_scalar(h, 1.0, -1.0).is_err(),
        "a negative measurement variance must be refused"
    );
    assert_eq!(filter.state(), &state_before);
    assert_eq!(filter.covariance(), &cov_before);
}

#[test]
fn a_refused_update_leaves_the_run_able_to_continue() {
    // After a refusal, a subsequent well-posed fix still folds — the filter is not poisoned.
    let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), [4.0; NAV_STATES]).unwrap();
    let mut h = [0.0f64; NAV_STATES];
    h[0] = 1.0;
    assert!(filter.update_scalar(h, 5.0, -1.0).is_err()); // refused (negative r)
    filter.update_scalar(h, 5.0, 1.0).unwrap(); // valid fold still works
    assert!(
        (filter.state().position_error()[0] - 4.0).abs() < 1e-9,
        "a valid fold after a refusal still pulls the estimate"
    );
}

#[test]
fn a_valid_update_is_bit_identical_after_the_guard() {
    // The guard is a pure early-return before the (unchanged) Joseph arithmetic, so a well-posed fold
    // is byte-for-byte what it was before this change. Pinned as an exact-f64 regression: h = e_0,
    // P = diag(4.0), z = 5.0, r = 1.0 → k_0 = 4/5, x_new_0 = 4.0, P[0][0] = (1−k_0)²·4 + k_0².
    let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), [4.0; NAV_STATES]).unwrap();
    let mut h = [0.0f64; NAV_STATES];
    h[0] = 1.0;
    filter.update_scalar(h, 5.0, 1.0).unwrap();
    assert_eq!(
        filter.state().position_error()[0],
        4.0,
        "estimate pulled to the fix (exact)"
    );
    // cov[0][0] = (1−4/5)²·4 + 1·(4/5)²; cov[1][1] = cov[2][2] = 4.0 (untouched diagonal).
    assert_eq!(filter.covariance()[0][0], EXPECTED_COV00);
    assert_eq!(filter.position_variance(), EXPECTED_COV00 + 8.0);
}

// ── The process-noise discretisation (design D1): Q_d = Q_c·dt ────────────────────────────────────

#[test]
fn covariance_growth_is_invariant_under_step_refinement() {
    // Over a fixed horizon T, with Q_d = Q_c·dt, the accumulated process noise is a function of elapsed
    // time, not step count. The accelerometer-bias axis (index 9) is a *leaf* of the transition matrix
    // (F row 9 = e_9, no incoming coupling), so its variance accumulates exactly T·Q_c; halving dt must
    // leave it unchanged. Under the old per-step Q it would double.
    let horizon = 1.0f64;
    let qc = 3.0e-3; // spectral density on the accel-bias axis
    let mut q = [0.0f64; NAV_STATES];
    q[9] = qc;
    let run = |dt: f64| {
        let n = (horizon / dt).round() as usize;
        let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), [0.0; NAV_STATES]).unwrap();
        for _ in 0..n {
            filter.predict(dt, [0.0, 0.0, 0.0], q).unwrap();
        }
        filter.covariance()[9][9]
    };
    let coarse = run(0.01); // 100 steps
    let fine = run(0.005); // 200 steps
    let expected = horizon * qc; // T·Q_c
    assert!(
        (coarse - expected).abs() < 1e-12,
        "leaf variance is T·Q_c (elapsed time, not step count): {coarse} vs {expected}"
    );
    assert!(
        (coarse - fine).abs() < 1e-12,
        "terminal covariance is invariant under halving dt: {coarse} vs {fine}"
    );
}

#[test]
fn changing_dt_alone_does_not_retune_the_filter() {
    // The position witness the examples gate on. With only a position spectral density (no velocity
    // noise, no seeded cross-covariance), the position block is also a leaf, so its terminal variance
    // over a fixed horizon is T·Q_c regardless of the step size — the filter is not silently re-tuned by
    // a change of dt. (Under the pre-fix per-step Q, halving dt doubled this.)
    let horizon = 2.0f64;
    let qc = 5.0e-4;
    let mut q = [0.0f64; NAV_STATES];
    q[0] = qc; // position-x spectral density only
    let run = |dt: f64| {
        let n = (horizon / dt).round() as usize;
        let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), [0.0; NAV_STATES]).unwrap();
        for _ in 0..n {
            filter.predict(dt, [0.0, 0.0, 0.0], q).unwrap();
        }
        filter.covariance()[0][0]
    };
    let coarse = run(0.02);
    let fine = run(0.01);
    assert!(
        (coarse - fine).abs() < 1e-12,
        "position variance over a fixed horizon is dt-invariant: {coarse} vs {fine}"
    );
    assert!(
        (coarse - horizon * qc).abs() < 1e-12,
        "and equals T·Q_c: {coarse} vs {}",
        horizon * qc
    );
}

// ── The guarded predict: dt and the spectral density ──────────────────────────────────────────────

#[test]
fn predict_refuses_a_non_positive_or_non_finite_step_and_leaves_the_filter_untouched() {
    // `dt` reaches both `F` and the `Q_c·dt` discretisation. A NaN step writes NaN through the whole
    // covariance; a negative step subtracts `|dt|·Q_c` from the diagonal, leaving negative variances
    // behind a `predict` that reported success. Both must be refused, atomically.
    for dt in [f64::NAN, f64::INFINITY, -0.01, 0.0] {
        let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), [4.0; NAV_STATES]).unwrap();
        let state_before = *filter.state();
        let cov_before = *filter.covariance();
        assert!(
            filter
                .predict(dt, [9.81, 0.0, 0.0], [1e-6; NAV_STATES])
                .is_err(),
            "dt = {dt} must be refused"
        );
        assert_eq!(filter.state(), &state_before, "state untouched (dt = {dt})");
        assert_eq!(
            filter.covariance(),
            &cov_before,
            "covariance untouched (dt = {dt})"
        );
    }
}

#[test]
fn predict_refuses_a_negative_or_non_finite_spectral_density() {
    // A variance rate is non-negative and finite. A negative one *shrinks* the covariance on a
    // predict — uncertainty falling while dead-reckoning, the wrong direction to be wrong.
    for bad in [f64::NAN, f64::INFINITY, -1e-6] {
        let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), [4.0; NAV_STATES]).unwrap();
        let cov_before = *filter.covariance();
        let mut q = [1e-6f64; NAV_STATES];
        q[11] = bad;
        assert!(
            filter.predict(0.01, [9.81, 0.0, 0.0], q).is_err(),
            "a spectral density of {bad} must be refused"
        );
        assert_eq!(
            filter.covariance(),
            &cov_before,
            "covariance untouched (q = {bad})"
        );
    }
    // A zero spectral density is a valid (noiseless) axis, not a rejection.
    let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), [4.0; NAV_STATES]).unwrap();
    assert!(
        filter
            .predict(0.01, [9.81, 0.0, 0.0], [0.0; NAV_STATES])
            .is_ok(),
        "a zero spectral density is admissible"
    );
}

#[test]
fn a_refused_predict_leaves_the_run_able_to_continue() {
    // After a refusal the filter is not poisoned: the next well-posed step still grows the variance.
    let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), [4.0; NAV_STATES]).unwrap();
    let before = filter.position_variance();
    assert!(filter.predict(-1.0, [0.0; 3], [1e-3; NAV_STATES]).is_err());
    filter.predict(0.1, [0.0; 3], [1e-3; NAV_STATES]).unwrap();
    assert!(
        filter.position_variance() > before,
        "a valid step after a refusal still propagates: {before} -> {}",
        filter.position_variance()
    );
}

#[test]
fn a_long_predict_only_run_stays_symmetric_enough_to_restore() {
    // `predict` forms `F·P·Fᵀ + Q_d` and does not re-symmetrize, so the two triple products sum in
    // different orders and float-level asymmetry re-enters every step. This pins how far that drifts
    // against the `√ε` scale-relative band `restore` admits: over a long dead-reckoning coast the
    // residual stays orders of magnitude inside it, so snapshot/resume after a predict-only run is not
    // a rejection hazard. A change that made the asymmetry grow with step count would fail here first.
    let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), [2500.0; NAV_STATES]).unwrap();
    let q = [1e-4f64; NAV_STATES];
    for _ in 0..5000 {
        filter.predict(0.01, [9.81, 0.1, -0.2], q).unwrap();
    }
    let cov = *filter.covariance();
    let tol = f64::EPSILON.sqrt();
    let mut worst = 0.0f64;
    for (i, row) in cov.iter().enumerate() {
        for (j, &a) in row.iter().enumerate().skip(i + 1) {
            let b = cov[j][i];
            let band = tol * (1.0 + a.abs().max(b.abs()));
            worst = worst.max((a - b).abs() / band);
        }
    }
    assert!(
        worst < 1.0e-2,
        "predict-only asymmetry stays far inside the restore band: {worst} of the admitted residual"
    );
    assert!(
        NavFilter::restore(*filter.state(), cov).is_ok(),
        "a long predict-only run still restores"
    );
}

/// Exact `f64` value of `cov[0][0]` after the fold, reproduced in the **same operation order** the
/// Joseph update uses (`((1−k0)·4)·(1−k0) + (1·k0)·k0`), so it is bit-identical to the implementation by
/// construction. Pins the valid-path arithmetic: any reordering or algebraic change is caught, and the
/// D2 guard — a pure early-return before this arithmetic — leaves it byte-unchanged.
const EXPECTED_COV00: f64 = {
    let k0 = 4.0 / 5.0;
    ((1.0 - k0) * 4.0) * (1.0 - k0) + (1.0 * k0) * k0
};

// ── Closed forms ──────────────────────────────────────────────────────────────────────────────────

/// `n` fixes `z_k = k` of a constant scalar with prior `N(0, p0)` and measurement variance `r`.
/// Returns the estimate and the variance of the measured axis.
fn fold_constant<R: RealField + FromPrimitive>(p0: f64, r: f64, n: usize) -> (R, R) {
    let lift = |v: f64| R::from_f64(v).expect("a finite f64 lifts into R");
    let mut filter = NavFilter::new(InsErrorState::<R>::zero(), [lift(p0); NAV_STATES]).unwrap();
    let mut h = [R::zero(); NAV_STATES];
    h[1] = R::one();
    for k in 1..=n {
        filter.update_scalar(h, lift(k as f64), lift(r)).unwrap();
    }
    (
        filter.state().position_error()[1],
        filter.covariance()[1][1],
    )
}

#[test]
fn repeated_fixes_reproduce_the_bayesian_posterior() {
    // Information adds: p = 1/(1/p0 + n/r) and x = p·Σz/r. With p0 = 4, r = 2, n = 10 and Σz = 55:
    // p = 1/5.25 = 4/21 and x = 110/21.
    let (x, p) = fold_constant::<f64>(4.0, 2.0, 10);
    assert!((x - 110.0 / 21.0).abs() < 1e-13 && (p - 4.0 / 21.0).abs() < 1e-14);
    let (x, p) = fold_constant::<f32>(4.0, 2.0, 10);
    assert!((x - 110.0 / 21.0).abs() < 1e-5 && (p - 4.0 / 21.0).abs() < 1e-6);
    let (x, p) = fold_constant::<Float106>(4.0, 2.0, 10);
    assert!((x * 21.0 - Float106::from(110.0)).abs() < Float106::from(1e-27));
    assert!((p * 21.0 - Float106::from(4.0)).abs() < Float106::from(1e-28));
}

#[test]
fn a_position_fix_corrects_the_velocity_through_the_cross_covariance() {
    // One predict of dt from P = diag(0 on position, σ² on velocity) gives P_pp = σ²·dt²,
    // P_pv = σ²·dt. A fix z with variance r then moves the velocity by σ²·dt·z/(σ²·dt² + r) and
    // leaves P_vv = σ²·r/(σ²·dt² + r).
    let (sigma2, dt, r, z) = (9.0, 2.0, 12.0, 4.0);
    let mut diag = [0.0f64; NAV_STATES];
    diag[5] = sigma2;
    let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), diag).unwrap();
    filter.predict(dt, [0.0; 3], [0.0; NAV_STATES]).unwrap();
    assert_eq!(filter.covariance()[2][2], 36.0);
    assert_eq!(filter.covariance()[2][5], 18.0);
    assert_eq!(filter.covariance()[5][2], 18.0);
    let mut h = [0.0f64; NAV_STATES];
    h[2] = 1.0;
    filter.update_scalar(h, z, r).unwrap();
    assert!((filter.state().position_error()[2] - 3.0).abs() < 1e-14);
    assert!((filter.state().velocity_error()[2] - 1.5).abs() < 1e-14);
    assert!((filter.covariance()[2][2] - 9.0).abs() < 1e-13);
    assert!((filter.covariance()[2][5] - 4.5).abs() < 1e-13);
    assert!((filter.covariance()[5][5] - 2.25).abs() < 1e-13);
}

#[test]
fn a_fix_far_more_precise_than_the_prior_keeps_its_own_variance() {
    // p = r/(1 + r) ≈ r for r = 1e-20. The short form P − K·h·P rounds this variance to zero.
    let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), [1.0; NAV_STATES]).unwrap();
    let mut h = [0.0f64; NAV_STATES];
    h[0] = 1.0;
    filter.update_scalar(h, 0.5, 1e-20).unwrap();
    let p = filter.covariance()[0][0];
    assert!((p - 1e-20).abs() < 1e-32, "posterior variance {p}");
}

#[test]
fn a_long_aided_run_keeps_the_covariance_symmetric_and_positive() {
    // 2000 predict steps with a precise fix on each axis. After a fold the matrix is exactly symmetric,
    // and the LDLᵀ pivots of the matrix scaled to a unit diagonal are positive.
    let mut diag = [1.0f64; NAV_STATES];
    diag[..3].fill(2500.0);
    diag[6..9].fill(1e-6);
    diag[9..12].fill(1e-4);
    diag[12..15].fill(1e-10);
    diag[15] = 1e-10;
    diag[16] = 1e-14;
    let q: [f64; NAV_STATES] = core::array::from_fn(|i| 1e-6 * diag[i]);
    let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), diag).unwrap();
    for _ in 0..2000 {
        filter.predict(0.1, [9.81, 0.4, -2.0], q).unwrap();
        for i in 0..3 {
            let mut h = [0.0f64; NAV_STATES];
            h[i] = 1.0;
            filter.update_scalar(h, 0.0, 1e-4).unwrap();
        }
    }
    let p = filter.covariance();
    let mut a: Vec<Vec<f64>> = (0..NAV_STATES)
        .map(|i| {
            (0..NAV_STATES)
                .map(|j| {
                    assert_eq!(p[i][j], p[j][i], "asymmetric at [{i}][{j}]");
                    p[i][j] / (p[i][i] * p[j][j]).sqrt()
                })
                .collect()
        })
        .collect();
    for k in 0..NAV_STATES {
        let pivot_row = a[k].clone();
        assert!(pivot_row[k] > 0.0, "pivot {k} is {}", pivot_row[k]);
        for row in a.iter_mut().skip(k + 1) {
            let factor = row[k] / pivot_row[k];
            for (x, y) in row.iter_mut().zip(&pivot_row) {
                *x -= factor * y;
            }
        }
    }
}

// ── Refusals ──────────────────────────────────────────────────────────────────────────────────────

#[test]
fn restore_holds_a_small_block_to_its_own_scale() {
    // Two gyro-bias axes with variance 1e-12 and cross terms ±5e-13: the two halves contradict each
    // other, whatever the size of the position variance.
    let mut cov = [[0.0f64; NAV_STATES]; NAV_STATES];
    for (i, row) in cov.iter_mut().enumerate() {
        row[i] = if i < 12 { 2500.0 } else { 1e-12 };
    }
    cov[12][13] = 5e-13;
    cov[13][12] = 5e-13;
    assert!(NavFilter::restore(InsErrorState::<f64>::zero(), cov).is_ok());
    cov[13][12] = -5e-13;
    assert!(NavFilter::restore(InsErrorState::<f64>::zero(), cov).is_err());
    cov[13][12] = 5e-13;
    // A position/gyro-bias entry is bounded by √(2500·1e-12) = 5e-5, not by the position scale.
    cov[0][12] = 2.5e-5;
    cov[12][0] = 2.51e-5;
    assert!(NavFilter::restore(InsErrorState::<f64>::zero(), cov).is_err());
}

#[test]
fn a_non_finite_error_state_is_refused() {
    for bad in [f64::NAN, f64::INFINITY] {
        for i in 0..NAV_STATES {
            let mut x = [0.0f64; NAV_STATES];
            x[i] = bad;
            let state = InsErrorState::from_array(x);
            assert!(NavFilter::new(state, [1.0; NAV_STATES]).is_err());
            let cov =
                core::array::from_fn(|r| core::array::from_fn(|c| if r == c { 1.0 } else { 0.0 }));
            assert!(NavFilter::restore(state, cov).is_err());
        }
    }
}

#[test]
fn predict_refuses_a_non_finite_specific_force_and_leaves_the_filter_untouched() {
    for bad in [f64::NAN, f64::INFINITY] {
        for axis in 0..3 {
            let mut f = [1.0f64; 3];
            f[axis] = bad;
            let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), [4.0; 17]).unwrap();
            let before = *filter.covariance();
            assert!(
                filter.predict(0.1, f, [0.0; 17]).is_err(),
                "f[{axis}] = {bad}"
            );
            assert_eq!(filter.covariance(), &before);
        }
    }
}

#[test]
fn predict_refuses_a_step_that_overflows_and_leaves_the_filter_untouched() {
    let state = InsErrorState::<f64>::from_biases([1.0; 3], [0.0; 3]);
    let mut filter = NavFilter::new(state, [4.0; 17]).unwrap();
    let before = *filter.covariance();
    assert!(filter.predict(1e200, [0.0; 3], [0.0; 17]).is_err());
    assert_eq!(filter.covariance(), &before);
    assert_eq!(filter.state(), &state);
}

#[test]
fn restore_admits_the_rounding_asymmetry_of_a_long_run() {
    // Fixes with a zero-variance clock and zero-variance biases, then a predict, which does not
    // symmetrise. The snapshot must restore in both precisions.
    fn check<R: RealField + FromPrimitive>() {
        let lift = |v: f64| R::from_f64(v).expect("a finite f64 lifts into R");
        let mut diag = [R::zero(); NAV_STATES];
        diag[..3].fill(lift(2500.0));
        diag[3..6].fill(lift(1.0));
        diag[6..9].fill(lift(1e-6));
        let q = diag.map(|d| d * lift(1e-6));
        let mut filter = NavFilter::new(InsErrorState::<R>::zero(), diag).unwrap();
        for step in 0..500 {
            let f = [lift(9.81), lift(0.4), lift(-2.0)];
            filter.predict(lift(0.1), f, q).unwrap();
            assert!(
                NavFilter::restore(*filter.state(), *filter.covariance()).is_ok(),
                "step {step}"
            );
            for i in 0..3 {
                let mut h = [R::zero(); NAV_STATES];
                h[i] = R::one();
                filter.update_scalar(h, R::zero(), lift(1e-2)).unwrap();
            }
        }
    }
    check::<f32>();
    check::<f64>();
}

#[test]
fn an_exact_measurement_fixes_the_state_and_removes_its_variance() {
    let mut filter = NavFilter::new(InsErrorState::<f64>::zero(), [4.0; NAV_STATES]).unwrap();
    let mut h = [0.0f64; NAV_STATES];
    h[1] = 1.0;
    filter.update_scalar(h, 3.0, 0.0).unwrap();
    assert_eq!(filter.state().position_error(), [0.0, 3.0, 0.0]);
    assert_eq!(filter.covariance()[1][1], 0.0);
    assert_eq!(filter.covariance()[0][0], 4.0);
}
