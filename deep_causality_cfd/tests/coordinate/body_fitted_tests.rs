/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tier-B Stage 1: the body-fitted polar coordinate — chain-rule physical gradient to scheme order,
//! free-stream preservation, low-rank Jacobian, and the rank-lever gate (fitted `χ ~ O(10)`
//! resolution-independent vs Cartesian `χ ~ √side`).

use deep_causality_algebra::ConjugateScalar;
use deep_causality_cfd::{BodyFittedCoordinate, CfdScalar, dequantize_2d, quantize_2d};
use deep_causality_num::Float106;
use deep_causality_physics::PhysicsErrorEnum;
use deep_causality_tensor::{CausalTensor, Truncation};

const TAU: f64 = core::f64::consts::TAU;

fn full() -> Truncation<f64> {
    Truncation::by_tol(1e-10).unwrap()
}

fn smoothed_step(d: f64, w: f64) -> f64 {
    0.5 * (1.0 + (d / w).tanh())
}

#[test]
fn gradient_recovers_physical_derivative() {
    // Full annulus (ξ periodic), radius 0.6 → 2.2. u = x (physical): ∂x/∂x = 1, ∂x/∂y = 0.
    let (lx, ly) = (5usize, 5usize);
    let (r0, dr, th0, dth) = (0.6f64, 1.6, 0.0, TAU);
    let coord = BodyFittedCoordinate::<f64>::new(lx, ly, r0, dr, th0, dth, full()).unwrap();
    let u = coord
        .sample(|xi, eta| (r0 + eta * dr) * (th0 + xi * dth).cos())
        .unwrap();
    let (dudx, dudy) = coord.physical_gradient(&u).unwrap();
    let gx = dequantize_2d(&dudx, lx, ly).unwrap();
    let gy = dequantize_2d(&dudy, lx, ly).unwrap();
    let (nx, ny) = (1usize << lx, 1usize << ly);
    // Interior radial rows (the periodic operator wraps at the η boundary — a Stage-2 refinement).
    for i in 0..nx {
        for j in 1..ny - 1 {
            let dx = gx.as_slice()[i * ny + j];
            let dy = gy.as_slice()[i * ny + j];
            assert!((dx - 1.0).abs() < 0.02, "∂x/∂x at {i},{j} = {dx}");
            assert!(dy.abs() < 0.02, "∂x/∂y at {i},{j} = {dy}");
        }
    }
}

#[test]
fn gradient_converges_second_order() {
    // The interior error of the chain-rule gradient drops ~4× per refinement (2nd order).
    let err = |l: usize| {
        let (r0, dr) = (0.6f64, 1.6);
        let coord = BodyFittedCoordinate::<f64>::new(l, l, r0, dr, 0.0, TAU, full()).unwrap();
        let u = coord
            .sample(|xi, eta| (r0 + eta * dr) * (xi * TAU).cos())
            .unwrap();
        let (dudx, _) = coord.physical_gradient(&u).unwrap();
        let gx = dequantize_2d(&dudx, l, l).unwrap();
        let (nx, ny) = (1usize << l, 1usize << l);
        let mut m = 0.0f64;
        for i in 0..nx {
            for j in 1..ny - 1 {
                m = m.max((gx.as_slice()[i * ny + j] - 1.0).abs());
            }
        }
        m
    };
    let (e5, e6) = (err(5), err(6));
    assert!(e6 < e5 * 0.4, "not ~2nd order: e5={e5}, e6={e6}");
}

#[test]
fn free_stream_preserved() {
    // A uniform field has exactly zero physical gradient (the metric identity holds discretely).
    let (lx, ly) = (5usize, 5usize);
    let coord = BodyFittedCoordinate::<f64>::new(lx, ly, 0.6, 1.6, 0.0, TAU, full()).unwrap();
    let u = coord.sample(|_xi, _eta| 3.7).unwrap();
    let (dudx, dudy) = coord.physical_gradient(&u).unwrap();
    let gx = dequantize_2d(&dudx, lx, ly).unwrap();
    let gy = dequantize_2d(&dudy, lx, ly).unwrap();
    for v in gx.as_slice().iter().chain(gy.as_slice()) {
        assert!(v.abs() < 1e-9, "free-stream gradient nonzero: {v}");
    }
}

