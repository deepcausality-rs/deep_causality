/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_metric::{
    EastCoastMetric, LorentzianMetric, Metric, MetricError, WestCoastMetric, detect_convention,
    east_to_west, is_lorentzian, west_to_east,
};

// =============================================================================
// Conversion function tests
// =============================================================================

#[test]
fn test_west_to_east() {
    let west = Metric::Minkowski(4);
    let east = west_to_east(&west).expect("Minkowski(4) is West Coast");

    for (i, sign) in [-1, 1, 1, 1].into_iter().enumerate() {
        assert_eq!(east.as_metric().sign_of_sq(i), sign, "generator {}", i);
    }
}

#[test]
fn test_east_to_west() {
    let east = Metric::Custom {
        dim: 4,
        neg_mask: 0b0001,
        zero_mask: 0,
    };
    let west = east_to_west(&east).expect("(-+++) is East Coast");

    for (i, sign) in [1, -1, -1, -1].into_iter().enumerate() {
        assert_eq!(west.as_metric().sign_of_sq(i), sign, "generator {}", i);
    }
}

#[test]
fn test_conversions_refuse_a_metric_of_the_target_convention() {
    assert_eq!(
        west_to_east(&Metric::Lorentzian(4)),
        Err(MetricError::sign_convention_mismatch(
            "East Coast convention requires time (index 0) to have sign -1"
        ))
    );
    assert_eq!(
        east_to_west(&Metric::Minkowski(4)),
        Err(MetricError::sign_convention_mismatch(
            "West Coast convention requires time (index 0) to have sign +1"
        ))
    );
}

// =============================================================================
// detect_convention tests
// =============================================================================

#[test]
fn test_detect_east_coast() {
    let metric = Metric::Custom {
        dim: 4,
        neg_mask: 0b0001,
        zero_mask: 0,
    };
    assert_eq!(detect_convention(&metric), Some(true));
}

#[test]
fn test_detect_west_coast() {
    let metric = Metric::Minkowski(4);
    assert_eq!(detect_convention(&metric), Some(false));
}

#[test]
fn test_detect_euclidean() {
    let metric = Metric::Euclidean(4);
    assert_eq!(detect_convention(&metric), None);
}

#[test]
fn test_detect_small_dim() {
    // Minkowski(1) and Lorentzian(1) have a time generator and no space generator to compare.
    for metric in [
        Metric::Euclidean(1),
        Metric::Minkowski(0),
        Metric::Lorentzian(0),
        Metric::Minkowski(1),
        Metric::Lorentzian(1),
    ] {
        assert_eq!(detect_convention(&metric), None, "for {:?}", metric);
    }
}

#[test]
fn test_detect_convention_in_two_dimensions() {
    assert_eq!(detect_convention(&Metric::Minkowski(2)), Some(false));
    assert_eq!(detect_convention(&Metric::Lorentzian(2)), Some(true));
}

/// The answer does not take a scan of the whole dimension.
#[test]
fn test_detect_convention_in_the_largest_dimension() {
    let dim = usize::MAX;
    let east = Metric::Custom {
        dim,
        neg_mask: 1,
        zero_mask: 0,
    };
    let west = Metric::Generic {
        p: 1,
        q: dim - 1,
        r: 0,
    };
    for (metric, east) in [
        (Metric::Minkowski(dim), false),
        (Metric::Lorentzian(dim), true),
        (east, true),
        (west, false),
    ] {
        assert_eq!(detect_convention(&metric), Some(east), "for {:?}", metric);
    }
}

/// The masks reach generators 0 to 63, and every later one squares to +1.
#[test]
fn test_detect_convention_at_the_end_of_the_masks() {
    let west = |dim| Metric::Custom {
        dim,
        neg_mask: !1,
        zero_mask: 0,
    };
    assert_eq!(detect_convention(&west(64)), Some(false));
    assert_eq!(detect_convention(&west(65)), None);
}

#[test]
fn test_detect_refuses_a_mixed_signature() {
    // Generators 0 and 1 look like one of the conventions; the last one contradicts it. The
    // convention wrappers refuse the same metrics.
    let east_then_negative = Metric::Custom {
        dim: 4,
        neg_mask: 0b1001, // (-++-)
        zero_mask: 0,
    };
    let west_then_positive = Metric::Custom {
        dim: 4,
        neg_mask: 0b0110, // (+--+)
        zero_mask: 0,
    };
    for metric in [east_then_negative, west_then_positive] {
        assert!(EastCoastMetric::new(metric).is_err(), "for {:?}", metric);
        assert!(WestCoastMetric::new(metric).is_err(), "for {:?}", metric);
        assert_eq!(detect_convention(&metric), None, "for {:?}", metric);
    }
}

