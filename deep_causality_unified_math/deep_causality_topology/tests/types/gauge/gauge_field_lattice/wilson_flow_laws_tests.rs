/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Wilson flow against an exact solution, its convergence order, and the decay of the action.
//!
//! On a 2D torus of shape `[2, L]` take `θ_0 = 0` and `θ_1(x) = (-1)^{x_0} φ/2`. The plaquette
//! angles are `∓φ`, and `V̇ = -P(UV) V` reduces to `φ̇ = -4 sin φ`, which is solved by
//! `tan(φ(t)/2) = tan(φ(0)/2) e^{-4t}`. The diagonal embedding `diag(e^{iθ}, e^{-iθ}, 1, ..)` is
//! traceless in the Lie algebra, so the same solution holds for SU(2) and SU(3).

use deep_causality_num::{Float, Float106};
use deep_causality_num_complex::Complex;
use deep_causality_stats::Xoshiro256;
use deep_causality_topology::{
    FlowMethod, FlowParams, GaugeGroup, LatticeCell, LatticeComplex, LatticeGaugeField,
    LinkVariable, SU2, SU3, U1,
};
use std::sync::Arc;

type Field<G, const D: usize> = LatticeGaugeField<G, D, Complex<f64>, f64>;

/// The staggered field with plaquette angle `phi`.
fn staggered<G: GaugeGroup>(phi: f64, beta: f64) -> Field<G, 2> {
    let mut field = Field::<G, 2>::identity(Arc::new(LatticeComplex::torus([2, 3])), beta);
    let n = G::matrix_dim();
    for x in 0..2 {
        for y in 0..3 {
            let theta = if x == 0 { phi / 2.0 } else { -phi / 2.0 };
            let mut link = LinkVariable::identity();
            link.matrix_mut()[0] = Complex::new(theta.cos(), theta.sin());
            if n > 1 {
                link.matrix_mut()[n + 1] = Complex::new(theta.cos(), -theta.sin());
            }
            field.set_link(LatticeCell::edge([x, y], 1), link);
        }
    }
    field
}

/// `φ(t)` of the exact solution.
fn exact_angle(phi: f64, t: f64) -> f64 {
    2.0 * ((phi / 2.0).tan() * (-4.0 * t).exp()).atan()
}

/// The largest distance of the flowed links from the exact solution.
fn flow_error<G: GaugeGroup>(phi: f64, params: &FlowParams<f64>) -> f64 {
    let flowed = staggered::<G>(phi, 1.7).try_flow(params).expect("flow");
    let want = staggered::<G>(exact_angle(phi, params.t_max), 1.7);
    max_distance(&flowed, &want)
}

fn max_distance<G: GaugeGroup, const D: usize>(a: &Field<G, D>, b: &Field<G, D>) -> f64 {
    a.iter_links()
        .flat_map(|(edge, link)| {
            let other = b.link(&edge).expect("the same edges").as_slice().to_vec();
            link.as_slice()
                .iter()
                .zip(other)
                .map(|(x, y)| (*x - y).norm())
                .collect::<Vec<_>>()
        })
        .fold(0.0, f64::max)
}

fn params(method: FlowMethod, epsilon: f64, t_max: f64) -> FlowParams<f64> {
    FlowParams {
        epsilon,
        t_max,
        method,
    }
}

#[test]
fn test_flow_follows_the_exact_solution() {
    // Local error of order ε⁴ with a constant of order (4 * 2)³ from the ODE.
    let rk3 = params(FlowMethod::RungeKutta3, 0.002, 0.3);
    for phi in [0.5, 2.0, -2.8] {
        assert!(flow_error::<U1>(phi, &rk3) < 1e-6);
        assert!(flow_error::<SU2>(phi, &rk3) < 1e-6);
        assert!(flow_error::<SU3>(phi, &rk3) < 1e-6);
    }
}

#[test]
fn test_flow_methods_converge_at_their_order() {
    for (method, order) in [(FlowMethod::Euler, 1.0), (FlowMethod::RungeKutta3, 3.0)] {
        let coarse = flow_error::<SU2>(2.0, &params(method, 0.0125, 0.1));
        let fine = flow_error::<SU2>(2.0, &params(method, 0.00625, 0.1));
        let measured = (coarse / fine).log2();
        assert!(
            (measured - order).abs() < 0.2,
            "{method:?}: order {measured}, errors {coarse:e} and {fine:e}"
        );
    }
}