#[test]
fn position_maps_computational_to_physical_polar_point() {
    // (x, y) = (r·cosθ, r·sinθ) with θ = θ0 + ξ·Δθ, r = r0 + η·Δr; |position| = r exactly.
    let (r0, dr, th0, dth) = (0.6f64, 1.6, 0.2, TAU);
    let coord = BodyFittedCoordinate::<f64>::new(5, 5, r0, dr, th0, dth, full()).unwrap();
    for &(xi, eta) in &[(0.0, 0.0), (0.25, 0.5), (0.5, 1.0), (0.75, 0.3)] {
        let (x, y) = coord.position(xi, eta);
        let theta = th0 + xi * dth;
        let r = r0 + eta * dr;
        assert!((x - r * theta.cos()).abs() < 1e-12, "x at {xi},{eta}");
        assert!((y - r * theta.sin()).abs() < 1e-12, "y at {xi},{eta}");
        // Radius invariant: |position| = r regardless of the angle.
        assert!(((x * x + y * y).sqrt() - r).abs() < 1e-12, "|position| = r");
    }
}

#[test]
fn rejects_nonpositive_geometry() {
    let t = full();
    let bad = |r0, dr, dth| BodyFittedCoordinate::<f64>::new(4, 4, r0, dr, 0.0, dth, t);
    // r0 ≤ 0. (BodyFittedCoordinate is not Debug, so match the error without unwrap_err.)
    match bad(0.0, 1.6, TAU) {
        Err(e) => assert!(
            matches!(e.0, PhysicsErrorEnum::PhysicalInvariantBroken(_)),
            "r0 = 0 must be PhysicalInvariantBroken"
        ),
        Ok(_) => panic!("r0 = 0 must be rejected"),
    }
    // dr ≤ 0.
    assert!(bad(0.6, 0.0, TAU).is_err(), "dr = 0");
    assert!(bad(0.6, -1.0, TAU).is_err(), "dr < 0");
    // dtheta ≤ 0.
    assert!(bad(0.6, 1.6, 0.0).is_err(), "dtheta = 0");
    assert!(bad(0.6, 1.6, -1.0).is_err(), "dtheta < 0");
}

#[test]
fn jacobian_is_low_rank() {
    let coord = BodyFittedCoordinate::<f64>::new(6, 6, 0.6, 1.6, 0.0, TAU, full()).unwrap();
    let bond = coord.jacobian().max_bond();
    assert!(bond <= 4, "Jacobian should be low-rank, got bond {bond}");
}

#[test]
fn rank_lever_fitted_bounded_cartesian_grows() {
    let (r_shock, w) = (1.4f64, 0.08f64);

    // Fitted: the curved shock is a constant-radius surface → a step in η, constant in ξ → low-rank.
    let fitted_bond = |l: usize| -> usize {
        let (r0, dr) = (0.6f64, 1.6);
        let coord = BodyFittedCoordinate::<f64>::new(l, l, r0, dr, 0.0, TAU, full()).unwrap();
        coord
            .sample(|_xi, eta| smoothed_step((r0 + eta * dr) - r_shock, w))
            .unwrap()
            .max_bond()
    };

    // Cartesian: the same curved shock captured on an [-2,2]² grid → rank grows with resolution.
    let cart_bond = |l: usize| -> usize {
        let n = 1usize << l;
        let mut data = vec![0.0f64; n * n];
        for i in 0..n {
            for j in 0..n {
                let x = -2.0 + 4.0 * (i as f64) / (n as f64);
                let y = -2.0 + 4.0 * (j as f64) / (n as f64);
                data[i * n + j] = smoothed_step((x * x + y * y).sqrt() - r_shock, w);
            }
        }
        let field = CausalTensor::new(data, vec![n, n]).unwrap();
        quantize_2d(&field, &full()).unwrap().max_bond()
    };

    let (f4, f7) = (fitted_bond(4), fitted_bond(7));
    let (c4, c7) = (cart_bond(4), cart_bond(7));

    // Fitted bond stays O(10) and bounded across the resolution sweep (it does not grow like √side).
    assert!(f4 <= 12 && f7 <= 12, "fitted bond not O(10): {f4} -> {f7}");
    // Cartesian capture grows with resolution...
    assert!(c7 > c4, "cartesian bond did not grow: {c4} -> {c7}");
    // ...and overtakes the fitted bond at high resolution — the measured rank lever.
    assert!(
        c7 > f7,
        "no rank lever: cartesian {c7} should exceed fitted {f7}"
    );
}