// =============================================================================
// is_lorentzian tests
// =============================================================================

#[test]
fn test_is_lorentzian_minkowski() {
    assert!(is_lorentzian(&Metric::Minkowski(4)));
}

#[test]
fn test_is_lorentzian_east_coast() {
    let metric = Metric::Custom {
        dim: 4,
        neg_mask: 0b0001,
        zero_mask: 0,
    };
    assert!(is_lorentzian(&metric));
}

#[test]
fn test_is_not_lorentzian_euclidean() {
    assert!(!is_lorentzian(&Metric::Euclidean(4)));
}

#[test]
fn test_is_not_lorentzian_without_both_signs() {
    // One definite sign is missing, whatever the count of the other.
    for n in [1, 2, 4] {
        assert!(!is_lorentzian(&Metric::Euclidean(n)), "Euclidean({})", n);
        assert!(
            !is_lorentzian(&Metric::NonEuclidean(n)),
            "NonEuclidean({})",
            n
        );
    }
}

#[test]
fn test_is_not_lorentzian_with_two_time_directions() {
    // Cl(2, 2) and Cl(2, 3) have two generators of the rarer sign.
    assert!(!is_lorentzian(&Metric::Generic { p: 2, q: 2, r: 0 }));
    assert!(!is_lorentzian(&Metric::Generic { p: 2, q: 3, r: 0 }));
    assert!(!is_lorentzian(&Metric::Generic { p: 3, q: 2, r: 0 }));
}

#[test]
fn test_is_not_lorentzian_pga() {
    // PGA has a degenerate direction, not a proper Lorentzian
    assert!(!is_lorentzian(&Metric::PGA(4)));
}

// =============================================================================
// Cross-convention tests
// =============================================================================

#[test]
fn test_east_west_roundtrip() {
    // The conversions are inverse to each other at every dimension the constructors admit, and the
    // two conventions are exact negatives generator by generator.
    for dim in 2..=64 {
        let east = EastCoastMetric::new_nd(dim).expect("dimension in 2..=64");
        let west = WestCoastMetric::new_nd(dim).expect("dimension in 2..=64");

        let to_west = east_to_west(east.as_metric()).expect("East Coast input");
        let to_east = west_to_east(west.as_metric()).expect("West Coast input");
        for i in 0..dim {
            let east_sign = east.as_metric().sign_of_sq(i);
            let west_sign = west.as_metric().sign_of_sq(i);
            assert_eq!(east_sign, -west_sign, "generator {} of {}", i, dim);
            assert_eq!(to_west.as_metric().sign_of_sq(i), west_sign);
            assert_eq!(to_east.as_metric().sign_of_sq(i), east_sign);
        }

        let back = west_to_east(to_west.as_metric()).expect("West Coast input");
        assert_eq!(back, east, "dimension {}", dim);
    }
}

#[test]
fn test_trait_getters_agree_with_the_wrapped_metric() {
    fn check<M: LorentzianMetric>(m: M, east: bool) {
        assert_eq!(m.time_sign(), m.as_metric().sign_of_sq(0));
        for i in 1..m.dimension() {
            assert_eq!(m.space_sign(), m.as_metric().sign_of_sq(i));
        }
        assert_eq!(m.is_east_coast(), east);
        assert_eq!(m.is_west_coast(), !east);
        assert_eq!(detect_convention(m.as_metric()), Some(east));
        assert!(is_lorentzian(m.as_metric()));
    }

    check(EastCoastMetric::minkowski_4d(), true);
    check(EastCoastMetric::minkowski_3d(), true);
    check(WestCoastMetric::minkowski_4d(), false);
    check(WestCoastMetric::minkowski_3d(), false);
}

/// Both conventions are non-degenerate: a null generator at any position rules them out.
#[test]
fn test_detect_convention_rejects_null_generators() {
    for signs in [[-1, 1, 0], [1, -1, 0], [0, -1, 1], [-1, 0, 1]] {
        let metric = Metric::from_signs(&signs).expect("valid signs");
        assert_eq!(detect_convention(&metric), None, "for {signs:?}");
    }
    // The null generator lies past the 64 generators a mask describes.
    let far = Metric::Generic { p: 1, q: 80, r: 1 };
    assert_eq!(detect_convention(&far), None);
}
