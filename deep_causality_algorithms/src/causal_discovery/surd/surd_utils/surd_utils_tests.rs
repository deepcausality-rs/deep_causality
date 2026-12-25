/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

// surd_utils are private and thus cannot be tested in the test folder.
// While a lot gets tested through the public API, these tests cover some rare corner cases.

use crate::causal_discovery::surd::surd_utils;
use crate::causal_discovery::surd::surd_utils::surd_utils_cdl;
use alloc::string::ToString;
use alloc::{vec, vec::Vec};
use deep_causality_num::BFloat16;
use deep_causality_tensor::{CausalTensor, CausalTensorError};

#[test]
fn test_diff_empty() {
    let data = Vec::<f64>::new();

    let diff = surd_utils::diff(data.as_slice());

    assert!(diff.is_empty());
}

#[test]
fn test_diff_measures_the_first_element_against_zero() {
    assert_eq!(surd_utils::diff(&[2.0, 5.0, 4.0]), vec![2.0, 3.0, -1.0]);
}

#[test]
fn test_combinations_r_empty() {
    let data = Vec::<f64>::new();
    let r = 0;

    let result = surd_utils::combinations(data.as_slice(), r);

    assert_eq!(result.len(), 1);
    assert!(result[0].is_empty());
}

#[test]
#[should_panic]
fn test_combinations_r_exceeds_pool() {
    let data = Vec::<f64>::new();
    let r = 3;
    // Triggers panic: Cannot choose r elements from a pool smaller than r.
    surd_utils::combinations(data.as_slice(), r);
}

#[test]
fn test_ravel_index_from_coords_dimension_mismatch() {
    let coords = &[1, 2];
    let shape = &[3, 3, 3]; // Mismatched dimensions
    let result = surd_utils_cdl::ravel_index_from_coords_option(coords, shape);
    assert!(matches!(result, Err(CausalTensorError::DimensionMismatch)));
}

#[test]
fn test_ravel_index_from_coords_axis_out_of_bounds() {
    let coords = &[1, 5];
    let shape = &[3, 3]; // 5 is out of bounds for second axis
    let result = surd_utils_cdl::ravel_index_from_coords_option(coords, shape);
    assert!(matches!(result, Err(CausalTensorError::AxisOutOfBounds)));
}

#[test]
fn test_arg_sort_stable_orders_by_value() {
    // Well-separated values (gaps far larger than `tol`) sort ascending.
    let data = vec![3.0_f64, 1.0, 2.0];
    let order = surd_utils::arg_sort_stable(&data, 1e-9);
    assert_eq!(order, vec![1, 2, 0]);
}

#[test]
fn test_arg_sort_stable_sub_tolerance_keeps_original_order() {
    // Values differing by far less than `tol` fall in the same grid cell and are
    // treated as ties; the stable sort preserves their original index order,
    // independent of the sub-resolution differences (here the larger value comes
    // first in the input and must stay first).
    let data = vec![1.0_f64 + 1e-15, 1.0, 1.0 - 1e-15];
    let order = surd_utils::arg_sort_stable(&data, 1e-9);
    assert_eq!(order, vec![0, 1, 2]);
}

#[test]
fn test_arg_sort_stable_empty() {
    let data = Vec::<f64>::new();
    let order = surd_utils::arg_sort_stable(&data, 1e-9);
    assert!(order.is_empty());
}

// ---------------------------------------------------------------------------
// entropy_nvars: marginal-path zero-probability branch (mod.rs line ~142)
// ---------------------------------------------------------------------------

#[test]
fn test_entropy_nvars_marginal_path_with_zero_entry() {
    // 2-dim joint over (X, Y). Requesting entropy of axis 0 sums out axis 1,
    // taking the marginal path (axes_to_sum_out is non-empty). The marginal of
    // X has a zero entry, exercising the `else { acc }` skip branch in the
    // marginal-distribution entropy fold.
    // P(X=0,*) = 0, P(X=1,*) = 1.0 split across Y.
    let data = vec![0.0_f64, 0.0, 0.5, 0.5];
    let p = CausalTensor::new(data, vec![2, 2]).unwrap();

    // Marginal over axis 0 is [0.0, 1.0]; the 0.0 entry hits the skip branch.
    let h = surd_utils::entropy_nvars(&p, &[0]).unwrap();

    // Entropy of a deterministic marginal [0, 1] is 0.
    assert!(h.abs() < 1e-12);
}

// ---------------------------------------------------------------------------
// entropy_nvars_cdl: all-None / all-zero marginal -> entropy 0 (surd_utils_cdl line ~158)
// ---------------------------------------------------------------------------

