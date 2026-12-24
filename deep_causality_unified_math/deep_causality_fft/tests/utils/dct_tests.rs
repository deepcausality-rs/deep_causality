/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_fft::utils_tests::oracle::{
    Precision, dct, norm, real_error_in_eps, real_signal, widen_real,
};
use deep_causality_fft::{DctType, naive_dct_i, naive_dct_ii, naive_dct_iii};
use deep_causality_num::Float106;

/// The largest error over `eps·‖x‖₂`. It grows with the length, because the reference is a plain
/// sum with angles up to `2π`; the bound is about twice the largest value to length 40.
fn assert_matches_oracle<R: Precision>(n: usize) {
    let x = real_signal::<R>(n, 1);
    let wide = widen_real(&x);
    let size = norm(&wide);
    let wide: Vec<Float106> = wide.iter().map(|z| z.re).collect();
    let mut cases = vec![
        (DctType::II, naive_dct_ii(&x)),
        (DctType::III, naive_dct_iii(&x)),
    ];
    if n > 1 {
        cases.push((DctType::I, naive_dct_i(&x)));
    }
    for (ty, got) in cases {
        let error = real_error_in_eps(&got, &dct(ty, &wide), size);
        assert!(error < 12.0, "{ty:?}, n={n}: {error} eps");
    }
}

#[test]
fn naive_dcts_match_the_direct_sums() {
    for n in 1..=40 {
        assert_matches_oracle::<f32>(n);
        assert_matches_oracle::<f64>(n);
        assert_matches_oracle::<Float106>(n);
    }
}

#[test]
fn naive_dcts_of_an_empty_input_are_empty() {
    assert!(naive_dct_ii::<f64>(&[]).is_empty());
}
