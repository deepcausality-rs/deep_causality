/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_tensor::{CausalTensor, Tensor};
use deep_causality_topology::DifferentialForm;

#[test]
fn test_constant_form() {
    let form: DifferentialForm<f64> = DifferentialForm::constant(0, 4, 1.0);
    assert_eq!(form.degree(), 0);
    assert_eq!(form.dim(), 4);
    assert_eq!(form.coefficients().as_slice(), &[1.0]);
    assert!(form.is_scalar());
    assert!(!form.is_covector());
}

#[test]
fn test_from_coefficients() {
    let form = DifferentialForm::from_coefficients(1, 3, vec![1.0, 2.0, 3.0]);
    assert_eq!(form.degree(), 1);
    assert_eq!(form.coefficients().as_slice(), &[1.0, 2.0, 3.0]);
    assert!(form.is_covector());
}

#[test]
fn test_form_add() {
    let a = DifferentialForm::from_coefficients(1, 2, vec![1.0, 2.0]);
    let b = DifferentialForm::from_coefficients(1, 2, vec![3.0, 4.0]);
    let c = a.add(&b);
    assert_eq!(c.coefficients().as_slice(), &[4.0, 6.0]);
}

#[test]
fn test_form_scale() {
    let a = DifferentialForm::from_coefficients(1, 2, vec![1.0, 2.0]);
    let b = a.scale(2.0);
    assert_eq!(b.coefficients().as_slice(), &[2.0, 4.0]);
}

#[test]
fn test_zero_form() {
    let form: DifferentialForm<f64> = DifferentialForm::zero(2, 3); // 3D 2-form
    // Dim 3, degree 2 -> C(3,2) = 3 components
    assert_eq!(form.num_components(), 3);
    assert_eq!(form.degree(), 2);
    assert_eq!(form.dim(), 3);
    assert_eq!(form.coefficients().as_slice(), &[0.0; 3]);
    assert!(!form.is_scalar());
    assert!(!form.is_covector());
}

#[test]
fn test_map() {
    let a = DifferentialForm::from_coefficients(1, 1, vec![1.0, 2.0]);
    let b = a.map(|x| x * 2.0);
    assert_eq!(b.coefficients().as_slice(), &[2.0, 4.0]);
}

#[test]
fn test_from_tensor() {
    // Test the unconstrained constructor
    let tensor = CausalTensor::from_vec(vec![1, 2, 3], &[3]);
    let form = DifferentialForm::from_tensor(1, 3, tensor);
    assert_eq!(form.coefficients().as_slice(), &[1, 2, 3]);
}

// =============================================================================
// Constructor coverage
// =============================================================================

#[test]
fn test_from_generator() {
    let form: DifferentialForm<f64> = DifferentialForm::from_generator(1, 3, |i| (i + 1) as f64);
    // 1-form in 3D has 3 components
    assert_eq!(form.num_components(), 3);
    assert_eq!(form.coefficients().as_slice(), &[1.0, 2.0, 3.0]);
}

#[test]
fn the_stored_coefficients_are_the_independent_components() {
    for dim in 0..5 {
        for degree in 0..8 {
            for form in [
                DifferentialForm::<f64>::zero(degree, dim),
                DifferentialForm::constant(degree, dim, 2.5),
                DifferentialForm::from_generator(degree, dim, |i| i as f64),
            ] {
                let what = format!("degree {degree} in dimension {dim}");
                assert_eq!(form.coefficients().len(), form.num_components(), "{what}");
                assert_eq!(form.get(0).is_none(), degree > dim, "{what}");
            }
        }
    }

    // The space above the top degree holds the zero form only, and it is closed under addition.
    let above: DifferentialForm<f64> = DifferentialForm::constant(4, 3, 2.5);
    assert_eq!(above, DifferentialForm::zero(4, 3));
    assert_eq!(above.add(&above), above);
}

// =============================================================================
// Getter coverage
// =============================================================================

#[test]
fn test_is_top_form() {
    let not_top: DifferentialForm<f64> = DifferentialForm::constant(1, 3, 1.0);
    assert!(!not_top.is_top_form(), "1-form in 3D is not top form");

    let top: DifferentialForm<f64> = DifferentialForm::constant(3, 3, 1.0);
    assert!(top.is_top_form(), "3-form in 3D is top form");
}

