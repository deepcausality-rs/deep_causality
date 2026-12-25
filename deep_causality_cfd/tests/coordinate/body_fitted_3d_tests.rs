/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for `BodyFittedCoordinate3d` (the spherical-shell fitted metric). The decisive check: the
//! physical gradient of a purely **radial** field equals the unit radial vector `r̂ = (sinθcosφ,
//! sinθsinφ, cosθ)` — i.e. the 3-D chain-rule inverse-Jacobian metric is correct — plus the Jacobian
//! volume element, `position`, the pole/parameter rejections, and static-dispatch usability.

use deep_causality_cfd::{BodyFittedCoordinate3d, MetricProvider3d, dequantize_3d};
use deep_causality_tensor::Truncation;

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;

fn trunc() -> Truncation<f64> {
    Truncation::by_tol(1e-10).unwrap()
}

fn shell(l: usize) -> BodyFittedCoordinate3d<f64> {
    // r ∈ [1, 2], θ ∈ [0.3, 2.3] ⊂ (0, π), φ ∈ [0, 2π) (full revolution).
    BodyFittedCoordinate3d::<f64>::new(l, l, l, 1.0, 1.0, 0.3, 2.0, 0.0, TAU, trunc()).unwrap()
}

#[test]
fn radial_field_gradient_is_the_unit_radial_vector() {
    let l = 4usize;
    let n = 1usize << l;
    let coord = shell(l);
    // u(ξ, η, ζ) = r(ζ) = 1 + ζ·1 — a purely radial field; ∇u = r̂.
    let u = coord.sample(|_xi, _eta, zeta| 1.0 + zeta).unwrap();
    let (gx, gy, gz) = coord.physical_gradient(&u).unwrap();
    let (gx, gy, gz) = (
        dequantize_3d(&gx, l, l, l).unwrap(),
        dequantize_3d(&gy, l, l, l).unwrap(),
        dequantize_3d(&gz, l, l, l).unwrap(),
    );
    let idx = |i: usize, j: usize, k: usize| (i * n + j) * n + k;

    let mut max_err = 0.0f64;
    // Interior ζ (avoid the periodic radial boundary at k = 0, N-1); a spread of (ξ, η).
    for &i in &[0usize, n / 4, n / 2] {
        for &j in &[1usize, n / 3, n / 2, (2 * n) / 3] {
            for &k in &[1usize, n / 2, n - 2] {
                let phi = 0.0 + (i as f64 / n as f64) * TAU;
                let theta = 0.3 + (j as f64 / n as f64) * 2.0;
                let (rx, ry, rz) = (
                    theta.sin() * phi.cos(),
                    theta.sin() * phi.sin(),
                    theta.cos(),
                );
                max_err = max_err
                    .max((gx.as_slice()[idx(i, j, k)] - rx).abs())
                    .max((gy.as_slice()[idx(i, j, k)] - ry).abs())
                    .max((gz.as_slice()[idx(i, j, k)] - rz).abs());
            }
        }
    }
    assert!(
        max_err < 1e-6,
        "physical gradient of r must be r̂; max err {max_err}"
    );
}

#[test]
fn jacobian_is_the_spherical_volume_element() {
    let l = 4usize;
    let n = 1usize << l;
    let coord = shell(l);
    let jac = dequantize_3d(coord.jacobian(), l, l, l).unwrap();
    let idx = |i: usize, j: usize, k: usize| (i * n + j) * n + k;
    // |J| = r²·sinθ·Δr·Δθ·Δφ, with Δr = 1, Δθ = 2, Δφ = 2π.
    let mut max_err = 0.0f64;
    for &i in &[0usize, n / 2] {
        for &j in &[0usize, n / 2, n - 1] {
            for &k in &[0usize, n / 2, n - 1] {
                let theta = 0.3 + (j as f64 / n as f64) * 2.0;
                let r = 1.0 + (k as f64 / n as f64) * 1.0;
                let expected = r * r * theta.sin() * 1.0 * 2.0 * TAU;
                max_err = max_err.max((jac.as_slice()[idx(i, j, k)] - expected).abs());
            }
        }
    }
    assert!(max_err < 1e-6, "Jacobian volume element error {max_err}");
}

#[test]
fn position_has_radius_r() {
    let coord = shell(4);
    for &(xi, eta, zeta) in &[(0.0, 0.0, 0.0), (0.25, 0.5, 0.5), (0.75, 0.9, 1.0)] {
        let (x, y, z) = coord.position(xi, eta, zeta);
        let r = (x * x + y * y + z * z).sqrt();
        let expected = 1.0 + zeta * 1.0;
        assert!(
            (r - expected).abs() < 1e-12,
            "|position| = r: {r} vs {expected}"
        );
    }
}

#[test]
fn rejects_poles_and_nonpositive_parameters() {
    let t = trunc();
    // Polar range touching a pole (θ0 = 0).
    assert!(BodyFittedCoordinate3d::<f64>::new(3, 3, 3, 1.0, 1.0, 0.0, 1.0, 0.0, TAU, t).is_err());
    // Polar range crossing π.
    assert!(BodyFittedCoordinate3d::<f64>::new(3, 3, 3, 1.0, 1.0, 0.3, PI, 0.0, TAU, t).is_err());
    // Non-positive radius / spans.
    assert!(BodyFittedCoordinate3d::<f64>::new(3, 3, 3, 0.0, 1.0, 0.3, 1.0, 0.0, TAU, t).is_err());
    assert!(BodyFittedCoordinate3d::<f64>::new(3, 3, 3, 1.0, -1.0, 0.3, 1.0, 0.0, TAU, t).is_err());
}

