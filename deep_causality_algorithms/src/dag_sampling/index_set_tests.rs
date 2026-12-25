/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use super::index_set::IndexSet;

#[test]
fn test_is_subset() {
    let set = |v: &[usize]| IndexSet::from_sorted(v.to_vec());
    let outer = set(&[1, 3, 5]);
    for inner in [&[][..], &[1], &[3, 5], &[1, 3, 5]] {
        assert!(set(inner).is_subset(&outer), "{inner:?}");
    }
    for other in [&[2][..], &[1, 4], &[1, 3, 6], &[1, 3, 5, 7]] {
        assert!(!set(other).is_subset(&outer), "{other:?}");
    }
}
