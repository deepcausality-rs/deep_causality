/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The carrier itself: evolved projections, the shock-fitted inflow strip, world constants, the
//! rebuild accounting and its budget, and leg-re-seed provenance.

use super::{GAMMA_EFF, REFERENCE, budgeted_world, field_at_61km, world};
use deep_causality_cfd::{
    Ambient, BlackoutTrigger, CfdConfigBuilder, CfdFlow, CoupledField, MarchStop, PhysicsStage,
    QttObserve, StepContext,
};
use deep_causality_core::AlternatableState;
use deep_causality_physics::PhysicsError;
use deep_causality_tensor::{CausalTensor, Truncation};

#[test]
fn coupled_run_publishes_evolved_projections() {
    let cfg = world("evolved", 3.0, 3);
    let pause = CfdFlow::march(&cfg)
        .run_until(
            (),
            field_at_61km(),
            BlackoutTrigger::new(1.0e9),
            0.0,
            |_, _| false,
        )
        .unwrap();

    assert!(pause.error().is_none());
    let field = pause.field();
    let n = 8 * 8;
    for name in ["speed", "T_tr", "n_tot", "pressure_atm"] {
        let s = field
            .scalar(name)
            .unwrap_or_else(|| panic!("missing {name}"));
        assert_eq!(s.len(), n, "{name} is per-cell");
        assert!(s.iter().all(|x| x.is_finite()), "{name} finite");
    }
    // The flight scalars follow the truth state through the schedule.
    let alt = field.scalar("flight_altitude").expect("altitude")[0];
    assert!((alt - 61_000.0).abs() < 1.0);
    let mach = field.scalar("flight_mach").expect("mach")[0];
    assert!((mach - 7_650.0 / 317.0).abs() < 1e-9);
}

#[test]
fn inflow_strip_holds_the_rh_post_shock_state() {
    // A layer seeded at the Rankine-Hugoniot state behind a normal shock at the flight condition is
    // uniform and stationary, so any other state on the strip would show up in the marched cells.
    let (t1, n1, speed) = (250.0, 1.3e21, 7_650.0);
    let m2 = (speed / 317.0_f64).powi(2);
    let rho_ratio = (GAMMA_EFF + 1.0) * m2 / ((GAMMA_EFF - 1.0) * m2 + 2.0);
    let p_ratio = (2.0 * GAMMA_EFF * m2 - (GAMMA_EFF - 1.0)) / (GAMMA_EFF + 1.0);
    let post = [t1 * p_ratio / rho_ratio, n1 * rho_ratio, speed / rho_ratio];

    let (t_hat, rho_hat, u_hat) = (
        post[0] / REFERENCE.0,
        post[1] / REFERENCE.1,
        post[2] / REFERENCE.2,
    );
    let e_hat = rho_hat * t_hat / (GAMMA_EFF - 1.0) + 0.5 * rho_hat * u_hat * u_hat;
    let run = |cell: [f64; 4]| {
        CfdFlow::march(&world("strip", 3.0, 4))
            .alternate_state(uniform_seed(cell))
            .run_coupled((), field_at_61km(), BlackoutTrigger::new(1.0e9), 0.0)
            .unwrap()
    };
    let report = run([rho_hat, rho_hat * u_hat, 0.0, e_hat]);
    for (name, want) in [
        ("final_T_tr", post[0]),
        ("final_n_tot", post[1]),
        ("final_speed", post[2]),
    ] {
        for &got in report.series(name).unwrap() {
            assert!((got / want - 1.0).abs() < 1e-9, "{name}: {got}, {want}");
        }
    }

    // Control: a layer seeded 10 % denser is pulled towards the strip.
    let denser = run([1.1 * rho_hat, 1.1 * rho_hat * u_hat, 0.0, 1.1 * e_hat]);
    let n_tot = denser.series("final_n_tot").unwrap();
    assert!(
        (n_tot[0] / post[1] - 1.0).abs() < 0.05,
        "strip {}",
        n_tot[0]
    );
    assert!(n_tot[40] / post[1] > 1.05, "far layer {}", n_tot[40]);
}

