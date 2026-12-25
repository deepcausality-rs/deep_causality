/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::{CausalMultiVector, Metric};
use alloc::vec::Vec;

type Mv = CausalMultiVector<f64>;

/// The product of two blades by the defining rewrite rules, applied to the word of generators
/// `e_A e_B`: `e_i e_j = -e_j e_i` for `i != j`, and `e_i e_i = sign_of_sq(i)`.
fn product_by_rewriting(a: usize, b: usize, metric: &Metric) -> (i32, usize) {
    let dim = metric.dimension();
    let bits = |m: usize| (0..dim).filter(move |i| m & (1 << i) != 0);
    let mut word: Vec<usize> = bits(a).chain(bits(b)).collect();
    let mut sign = 1;
    let mut k = 0;
    while k + 1 < word.len() {
        if word[k] == word[k + 1] {
            sign *= metric.sign_of_sq(word[k]);
            word.drain(k..k + 2);
            k = 0;
        } else if word[k] > word[k + 1] {
            word.swap(k, k + 1);
            sign = -sign;
            k = 0;
        } else {
            k += 1;
        }
    }
    let blade = word.iter().map(|i| 1 << i).sum();
    (sign, if sign == 0 { 0 } else { blade })
}

fn signatures() -> [Metric; 8] {
    [
        Metric::Euclidean(0),
        Metric::Euclidean(1),
        Metric::Euclidean(5),
        Metric::NonEuclidean(5),
        Metric::Minkowski(4),
        Metric::Lorentzian(4),
        Metric::PGA(4),
        // e0² = 0, e1² = -1, e2² = 1, e3² = -1, e4² = 0
        Metric::Custom {
            dim: 5,
            neg_mask: 0b01010,
            zero_mask: 0b10001,
        },
    ]
}

#[test]
fn test_basis_product_follows_the_rewrite_rules_for_every_blade_pair() {
    for metric in signatures() {
        let count = 1 << metric.dimension();
        for a in 0..count {
            for b in 0..count {
                assert_eq!(
                    Mv::basis_product(a, b, &metric),
                    product_by_rewriting(a, b, &metric),
                    "{metric:?}: blade {a:#b} times blade {b:#b}"
                );
            }
        }
    }
}

#[test]
fn test_basis_product_cached_follows_the_rewrite_rules_for_every_blade_pair() {
    for metric in signatures() {
        let dim = metric.dimension();
        let signs: Vec<i8> = (0..dim).map(|i| metric.sign_of_sq(i) as i8).collect();
        for a in 0..1 << dim {
            for b in 0..1 << dim {
                let (sign, blade) = Mv::basis_product_cached(a, b, dim, &signs);
                assert_eq!(
                    (i32::from(sign), blade),
                    product_by_rewriting(a, b, &metric),
                    "{metric:?}: blade {a:#b} times blade {b:#b}"
                );
            }
        }
    }
}

/// The highest generator of a 63-dimensional algebra uses bit 62, the last one below the sign bit
/// of a 64-bit blade mask.
#[test]
#[cfg(target_pointer_width = "64")]
fn test_basis_products_at_the_top_of_the_blade_mask() {
    let metric = Metric::NonEuclidean(63);
    let signs = [-1_i8; 63];
    let all = (1_usize << 63) - 1;
    let top = 1_usize << 62;
    let bottom = 1_usize;

    for (a, b) in [
        (top, bottom),
        (bottom, top),
        (top, top),
        (all, top),
        (all, bottom),
        (all, all),
    ] {
        let expected = product_by_rewriting(a, b, &metric);
        assert_eq!(Mv::basis_product(a, b, &metric), expected);
        let (sign, blade) = Mv::basis_product_cached(a, b, 63, &signs);
        assert_eq!((i32::from(sign), blade), expected);
    }

    // I² = (-1)^(n(n-1)/2) · (-1)^n with n = 63: the exponents are 1953 and 63, both odd.
    assert_eq!(Mv::basis_product(all, all, &metric), (1, 0));
}
