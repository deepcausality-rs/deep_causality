/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for metrics.rs - Spacetime metric constructors and error handling

use deep_causality_physics::PhysicsErrorEnum;

use deep_causality_physics::theories::general_relativity::{
    flrw_metric_at, kerr_metric_at, minkowski_metric, schwarzschild_christoffel_at,
    schwarzschild_kretschmann, schwarzschild_metric_at,
};
use std::f64::consts::PI;

// ============================================================================
// Metric Constructors
// ============================================================================

#[test]
fn test_minkowski_spacetime() {
    let metric = minkowski_metric();
    assert_eq!(metric.shape(), &[4, 4]);

    // Verify signature (-+++)
    let diag = metric.as_slice();
    assert_eq!(diag[0], -1.0); // g_00
    assert_eq!(diag[5], 1.0); // g_11
    assert_eq!(diag[10], 1.0); // g_22
    assert_eq!(diag[15], 1.0); // g_33
}

#[test]
fn test_schwarzschild_metric_properties() {
    let mass = 1.0;
    let r = 10.0;
    let metric = schwarzschild_metric_at(mass, r).expect("Should create metric");

    let data = metric.as_slice();
    // g_tt = -(1 - 2M/r) = -(1 - 2/10) = -0.8
    assert!((data[0] - (-0.8)).abs() < 1e-10);

    // g_rr = 1/(1 - 2M/r) = 1/0.8 = 1.25
    assert!((data[5] - 1.25).abs() < 1e-10);

    // g_theta = r^2 = 100
    assert!((data[10] - 100.0).abs() < 1e-10);

    // On the equator g_phi = r^2 as well
    assert!((data[15] - 100.0).abs() < 1e-10);
}

#[test]
fn test_kerr_black_hole() {
    let mass = 2.0;
    let r = 20.0;
    let theta = PI / 2.0; // Equatorial

    // Case 1: Non-rotating (a=0) limit -> Should match Schwarzschild
    let kerr0 = kerr_metric_at(mass, 0.0, r, theta).unwrap();
    let schw = schwarzschild_metric_at(mass, r).unwrap();

    let k_data = kerr0.as_slice();
    let s_data = schw.as_slice();

    for i in 0..16 {
        assert!(
            (k_data[i] - s_data[i]).abs() < 1e-10,
            "Mismatch at index {}",
            i
        );
    }

    // Case 2: a rotating black hole. Frame dragging is the whole difference between Kerr and
    // Schwarzschild, and it lives in the off-diagonal g_{t phi} term: zero when a = 0, non-zero
    // otherwise.
    let spin = mass * 0.9;
    let kerr_rot = kerr_metric_at(mass, spin, r, theta).unwrap();
    let rot = kerr_rot.as_slice();

    let g_t_phi: f64 = rot[3]; // row 0, column 3
    let g_phi_t: f64 = rot[12]; // row 3, column 0
    assert!(
        g_t_phi.abs() > 1e-12,
        "a rotating Kerr metric must have a non-zero g_(t phi); got {g_t_phi}"
    );
    assert!(
        (g_t_phi - g_phi_t).abs() < 1e-12,
        "the metric must stay symmetric: g_(t phi) = {g_t_phi}, g_(phi t) = {g_phi_t}"
    );

    // And the non-rotating case must not have it, so the term tracks the spin rather than being
    // present for every input.
    let g_t_phi_static: f64 = k_data[3];
    assert!(
        g_t_phi_static.abs() < 1e-12,
        "a = 0 must switch frame dragging off; got {g_t_phi_static}"
    );

    // Frame dragging grows with the spin.
    let slower = kerr_metric_at(mass, spin * 0.5, r, theta).unwrap();
    let g_t_phi_slower: f64 = slower.as_slice()[3];
    assert!(
        g_t_phi_slower.abs() < g_t_phi.abs(),
        "halving the spin must reduce frame dragging: {g_t_phi_slower} against {g_t_phi}"
    );
}

/// Without mass the Kerr metric is flat space in oblate coordinates, `x = √(r² + a²) sin θ cos φ`,
/// `z = r cos θ`. The mass enters through `Δ`: the (t, φ) block has determinant `-Δ sin²θ` and
/// `g_rr = Σ/Δ`.
#[test]
fn test_kerr_metric_off_the_equator() {
    let (a, r, theta) = (1.2_f64, 5.0_f64, 1.0_f64);
    let (st, ct) = theta.sin_cos();
    let sigma = r * r + a * a * ct * ct;

    let flat = kerr_metric_at(0.0, a, r, theta).unwrap();
    let g = flat.as_slice();
    let rho = (r * r + a * a).sqrt();
    let expected = [
        (0, -1.0),
        (3, 0.0),
        (5, (r * st / rho).powi(2) + ct * ct),
        (10, (rho * ct).powi(2) + (r * st).powi(2)),
        (15, (rho * st).powi(2)),
    ];
    for (i, want) in expected {
        assert!((g[i] - want).abs() < 1e-12, "{i}: {} against {want}", g[i]);
    }

    let mass = 2.0;
    let delta = r * r - 2.0 * mass * r + a * a;
    let kerr = kerr_metric_at(mass, a, r, theta).unwrap();
    let g = kerr.as_slice();
    assert!((g[0] * g[15] - g[3] * g[12] + delta * st * st).abs() < 1e-12);
    assert!((g[5] - sigma / delta).abs() < 1e-12);
    assert!((g[10] - sigma).abs() < 1e-12);
    // A hole with positive spin drags towards positive φ: -g_tφ/g_φφ > 0.
    assert!(-g[3] / g[15] > 0.0);
    // g_tt = -1 at large distance, and the pull is 2Mr/Σ.
    assert!((g[0] + 1.0 - 20.0 / sigma).abs() < 1e-12);
    for i in [1, 2, 4, 6, 7, 8, 9, 11, 13, 14] {
        assert_eq!(g[i], 0.0, "component {i}");
    }
}

