/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::{ConjugateScalar, Module, RealField, Ring};
use deep_causality_num::{Float106, FromPrimitive, One, Zero};
use deep_causality_tensor::{CausalTensor, CausalTensorTrain, TensorTrain, Truncation};

fn v<T: FromPrimitive>(x: f64) -> T {
    T::from_f64(x).unwrap()
}

fn tensor<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>(
    data: &[f64],
    shape: &[usize],
) -> CausalTensor<T> {
    CausalTensor::new(data.iter().map(|&x| v::<T>(x)).collect(), shape.to_vec()).unwrap()
}

fn tol<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>() -> T {
    T::epsilon().sqrt() * v::<T>(64.0)
}

fn assert_dense_eq<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>(
    a: &CausalTensor<T>,
    b: &CausalTensor<T>,
) {
    assert_eq!(a.shape(), b.shape());
    for (x, y) in a.as_slice().iter().zip(b.as_slice().iter()) {
        assert!((*x - *y).abs() <= tol::<T>(), "differ beyond tolerance");
    }
}

fn sample<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>(
    seed: f64,
) -> CausalTensorTrain<T> {
    let data: Vec<f64> = (0..12).map(|i| (i as f64) * 0.3 + seed).collect();
    CausalTensorTrain::from_dense(
        &tensor::<T>(&data, &[2, 3, 2]),
        &Truncation::<T>::by_bond(64).unwrap(),
    )
    .unwrap()
}

// Generic bounds that only compile if the markers actually engage.
fn assert_is_module<V: Module<f64>>(_: &V) {}
fn assert_is_ring<R: Ring>(_: &R) {}

fn check_additive_identity<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>() {
    let a = sample::<T>(1.0);
    let zero = CausalTensorTrain::<T>::zero();

    // a + 0 = a and 0 + a = a, for an `a` of arbitrary shape.
    assert_dense_eq(
        &(a.clone() + zero.clone()).to_dense().unwrap(),
        &a.to_dense().unwrap(),
    );
    assert_dense_eq(
        &(zero.clone() + a.clone()).to_dense().unwrap(),
        &a.to_dense().unwrap(),
    );

    // is_zero / densification of the bare identity.
    assert!(zero.is_zero());
    assert!(!a.is_zero());
    assert_eq!(zero.to_dense().unwrap().shape(), &[] as &[usize]);
    assert!(zero.to_dense().unwrap().as_slice()[0].abs() <= tol::<T>());

    // a - a is zero.
    let diff = a.clone() - a.clone();
    for x in diff.to_dense().unwrap().as_slice() {
        assert!(x.abs() <= tol::<T>());
    }
}

fn check_multiplicative_identity<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>() {
    let a = sample::<T>(0.5);
    let one = CausalTensorTrain::<T>::one();

    // a * 1 = a and 1 * a = a under the Hadamard product.
    assert_dense_eq(
        &(a.clone() * one.clone()).to_dense().unwrap(),
        &a.to_dense().unwrap(),
    );
    assert_dense_eq(
        &(one.clone() * a.clone()).to_dense().unwrap(),
        &a.to_dense().unwrap(),
    );
    assert!(one.is_one());
    assert!(!a.is_one());
    let od = one.to_dense().unwrap();
    assert_eq!(od.shape(), &[] as &[usize]);
    assert!((od.as_slice()[0] - v::<T>(1.0)).abs() <= tol::<T>());
}

fn check_operators<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>() {
    let a = sample::<T>(1.0);
    let b = sample::<T>(-2.0);

    // + matches the trait add.
    assert_dense_eq(
        &(a.clone() + b.clone()).to_dense().unwrap(),
        &a.add(&b).unwrap().to_dense().unwrap(),
    );
    // scalar Mul<T> matches scale.
    let s = v::<T>(3.0);
    assert_dense_eq(
        &(a.clone() * s).to_dense().unwrap(),
        &a.scale(s).to_dense().unwrap(),
    );
    // Hadamard Mul<Self> matches the trait.
    assert_dense_eq(
        &(a.clone() * b.clone()).to_dense().unwrap(),
        &a.hadamard(&b).unwrap().to_dense().unwrap(),
    );
    // Module::scale provided method.
    let scaled = Module::scale(&a, s);
    assert_dense_eq(&scaled.to_dense().unwrap(), &a.scale(s).to_dense().unwrap());
}

