/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_physics::{graphene_lattice_const, real_from_f64};

#[test]
fn test_graphene_lattice_constant_follows_from_the_bond_length() {
    // a = sqrt(3) a_CC with the carbon-carbon distance 0.142 nm.
    let a: f64 = graphene_lattice_const();
    assert!((a - 3.0_f64.sqrt() * 0.142e-9).abs() < 1e-13, "a = {a:e}");
    assert_eq!(graphene_lattice_const::<f32>(), 0.246e-9_f32);
}

#[test]
fn test_real_from_f64_rounds_to_the_target_type() {
    assert_eq!(real_from_f64::<f64>(0.1), 0.1);
    assert_eq!(real_from_f64::<f32>(0.1), 0.1_f32);
}