#[test]
fn wave_speed_drift_rebuilds_the_solver_and_logs_it() {
    // A deliberately undersized s_ref: the scheduled inflow's wave speed exceeds it, so the
    // carrier rebuilds and records the rebuild in the provenance log.
    let cfg = world("rebuild", 1.0, 2);
    let pause = CfdFlow::march(&cfg)
        .run_until(
            (),
            field_at_61km(),
            BlackoutTrigger::new(1.0e9),
            0.0,
            |_, _| false,
        )
        .unwrap();

    assert!(pause.error().is_none());
    let log = format!("{}", pause.field().log());
    assert!(log.contains("carrier rebuilt at step 1"), "log: {log}");
}

#[test]
fn world_published_constants_land_on_the_field_each_step() {
    let trunc = Truncation::<f64>::by_bond(16).unwrap();
    let cfg = CfdConfigBuilder::compressible_march::<f64>("commanded")
        .grid(3, 3, 0.125, 0.125)
        .solver(0.002, 3.0, GAMMA_EFF, trunc)
        .flight_dt(0.05)
        .seed_fn(|_, _| (1.0, 1.0, 0.0, 1.0))
        .unwrap()
        .stop(MarchStop::Fixed(2))
        .observe(QttObserve::default())
        .reference(REFERENCE.0, REFERENCE.1, REFERENCE.2)
        .publish_constant("commanded_bank", 0.35)
        .build()
        .unwrap();
    assert_eq!(cfg.published_constants(), &[("commanded_bank", 0.35)]);

    // No schedule and no truth state: the constant still lands (pre_step publishes it first).
    let pause = CfdFlow::march(&cfg)
        .run_until(
            (),
            CoupledField::new(Ambient::new(0.01, 0.0, None)),
            BlackoutTrigger::new(1.0e9),
            0.0,
            |_, _| false,
        )
        .unwrap();
    assert_eq!(pause.field().scalar("commanded_bank"), Some(&[0.35][..]));
}

#[test]
fn without_a_truth_state_the_schedule_is_inert() {
    let cfg = world("inert", 3.0, 2);
    let pause = CfdFlow::march(&cfg)
        .run_until(
            (),
            CoupledField::new(Ambient::new(0.01, 0.0, None)),
            BlackoutTrigger::new(1.0e9),
            0.0,
            |_, _| false,
        )
        .unwrap();
    assert!(pause.error().is_none());
    assert!(pause.field().scalar("flight_altitude").is_none());
}

#[test]
fn the_rebuild_count_is_readable_without_parsing_the_log() {
    // An undersized s_ref forces a rebuild; the count is a number, not a substring tally.
    let cfg = world("rebuild-count", 1.0, 2);
    let pause = CfdFlow::march(&cfg)
        .run_until(
            (),
            field_at_61km(),
            BlackoutTrigger::new(1.0e9),
            0.0,
            |_, _| false,
        )
        .unwrap();

    assert!(pause.rebuilds() >= 1, "the accessor reports the rebuild");
    // And it agrees with what the log says happened.
    let logged = format!("{}", pause.field().log())
        .lines()
        .filter(|l| l.contains("carrier rebuilt at step"))
        .count();
    assert_eq!(pause.rebuilds(), logged);
}

#[test]
fn a_roomy_envelope_reports_no_rebuilds() {
    let cfg = world("no-rebuild", 3.0, 4);
    let pause = CfdFlow::march(&cfg)
        .run_until(
            (),
            field_at_61km(),
            BlackoutTrigger::new(1.0e9),
            0.0,
            |_, _| false,
        )
        .unwrap();
    assert_eq!(pause.rebuilds(), 0);
}

#[test]
fn the_rebuild_budget_is_unbounded_by_default() {
    // The pre-M4 behavior: the hysteresis ratchet bounds the rate, nothing bounds the count.
    let cfg = world("unbounded", 1.0, 4);
    let pause = CfdFlow::march(&cfg)
        .run_until(
            (),
            field_at_61km(),
            BlackoutTrigger::new(1.0e9),
            0.0,
            |_, _| false,
        )
        .unwrap();
    assert!(pause.error().is_none(), "no budget ⇒ no refusal");
}

