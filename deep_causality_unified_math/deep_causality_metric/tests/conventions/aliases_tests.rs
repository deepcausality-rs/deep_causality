/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_metric::{
    LorentzianMetric, PARTICLE_MINKOWSKI_4D, ParticleMetric, RELATIVITY_MINKOWSKI_4D,
    RelativityMetric,
};

#[test]
fn test_relativity_minkowski_is_mostly_plus() {
    let m: RelativityMetric = RELATIVITY_MINKOWSKI_4D;
    assert_eq!(m.dimension(), 4);
    for (i, sign) in [-1, 1, 1, 1].into_iter().enumerate() {
        assert_eq!(m.as_metric().sign_of_sq(i), sign, "generator {}", i);
    }
}

#[test]
fn test_particle_minkowski_is_mostly_minus() {
    let m: ParticleMetric = PARTICLE_MINKOWSKI_4D;
    assert_eq!(m.dimension(), 4);
    for (i, sign) in [1, -1, -1, -1].into_iter().enumerate() {
        assert_eq!(m.as_metric().sign_of_sq(i), sign, "generator {}", i);
    }
}