#[test]
fn test_entropy_nvars_cdl_all_none_is_empty_input() {
    // A marginal in which every entry is absent has no distribution to take the entropy of. Zero is
    // the entropy of a certain outcome, which is a different statement from having observed nothing.
    let data: Vec<Option<f64>> = vec![None, None, None, None];
    let p = CausalTensor::new(data, vec![2, 2]).unwrap();

    let err = surd_utils_cdl::entropy_nvars_cdl(&p, &[0]).unwrap_err();
    assert!(
        err.to_string().to_lowercase().contains("empty"),
        "an all-absent marginal is EmptyInput, got: {err}"
    );
}

#[test]
fn test_entropy_nvars_cdl_all_zero_returns_zero() {
    let data: Vec<Option<f64>> = vec![Some(0.0), Some(0.0), Some(0.0), Some(0.0)];
    let p = CausalTensor::new(data, vec![2, 2]).unwrap();

    let h = surd_utils_cdl::entropy_nvars_cdl(&p, &[0]).unwrap();
    assert_eq!(h, 0.0);
}

#[test]
fn test_entropy_nvars_cdl_counts_mass_below_epsilon() {
    // 256 equally likely outcomes have 8 bits. In `BFloat16` each of them has a probability of
    // 1/256, half an epsilon.
    let cell = Some(BFloat16::round_from_f64(1.0 / 256.0));
    let p = CausalTensor::new(vec![cell; 256], vec![256]).unwrap();

    let h = surd_utils_cdl::entropy_nvars_cdl(&p, &[0]).unwrap();
    assert_eq!(h, BFloat16::round_from_f64(8.0));
}

#[test]
fn test_entropy_nvars_cdl_counts_a_rare_outcome() {
    // `(1, 1e-6)` normalizes to about `(1, 1e-6)`. The entropy of a rare outcome of probability q
    // is q (log2(1/q) + log2(e)) to first order: 1e-6 * (19.931569 + 1.442695).
    let data: Vec<Option<f64>> = vec![Some(1.0), Some(1e-6)];
    let p = CausalTensor::new(data, vec![2]).unwrap();

    let h = surd_utils_cdl::entropy_nvars_cdl(&p, &[0]).unwrap();
    assert!((h - 2.137_426_4e-5).abs() < 1e-10, "got {h}");
}

// ---------------------------------------------------------------------------
// marginal: sums out every axis not kept
// ---------------------------------------------------------------------------

#[test]
fn test_marginal_keeps_listed_axes_in_order() {
    // p[i, j, k] = 100*i + 10*j + k on shape [2, 3, 4]: every axis has a different size and
    // every cell a different value, so a wrong axis or a wrong order changes the result.
    let data: Vec<f64> = (0..2)
        .flat_map(|i| (0..3).flat_map(move |j| (0..4).map(move |k| (100 * i + 10 * j + k) as f64)))
        .collect();
    let p = CausalTensor::new(data, vec![2, 3, 4]).unwrap();

    let kept = surd_utils::marginal(&p, &[0, 2]).unwrap();
    assert_eq!(kept.shape(), &[2, 4]);
    // Sum over j of (100 i + 10 j + k) = 300 i + 30 + 3 k.
    let expected: Vec<f64> = (0..2)
        .flat_map(|i| (0..4).map(move |k| (300 * i + 30 + 3 * k) as f64))
        .collect();
    assert_eq!(kept.as_slice(), expected.as_slice());

    let middle = surd_utils::marginal(&p, &[1]).unwrap();
    assert_eq!(middle.shape(), &[3]);
    // Sum over i, k of (100 i + 10 j + k) = 400 + 80 j + 12.
    assert_eq!(middle.as_slice(), &[412.0, 492.0, 572.0]);
}

#[test]
fn test_marginal_keeping_every_axis_returns_the_tensor() {
    let p = CausalTensor::new(vec![1.0_f64, 2.0, 3.0, 4.0, 5.0, 6.0], vec![2, 3]).unwrap();
    let same = surd_utils::marginal(&p, &[0, 1]).unwrap();
    assert_eq!(same.shape(), &[2, 3]);
    assert_eq!(same.as_slice(), p.as_slice());
}

#[test]
fn test_marginal_keeping_no_axis_sums_everything() {
    let p = CausalTensor::new(vec![1.0_f64, 2.0, 3.0, 4.0, 5.0, 6.0], vec![2, 3]).unwrap();
    let total = surd_utils::marginal(&p, &[]).unwrap();
    assert_eq!(total.as_slice(), &[21.0]);
}