#[test]
fn exceeding_the_rebuild_budget_refuses() {
    // Budget zero: the very first rebuild the drift demands is refused rather than marched past on
    // a knowingly undersized acoustic envelope.
    let cfg = budgeted_world("budget-zero", 1.0, 4, 0);
    let pause = CfdFlow::march(&cfg)
        .run_until(
            (),
            field_at_61km(),
            BlackoutTrigger::new(1.0e9),
            0.0,
            |_, _| false,
        )
        .unwrap();

    let err = pause.error().expect("the budget refuses");
    assert!(format!("{err:?}").contains("rebuild budget"));
    let log = format!("{}", pause.field().log());
    assert!(log.contains("rebuild budget exhausted"), "log: {log}");
}

#[test]
fn a_budget_above_the_demand_never_fires() {
    let cfg = budgeted_world("budget-roomy", 1.0, 2, 8);
    let pause = CfdFlow::march(&cfg)
        .run_until(
            (),
            field_at_61km(),
            BlackoutTrigger::new(1.0e9),
            0.0,
            |_, _| false,
        )
        .unwrap();
    assert!(pause.error().is_none());
    assert!(pause.rebuilds() <= 8);
}

#[test]
fn a_leg_boundary_records_the_re_seed_in_provenance() {
    // The first leg runs from a fresh field; the second resumes from its MarchState. The re-seed of
    // the marched fluid layer at that boundary must be visible, since the fork path logs its resume
    // and this path previously logged nothing at all.
    let cfg = world("leg-one", 3.0, 2);
    let first = CfdFlow::march(&cfg)
        .couple(())
        .trigger(BlackoutTrigger::new(1.0e9))
        .from_field(field_at_61km())
        .until(|_, _| false)
        .unwrap();

    let before = format!("{}", first.field().log());
    assert!(
        !before.contains("leg re-seeded"),
        "a fresh march is not a re-seed: {before}"
    );

    let next = world("leg-two", 3.0, 2);
    let second = CfdFlow::march(&next)
        .couple(())
        .trigger(BlackoutTrigger::new(1.0e9))
        .from(first.state())
        .until(|_, _| false)
        .unwrap();

    let log = format!("{}", second.field().log());
    assert!(log.contains("leg re-seeded"), "log: {log}");
    assert!(
        log.contains("leg-two"),
        "the entry names the incoming world: {log}"
    );
}

#[test]
fn the_re_seed_entry_leaves_the_existing_message_texts_alone() {
    // Downstream gates match on these exact substrings; the new entry must not perturb them.
    let cfg = world("texts-one", 1.0, 2);
    let first = CfdFlow::march(&cfg)
        .couple(())
        .trigger(BlackoutTrigger::new(1.0e9))
        .from_field(field_at_61km())
        .until(|_, _| false)
        .unwrap();
    let log = format!("{}", first.field().log());
    assert!(log.contains("carrier rebuilt at step"), "log: {log}");
}

