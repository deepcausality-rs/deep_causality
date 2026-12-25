/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The default methods of `GaugeGroup`, on groups that override none of them.

use deep_causality_metric::Metric;
use deep_causality_topology::{GaugeGroup, SE3, SO3_1, SU2, SU2_U1, SU3, SU3_SU2_U1, U1};

/// A group with `DIM` generators and every default in place.
#[derive(Debug, Clone)]
struct Defaults<const DIM: usize>;

impl<const DIM: usize> GaugeGroup for Defaults<DIM> {
    const LIE_ALGEBRA_DIM: usize = DIM;
    const IS_ABELIAN: bool = false;

    fn name() -> &'static str {
        "defaults"
    }
}

#[test]
fn matrix_dim_inverts_the_generator_count_of_su_n() {
    // SU(N) has N^2 - 1 generators.
    assert_eq!(Defaults::<0>::matrix_dim(), 1);
    assert_eq!(Defaults::<3>::matrix_dim(), 2);
    assert_eq!(Defaults::<8>::matrix_dim(), 3);
    assert_eq!(Defaults::<15>::matrix_dim(), 4);
    assert_eq!(Defaults::<24>::matrix_dim(), 5);
    assert_eq!(Defaults::<99>::matrix_dim(), 10);
}

#[test]
fn matrix_dim_is_zero_for_a_count_no_su_n_has() {
    // One below and one above a square, and the midpoint between two squares.
    assert_eq!(Defaults::<1>::matrix_dim(), 0);
    assert_eq!(Defaults::<2>::matrix_dim(), 0);
    assert_eq!(Defaults::<7>::matrix_dim(), 0);
    assert_eq!(Defaults::<9>::matrix_dim(), 0);
    assert_eq!(Defaults::<11>::matrix_dim(), 0);
}

#[test]
fn structure_constants_default_to_an_abelian_algebra() {
    for a in 0..3 {
        for b in 0..3 {
            for c in 0..3 {
                assert_eq!(Defaults::<3>::structure_constant(a, b, c), 0.0);
            }
        }
    }
}

#[test]
fn the_default_metric_is_four_dimensional_minkowski() {
    assert_eq!(Defaults::<3>::SPACETIME_DIM, 4);
    assert_eq!(Defaults::<3>::default_metric(), Metric::Minkowski(4));
}

#[test]
fn the_unitary_groups_are_the_products_of_su_n_and_u1() {
    const {
        assert!(Defaults::<3>::IS_UNITARY);
        assert!(U1::IS_UNITARY && SU2::IS_UNITARY && SU3::IS_UNITARY);
        assert!(SU2_U1::IS_UNITARY && SU3_SU2_U1::IS_UNITARY);
        assert!(!SO3_1::IS_UNITARY && !SE3::IS_UNITARY);
    }
}
