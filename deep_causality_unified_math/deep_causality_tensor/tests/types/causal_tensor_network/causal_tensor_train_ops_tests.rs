/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_algebra::{ConjugateScalar, RealField};
use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_num_complex::Complex;
use deep_causality_tensor::{
    CausalTensor, CausalTensorError, CausalTensorTrain, Tensor, TensorTrain, Truncation,
};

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

fn close<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>(a: T, b: T) {
    assert!(
        (a - b).abs() <= tol::<T>(),
        "values differ beyond tolerance"
    );
}

fn assert_dense_eq<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>(
    a: &CausalTensor<T>,
    b: &CausalTensor<T>,
) {
    assert_eq!(a.shape(), b.shape());
    for (x, y) in a.as_slice().iter().zip(b.as_slice().iter()) {
        close(*x, *y);
    }
}

fn dense_a<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>() -> CausalTensor<T> {
    let data: Vec<f64> = (0..12).map(|i| (i as f64) * 0.5 - 1.0).collect();
    tensor::<T>(&data, &[2, 3, 2])
}
fn dense_b<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>() -> CausalTensor<T> {
    let data: Vec<f64> = (0..12).map(|i| 2.0 - (i as f64) * 0.3).collect();
    tensor::<T>(&data, &[2, 3, 2])
}

fn tt<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>(
    dense: &CausalTensor<T>,
) -> CausalTensorTrain<T> {
    let full = Truncation::<T>::by_bond(4096).unwrap();
    CausalTensorTrain::from_dense(dense, &full).unwrap()
}

fn check_inner_norm<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>() {
    let (da, db) = (dense_a::<T>(), dense_b::<T>());
    let (ta, tb) = (tt(&da), tt(&db));

    // inner matches the dense dot product.
    let mut want = T::zero();
    for (x, y) in da.as_slice().iter().zip(db.as_slice().iter()) {
        want += *x * *y;
    }
    close(ta.inner(&tb).unwrap(), want);

    // norm matches the dense Frobenius norm.
    let mut sq = T::zero();
    for x in da.as_slice() {
        sq += *x * *x;
    }
    close(ta.norm().unwrap(), sq.sqrt());
}

fn check_linear<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>() {
    let (da, db) = (dense_a::<T>(), dense_b::<T>());
    let (ta, tb) = (tt(&da), tt(&db));

    // add
    let sum = ta.add(&tb).unwrap().to_dense().unwrap();
    let want = tensor_from::<T>(
        da.as_slice()
            .iter()
            .zip(db.as_slice())
            .map(|(x, y)| *x + *y)
            .collect(),
        &[2, 3, 2],
    );
    assert_dense_eq(&sum, &want);

    // scale
    let s = v::<T>(2.5);
    let scaled = ta.scale(s).to_dense().unwrap();
    let want = tensor_from::<T>(da.as_slice().iter().map(|x| *x * s).collect(), &[2, 3, 2]);
    assert_dense_eq(&scaled, &want);

    // add_scalar
    let c = v::<T>(-0.75);
    let added = ta.add_scalar(c).unwrap().to_dense().unwrap();
    let want = tensor_from::<T>(da.as_slice().iter().map(|x| *x + c).collect(), &[2, 3, 2]);
    assert_dense_eq(&added, &want);

    // hadamard
    let had = ta.hadamard(&tb).unwrap().to_dense().unwrap();
    let want = tensor_from::<T>(
        da.as_slice()
            .iter()
            .zip(db.as_slice())
            .map(|(x, y)| *x * *y)
            .collect(),
        &[2, 3, 2],
    );
    assert_dense_eq(&had, &want);
}

fn check_marginalize<T: RealField + FromPrimitive + ConjugateScalar<Real = T> + Default>() {
    let da = dense_a::<T>();
    let ta = tt(&da);

    // Sum out the middle site → compare to dense sum_axes.
    let got = ta.marginalize(&[1]).unwrap().to_dense().unwrap();
    let want = da.sum_axes(&[1]).unwrap();
    assert_dense_eq(&got, &want);

    // Sum out the first site.
    let got = ta.marginalize(&[0]).unwrap().to_dense().unwrap();
    let want = da.sum_axes(&[0]).unwrap();
    assert_dense_eq(&got, &want);

    // Sum out two sites (first and last).
    let got = ta.marginalize(&[0, 2]).unwrap().to_dense().unwrap();
    let want = da.sum_axes(&[0, 2]).unwrap();
    assert_dense_eq(&got, &want);
}

