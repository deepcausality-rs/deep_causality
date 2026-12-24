/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) "2025" . The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_num_complex::Quaternion;
use deep_causality_tensor::{CausalTensor, CausalTensorError, Tensor};

// --- group.rs: zero / add / sub / neg ---

#[test]
fn test_group_zero() {
    let z = CausalTensor::<f64>::zero(&[2, 3]);
    assert_eq!(z.shape(), &[2, 3]);
    assert_eq!(z.as_slice(), &[0.0; 6]);
}

#[test]
fn test_group_zero_scalar() {
    let z = CausalTensor::<f64>::zero(&[]);
    assert_eq!(z.shape(), &[] as &[usize]);
    assert_eq!(z.as_slice(), &[0.0]);
}

#[test]
fn test_group_add() {
    let a = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]).unwrap();
    let b = CausalTensor::new(vec![10.0, 20.0, 30.0, 40.0], vec![2, 2]).unwrap();
    let c = a.add(&b);
    assert_eq!(c.shape(), &[2, 2]);
    assert_eq!(c.as_slice(), &[11.0, 22.0, 33.0, 44.0]);
}

#[test]
#[should_panic(expected = "Shape mismatch in addition")]
fn test_group_add_shape_mismatch_panics() {
    let a = CausalTensor::new(vec![1.0, 2.0], vec![2]).unwrap();
    let b = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let _ = a.add(&b);
}

#[test]
fn test_group_sub() {
    let a = CausalTensor::new(vec![10.0, 20.0, 30.0, 40.0], vec![2, 2]).unwrap();
    let b = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]).unwrap();
    let c = a.sub(&b);
    assert_eq!(c.as_slice(), &[9.0, 18.0, 27.0, 36.0]);
}

#[test]
#[should_panic(expected = "Shape mismatch in subtraction")]
fn test_group_sub_shape_mismatch_panics() {
    let a = CausalTensor::new(vec![1.0, 2.0], vec![2]).unwrap();
    let b = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let _ = a.sub(&b);
}

#[test]
fn test_group_neg() {
    let a = CausalTensor::new(vec![1.0, -2.0, 3.0], vec![3]).unwrap();
    let n = a.neg();
    assert_eq!(n.as_slice(), &[-1.0, 2.0, -3.0]);
    assert_eq!(n.shape(), &[3]);
}

// --- module.rs: scale ---

#[test]
fn test_module_scale_f64() {
    let a = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]).unwrap();
    let scaled = a.scale(2.0_f64);
    assert_eq!(scaled.as_slice(), &[2.0, 4.0, 6.0, 8.0]);
    assert_eq!(scaled.shape(), &[2, 2]);
}

// --- ring.rs: mul / one / ones / identity ---

#[test]
fn test_ring_mul() {
    let a = CausalTensor::new(vec![1.0, 2.0, 3.0, 4.0], vec![2, 2]).unwrap();
    let b = CausalTensor::new(vec![5.0, 6.0, 7.0, 8.0], vec![2, 2]).unwrap();
    let c = a.mul(&b);
    assert_eq!(c.as_slice(), &[5.0, 12.0, 21.0, 32.0]);
    assert_eq!(c.shape(), &[2, 2]);
}

#[test]
#[should_panic(expected = "Shape mismatch in multiplication")]
fn test_ring_mul_shape_mismatch_panics() {
    let a = CausalTensor::new(vec![1.0, 2.0], vec![2]).unwrap();
    let b = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let _ = a.mul(&b);
}

#[test]
fn test_ring_one() {
    let o = CausalTensor::<f64>::one(&[2, 2]);
    assert_eq!(o.shape(), &[2, 2]);
    assert_eq!(o.as_slice(), &[1.0; 4]);
}

#[test]
fn test_ring_ones_alias() {
    let o = CausalTensor::<f64>::ones(&[3]);
    assert_eq!(o.shape(), &[3]);
    assert_eq!(o.as_slice(), &[1.0, 1.0, 1.0]);
}

#[test]
fn test_ring_identity_success() {
    let id = CausalTensor::<f64>::identity(&[3, 3]).unwrap();
    assert_eq!(id.shape(), &[3, 3]);
    assert_eq!(
        id.as_slice(),
        &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]
    );
}

#[test]
fn test_ring_identity_not_2d() {
    let err = CausalTensor::<f64>::identity(&[3]).unwrap_err();
    assert_eq!(err, CausalTensorError::DimensionMismatch);

    let err3 = CausalTensor::<f64>::identity(&[2, 2, 2]).unwrap_err();
    assert_eq!(err3, CausalTensorError::DimensionMismatch);
}

#[test]
fn test_ring_identity_not_square() {
    let err = CausalTensor::<f64>::identity(&[2, 3]).unwrap_err();
    assert_eq!(err, CausalTensorError::ShapeMismatch);
}

// --- Blanket-implemented marker traits (AbelianGroup / Ring via deep_causality_algebra) ---

#[test]
fn test_blanket_add_group_adds_element_wise() {
    use deep_causality_algebra::AddGroup;
    // Exercises the blanket AddGroup impl: Zero + Add + Sub + Neg.
    let a = CausalTensor::new(vec![1.0, 2.0], vec![2]).unwrap();
    let b = CausalTensor::new(vec![3.0, 4.0], vec![2]).unwrap();
    fn use_add_group<G: AddGroup + Clone>(x: &G, y: &G) -> G {
        x.clone() + y.clone()
    }
    let c = use_add_group(&a, &b);
    assert_eq!(c.as_slice(), &[4.0, 6.0]);
}