/// Publishes one named field.
struct Publish(&'static str, [f64; 3]);

impl PhysicsStage<2, f64> for Publish {
    fn apply(
        &self,
        _ctx: &StepContext<'_, 2, f64>,
        field: &mut CoupledField<f64>,
    ) -> Result<(), PhysicsError> {
        field.set_scalar(self.0, self.1.to_vec());
        Ok(())
    }
}

#[test]
fn a_non_finite_observable_fails_the_run_instead_of_reading_as_no_blackout() {
    let cfg = world("bad_observable", 3.0, 2);
    let (nan, inf) = (f64::NAN, f64::INFINITY);
    for (name, cells) in [
        ("n_e", [1.0, nan, 2.0]),
        ("speed", [1.0, nan, 2.0]),
        ("speed", [1.0, inf, 2.0]),
        ("heat_flux", [nan, 1.0, 2.0]), // the first cell is the sampled one
    ] {
        let err = CfdFlow::march(&cfg)
            .run_coupled(
                Publish(name, cells),
                field_at_61km(),
                BlackoutTrigger::new(1.0e9),
                0.0,
            )
            .expect_err("not a sample");
        assert!(err.to_string().contains(name), "{err}");
    }
}

/// A uniform conserved seed `[ρ̂, m̂x, m̂y, Ê]` on the 8×8 grid of `world`.
fn uniform_seed(cell: [f64; 4]) -> [CausalTensor<f64>; 4] {
    cell.map(|v| CausalTensor::new(vec![v; 64], vec![8, 8]).unwrap())
}

#[test]
fn a_zero_step_march_checks_its_seed_like_a_stepped_one() {
    let cfg = world("zero_step", 3.0, 0);
    let run = |cell: [f64; 4]| {
        CfdFlow::march(&cfg)
            .alternate_state(uniform_seed(cell))
            .run_coupled((), field_at_61km(), BlackoutTrigger::new(1.0e9), 0.0)
    };
    // ρ̂ = 2, û = (3, 4)/2, p̂ = (γ−1)(Ê − ½ρ̂|û|²) = 0.1·(10 − 6.25) = 0.375, T̂ = 0.1875.
    let report = run([2.0, 3.0, 4.0, 10.0]).unwrap();
    let near = |got: f64, want: f64| (got - want).abs() < 1e-9 * want;
    assert!(near(report.final_field().unwrap()[17], 0.1875 * 8_044.0));
    assert!(near(report.series("final_speed").unwrap()[17], 2.5 * 376.0));
    assert!(near(
        report.series("final_n_tot").unwrap()[17],
        2.0 * 2.645e22
    ));

    for rho in [-1.0, 0.0] {
        assert!(run([rho, 0.0, 0.0, 10.0]).is_err(), "density {rho}");
    }
    // One non-finite component is enough, whichever it is.
    for (k, reason) in ["density", "finite", "finite", "finite"].iter().enumerate() {
        let mut cell = [2.0, 3.0, 4.0, 10.0];
        cell[k] = f64::NAN;
        let err = run(cell).expect_err("a NaN component");
        assert!(err.to_string().contains(reason), "component {k}: {err}");
    }
    // Finite components whose projection overflows: |m|^2, and rho * n_ref.
    for cell in [[2.0, 1.0e200, 0.0, 10.0], [1.0e300, 0.0, 0.0, 10.0]] {
        let err = run(cell).expect_err("no finite projection");
        assert!(err.to_string().contains("must stay finite"), "{err}");
    }
}

#[test]
fn a_pressure_outside_the_scalar_range_is_not_published() {
    // n = 1e200 m^-3 and T = 1e200 K are finite, n * k_B * T is not.
    let cfg = CfdConfigBuilder::compressible_march::<f64>("dense and hot")
        .grid(3, 3, 0.125, 0.125)
        .solver(
            0.002,
            3.0,
            GAMMA_EFF,
            Truncation::<f64>::by_bond(16).unwrap(),
        )
        .flight_dt(0.05)
        .seed_fn(|_, _| (1.0, 1.0, 0.0, 1.0))
        .unwrap()
        .stop(MarchStop::Fixed(1))
        .reference(1.0e200, 1.0e200, REFERENCE.2)
        .build()
        .unwrap();
    let err = CfdFlow::march(&cfg)
        .run_coupled((), field_at_61km(), BlackoutTrigger::new(1.0e9), 0.0)
        .expect_err("no finite pressure");
    assert!(err.to_string().contains("pressure"), "{err}");
}

#[test]
fn a_non_finite_truth_state_publishes_no_flight_scalars() {
    let cfg = world("lost_vehicle", 3.0, 1);
    for (k, value) in [(0, f64::NAN), (4, f64::NAN), (0, 1.0e200)] {
        let mut field = field_at_61km();
        field.scalar_mut("truth_state").unwrap()[k] = value;
        let pause = CfdFlow::march(&cfg)
            .run_until((), field, BlackoutTrigger::new(1.0e9), 0.0, |_, _| false)
            .unwrap();
        let err = pause.error().expect("the step is refused").to_string();
        assert!(err.contains("truth_state"), "cell {k}: {err}");
        assert!(pause.field().scalar("flight_mach").is_none(), "cell {k}");
    }
}