fn tensor_from<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>(
    data: Vec<T>,
    shape: &[usize],
) -> CausalTensor<T> {
    CausalTensor::new(data, shape.to_vec()).unwrap()
}

#[test]
fn test_inner_norm_f32() {
    check_inner_norm::<f32>();
}
#[test]
fn test_inner_norm_f64() {
    check_inner_norm::<f64>();
}
#[test]
fn test_inner_norm_float106() {
    check_inner_norm::<Float106>();
}

#[test]
fn test_linear_f32() {
    check_linear::<f32>();
}
#[test]
fn test_linear_f64() {
    check_linear::<f64>();
}
#[test]
fn test_linear_float106() {
    check_linear::<Float106>();
}

#[test]
fn test_marginalize_f32() {
    check_marginalize::<f32>();
}
#[test]
fn test_marginalize_f64() {
    check_marginalize::<f64>();
}
#[test]
fn test_marginalize_float106() {
    check_marginalize::<Float106>();
}

/// Fused `hadamard_rounded` must equal `hadamard(other).round(trunc)` to tolerance, at every
/// supported real precision.
fn check_hadamard_rounded_fused<T: RealField + FromPrimitive + ConjugateScalar<Real = T>>() {
    let (da, db) = (dense_a::<T>(), dense_b::<T>());
    let (ta, tb) = (tt(&da), tt(&db));
    for trunc in [
        Truncation::<T>::by_bond(4096).unwrap(),
        Truncation::<T>::by_tol(v::<T>(1e-10)).unwrap(),
    ] {
        let fused = ta
            .hadamard_rounded(&tb, &trunc)
            .unwrap()
            .to_dense()
            .unwrap();
        let build_then_round = ta
            .hadamard(&tb)
            .unwrap()
            .round(&trunc)
            .unwrap()
            .to_dense()
            .unwrap();
        assert_dense_eq(&fused, &build_then_round);
        // ...and both equal the exact elementwise product.
        let want = tensor_from::<T>(
            da.as_slice()
                .iter()
                .zip(db.as_slice())
                .map(|(x, y)| *x * *y)
                .collect(),
            &[2, 3, 2],
        );
        assert_dense_eq(&fused, &want);
    }
}
#[test]
fn test_hadamard_rounded_fused_f64() {
    check_hadamard_rounded_fused::<f64>();
}
#[test]
fn test_hadamard_rounded_fused_float106() {
    check_hadamard_rounded_fused::<Float106>();
}

#[test]
fn test_shape_mismatch_errors() {
    let a = tt(&dense_a::<f64>());
    let other = CausalTensorTrain::from_dense(
        &tensor::<f64>(&[1.0, 2.0, 3.0, 4.0], &[2, 2]),
        &Truncation::<f64>::by_bond(8).unwrap(),
    )
    .unwrap();
    assert!(matches!(
        a.inner(&other),
        Err(CausalTensorError::ShapeMismatch)
    ));
    assert!(matches!(
        a.add(&other),
        Err(CausalTensorError::ShapeMismatch)
    ));
    assert!(matches!(
        a.hadamard(&other),
        Err(CausalTensorError::ShapeMismatch)
    ));
    // marginalize errors.
    assert!(matches!(
        a.marginalize(&[9]),
        Err(CausalTensorError::IndexOutOfBounds)
    ));
    assert!(matches!(
        a.marginalize(&[0, 1, 2]),
        Err(CausalTensorError::InvalidParameter(_))
    ));
}

/// A two-site train of bond two over physical dimension one: `x = a₀·b₀ + a₁·b₁`.
fn dot_train(a: [f64; 2], b: [f64; 2]) -> CausalTensorTrain<f64> {
    CausalTensorTrain::from_cores(vec![
        CausalTensor::new(a.to_vec(), vec![1, 1, 2]).unwrap(),
        CausalTensor::new(b.to_vec(), vec![2, 1, 1]).unwrap(),
    ])
    .unwrap()
}

