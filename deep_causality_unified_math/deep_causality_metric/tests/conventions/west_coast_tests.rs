/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_metric::{LorentzianMetric, Metric, MetricError, WestCoastMetric};

/// Asserts that the wrapped metric is (+-...-) at every index and that the sign getters agree.
fn assert_west_coast_signs(m: &WestCoastMetric, dim: usize) {
    assert_eq!(m.dimension(), dim);
    assert_eq!(m.as_metric().sign_of_sq(0), 1, "time");
    assert_eq!(m.time_sign(), 1);
    assert_eq!(m.space_sign(), -1);
    for i in 1..dim {
        assert_eq!(m.as_metric().sign_of_sq(i), -1, "generator {}", i);
    }
}

// =============================================================================
// Construction tests
// =============================================================================

#[test]
fn test_west_coast_minkowski_4d_constant() {
    assert_west_coast_signs(&WestCoastMetric::MINKOWSKI_4D, 4);
}

#[test]
fn test_west_coast_minkowski_3d_constant() {
    assert_west_coast_signs(&WestCoastMetric::MINKOWSKI_3D, 3);
}

#[test]
fn test_west_coast_new_valid() {
    let metric = Metric::Minkowski(4); // (+---)
    let west = WestCoastMetric::new(metric).expect("(1, -1, -1, -1) is West Coast");
    assert_eq!(west.as_metric(), &metric);
    assert_west_coast_signs(&west, 4);
}

#[test]
fn test_west_coast_new_invalid_time() {
    // The opposite convention, and a null time generator.
    for metric in [Metric::Lorentzian(4), Metric::PGA(4)] {
        assert_eq!(
            WestCoastMetric::new(metric),
            Err(MetricError::sign_convention_mismatch(
                "West Coast convention requires time (index 0) to have sign +1"
            )),
            "for {:?}",
            metric
        );
    }
}

#[test]
fn test_west_coast_new_invalid_dim() {
    // The single generator has the West Coast time sign, so only the dimension is at fault.
    assert_eq!(
        WestCoastMetric::new(Metric::Euclidean(1)),
        Err(MetricError::invalid_dimension(
            "Lorentzian metric requires at least 2 dimensions"
        ))
    );
}

#[test]
fn test_west_coast_new_accepts_two_dimensions() {
    let metric = Metric::Minkowski(2);
    let west = WestCoastMetric::new(metric).expect("two dimensions are the smallest admitted");
    assert_west_coast_signs(&west, 2);
}

#[test]
fn test_west_coast_from_east_coast() {
    let east = Metric::Custom {
        dim: 4,
        neg_mask: 0b0001,
        zero_mask: 0,
    };
    let west =
        WestCoastMetric::from_east_coast(east).expect("the flip of East Coast is West Coast");
    assert_west_coast_signs(&west, 4);
}

#[test]
fn test_west_coast_from_east_coast_refuses_its_own_convention() {
    // The flip turns West Coast input into East Coast, which the constructor refuses at index 0.
    assert_eq!(
        WestCoastMetric::from_east_coast(WestCoastMetric::minkowski_4d().into_metric()),
        Err(MetricError::sign_convention_mismatch(
            "West Coast convention requires time (index 0) to have sign +1"
        ))
    );
}

#[test]
fn test_west_coast_from_east_coast_above_bitmask_capacity() {
    let east = Metric::Lorentzian(65);
    let west =
        WestCoastMetric::from_east_coast(east).expect("the flip of East Coast is West Coast");
    assert_west_coast_signs(&west, 65);
}

#[test]
fn test_west_coast_new_nd() {
    // 2 and 64 are the ends of the admitted range.
    for dim in [2, 5, 64] {
        let west = WestCoastMetric::new_nd(dim).expect("dimension in 2..=64");
        assert_west_coast_signs(&west, dim);
    }
}

#[test]
fn test_west_coast_new_nd_invalid() {
    for dim in [0, 1] {
        assert_eq!(
            WestCoastMetric::new_nd(dim),
            Err(MetricError::invalid_dimension(
                "Lorentzian metric requires at least 2 dimensions"
            )),
            "dimension {}",
            dim
        );
    }
    assert_eq!(
        WestCoastMetric::new_nd(65),
        Err(MetricError::invalid_dimension(
            "dimension exceeds bitmask capacity (max 64)"
        ))
    );
}

// =============================================================================
// LorentzianMetric trait tests
// =============================================================================