#[test]
fn geometry_getters_report_construction_parameters() {
    // shell(l) is built with r ∈ [1, 2], θ ∈ [0.3, 2.3], φ ∈ [0, 2π): r0=1, dr=1, θ0=0.3, dθ=2, φ0=0, dφ=2π.
    let coord = shell(4);
    assert!((coord.r0() - 1.0).abs() < 1e-15, "r0");
    assert!((coord.dr() - 1.0).abs() < 1e-15, "dr");
    assert!((coord.theta0() - 0.3).abs() < 1e-15, "theta0");
    assert!((coord.dtheta() - 2.0).abs() < 1e-15, "dtheta");
    assert!((coord.phi0() - 0.0).abs() < 1e-15, "phi0");
    assert!((coord.dphi() - TAU).abs() < 1e-15, "dphi");
}

#[test]
fn usable_by_static_dispatch() {
    fn dims_of<M: MetricProvider3d<f64>>(m: &M) -> (usize, usize, usize) {
        m.dims()
    }
    let coord = shell(3);
    assert_eq!(dims_of(&coord), (3, 3, 3));
}

#[test]
fn the_metric_inverts_the_position_map_to_second_order() {
    // The gradient of (x, y, z) is the 3×3 identity. A sector away from every axis on a lattice with
    // three different mode counts keeps all eight metric entries non-zero.
    let err = |l: usize| {
        let (lx, ly, lz) = (l + 1, l, l + 2);
        let coord =
            BodyFittedCoordinate3d::<f64>::new(lx, ly, lz, 1.0, 0.8, 0.5, 0.9, 0.3, 1.1, trunc())
                .unwrap();
        let (nx, ny, nz) = (1usize << lx, 1usize << ly, 1usize << lz);
        let mut worst = 0.0f64;
        for axis in 0..3 {
            let u = coord
                .sample(|xi, eta, zeta| {
                    let p = coord.position(xi, eta, zeta);
                    [p.0, p.1, p.2][axis]
                })
                .unwrap();
            let (gx, gy, gz) = coord.physical_gradient(&u).unwrap();
            for (d, train) in [gx, gy, gz].iter().enumerate() {
                let exact = if d == axis { 1.0 } else { 0.0 };
                let dense = dequantize_3d(train, lx, ly, lz).unwrap();
                for i in 1..nx - 1 {
                    for j in 1..ny - 1 {
                        for k in 1..nz - 1 {
                            let v = dense.as_slice()[(i * ny + j) * nz + k];
                            worst = worst.max((v - exact).abs());
                        }
                    }
                }
            }
        }
        worst
    };
    let e = [err(2), err(3), err(4)];
    // The coarsest grid has two interior rows, so only the finest pair is held to the order closely.
    assert!(e[1] < 0.4 * e[0], "errors {e:?}");
    let order = (e[1] / e[2]).log2();
    assert!((order - 2.0).abs() < 0.3, "order {order}, errors {e:?}");
}

#[test]
fn position_uses_the_physics_convention_for_the_angles() {
    // θ is measured from +z and φ from +x: at θ = π/2, φ = π/2 the point lies on +y.
    let coord =
        BodyFittedCoordinate3d::<f64>::new(3, 3, 3, 1.0, 1.0, PI / 4.0, PI / 2.0, 0.0, PI, trunc())
            .unwrap();
    let (x, y, z) = coord.position(0.5, 0.5, 0.5);
    assert!(x.abs() < 1e-15 && (y - 1.5).abs() < 1e-15 && z.abs() < 1e-15);
}

#[test]
fn rejects_non_finite_geometry_and_more_than_one_revolution() {
    let new = |r0, dr, th0, dth, ph0, dph| {
        BodyFittedCoordinate3d::<f64>::new(2, 2, 2, r0, dr, th0, dth, ph0, dph, trunc()).err()
    };
    for bad in [f64::NAN, f64::INFINITY] {
        for (what, err) in [
            ("r0", new(bad, 1.0, 0.3, 1.0, 0.0, TAU)),
            ("dr", new(1.0, bad, 0.3, 1.0, 0.0, TAU)),
            ("theta0", new(1.0, 1.0, bad, 1.0, 0.0, TAU)),
            ("dtheta", new(1.0, 1.0, 0.3, bad, 0.0, TAU)),
            ("phi0", new(1.0, 1.0, 0.3, 1.0, bad, TAU)),
            ("dphi", new(1.0, 1.0, 0.3, 1.0, 0.0, bad)),
        ] {
            let msg = format!("{}", err.expect("non-finite geometry must be refused"));
            assert!(msg.contains(what), "{what} = {bad}: {msg}");
        }
    }
    assert!(new(1.0, 1.0, 0.3, 1.0, 0.0, 1.05 * TAU).is_some());
    assert!(new(1.0, 1.0, 0.3, 1.0, 0.0, 0.0).is_some(), "dphi = 0");
    assert!(new(1.0, 1.0, 0.3, 0.0, 0.0, TAU).is_some(), "dtheta = 0");
}

#[test]
fn a_shell_beyond_one_revolution_the_scalar_range_or_the_address_space_is_refused() {
    let new = |l: usize, r: f64, dphi: f64| {
        BodyFittedCoordinate3d::<f64>::new(l, 2, 2, r, r, 0.3, 1.0, 0.0, dphi, trunc()).is_ok()
    };
    assert!(new(2, 1.0, TAU));
    assert!(!new(2, 1.0, TAU + 1e-9), "an overlap of 1e-9");
    assert!(!new(2, 1e150, TAU), "an infinite volume factor");
    assert!(!new(2, 1e-150, TAU), "a zero volume factor");
    for l in [57, 64, usize::MAX] {
        assert!(!new(l, 1.0, TAU), "{l}");
    }
}