#[test]
fn commutativity_is_conditional_on_the_element_type() {
    // Multiplication is element-wise, so the tensor commutes exactly when its elements do. The
    // marker is therefore bounded on `T` rather than asserted flatly: a tensor of quaternions
    // must not inherit a law its elements do not have.
    fn assert_commutative<
        T: deep_causality_algebra::Commutative<deep_causality_algebra::Multiplicative>,
    >() {
    }
    fn assert_commutative_ring<T: deep_causality_algebra::CommutativeRing>() {}

    assert_commutative::<CausalTensor<f64>>();
    assert_commutative::<CausalTensor<i64>>();
    // ...and with it the rung the marker unlocks, matching `CausalTensorTrain`.
    assert_commutative_ring::<CausalTensor<f64>>();

    // `assert_commutative::<CausalTensor<Quaternion<f64>>>()` does NOT compile, because
    // `Quaternion<T>` carries no `Commutative` impl.
}

#[test]
fn element_wise_product_actually_commutes() {
    // The law itself, not just the marker.
    let a = CausalTensor::new(vec![1.0_f64, 2.0, 3.0, 4.0], vec![2, 2]).unwrap();
    let b = CausalTensor::new(vec![5.0_f64, 6.0, 7.0, 8.0], vec![2, 2]).unwrap();
    assert_eq!(a.mul(&b), b.mul(&a));
}

#[test]
fn quaternion_products_keep_the_operand_order() {
    // i*j = k and j*i = -k.
    let i = Quaternion::new(0.0_f64, 1.0, 0.0, 0.0);
    let j = Quaternion::new(0.0_f64, 0.0, 1.0, 0.0);
    let k = Quaternion::new(0.0_f64, 0.0, 0.0, 1.0);
    let a = CausalTensor::new(vec![i, j], vec![2]).unwrap();
    let b = CausalTensor::new(vec![j, i], vec![2]).unwrap();
    assert_eq!(a.mul(&b).as_slice(), &[k, -k]);
    assert_eq!(b.mul(&a).as_slice(), &[-k, k]);
}

#[test]
fn the_group_and_ring_laws_hold_element_wise() {
    let a = CausalTensor::new(vec![3_i64, -5, 7, 11, 0, -2], vec![2, 3]).unwrap();
    let b = CausalTensor::new(vec![1_i64, 4, -9, 6, 8, 5], vec![2, 3]).unwrap();
    let c = CausalTensor::new(vec![-7_i64, 2, 3, -1, 10, 4], vec![2, 3]).unwrap();
    let zero = CausalTensor::<i64>::zero(&[2, 3]);
    let one = CausalTensor::<i64>::one(&[2, 3]);

    assert_eq!(a.add(&zero), a);
    assert_eq!(a.add(&a.neg()), zero);
    assert_eq!(a.sub(&b), a.add(&b.neg()));
    assert_eq!(a.sub(&b), b.sub(&a).neg());
    assert_eq!(a.mul(&one), a);
    assert_eq!(a.mul(&zero), zero);
    assert_eq!(a.mul(&b.add(&c)), a.mul(&b).add(&a.mul(&c)));
    assert_eq!(a.scale(3), a.add(&a).add(&a));
}

#[test]
fn identity_is_neutral_for_the_matrix_product() {
    let a = CausalTensor::new(vec![1_i64, 2, 3, 4, 5, 6], vec![2, 3]).unwrap();
    let left = CausalTensor::<i64>::identity(&[2, 2]).unwrap();
    let right = CausalTensor::<i64>::identity(&[3, 3]).unwrap();
    assert_eq!(left.matmul(&a).unwrap(), a);
    assert_eq!(a.matmul(&right).unwrap(), a);
}

#[test]
fn inherent_operations_read_a_permuted_operand_by_index() {
    // p is [[1, 2, 3], [4, 5, 6]] transposed, so [[1, 4], [2, 5], [3, 6]].
    let p = CausalTensor::new(vec![1_i64, 2, 3, 4, 5, 6], vec![2, 3])
        .unwrap()
        .permute_axes(&[1, 0])
        .unwrap();
    let t = CausalTensor::new(vec![10_i64, 20, 30, 40, 50, 60], vec![3, 2]).unwrap();
    let expected = |data: Vec<i64>| CausalTensor::new(data, vec![3, 2]).unwrap();

    assert_eq!(p.add(&t), expected(vec![11, 24, 32, 45, 53, 66]));
    assert_eq!(t.add(&p), expected(vec![11, 24, 32, 45, 53, 66]));
    assert_eq!(p.sub(&t), expected(vec![-9, -16, -28, -35, -47, -54]));
    assert_eq!(t.sub(&p), expected(vec![9, 16, 28, 35, 47, 54]));
    assert_eq!(p.mul(&t), expected(vec![10, 80, 60, 200, 150, 360]));
    assert_eq!(t.mul(&p), expected(vec![10, 80, 60, 200, 150, 360]));
    assert_eq!(p.neg(), expected(vec![-1, -4, -2, -5, -3, -6]));
    assert_eq!(p.scale(7), expected(vec![7, 28, 14, 35, 21, 42]));
}

#[test]
#[should_panic(expected = "the element count of the shape overflows usize")]
fn zero_panics_when_the_element_count_overflows() {
    let _ = CausalTensor::<f64>::zero(&[usize::MAX, 2]);
}

#[test]
#[should_panic(expected = "the element count of the shape overflows usize")]
fn one_panics_when_the_element_count_overflows() {
    let _ = CausalTensor::<f64>::one(&[usize::MAX, 2]);
}