#[test]
fn test_west_coast_trait_minkowski_4d() {
    let m = WestCoastMetric::minkowski_4d();
    assert_eq!(m, WestCoastMetric::MINKOWSKI_4D);
}

#[test]
fn test_west_coast_trait_minkowski_3d() {
    let m = WestCoastMetric::minkowski_3d();
    assert_eq!(m, WestCoastMetric::MINKOWSKI_3D);
}

#[test]
fn test_west_coast_trait_is_west_coast() {
    let m = WestCoastMetric::minkowski_4d();
    assert!(m.is_west_coast());
    assert!(!m.is_east_coast());
}

#[test]
fn test_west_coast_trait_signs() {
    let m = WestCoastMetric::minkowski_4d();
    assert_eq!(m.time_sign(), 1);
    assert_eq!(m.space_sign(), -1);
}

#[test]
fn test_west_coast_trait_signature() {
    let m = WestCoastMetric::minkowski_4d();
    // West Coast 4D: (+---) = (1, 3, 0)
    assert_eq!(m.signature(), (1, 3, 0));
}

#[test]
fn test_west_coast_into_metric() {
    let west = WestCoastMetric::minkowski_4d();
    assert_eq!(west.into_metric(), Metric::Minkowski(4));
}

#[test]
fn test_west_coast_inner() {
    let west = WestCoastMetric::minkowski_4d();
    assert_eq!(west.inner(), &Metric::Minkowski(4));
}

// =============================================================================
// Trait bound tests
// =============================================================================

#[test]
fn test_west_coast_copy() {
    let m1 = WestCoastMetric::minkowski_4d();
    let m2 = m1; // Copy
    assert_eq!(m1, m2);
}

#[test]
fn test_west_coast_debug() {
    let m = WestCoastMetric::minkowski_4d();
    let debug = format!("{:?}", m);
    assert!(debug.contains("WestCoastMetric"));
}

#[test]
fn test_west_coast_hash() {
    use std::collections::HashSet;
    let mut set = HashSet::new();
    set.insert(WestCoastMetric::MINKOWSKI_4D);
    set.insert(WestCoastMetric::MINKOWSKI_4D);
    set.insert(WestCoastMetric::MINKOWSKI_3D);
    assert_eq!(set.len(), 2);
}

// =============================================================================
// Space-dimension refusal
// =============================================================================

#[test]
fn test_west_coast_new_rejects_space_dimension_with_the_wrong_sign() {
    // Time is +1, so the construction clears the first check and is refused only by the loop over
    // the space dimensions. Euclidean(4) is (++++): e0 is right and e1..e3 are not.
    let err = WestCoastMetric::new(Metric::Euclidean(4))
        .expect_err("(++++) is not West Coast in its space dimensions");

    assert_eq!(
        err,
        MetricError::sign_convention_mismatch(
            "West Coast convention requires space dimensions to have sign -1"
        ),
        "the refusal must name the space dimensions, not the time dimension"
    );
}

#[test]
fn test_west_coast_new_rejects_a_single_wrong_space_dimension() {
    // Only the last generator is wrong, so a loop that stops early accepts this metric.
    let metric = Metric::Custom {
        dim: 4,
        neg_mask: 0b0110, // e0 = +1 (correct), e1, e2 = -1 (correct), e3 = +1 (wrong)
        zero_mask: 0,
    };
    assert_eq!(metric.sign_of_sq(0), 1);
    assert_eq!(metric.sign_of_sq(1), -1);
    assert_eq!(metric.sign_of_sq(2), -1);
    assert_eq!(metric.sign_of_sq(3), 1);

    let err = WestCoastMetric::new(metric).expect_err("e3 = +1 is not West Coast");
    assert_eq!(
        err,
        MetricError::sign_convention_mismatch(
            "West Coast convention requires space dimensions to have sign -1"
        )
    );
}

#[test]
fn test_west_coast_new_accepts_a_degenerate_space_dimension() {
    // The loop admits 0 beside -1, so a null space generator is not a convention violation.
    let metric = Metric::Custom {
        dim: 4,
        neg_mask: 0b0110,  // e1, e2 = -1
        zero_mask: 0b1000, // e3 = 0
    };
    let west = WestCoastMetric::new(metric).expect("a null space generator is admitted");
    assert_eq!(west.dimension(), 4);
    assert_eq!(west.signature(), (1, 2, 1));
}
