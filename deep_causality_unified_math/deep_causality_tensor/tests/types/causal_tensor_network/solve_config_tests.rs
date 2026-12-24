/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_tensor::{CausalTensorError, CrossConfig, SolveConfig};

fn message<T: core::fmt::Debug>(r: Result<T, CausalTensorError>) -> String {
    match r {
        Err(CausalTensorError::InvalidParameter(m)) => m,
        other => panic!("expected InvalidParameter, got {other:?}"),
    }
}

#[test]
fn test_solve_config_getters_return_each_argument() {
    let c = SolveConfig::<f64>::new(7, 1e-3, 1e-5).expect("valid");
    assert_eq!(c.max_sweeps(), 7);
    assert_eq!(c.tol(), 1e-3);
    assert_eq!(c.ridge(), 1e-5);
}

#[test]
fn test_solve_config_validation_boundary() {
    assert!(SolveConfig::<f64>::new(1, 0.0, 0.0).is_ok());
    assert!(message(SolveConfig::<f64>::new(0, 0.0, 0.0)).contains("max_sweeps"));
    let below = -f64::MIN_POSITIVE;
    assert!(message(SolveConfig::<f64>::new(1, below, 0.0)).contains("tol and ridge"));
    assert!(message(SolveConfig::<f64>::new(1, 0.0, below)).contains("tol and ridge"));
}

#[test]
fn test_cross_config_getters_return_each_argument() {
    let c = CrossConfig::<f64>::new(3, 5, 1e-4, 17, 99).expect("valid");
    assert_eq!(c.max_sweeps(), 3);
    assert_eq!(c.rank_cap(), 5);
    assert_eq!(c.tol(), 1e-4);
    assert_eq!(c.check_samples(), 17);
    assert_eq!(c.seed(), 99);
}

/// `with_rank_cap` documents 256 residual samples and leaves its two arguments as given.
#[test]
fn test_cross_config_with_rank_cap_defaults() {
    let c = CrossConfig::<f64>::with_rank_cap(5, 1e-4).expect("valid");
    assert_eq!(c.rank_cap(), 5);
    assert_eq!(c.tol(), 1e-4);
    assert_eq!(c.check_samples(), 256);
    assert_eq!(
        c,
        CrossConfig::new(8, 5, 1e-4, 256, 0x1234_5678).expect("valid")
    );
    assert!(message(CrossConfig::<f64>::with_rank_cap(0, 1e-4)).contains("rank_cap"));
}

#[test]
fn test_cross_config_validation_boundary() {
    assert!(CrossConfig::<f64>::new(1, 1, 0.0, 0, 0).is_ok());
    assert!(message(CrossConfig::<f64>::new(0, 1, 0.0, 0, 0)).contains("max_sweeps"));
    assert!(message(CrossConfig::<f64>::new(1, 0, 0.0, 0, 0)).contains("rank_cap"));
    let below = -f64::MIN_POSITIVE;
    assert!(message(CrossConfig::<f64>::new(1, 1, below, 0, 0)).contains("tol"));
}