/// Lengths of 10⁻⁶ are as far from the ring as lengths of one.
#[test]
fn test_kerr_metric_in_small_units() {
    let theta = 1.0;
    let one = kerr_metric_at(1.0, 0.5, 5.0, theta).unwrap();
    let small = kerr_metric_at(1e-6, 0.5e-6, 5e-6, theta).unwrap();
    assert!((one.as_slice()[0] - small.as_slice()[0]).abs() < 1e-14);
    assert!((one.as_slice()[5] - small.as_slice()[5]).abs() < 1e-13);
}

#[test]
fn test_flrw_metric_of_each_curvature() {
    let theta = PI / 6.0; // sin² θ = 1/4
    // a = 3: 9 / (1 - kr²), 9 r² and 9 r² / 4.
    for (k, r, g_rr, g_theta, g_phi) in [
        (0.0, 5.0, 9.0, 225.0, 56.25),
        (1.0, 0.6, 14.0625, 3.24, 0.81),
        (-1.0, 0.75, 5.76, 5.0625, 1.265625),
    ] {
        let metric = flrw_metric_at(3.0, k, r, theta).unwrap();
        let mut expected = [0.0; 16];
        [expected[0], expected[5], expected[10], expected[15]] = [-1.0, g_rr, g_theta, g_phi];
        for (got, want) in metric.as_slice().iter().zip(expected) {
            assert!((got - want).abs() < 1e-12, "k = {k}: {got} against {want}");
        }
    }
}

// ============================================================================
// Schwarzschild Christoffel Components
// ============================================================================

/// `Γ^a_bc = ½ g^aa (∂_b g_ac + ∂_c g_ab - ∂_a g_bc)` with the metric differenced along r. On the
/// equator the θ derivative of `sin² θ` vanishes, and the metric depends on nothing else.
#[test]
fn test_schwarzschild_christoffel_is_the_connection_of_the_metric() {
    let (mass, r, h) = (1.5, 10.0, 1e-3);
    let metric = |r: f64| schwarzschild_metric_at(mass, r).unwrap();
    let (above, below, here) = (metric(r + h), metric(r - h), metric(r));
    let derivative = |c: usize, a: usize, b: usize| {
        if c == 1 {
            (above.as_slice()[a * 4 + b] - below.as_slice()[a * 4 + b]) / (2.0 * h)
        } else {
            0.0
        }
    };

    let christoffel = schwarzschild_christoffel_at(mass, r).unwrap();
    assert_eq!(christoffel.shape(), &[4, 4, 4]);
    for (i, &got) in christoffel.as_slice().iter().enumerate() {
        let (a, b, c) = (i / 16, i / 4 % 4, i % 4);
        let lowered = derivative(b, a, c) + derivative(c, a, b) - derivative(a, b, c);
        let expected = 0.5 * lowered / here.as_slice()[a * 5];
        assert!(
            (got - expected).abs() < 1e-8,
            "({a}, {b}, {c}): {got} against {expected}"
        );
    }
}

#[test]
fn test_schwarzschild_kretschmann_various_values() {
    // K = 48 M² / r⁶
    let test_cases = [
        (1.0, 10.0, 48.0 / 1_000_000.0),
        (2.0, 10.0, 48.0 * 4.0 / 1_000_000.0),
        (1.0, 100.0, 48.0 / 1e12),
    ];

    for (mass, r, expected) in test_cases {
        let k = schwarzschild_kretschmann(mass, r);
        assert!(
            (k - expected).abs() / expected.max(1e-15) < 1e-10,
            "K({}, {}) = {} (expected {})",
            mass,
            r,
            k,
            expected
        );
    }
}

// ============================================================================
// Error Paths
// ============================================================================