#[test]
fn the_metric_inverts_the_position_map_to_second_order() {
    // The gradient of the physical coordinates is the identity: ∇x = (1, 0), ∇y = (0, 1). A partial
    // annulus with θ0 ≠ 0 on an unequal lattice keeps every metric entry non-zero.
    let err = |lx: usize| {
        let ly = lx + 1;
        let coord = BodyFittedCoordinate::<f64>::new(lx, ly, 0.6, 1.6, 0.3, 1.1, full()).unwrap();
        let x = coord.sample(|xi, eta| coord.position(xi, eta).0).unwrap();
        let y = coord.sample(|xi, eta| coord.position(xi, eta).1).unwrap();
        let (xx, xy) = coord.physical_gradient(&x).unwrap();
        let (yx, yy) = coord.physical_gradient(&y).unwrap();
        let (nx, ny) = (1usize << lx, 1usize << ly);
        let mut worst = 0.0f64;
        for (train, exact) in [(xx, 1.0), (xy, 0.0), (yx, 0.0), (yy, 1.0)] {
            let dense = dequantize_2d(&train, lx, ly).unwrap();
            for i in 1..nx - 1 {
                for j in 1..ny - 1 {
                    worst = worst.max((dense.as_slice()[i * ny + j] - exact).abs());
                }
            }
        }
        worst
    };
    let e = [err(4), err(5), err(6)];
    for w in e.windows(2) {
        let order = (w[0] / w[1]).log2();
        assert!((order - 2.0).abs() < 0.2, "order {order}, errors {e:?}");
    }
}

#[test]
fn the_jacobian_integrates_to_the_area_of_the_annulus() {
    // |J| is linear in η, so the trapezoidal rule over η is exact; the η = 1 row is the linear
    // extrapolation. Area of the sector: ½·(2.2² − 0.6²)·1.1 = 2.464.
    let (lx, ly) = (3usize, 4usize);
    let coord = BodyFittedCoordinate::<f64>::new(lx, ly, 0.6, 1.6, 0.3, 1.1, full()).unwrap();
    let jac = dequantize_2d(coord.jacobian(), lx, ly).unwrap();
    let (nx, ny) = (1usize << lx, 1usize << ly);
    for i in 0..nx {
        let row = &jac.as_slice()[i * ny..(i + 1) * ny];
        let last = 2.0 * row[ny - 1] - row[ny - 2];
        let area = (row.iter().sum::<f64>() + 0.5 * (last - row[0])) / ny as f64;
        assert!((area - 2.464).abs() < 1e-9, "row {i}: {area}");
    }
}

#[test]
fn rejects_non_finite_geometry_and_more_than_one_revolution() {
    let new =
        |r0, dr, th0, dth| BodyFittedCoordinate::<f64>::new(3, 3, r0, dr, th0, dth, full()).err();
    for bad in [f64::NAN, f64::INFINITY] {
        for (what, err) in [
            ("r0", new(bad, 1.6, 0.0, TAU)),
            ("dr", new(0.6, bad, 0.0, TAU)),
            ("theta0", new(0.6, 1.6, bad, TAU)),
            ("dtheta", new(0.6, 1.6, 0.0, bad)),
        ] {
            let msg = format!("{}", err.expect("non-finite geometry must be refused"));
            assert!(msg.contains(what), "{what} = {bad}: {msg}");
        }
    }
    assert!(new(0.6, 1.6, 0.0, 1.05 * TAU).is_some(), "1.05 revolutions");
    assert!(new(0.6, 1.6, 0.0, TAU).is_none(), "one revolution");
}

/// One revolution is accepted as each scalar type computes it; a wider span is refused in proportion
/// to the type's epsilon.
#[test]
fn the_revolution_bound_follows_the_scalar_type() {
    fn check<R: CfdScalar + ConjugateScalar<Real = R>>() {
        let new = |dtheta: R| {
            let one = R::one();
            let trunc = Truncation::by_bond(8).unwrap();
            BodyFittedCoordinate::<R>::new(2, 2, one, one, R::zero(), dtheta, trunc).is_ok()
        };
        let turn = R::pi() + R::pi();
        let eps = R::epsilon();
        let sixteen = R::from_f64(16.0).unwrap();
        assert!(new(turn));
        assert!(new(turn * (R::one() + eps)));
        assert!(new(R::from_f64(TAU).unwrap()));
        assert!(!new(turn * (R::one() + sixteen * eps)));
    }
    check::<f32>();
    check::<f64>();
    check::<Float106>();
}

#[test]
fn a_chart_beyond_the_scalar_range_or_the_address_space_is_refused() {
    let new = |l: (usize, usize), r0: f64, dr: f64| {
        BodyFittedCoordinate::<f64>::new(l.0, l.1, r0, dr, 0.0, 1.0, full()).is_ok()
    };
    assert!(new((2, 2), 1.0, 1.0));
    assert!(!new((2, 2), 1e200, 1e200), "an infinite volume factor");
    assert!(!new((2, 2), 1e-200, 1e-200), "a zero volume factor");
    for l in [(64, 1), (1, 64), (31, 31), (usize::MAX, 1)] {
        assert!(!new(l, 1.0, 1.0), "{l:?}");
    }
}
