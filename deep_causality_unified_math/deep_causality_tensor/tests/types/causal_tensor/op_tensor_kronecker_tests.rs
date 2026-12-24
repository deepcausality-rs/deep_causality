/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) "2025" . The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_num_complex::Complex;
use deep_causality_tensor::{CausalTensor, CausalTensorError, Tensor};

#[test]
fn test_kronecker_pauli_x_with_identity() {
    // σx ⊗ I = [[0,0,1,0],[0,0,0,1],[1,0,0,0],[0,1,0,0]]
    let sx = CausalTensor::new(vec![0.0, 1.0, 1.0, 0.0], vec![2, 2]).unwrap();
    let id = CausalTensor::new(vec![1.0, 0.0, 0.0, 1.0], vec![2, 2]).unwrap();
    let k = sx.kronecker(&id).unwrap();
    assert_eq!(k.shape(), &[4, 4]);
    #[rustfmt::skip]
    let expected = vec![
        0.0, 0.0, 1.0, 0.0,
        0.0, 0.0, 0.0, 1.0,
        1.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
    ];
    assert_eq!(k.as_slice(), expected.as_slice());
}

#[test]
fn test_kronecker_rectangular_shapes() {
    // (1x2) ⊗ (2x1) = 2x2
    let a = CausalTensor::new(vec![2.0, 3.0], vec![1, 2]).unwrap();
    let b = CausalTensor::new(vec![5.0, 7.0], vec![2, 1]).unwrap();
    let k = a.kronecker(&b).unwrap();
    assert_eq!(k.shape(), &[2, 2]);
    // Block layout: [ 2*b | 3*b ] stacked as columns
    assert_eq!(k.as_slice(), &[10.0, 15.0, 14.0, 21.0]);
}

#[test]
fn test_kronecker_complex_entries() {
    let i = Complex::new(0.0, 1.0);
    let one = Complex::new(1.0, 0.0);
    let a = CausalTensor::new(vec![i, Complex::new(0.0, 0.0)], vec![1, 2]).unwrap();
    let b = CausalTensor::new(vec![one, i], vec![1, 2]).unwrap();
    let k = a.kronecker(&b).unwrap();
    assert_eq!(k.shape(), &[1, 4]);
    assert_eq!(k.as_slice()[0], i); // i * 1
    assert_eq!(k.as_slice()[1], Complex::new(-1.0, 0.0)); // i * i
    assert_eq!(k.as_slice()[2], Complex::new(0.0, 0.0));
    assert_eq!(k.as_slice()[3], Complex::new(0.0, 0.0));
}

#[test]
fn test_kronecker_mixed_product_identity() {
    // (A ⊗ B) · (C ⊗ D) = (A·C) ⊗ (B·D)
    let a: CausalTensor<f64> = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]).unwrap();
    let b = CausalTensor::new(vec![0.0, 1.0, 1.0, 0.0], vec![2, 2]).unwrap();
    let c = CausalTensor::new(vec![2.0, 0.0, 0.0, 2.0], vec![2, 2]).unwrap();
    let d = CausalTensor::new(vec![1.0, 1.0, 0.0, 1.0], vec![2, 2]).unwrap();

    let lhs = a
        .kronecker(&b)
        .unwrap()
        .matmul(&c.kronecker(&d).unwrap())
        .unwrap();
    let rhs = a
        .matmul(&c)
        .unwrap()
        .kronecker(&b.matmul(&d).unwrap())
        .unwrap();
    assert_eq!(lhs.shape(), rhs.shape());
    for (l, r) in lhs.as_slice().iter().zip(rhs.as_slice()) {
        assert!((l - r).abs() < 1e-12);
    }
}