/// `C(n, k)` satisfies Pascal's rule and has the row sum `2ⁿ`, and every constructor that sizes
/// itself stores that many coefficients.
#[test]
fn test_num_components_is_the_binomial_coefficient() {
    let count = |k: usize, n: usize| DifferentialForm::<f64>::constant(k, n, 1.0).num_components();
    assert_eq!(count(2, 4), 6);
    assert_eq!(count(3, 7), 35);
    for n in 0..12 {
        assert_eq!((0..=n).map(|k| count(k, n)).sum::<usize>(), 1 << n);
        for k in 0..=n {
            if k > 0 && n > 0 {
                assert_eq!(count(k, n), count(k - 1, n - 1) + count(k, n - 1));
            }
            let expected = count(k, n);
            let zero: DifferentialForm<f64> = DifferentialForm::zero(k, n);
            let constant = DifferentialForm::constant(k, n, 2.5);
            let generated = DifferentialForm::from_generator(k, n, |i| i);
            assert_eq!(zero.coefficients().as_slice(), vec![0.0; expected]);
            assert_eq!(constant.coefficients().as_slice(), vec![2.5; expected]);
            assert_eq!(
                generated.coefficients().as_slice(),
                (0..expected).collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn test_get_valid_index() {
    let form = DifferentialForm::from_coefficients(1, 3, vec![10.0, 20.0, 30.0]);

    assert_eq!(form.get(0), Some(&10.0));
    assert_eq!(form.get(1), Some(&20.0));
    assert_eq!(form.get(2), Some(&30.0));
}

#[test]
fn test_get_out_of_bounds() {
    let form = DifferentialForm::from_coefficients(1, 2, vec![1.0, 2.0]);

    assert_eq!(form.get(5), None, "Out of bounds should return None");
}

// =============================================================================
// Operation edge cases
// =============================================================================

#[test]
fn test_map_type_conversion() {
    let float_form = DifferentialForm::from_coefficients(1, 2, vec![1.0, 2.0]);

    // Map to integers (rounded)
    let int_form: DifferentialForm<i32> = float_form.map(|x| *x as i32);

    assert_eq!(int_form.coefficients().as_slice(), &[1, 2]);
}

#[test]
#[should_panic(expected = "Form degrees must match")]
fn test_add_mismatched_degree() {
    let a = DifferentialForm::from_coefficients(0, 2, vec![1.0]);
    let b = DifferentialForm::from_coefficients(1, 2, vec![1.0, 2.0]);

    let _ = a.add(&b); // Should panic
}

#[test]
#[should_panic(expected = "Form dimensions must match")]
fn test_add_mismatched_dim() {
    let a = DifferentialForm::from_coefficients(1, 2, vec![1.0, 2.0]);
    let b = DifferentialForm::from_coefficients(1, 3, vec![1.0, 2.0, 3.0]);

    let _ = a.add(&b); // Should panic
}

#[test]
fn test_scale_zero() {
    let form = DifferentialForm::from_coefficients(1, 2, vec![5.0, 10.0]);
    let scaled = form.scale(0.0);

    assert!(scaled.coefficients().as_slice().iter().all(|&x| x == 0.0));
}

/// A smooth 2-form in two dimensions stored as an antisymmetric matrix.
fn matrix_form(value: f64) -> DifferentialForm<f64> {
    DifferentialForm::from_tensor(
        2,
        2,
        CausalTensor::from_vec(vec![0.0, value, -value, 0.0], &[2, 2]),
    )
}

/// The pointwise operations keep the coefficient layout, so `ω + ω = 2ω` compares equal as forms.
#[test]
fn test_operations_keep_the_coefficient_shape() {
    let sum = matrix_form(1.5).add(&matrix_form(0.5));
    assert_eq!(sum, matrix_form(2.0));
    assert_eq!(matrix_form(1.5).scale(-2.0), matrix_form(-3.0));
    assert_eq!(matrix_form(1.5).map(|x| x * 2.0), matrix_form(3.0));
    let form = matrix_form(1.5);
    assert_eq!(form.add(&form), form.scale(2.0));
}

#[test]
#[should_panic(expected = "Form coefficient shapes must match")]
fn test_add_mismatched_coefficient_count() {
    let a = DifferentialForm::from_coefficients(1, 3, vec![1.0, 2.0, 3.0]);
    let b = DifferentialForm::from_coefficients(1, 3, vec![1.0, 2.0]);
    let _ = a.add(&b);
}

/// A discrete form over a grade without cells carries no coefficients.
#[test]
fn test_from_coefficients_without_values() {
    let form = DifferentialForm::<f64>::from_coefficients(3, 2, vec![]);
    assert!(form.coefficients().is_empty());
    assert_eq!(form.degree(), 3);
    assert_eq!(form.dim(), 2);
    assert_eq!(form.get(0), None);
}

/// Permuting the axes of the coefficient matrix transposes the form's coefficients.
#[test]
fn test_permuted_coefficients_are_read_in_the_order_of_their_shape() {
    let matrix = CausalTensor::from_vec(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], &[2, 3]);
    let transposed = matrix.permute_axes(&[1, 0]).unwrap();
    let form = DifferentialForm::from_tensor(2, 3, transposed);

    assert_eq!(form.get(1), Some(&4.0));
    let doubled = CausalTensor::from_vec(vec![2.0, 8.0, 4.0, 10.0, 6.0, 12.0], &[3, 2]);
    assert_eq!(form.map(|x| x * 2.0).coefficients(), &doubled);
    assert_eq!(form.scale(2.0).coefficients(), &doubled);
    assert_eq!(form.add(&form).coefficients(), &doubled);
}

/// `C(64, 63) = C(64, 1) = 64`, while the products on the way up to 63 factors pass `C(64, 32)`
/// and exceed 64 bits.
#[test]
fn test_num_components_uses_the_shorter_product() {
    let form = DifferentialForm::constant(63, 64, 1.0);
    assert_eq!(form.num_components(), 64);
    assert_eq!(form.coefficients().len(), 64);
}