/// On a random SU(3) field, where the force is not diagonal and `Tr(UV)` has an imaginary part,
/// successive halvings of the step approach each other at the order of the method.
#[test]
fn test_flow_converges_at_its_order_on_a_random_su3_field() {
    let lattice = Arc::new(LatticeComplex::torus([2, 3, 2]));
    let field = Field::<SU3, 3>::try_random(lattice, 6.0, &mut Xoshiro256::from_seed(31)).unwrap();
    for (method, order) in [(FlowMethod::Euler, 1.0), (FlowMethod::RungeKutta3, 3.0)] {
        let at = |epsilon: f64| field.try_flow(&params(method, epsilon, 0.05)).unwrap();
        let (a, b, c) = (at(0.003125), at(0.0015625), at(0.00078125));
        let measured = (max_distance(&a, &b) / max_distance(&b, &c)).log2();
        assert!(
            (measured - order).abs() < 0.25,
            "{method:?}: order {measured}"
        );
    }
}

/// `t_max` is reached exactly when it is not a multiple of the step.
#[test]
fn test_flow_ends_at_t_max() {
    // Overshooting to t = 0.26 or stopping at 0.24 would be off by about 0.05.
    let error = flow_error::<U1>(1.5, &params(FlowMethod::RungeKutta3, 0.02, 0.25));
    assert!(error < 1e-3, "off by {error}");
    // One step longer than the whole interval is cut to the interval.
    let error = flow_error::<U1>(1.5, &params(FlowMethod::RungeKutta3, 5.0, 0.01));
    assert!(error < 1e-5, "off by {error}");
}

/// Ten steps of 0.1 end at `t_max = 1` although the running sum of 0.1 stops just short of it:
/// the flow to 0.5 followed by another 0.5 is the flow to 1.
#[test]
fn test_flow_composes() {
    let field = staggered::<SU2>(2.5, 1.0);
    let half = params(FlowMethod::RungeKutta3, 0.1, 0.5);
    let whole = params(FlowMethod::RungeKutta3, 0.1, 1.0);
    let twice = field.try_flow(&half).unwrap().try_flow(&half).unwrap();
    assert!(max_distance(&twice, &field.try_flow(&whole).unwrap()) < 1e-14);
}

#[test]
fn test_flow_does_not_depend_on_the_coupling() {
    let p = params(FlowMethod::RungeKutta3, 0.02, 0.1);
    let weak = staggered::<SU2>(1.0, 0.1).try_flow(&p).unwrap();
    let strong = staggered::<SU2>(1.0, 40.0).try_flow(&p).unwrap();
    assert_eq!(max_distance(&weak, &strong), 0.0);
    assert_eq!(*strong.beta(), 40.0);
}

/// The flow is steepest descent, so the action falls at every step on a random field, and every
/// link stays in SU(3).
#[test]
fn test_action_decreases_along_the_flow() {
    let lattice = Arc::new(LatticeComplex::torus([2, 3, 2, 2]));
    for method in [FlowMethod::Euler, FlowMethod::RungeKutta3] {
        let mut field =
            Field::<SU3, 4>::try_random(lattice.clone(), 6.0, &mut Xoshiro256::from_seed(32))
                .unwrap();
        let first = field.try_wilson_action().unwrap();
        let mut last = first;
        for step in 0..20 {
            field = field.try_flow(&params(method, 0.02, 0.02)).unwrap();
            let action = field.try_wilson_action().unwrap();
            assert!(action < last, "{method:?} step {step}: {last} to {action}");
            last = action;
        }
        assert!(last < 0.5 * first, "{method:?}: {first} to {last}");
        for (_, u) in field.iter_links() {
            assert!((u.determinant() - Complex::new(1.0, 0.0)).norm() < 1e-13);
            assert!((u.frobenius_norm_sq() - 3.0).abs() < 1e-13);
        }
    }
}

