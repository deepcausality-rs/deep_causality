/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Degenerate arguments of the cubical splitting. Its laws are in `tests/traits`.

use deep_causality_topology::{LatticeCell, SplittableCell, axis_mask};

#[test]
fn axis_mask_is_a_set_of_axes() {
    assert_eq!(axis_mask(&[]), 0);
    assert_eq!(axis_mask(&[3, 0]), 0b1001);
    // Naming an axis twice does not remove it.
    assert_eq!(axis_mask(&[1, 1]), 0b10);
}

#[test]
fn split_does_not_wrap_on_an_axis_of_extent_zero() {
    let layout = (vec![0, 3], vec![true, true]);
    let terms = LatticeCell::<2>::new([0, 2], 0b11).split(1, Some(&layout));

    let right: Vec<_> = terms.iter().map(|t| t.right().clone()).collect();
    assert_eq!(
        right,
        [LatticeCell::edge([1, 2], 1), LatticeCell::edge([0, 0], 0)]
    );
}
