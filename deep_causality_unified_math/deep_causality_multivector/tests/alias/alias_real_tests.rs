/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_multivector::{Metric, RealMultiVector};
use deep_causality_num_complex::{Complex, Quaternion};

#[test]
fn test_real_euclidean_algrebra() {
    let e = RealMultiVector::new_euclidean(vec![1.0, 2.0], 1);
    // Metric: Euclidean(1) -> e1^2 = +1
    assert_eq!(e.metric(), Metric::Euclidean(1));
    assert_eq!(e.data(), &vec![1.0, 2.0]);
}

#[test]
fn test_real_complex_number() {
    let c = RealMultiVector::new_complex_number(1.0, 2.0);
    // Metric: NonEuclidean(1) -> e1^2 = -1
    assert_eq!(c.metric(), Metric::NonEuclidean(1));
    assert_eq!(c.data(), &vec![1.0, 2.0]);
}

#[test]
fn test_real_split_complex() {
    let sc = RealMultiVector::new_split_complex(1.0, 2.0);
    // Metric: Euclidean(1) -> e1^2 = +1
    assert_eq!(sc.metric(), Metric::Euclidean(1));
    assert_eq!(sc.data(), &vec![1.0, 2.0]);
}

#[test]
fn test_real_quaternion() {
    let q = RealMultiVector::new_quaternion(1.0, 2.0, 3.0, 4.0);
    // Metric: NonEuclidean(2) -> e1^2 = -1, e2^2 = -1
    assert_eq!(q.metric(), Metric::NonEuclidean(2));
    assert_eq!(q.data(), &vec![1.0, 2.0, 3.0, 4.0]);
}

#[test]
fn test_real_split_quaternion() {
    let q = RealMultiVector::new_split_quaternion(1.0, 2.0, 3.0, 4.0);
    // Metric: Euclidean(2) -> e1^2 = +1, e2^2 = +1
    assert_eq!(q.metric(), Metric::Euclidean(2));
    assert_eq!(q.data(), &vec![1.0, 2.0, 3.0, 4.0]);
}

#[test]
fn test_real_aps_vector() {
    let data = vec![0.0; 8];
    let aps = RealMultiVector::new_aps_vector(data.clone());
    assert_eq!(aps.metric(), Metric::Euclidean(3));
    assert_eq!(aps.data().len(), 8);
}

#[test]
fn test_real_spacetime_algebra_1_3() {
    let data = vec![0.0; 16];
    let sta = RealMultiVector::new_spacetime_algebra_1_3(data.clone());
    assert_eq!(sta.metric(), Metric::Minkowski(4));
    assert_eq!(sta.data().len(), 16);
}

#[test]
fn test_real_spacetime_algebra_3_1() {
    let data = vec![0.0; 16];
    let sta = RealMultiVector::new_spacetime_algebra_3_1(data.clone());
    assert_eq!(
        sta.metric(),
        Metric::Custom {
            dim: 4,
            neg_mask: 1,
            zero_mask: 0,
        }
    );
    assert_eq!(sta.data().len(), 16);
}

#[test]
fn test_real_cga_vector() {
    let data = vec![0.0; 32];
    let cga = RealMultiVector::new_cga_vector(data.clone());

    // Metric (+ + + + -) = Generic { p: 4, q: 1, r: 0 }
    match cga.metric() {
        Metric::Generic { p, q, r } => {
            assert_eq!(p, 4);
            assert_eq!(q, 1);
            assert_eq!(r, 0);
        }
        _ => panic!("Expected Generic metric for CGA"),
    }
    assert_eq!(cga.data().len(), 32);
}

/// Cl(0, 1) multiplies like the complex numbers.
#[test]
fn test_complex_number_product() {
    let product = RealMultiVector::new_complex_number(1.0, 2.0)
        * RealMultiVector::new_complex_number(3.0, -5.0);
    let expected = Complex::new(1.0, 2.0) * Complex::new(3.0, -5.0);
    assert_eq!(product.data(), &[expected.re, expected.im]);
}

/// Cl(1, 0): `(1 + 2j)(3 - 5j) = 3 - 10 + (6 - 5)j` with `j² = 1`.
#[test]
fn test_split_complex_product() {
    let product = RealMultiVector::new_split_complex(1.0, 2.0)
        * RealMultiVector::new_split_complex(3.0, -5.0);
    assert_eq!(product.data(), &[-7.0, 1.0]);
}

/// Cl(0, 2) multiplies like the quaternions, with `i, j, k` on `e1, e2, e12`.
#[test]
fn test_quaternion_product_is_the_hamilton_product() {
    let (p, q) = ([1.0, 2.0, 3.0, 4.0], [-5.0, 6.0, 7.0, -8.0]);
    let product = RealMultiVector::new_quaternion(p[0], p[1], p[2], p[3])
        * RealMultiVector::new_quaternion(q[0], q[1], q[2], q[3]);
    let expected =
        Quaternion::new(p[0], p[1], p[2], p[3]) * Quaternion::new(q[0], q[1], q[2], q[3]);
    assert_eq!(
        product.data(),
        &[expected.w, expected.x, expected.y, expected.z]
    );
}

/// The generators of the physics algebras square to the documented signs.
#[test]
fn test_generator_squares_of_the_physics_algebras() {
    type Constructor = fn(Vec<f64>) -> RealMultiVector;
    let algebras: [(Constructor, &[f64]); 4] = [
        (RealMultiVector::new_aps_vector, &[1.0, 1.0, 1.0]),
        (
            RealMultiVector::new_spacetime_algebra_1_3,
            &[1.0, -1.0, -1.0, -1.0],
        ),
        (
            RealMultiVector::new_spacetime_algebra_3_1,
            &[-1.0, 1.0, 1.0, 1.0],
        ),
        (RealMultiVector::new_cga_vector, &[1.0, 1.0, 1.0, 1.0, -1.0]),
    ];
    for (constructor, squares) in algebras {
        for (generator, square) in squares.iter().enumerate() {
            let mut data = vec![0.0; 1 << squares.len()];
            data[1 << generator] = 1.0;
            let e = constructor(data.clone());
            assert_eq!(e.data(), &data);
            assert_eq!(
                (&e * &e).data()[0],
                *square,
                "{:?} e{generator}",
                e.metric()
            );
        }
    }
}