#[test]
fn test_markers_engage() {
    let a = sample::<f64>(1.0);
    assert_is_module(&a);
    assert_is_ring(&a);
}

#[test]
fn test_additive_identity_f32() {
    check_additive_identity::<f32>();
}
#[test]
fn test_additive_identity_f64() {
    check_additive_identity::<f64>();
}
#[test]
fn test_additive_identity_float106() {
    check_additive_identity::<Float106>();
}

#[test]
fn test_multiplicative_identity_f32() {
    check_multiplicative_identity::<f32>();
}
#[test]
fn test_multiplicative_identity_f64() {
    check_multiplicative_identity::<f64>();
}
#[test]
fn test_multiplicative_identity_float106() {
    check_multiplicative_identity::<Float106>();
}

#[test]
fn test_operators_f32() {
    check_operators::<f32>();
}
#[test]
fn test_operators_f64() {
    check_operators::<f64>();
}
#[test]
fn test_operators_float106() {
    check_operators::<Float106>();
}

/// Core entries of a train, for bit-exact comparison of operator results.
fn entries(t: &CausalTensorTrain<f64>) -> Vec<f64> {
    t.cores()
        .iter()
        .flat_map(|c| c.as_slice().to_vec())
        .collect()
}

/// `0` and `1` are neutral and `0` annihilates, on either side and against each other. The shared
/// physical dimensions are preserved, so the identity itself never leaks into the result.
#[test]
fn test_identities_under_every_operator() {
    let a = sample::<f64>(1.0);
    let zero = CausalTensorTrain::<f64>::zero;
    let one = CausalTensorTrain::<f64>::one;

    assert_eq!(a.clone() - zero(), a);
    assert_eq!(zero() - a.clone(), -a.clone());
    let negated: Vec<f64> = (-a.clone())
        .to_dense()
        .unwrap()
        .as_slice()
        .iter()
        .map(|x| -x)
        .collect();
    assert_eq!(negated, a.to_dense().unwrap().as_slice());

    assert!((a.clone() * zero()).is_zero());
    assert!((zero() * a.clone()).is_zero());
    assert!((zero() * one()).is_zero());
    assert!((one() * zero()).is_zero());
    assert!((one() * one()).is_one());
    assert!((-zero()).is_zero());
    assert!((zero() * 3.0).is_zero());
    assert!(!one().is_zero());
    assert!(!zero().is_one());
}

#[test]
fn test_sub_is_elementwise() {
    let (a, b) = (sample::<f64>(1.0), sample::<f64>(-2.0));
    // The two samples differ by the constant 3.
    for x in (a - b).to_dense().unwrap().as_slice() {
        assert!((x - 3.0).abs() <= 1e-12);
    }
}

#[test]
fn test_mul_assign_scales_a_train_and_keeps_the_zero() {
    let a = sample::<f64>(1.0);
    let mut b = a.clone();
    b *= -2.5;
    assert_eq!(b, a.scale(-2.5));
    assert_ne!(b, a);
    let mut z = CausalTensorTrain::<f64>::zero();
    z *= 2.0;
    assert!(z.is_zero());
}

#[test]
fn test_is_zero_requires_every_entry_to_vanish() {
    assert!(CausalTensorTrain::<f64>::zeros(&[2, 3]).is_zero());
    let mut data = vec![0.0; 6];
    data[5] = 1e-300;
    let core = CausalTensor::new(data, vec![1, 6, 1]).unwrap();
    let t = CausalTensorTrain::from_cores(vec![core]).unwrap();
    assert!(!t.is_zero());
    assert_eq!(entries(&t)[5], 1e-300);
}
