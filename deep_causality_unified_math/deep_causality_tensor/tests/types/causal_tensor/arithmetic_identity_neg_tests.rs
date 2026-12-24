/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) "2025" . The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_num::{One, Zero};
use deep_causality_tensor::{CausalTensor, Tensor};

// --- identity/mod.rs: Zero / One trait impls ---

#[test]
fn test_zero_trait_impl() {
    let z: CausalTensor<f64> = Zero::zero();
    // Scalar zero tensor has empty shape but holds one element.
    assert_eq!(z.shape(), &[] as &[usize]);
    assert_eq!(z.as_slice(), &[0.0]);
}

#[test]
fn test_zero_is_zero_true() {
    let t = CausalTensor::new(vec![0.0, 0.0, 0.0], vec![3]).unwrap();
    assert!(t.is_zero());
}

#[test]
fn test_zero_is_zero_false() {
    let t = CausalTensor::new(vec![0.0, 1.0, 0.0], vec![3]).unwrap();
    assert!(!t.is_zero());
}

#[test]
fn test_one_trait_impl() {
    let o: CausalTensor<f64> = One::one();
    assert_eq!(o.shape(), &[] as &[usize]);
    assert_eq!(o.as_slice(), &[1.0]);
}

#[test]
fn test_one_is_one_true() {
    let t = CausalTensor::new(vec![1.0, 1.0], vec![2]).unwrap();
    assert!(t.is_one());
}

#[test]
fn test_one_is_one_false() {
    let t = CausalTensor::new(vec![1.0, 2.0], vec![2]).unwrap();
    assert!(!t.is_one());
}

// --- neg/mod.rs: Neg for owned and reference ---

#[test]
fn test_neg_owned() {
    let t = CausalTensor::new(vec![1.0, -2.0, 3.0], vec![3]).unwrap();
    let n = -t;
    assert_eq!(n.as_slice(), &[-1.0, 2.0, -3.0]);
    assert_eq!(n.shape(), &[3]);
}

#[test]
fn test_neg_reference() {
    let t = CausalTensor::new(vec![4.0, -5.0], vec![2]).unwrap();
    let n = -&t;
    assert_eq!(n.as_slice(), &[-4.0, 5.0]);
    // Original is preserved because we negated a reference.
    assert_eq!(t.as_slice(), &[4.0, -5.0]);
}

#[test]
fn test_neg_owned_2d() {
    let t = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]).unwrap();
    let n = -t;
    assert_eq!(n.as_slice(), &[-1.0, -2.0, -3.0, -4.0]);
    assert_eq!(n.shape(), &[2, 2]);
}

#[test]
fn test_neg_of_a_permuted_tensor_negates_by_index() {
    // [[1, 2, 3], [4, 5, 6]] transposed is [[1, 4], [2, 5], [3, 6]].
    let p = CausalTensor::new(vec![1, 2, 3, 4, 5, 6], vec![2, 3])
        .unwrap()
        .permute_axes(&[1, 0])
        .unwrap();
    let expected = CausalTensor::new(vec![-1, -4, -2, -5, -3, -6], vec![3, 2]).unwrap();
    assert_eq!(-&p, expected);
    assert_eq!(-p, expected);
}

// --- The identity laws against a shaped tensor ---

#[test]
fn test_zero_is_neutral_for_a_shaped_tensor_on_both_sides() {
    let t = CausalTensor::new(vec![3, -5, 7, 11, 0, -2], vec![2, 3]).unwrap();
    let zero = || <CausalTensor<i32> as Zero>::zero();
    assert_eq!(&t + &zero(), t);
    assert_eq!(&zero() + &t, t);
    assert_eq!(&t - &zero(), t);
}

#[test]
fn test_one_is_neutral_for_a_shaped_tensor_on_both_sides() {
    let t = CausalTensor::new(vec![3, -5, 7, 11, 0, -2], vec![2, 3]).unwrap();
    let one = || <CausalTensor<i32> as One>::one();
    assert_eq!(&t * &one(), t);
    assert_eq!(&one() * &t, t);
    assert_eq!(&t / &one(), t);
}

#[test]
fn test_zero_annihilates_and_the_product_keeps_the_shape() {
    let t = CausalTensor::new(vec![3, -5, 7, 11, 0, -2], vec![2, 3]).unwrap();
    let product = &<CausalTensor<i32> as Zero>::zero() * &t;
    assert!(product.is_zero());
    assert_eq!(product.shape(), &[2, 3]);
}

#[test]
fn test_negative_zero_is_zero_and_nan_is_not() {
    assert!(
        CausalTensor::new(vec![0.0_f64, -0.0], vec![2])
            .unwrap()
            .is_zero()
    );
    assert!(
        !CausalTensor::new(vec![0.0_f64, f64::NAN], vec![2])
            .unwrap()
            .is_zero()
    );
}