#[test]
fn test_kerr_metric_negative_radius_error() {
    let result = kerr_metric_at(1.0, 0.5, -5.0, PI / 2.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_kerr_metric_horizon_singularity() {
    let mass = 1.0;
    let a = 0.0; // Non-rotating

    // At r = 2M (horizon), Δ = r² - 2Mr + a² = 4 - 4 = 0
    // This should trigger singularity error
    let result = kerr_metric_at(mass, a, 2.0 * mass, PI / 2.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_kerr_metric_ring_singularity() {
    // The ring singularity is where Σ = r² + a² cos²θ vanishes. At r = 0 and θ = π/2 the
    // cosine is zero, so Σ = 0 + a² · 0 = 0 for any spin.
    let result = kerr_metric_at(1.0, 0.5, 0.0, PI / 2.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_flrw_metric_nonpositive_scale_factor() {
    let result = flrw_metric_at(0.0, 0.0, 5.0, PI / 2.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );

    let result = flrw_metric_at(-1.0, 0.0, 5.0, PI / 2.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_flrw_metric_coordinate_singularity() {
    // Singularity at 1 - kr² = 0 → r = 1/√k for k > 0
    let k = 1.0;
    let r = 1.0; // At this point, 1 - kr² = 0

    let result = flrw_metric_at(1.0, k, r, PI / 2.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_schwarzschild_metric_nonpositive_radius() {
    let result = schwarzschild_metric_at(1.0, 0.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );

    let result = schwarzschild_metric_at(1.0, -5.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_schwarzschild_metric_inside_horizon() {
    let mass = 1.0;
    let r_s = 2.0 * mass; // Schwarzschild radius

    // At horizon
    let result = schwarzschild_metric_at(mass, r_s);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );

    // Inside horizon
    let result = schwarzschild_metric_at(mass, r_s * 0.5);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_schwarzschild_christoffel_error_paths() {
    // Zero radius
    let result = schwarzschild_christoffel_at(1.0, 0.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );

    // Negative radius
    let result = schwarzschild_christoffel_at(1.0, -5.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );

    // Inside horizon
    let result = schwarzschild_christoffel_at(1.0, 1.5); // r_s = 2
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_metrics_refuse_arguments_that_are_not_finite() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for result in [
            schwarzschild_metric_at(bad, 10.0),
            schwarzschild_metric_at(1.0, bad),
            schwarzschild_christoffel_at(bad, 10.0),
            schwarzschild_christoffel_at(1.0, bad),
            kerr_metric_at(bad, 0.5, 10.0, 1.0),
            kerr_metric_at(1.0, bad, 10.0, 1.0),
            kerr_metric_at(1.0, 0.5, bad, 1.0),
            kerr_metric_at(1.0, 0.5, 10.0, bad),
            flrw_metric_at(bad, 0.0, 1.0, 1.0),
            flrw_metric_at(1.0, bad, 1.0, 1.0),
            flrw_metric_at(1.0, 0.0, bad, 1.0),
            flrw_metric_at(1.0, 0.0, 1.0, bad),
        ] {
            assert!(matches!(
                result.unwrap_err().0,
                PhysicsErrorEnum::NumericalInstability(_)
            ));
        }
    }
}

/// The spatial metric would be zero.
#[test]
fn test_flrw_metric_refuses_a_scale_factor_whose_square_underflows() {
    assert!(flrw_metric_at(1e-150, 0.0, 1.0, 1.0).is_ok());
    assert!(matches!(
        flrw_metric_at(1e-170, 0.0, 1.0, 1.0).unwrap_err().0,
        PhysicsErrorEnum::NumericalInstability(_)
    ));
}

/// Beyond `kr² = 1` the radial component would be negative, a second time direction.
#[test]
fn test_flrw_metric_refuses_a_radius_beyond_a_closed_universe() {
    assert!(matches!(
        flrw_metric_at(1.0, 1.0, 1.5, 1.0).unwrap_err().0,
        PhysicsErrorEnum::NumericalInstability(_)
    ));
}

#[test]
fn test_schwarzschild_kretschmann_diverges_at_the_centre() {
    assert!(schwarzschild_kretschmann(1.0, 0.0).is_infinite());
}

/// For `a = 0.6 M` the outer horizon lies at 1.8 M. It is refused in every unit of length, and a
/// point one part in 10⁹ outside it is not.
#[test]
fn test_kerr_metric_refuses_the_horizon_in_every_unit() {
    for unit in [1e-6, 1.0, 1e6] {
        let at = |r: f64| kerr_metric_at(unit, 0.6 * unit, r * unit, 1.0);
        assert!(matches!(
            at(1.8).unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability(_)
        ));
        assert!(at(1.8 * (1.0 + 1e-9)).is_ok(), "unit {unit}");
    }
}

/// The arguments are finite and a component is not.
#[test]
fn test_metrics_refuse_components_that_overflow() {
    for result in [
        schwarzschild_metric_at(1.0, 1e200),
        schwarzschild_christoffel_at(0.0, 1e-310),
        kerr_metric_at(-1e200, 0.0, 1e-130, 1.0),
        flrw_metric_at(1e200, 0.0, 1.0, 1.0),
        flrw_metric_at(1.0, -1.0, 1e200, 1.0),
    ] {
        assert!(matches!(
            result.unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability(_)
        ));
    }
}