#[test]
fn test_kronecker_rejects_non_matrix() {
    let a = CausalTensor::new(vec![1.0, 2.0], vec![2]).unwrap();
    let b = CausalTensor::new(vec![1.0, 0.0, 0.0, 1.0], vec![2, 2]).unwrap();
    assert_eq!(
        a.kronecker(&b).unwrap_err(),
        CausalTensorError::DimensionMismatch
    );
    assert_eq!(
        b.kronecker(&a).unwrap_err(),
        CausalTensorError::DimensionMismatch
    );
}

type C = Complex<f64>;

/// An `m × n` matrix of small integers with no symmetry.
fn integers(m: usize, n: usize, seed: i32) -> CausalTensor<f64> {
    CausalTensor::from_shape_fn(&[m, n], |x| {
        let k = seed + (x[0] * n + x[1]) as i32;
        f64::from((k * k * 5 + 3 * k) % 13 - 6)
    })
}

fn gaussian_integers(m: usize, n: usize, seed: i32) -> CausalTensor<C> {
    let (re, im) = (integers(m, n, seed), integers(m, n, seed + 31));
    let data = re.as_slice().iter().zip(im.as_slice());
    CausalTensor::new(data.map(|(&r, &i)| C::new(r, i)).collect(), vec![m, n]).unwrap()
}

/// `(A ⊗ B)(C ⊗ D) = AC ⊗ BD` with every extent distinct. The entries are small integers, so both
/// sides are exact.
#[test]
fn test_kronecker_mixed_product_rectangular() {
    let (a, b) = (integers(2, 3, 1), integers(4, 5, 7));
    let (c, d) = (integers(3, 2, 13), integers(5, 1, 17));
    let lhs = a
        .kronecker(&b)
        .unwrap()
        .matmul(&c.kronecker(&d).unwrap())
        .unwrap();
    let rhs = a
        .matmul(&c)
        .unwrap()
        .kronecker(&b.matmul(&d).unwrap())
        .unwrap();
    assert_eq!(lhs.shape(), &[8, 2]);
    assert_eq!(lhs, rhs);
}

/// `(A ⊗ B)ᴴ = Aᴴ ⊗ Bᴴ`: the order of the factors is kept.
#[test]
fn test_kronecker_commutes_with_the_dagger() {
    let (a, b) = (gaussian_integers(2, 3, 1), gaussian_integers(4, 5, 7));
    assert_eq!(
        a.kronecker(&b).unwrap().dagger().unwrap(),
        a.dagger().unwrap().kronecker(&b.dagger().unwrap()).unwrap()
    );
}

/// Block `(i, j)` of `A ⊗ B` is `A[i, j] · B`, for contiguous and strided operands: entry `(r, c)`
/// splits into the block `(r / m₂, c / n₂)` and the position `(r mod m₂, c mod n₂)` inside it.
#[test]
fn test_kronecker_block_law() {
    let (a, b) = (integers(2, 3, 1), integers(4, 5, 7));
    let (at, bt) = (
        a.permute_axes(&[1, 0]).unwrap(),
        b.permute_axes(&[1, 0]).unwrap(),
    );
    for (x, y) in [(&a, &b), (&at, &b), (&a, &bt), (&at, &bt)] {
        let (m, n) = (y.shape()[0], y.shape()[1]);
        let shape = [x.shape()[0] * m, x.shape()[1] * n];
        let expected = CausalTensor::from_shape_fn(&shape, |p| {
            x.get(&[p[0] / m, p[1] / n]).expect("block inside x")
                * y.get(&[p[0] % m, p[1] % n]).expect("position inside y")
        });
        assert_eq!(x.kronecker(y).unwrap(), expected);
    }
}

/// Any one zero extent is refused as empty.
#[test]
fn test_kronecker_rejects_each_zero_extent() {
    let full = integers(2, 3, 1);
    for shape in [[0, 3], [3, 0]] {
        let empty = CausalTensor::<f64>::new(vec![], shape.to_vec()).unwrap();
        assert_eq!(empty.kronecker(&full), Err(CausalTensorError::EmptyTensor));
        assert_eq!(full.kronecker(&empty), Err(CausalTensorError::EmptyTensor));
    }
}
