/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The precision table, checked against the scalars it describes.
//!
//! Each row states facts about a type and about the fixtures built on it. A row that drifts from its
//! type turns the assertions that use it vacuous or unsatisfiable, so the facts are measured here in
//! the type's own arithmetic.

use deep_causality_algebra::RealField;
use deep_causality_num::{BFloat16, Float106, FromPrimitive, ToPrimitive, lift};
use deep_causality_stats::utils_tests::precision::{BF16, F32, F64, F106, Prec};

fn check_row<T: RealField + FromPrimitive + ToPrimitive>(name: &str, row: Prec) {
    let at = |x: f64| lift::<T>(x);
    let low = |x: T| x.to_f64().expect("every supported scalar lowers to f64");

    // The type.
    assert!(T::epsilon() == at(row.epsilon), "{name}: epsilon");
    assert!(at(row.max_finite).is_finite(), "{name}: max_finite");
    assert!(
        !(at(row.max_finite) * at(1.01)).is_finite(),
        "{name}: a finite value lies above max_finite"
    );
    assert_eq!(
        low(at(row.min_positive)),
        row.min_positive,
        "{name}: min_positive"
    );

    // The magnitudes that overflow on purpose.
    let huge = at(row.huge);
    assert!(
        huge.is_finite() && !(huge * huge).is_finite(),
        "{name}: huge is finite and its square is not"
    );
    let k = at(row.overflow_scale);
    let square_sum = |xs: [f64; 5]| {
        xs.iter()
            .fold(T::zero(), |acc, &x| acc + (at(x) * k) * (at(x) * k))
    };
    assert!(
        !square_sum([1.0, 2.0, 3.0, 4.0, 5.0]).is_finite(),
        "{name}: the raw squares overflow"
    );
    assert!(
        square_sum([-2.0, -1.0, 0.0, 1.0, 2.0]).is_finite(),
        "{name}: the squared deviations do not"
    );

    // The steps that must stay visible.
    let offset = row.cancel_offset;
    for step in [1.0, 2.0] {
        assert_eq!(
            low(at(offset + step) - at(offset)),
            step,
            "{name}: offset + {step} is exact"
        );
    }
    let nudged = at(10.0) + at(row.nudge);
    assert!(
        nudged > at(10.0) && nudged < at(12.0),
        "{name}: the nudge moves ten, and by less than a bin width"
    );

    // The tolerances are ordered by what the operation loses, and none is below the type.
    assert!(row.epsilon < row.native, "{name}: native");
    assert!(row.native <= row.reduction, "{name}: reduction");
    assert!(row.native <= row.solve, "{name}: solve");
    assert!(
        row.literal >= row.epsilon.max(f64::EPSILON),
        "{name}: a literal crosses through f64"
    );
    assert!(row.zero > row.epsilon && row.zero < 1.0, "{name}: zero");
}

#[test]
fn each_row_describes_its_scalar() {
    check_row::<BFloat16>("BFloat16", BF16);
    check_row::<f32>("f32", F32);
    check_row::<f64>("f64", F64);
    check_row::<Float106>("Float106", F106);
}

/// The native tolerance of each scalar is out of reach for the next narrower one.
#[test]
fn a_wider_scalar_is_held_to_a_tighter_tolerance() {
    for pair in [BF16, F32, F64, F106].windows(2) {
        assert!(pair[1].native < pair[0].epsilon);
    }
}