/// The norm of a one-element train is the modulus of `a·b`, also where the largest entries of the
/// two cores do not meet in a product, and their product or its square leaves the type.
#[test]
fn test_norm_where_the_core_maxima_do_not_meet() {
    for (a, b, want) in [
        ([1e300, 1.0], [1e-300, 1e300], 1e300),
        ([1.0, -1e300], [1e300, 1e-300], 1e300),
        ([1e100, 1e-120], [0.0, 1e100], 1e-20),
        ([1e200, 0.0], [1e-100, 1e200], 1e100),
        ([3e170, 1e10], [0.0, 3e170], 3e180),
    ] {
        let got = dot_train(a, b).norm().unwrap();
        assert!((got / want - 1.0).abs() < 1e-14, "{a:?}·{b:?}: {got:e}");
    }
    // Two products of 1e600 that cancel.
    assert_eq!(
        dot_train([1e300, 1e300], [1e300, -1e300]).norm().unwrap(),
        0.0
    );
}

/// Bond vectors far apart in size: a small one that the next core multiplies by a large entry, or
/// that alone enters the train, is in the norm. `a·b` is a value of the type in every case.
fn check_norm_of_bond_vectors_far_apart<T>(big: f64)
where
    T: RealField + FromPrimitive + ConjugateScalar<Real = T>,
{
    let small = 1.0 / big;
    let core = |data: &[f64], l: usize, r: usize| tensor::<T>(data, &[l, 1, r]);
    let up = core(&[big, 0.0, 0.0, small], 2, 2);
    let down = core(&[small, 0.0, 0.0, big], 2, 2);
    for (cores, want) in [
        // `1·0 + small·2`: every square of the represented value underflows.
        (
            vec![core(&[1.0, small], 1, 2), core(&[0.0, 2.0], 2, 1)],
            2.0 * small,
        ),
        // `big·0 + small·big`.
        (
            vec![core(&[big, small], 1, 2), core(&[0.0, big], 2, 1)],
            1.0,
        ),
        // `1·1 + small·big`: only the second term leaves the range of the square.
        (
            vec![core(&[1.0, small], 1, 2), core(&[1.0, big], 2, 1)],
            2.0,
        ),
        // `small·small·big·big` beside `big·big·small·0`, with ratios up to `big⁴` between the two.
        (
            vec![core(&[big, small], 1, 2), up, down, core(&[0.0, big], 2, 1)],
            1.0,
        ),
    ] {
        let got = CausalTensorTrain::from_cores(cores)
            .unwrap()
            .norm()
            .unwrap();
        let error = (got / v::<T>(want) - T::one()).abs();
        assert!(error <= T::epsilon() * v::<T>(2.0), "{want:e} at {big:e}");
    }
}

#[test]
fn test_norm_of_bond_vectors_far_apart() {
    check_norm_of_bond_vectors_far_apart::<BFloat16>(2f64.powi(100));
    check_norm_of_bond_vectors_far_apart::<f32>(2f64.powi(100));
    check_norm_of_bond_vectors_far_apart::<f64>(2f64.powi(660));
    check_norm_of_bond_vectors_far_apart::<Float106>(2f64.powi(660));
}

/// The square `1e-44` of the norm is subnormal in `f32` and holds one digit.
#[test]
fn test_norm_whose_square_is_subnormal() {
    let core = |data: Vec<f32>, l, r| CausalTensor::new(data, vec![l, 1, r]).unwrap();
    let train = CausalTensorTrain::from_cores(vec![
        core(vec![1.0, 1e-22], 1, 2),
        core(vec![0.0, 1.0], 2, 1),
    ])
    .unwrap();
    assert!((train.norm().unwrap() / 1e-22 - 1.0).abs() < 1e-6);
}