/// The interpolated `t₀` solves `t² E(t) = 0.3` with `E = 2 (1 - cos φ(t))` of the exact solution.
#[test]
fn test_find_t0_on_the_exact_solution() {
    // tan(φ(0)/2) = e⁴ keeps the energy up long enough for t² E to reach 0.3.
    let phi = 2.0 * 4.0_f64.exp().atan();
    let t2_energy = |t: f64| t * t * 2.0 * (1.0 - exact_angle(phi, t).cos());
    let (mut low, mut high) = (0.0, 0.5);
    assert!(t2_energy(high) > 0.3);
    for _ in 0..60 {
        let mid = 0.5 * (low + high);
        if t2_energy(mid) < 0.3 {
            low = mid;
        } else {
            high = mid;
        }
    }

    let field = staggered::<U1>(phi, 1.0);
    let t0 = |method, epsilon| field.try_find_t0(&params(method, epsilon, 0.6)).unwrap();
    // Linear interpolation over one step: |f''| ε² / (8 |f'|), about 0.4 ε².
    let fine = t0(FlowMethod::RungeKutta3, 0.005);
    assert!((fine - low).abs() < 2e-5, "{fine} against {low}");
    let euler = t0(FlowMethod::Euler, 0.0005);
    assert!((euler - low).abs() < 1e-3, "{euler} against {low}");

    // The step that crosses the target may be the last one.
    let last = field
        .try_find_t0(&params(FlowMethod::RungeKutta3, 0.005, low + 1e-6))
        .unwrap();
    assert!((last - low).abs() < 2e-5, "{last} against {low}");

    // Not reached: the search ends at t_max.
    let error = field
        .try_find_t0(&params(FlowMethod::RungeKutta3, 0.005, 0.9 * low))
        .unwrap_err();
    assert!(error.to_string().contains("did not reach 0.3"));

    // SU(2) has two charged entries, so its energy is twice as large and t₀ earlier.
    let su2 = staggered::<SU2>(phi, 1.0)
        .try_find_t0(&params(FlowMethod::RungeKutta3, 0.005, 0.6))
        .unwrap();
    let reached = 2.0 * t2_energy(su2);
    assert!((reached - 0.3).abs() < 1e-4, "t² E = {reached} at {su2}");
}

#[test]
fn test_flow_rejects_nan_parameters() {
    let field = staggered::<U1>(1.0, 1.0);
    let epsilon = params(FlowMethod::Euler, f64::NAN, 1.0);
    let t_max = params(FlowMethod::Euler, 0.1, f64::NAN);
    for (p, message) in [
        (epsilon, "epsilon must be > 0"),
        (t_max, "t_max must be >= 0"),
    ] {
        assert!(
            field
                .try_flow(&p)
                .unwrap_err()
                .to_string()
                .contains(message)
        );
        assert!(
            field
                .try_find_t0(&p)
                .unwrap_err()
                .to_string()
                .contains(message)
        );
    }
}

/// An infinite flow time is never reached, and neither is one at which a step is rounded away.
#[test]
fn test_flow_rejects_parameters_that_never_reach_t_max() {
    let field = staggered::<U1>(1.0, 1.0);
    for (epsilon, t_max, message) in [
        (0.1, f64::INFINITY, "must be finite"),
        (f64::INFINITY, 1.0, "must be finite"),
        (0.1, f64::MAX, "below the rounding"),
        (1e-17, 1.0, "below the rounding"),
    ] {
        for method in [FlowMethod::Euler, FlowMethod::RungeKutta3] {
            let p = params(method, epsilon, t_max);
            for error in [
                field.try_flow(&p).unwrap_err(),
                field.try_find_t0(&p).unwrap_err(),
            ] {
                assert!(error.to_string().contains(message), "{error}");
            }
        }
    }
}

/// The step weights are exact at the working precision: at `Float106` an RK3 step on a small
/// angle differs from the exact solution by the truncation error alone.
#[test]
fn test_flow_weights_carry_the_working_precision() {
    type Wide = Float106;
    let lattice = Arc::new(LatticeComplex::<2, Wide>::torus([2, 2]));
    let phi = 1.0;
    let mut field: LatticeGaugeField<U1, 2, Complex<Wide>, Wide> =
        LatticeGaugeField::identity(lattice, Wide::from(1.0));
    for x in 0..2 {
        for y in 0..2 {
            let theta = Wide::from(if x == 0 { phi / 2.0 } else { -phi / 2.0 });
            field.set_link(
                LatticeCell::edge([x, y], 1),
                LinkVariable::from_phase(theta),
            );
        }
    }
    let epsilon = 1e-6;
    let flowed = field
        .try_flow(&FlowParams {
            epsilon: Wide::from(epsilon),
            t_max: Wide::from(epsilon),
            method: FlowMethod::RungeKutta3,
        })
        .unwrap();
    let link = flowed
        .link(&LatticeCell::edge([0, 0], 1))
        .unwrap()
        .as_slice()[0];
    let got = link.im.atan2(link.re) * Wide::from(2.0);
    let half = Wide::from(phi / 2.0).tan() * (Wide::from(-4.0) * Wide::from(epsilon)).exp();
    let want = half.atan() * Wide::from(2.0);
    // The truncation error is of order (4 ε)⁴ / 24, about 1e-23.
    let error = (got - want).to_f64().abs();
    assert!(error < 1e-21, "off by {error:e}");
}