#[test]
fn entropy_rejects_invalid_probabilities() {
    for value in [-0.5, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let plain = deep_causality_tensor::CausalTensor::new(vec![value, 0.5], vec![2]).unwrap();
        assert!(matches!(
            super::entropy_nvars(&plain, &[0]),
            Err(deep_causality_tensor::CausalTensorError::InvalidParameter(
                _
            ))
        ));
        let optional =
            deep_causality_tensor::CausalTensor::new(vec![Some(value), Some(0.5)], vec![2])
                .unwrap();
        assert!(matches!(
            super::surd_utils_cdl::entropy_nvars_cdl(&optional, &[0]),
            Err(deep_causality_tensor::CausalTensorError::InvalidParameter(
                _
            ))
        ));
    }
}

#[test]
fn optional_entropy_strict_mass_boundary() {
    let eps = f64::EPSILON;
    for (mass, expected) in [(eps / 2.0, 0.0), (eps, 1.0), (eps * 2.0, 1.0)] {
        // Two equally likely outcomes have one bit, unless the caller's mass guard fires.
        let p = deep_causality_tensor::CausalTensor::new(
            vec![Some(mass / 2.0), None, Some(mass / 2.0)],
            vec![3],
        )
        .unwrap();
        let h = super::surd_utils_cdl::entropy_nvars_cdl(&p, &[0]).unwrap();
        assert!((h - expected).abs() < 1e-14);
    }
}

#[test]
fn test_resolution_is_the_floor_or_sixteen_epsilons() {
    assert_eq!(surd_utils::resolution(1e-14, 1.0_f64), 1e-14);
    assert_eq!(surd_utils::resolution(1e-9, 1.0_f64), 1e-9);
    // f32::EPSILON is 2^-23 and the epsilon of BFloat16 is 2^-7.
    assert_eq!(surd_utils::resolution(1e-9, 1.0_f32), 2.0_f32.powi(-19));
    assert_eq!(surd_utils::resolution(1e-9, 0.25_f32), 2.0_f32.powi(-21));
    assert_eq!(surd_utils::resolution(1e-9, 0.0_f32), 1e-9);
    assert_eq!(
        surd_utils::resolution(1e-9, BFloat16::round_from_f64(1.0)),
        BFloat16::round_from_f64(0.125)
    );
}

#[test]
fn test_div_or_zero_broadcasts_and_maps_an_empty_marginal_to_zero() {
    // The last marginal lies far below epsilon and is still a marginal.
    let tiny = 2.0_f64.powi(-70);
    let joint = CausalTensor::new(vec![1.0, 0.0, tiny, 3.0, 0.0, 3.0 * tiny], vec![2, 3]).unwrap();
    let marginal = CausalTensor::new(vec![4.0, 0.0, 4.0 * tiny], vec![3]).unwrap();
    let quotient = surd_utils::div_or_zero(&joint, &marginal).unwrap();
    assert_eq!(quotient.shape(), &[2, 3]);
    assert_eq!(quotient.as_slice(), &[0.25, 0.0, 0.25, 0.75, 0.0, 0.75]);
}

#[test]
fn test_leak_fraction_is_a_clamped_ratio() {
    let two = CausalTensor::new(vec![0.5_f64, 0.5], vec![2]).unwrap();
    assert_eq!(surd_utils::leak_fraction(0.8, 0.2, &two), 0.25);
    assert_eq!(surd_utils::leak_fraction(0.8, 0.9, &two), 1.0);
    assert_eq!(surd_utils::leak_fraction(0.8, -0.1, &two), 0.0);
    // At most 1e-14 bits of target entropy, or a single occupied target state: no leak.
    assert_eq!(surd_utils::leak_fraction(1e-14, 1e-14, &two), 0.0);
    assert_eq!(surd_utils::leak_fraction(1.1e-14, 1.1e-14, &two), 1.0);
    let one = CausalTensor::new(vec![0.0_f64, 1.0], vec![2]).unwrap();
    assert_eq!(surd_utils::leak_fraction(0.8, 0.2, &one), 0.0);
}

#[test]
fn test_table_mass_accepts_a_total_at_its_lower_bound() {
    let table = |cell: f64| CausalTensor::new(vec![cell], vec![1]).unwrap();
    assert_eq!(surd_utils::table_mass(&table(1e-14)), Ok(1e-14));
    assert_eq!(
        surd_utils::table_mass(&table(0.99e-14)),
        Err(CausalTensorError::InvalidOperation)
    );
}

#[test]
fn test_entropy_nvars_cdl_normalizes_a_table_with_a_zero_cell() {
    // The weights 2 : 0 : 2 are a fair coin.
    let p = CausalTensor::new(vec![Some(2.0_f64), Some(0.0), Some(2.0)], vec![3]).unwrap();
    let h = surd_utils_cdl::entropy_nvars_cdl(&p, &[0]).unwrap();
    assert!((h - 1.0).abs() < 1e-14, "{h}");
}
