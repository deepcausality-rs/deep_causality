/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_num_complex::Complex;
use deep_causality_topology::GaugeGroup;
use deep_causality_topology::LatticeComplex;
use deep_causality_topology::LatticeGaugeField;
use deep_causality_topology::LinkVariable;
use deep_causality_topology::TopologyError;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct U1;

impl GaugeGroup for U1 {
    const LIE_ALGEBRA_DIM: usize = 1;
    const IS_ABELIAN: bool = true;

    fn matrix_dim() -> usize {
        1
    }
    fn name() -> &'static str {
        "U1"
    }
}

#[test]
fn test_average_polyakov_loop_empty_lattice_returns_zero() {
    // Empty-lattice path through `if count == 0 { return Ok(R::zero()) }`.
    use std::collections::HashMap;
    let lattice = Arc::new(LatticeComplex::<2, f64>::new([0, 0], [false, false]));
    let links: HashMap<_, LinkVariable<U1, Complex<f64>, f64>> = HashMap::new();
    let field: LatticeGaugeField<U1, 2, Complex<f64>, f64> =
        LatticeGaugeField::from_links_unchecked(lattice, links, 1.0, ());
    let avg = field.try_average_polyakov_loop(0).unwrap();
    assert_eq!(avg, 0.0);
}

fn field_2d() -> LatticeGaugeField<U1, 2, Complex<f64>, f64> {
    LatticeGaugeField::identity(Arc::new(LatticeComplex::new([4, 5], [true, true])), 1.0)
}

fn assert_error_contains<T: std::fmt::Debug>(result: Result<T, TopologyError>, message: &str) {
    let text = result.expect_err("an invalid argument").to_string();
    assert!(text.contains(message), "{text}");
}

#[test]
fn test_loop_functions_reject_invalid_directions() {
    let field = field_2d();
    let site = [1, 2];
    // Equal directions, and the first direction past the last axis in either place.
    for (mu, nu) in [(0, 0), (1, 1), (0, 2), (2, 0)] {
        assert_error_contains(
            field.try_wilson_loop(&site, mu, nu, 1, 1),
            "Invalid directions",
        );
        assert_error_contains(
            field.try_plaquette(&site, mu, nu),
            "Invalid plaquette directions",
        );
        assert_error_contains(
            field.try_rectangle(&site, mu, nu),
            "Invalid rectangle directions",
        );
    }
    assert_error_contains(
        field.try_polyakov_loop(&site, 2),
        "Invalid temporal direction",
    );
}

#[test]
fn test_wilson_loop_rejects_a_zero_side() {
    let field = field_2d();
    for (r, t) in [(0, 1), (1, 0), (0, 0)] {
        assert_error_contains(
            field.try_wilson_loop(&[0, 0], 0, 1, r, t),
            "must be positive",
        );
    }
}