/// The moduli of a complex train: `|(3 + 4i)·1e-200 · 2i| = 1e-199`.
#[test]
fn test_norm_of_complex_bond_vectors_far_apart() {
    let core = |data: [(f64, f64); 2], l, r| {
        let data = data.map(|(re, im)| Complex::new(re, im)).to_vec();
        CausalTensor::new(data, vec![l, 1, r]).unwrap()
    };
    let train = CausalTensorTrain::from_cores(vec![
        core([(0.0, 1.0), (3e-200, 4e-200)], 1, 2),
        core([(0.0, 0.0), (0.0, 2.0)], 2, 1),
    ])
    .unwrap();
    let norm = train.norm().unwrap();
    assert_eq!(norm.im, 0.0);
    assert!((norm.re / 1e-199 - 1.0).abs() < 1e-14, "{norm:?}");
}

/// A power of two on the train moves only the exponent of the norm, and a train minus itself is
/// zero, also where the square of the norm is not representable.
#[test]
fn test_norm_has_the_same_bits_at_every_power_of_two() {
    let t = tt(&dense_a::<f64>());
    let norm = t.norm().unwrap();
    for k in [-900, -600, -60, 600, 900] {
        let s = 2f64.powi(k);
        let scaled = t.scale(s);
        assert_eq!(scaled.norm().unwrap(), norm * s, "2^{k}");
        let zero = scaled.add(&t.scale(-s)).unwrap();
        assert_eq!(zero.norm().unwrap(), 0.0, "2^{k}");
    }
}

/// Every entry of the train of `d` cores of ones with bond 4 is `4^(d−1)`, so the norm over `2^d`
/// entries is `2^(2(d−1) + d/2)`. Its square leaves `f32` from `d = 28`, and the norm of a core does
/// not.
#[test]
fn test_norm_of_a_long_train_whose_square_overflows() {
    for d in [26usize, 28, 40, 50] {
        let cores = (0..d)
            .map(|k| {
                let (l, r) = (if k == 0 { 1 } else { 4 }, if k == d - 1 { 1 } else { 4 });
                CausalTensor::new(vec![1f32; l * 2 * r], vec![l, 2, r]).unwrap()
            })
            .collect();
        let norm = CausalTensorTrain::from_cores(cores)
            .unwrap()
            .norm()
            .unwrap();
        assert_eq!(norm, 2f32.powi((2 * (d - 1) + d / 2) as i32), "{d} cores");
    }
}

/// The scales of the cores multiply to a finite norm in any order of the sites.
#[test]
fn test_norm_of_scales_whose_partial_products_leave_the_type() {
    for scales in [
        [1e300, 1e300, 1e-300],
        [1e-300, 1e300, 1e300],
        [1e-200, 1e-200, 1e300],
        [1e300, 1e-200, 1e-200],
    ] {
        let cores =
            scales.map(|s| CausalTensor::new(vec![3.0 * s, 4.0 * s], vec![1, 2, 1]).unwrap());
        let got = CausalTensorTrain::from_cores(cores.to_vec())
            .unwrap()
            .norm()
            .unwrap();
        let want = 125.0 * 10f64.powi(if scales.contains(&1e-300) { 300 } else { -100 });
        assert!((got / want - 1.0).abs() < 1e-14, "{scales:?}: {got:e}");
    }
}

/// A non-finite entry reaches the norm.
#[test]
fn test_norm_of_a_train_with_a_non_finite_entry() {
    let core = |x: f64, y: f64| CausalTensor::new(vec![x, y], vec![1, 2, 1]).unwrap();
    let norm = |a, b| {
        CausalTensorTrain::from_cores(vec![a, b])
            .unwrap()
            .norm()
            .unwrap()
    };
    for finite in [core(1.0, 2.0), core(1e-200, 1e-200)] {
        for inf in [f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(norm(core(inf, 1.0), finite.clone()), f64::INFINITY);
            assert_eq!(norm(finite.clone(), core(1.0, inf)), f64::INFINITY);
        }
        assert!(norm(core(f64::NAN, f64::NAN), finite.clone()).is_nan());
        assert!(norm(finite.clone(), core(1.0, f64::NAN)).is_nan());
    }
    // A zero core makes the train zero.
    assert_eq!(norm(core(f64::INFINITY, 1.0), core(0.0, 0.0)), 0.0);
}
