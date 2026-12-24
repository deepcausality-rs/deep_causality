/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_haft::{NaturalTransformation, OptionToVec};

#[test]
fn test_option_to_vec_keeps_the_value() {
    // Naturality alone admits the transformation that always returns the empty vector.
    assert_eq!(OptionToVec::transform(Some("kept")), vec!["kept"]);
    assert_eq!(OptionToVec::transform(None::<&str>), Vec::<&str>::new());
}
