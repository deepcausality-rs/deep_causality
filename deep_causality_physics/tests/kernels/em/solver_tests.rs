/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_multivector::{CausalMultiVector, Metric};
use deep_causality_physics::{MaxwellSolver, PhysicsError, PhysicsErrorEnum};

// ============================================================================
// Field Calculation Tests
// ============================================================================

#[test]
fn test_field_calculation_success() {
    let metric = Metric::Minkowski(4);

    // d = d/dx (e1) -> Index 2 (1<<1)
    let mut d_data = vec![0.0; 16];
    d_data[2] = 1.0;
    let d = CausalMultiVector::new(d_data, metric).unwrap();

    // A = A_y (e2) -> Index 4 (1<<2)
    let mut a_data = vec![0.0; 16];
    a_data[4] = 1.0;
    let a = CausalMultiVector::new(a_data, metric).unwrap();

    // F = d ^ A = e1 ^ e2 = e12
    let f = MaxwellSolver::calculate_field_tensor::<f64>(&d, &a).unwrap();

    for (blade, v) in f.data().iter().enumerate() {
        let want = if blade == 6 { 1.0 } else { 0.0 };
        assert_eq!(*v, want, "blade {blade}");
    }

    // The wedge is antisymmetric: A ^ d = -(d ^ A).
    let reversed = MaxwellSolver::calculate_field_tensor::<f64>(&a, &d).unwrap();
    assert_eq!(reversed.data()[6], -1.0);
}

#[test]
fn test_field_calculation_metric_mismatch() {
    let d = CausalMultiVector::new(vec![0.0; 16], Metric::Minkowski(4)).unwrap();
    let a = CausalMultiVector::new(vec![0.0; 8], Metric::Euclidean(3)).unwrap();

    let result = MaxwellSolver::calculate_field_tensor::<f64>(&d, &a);
    match result {
        Err(e) => match e.0 {
            PhysicsErrorEnum::DimensionMismatch(_) => {}
            _ => panic!("Expected DimensionMismatch, got {:?}", e),
        },
        Ok(_) => panic!("Should fail on metric mismatch"),
    }
}

#[test]
fn test_field_calculation_non_finite_input() {
    let metric = Metric::Minkowski(4);
    let mut d_data = vec![0.0; 16];
    d_data[2] = f64::INFINITY; // Infinite derivative
    let d = CausalMultiVector::new(d_data, metric).unwrap();

    let mut a_data = vec![0.0; 16];
    a_data[4] = 1.0; // Finite potential
    let a = CausalMultiVector::new(a_data, metric).unwrap();

    // If input is infinite, geometric product will be infinite/NaN
    let result = MaxwellSolver::calculate_field_tensor::<f64>(&d, &a);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

// ============================================================================
// Potential Divergence Tests
// ============================================================================

#[test]
fn test_potential_divergence_success_zero() {
    let metric = Metric::Euclidean(3);
    // Orthogonal: d = e1, A = e2 -> d.A = 0
    let mut d_data = vec![0.0; 8];
    d_data[1] = 1.0; // e1
    let d = CausalMultiVector::new(d_data, metric).unwrap();

    let mut a_data = vec![0.0; 8];
    a_data[2] = 1.0; // e2
    let a = CausalMultiVector::new(a_data, metric).unwrap();

    let div = MaxwellSolver::calculate_potential_divergence::<f64>(&d, &a).unwrap();
    assert_eq!(div, 0.0);
}

#[test]
fn test_potential_divergence_non_zero() {
    let metric = Metric::Euclidean(3);
    // Parallel: d = e1, A = e1 -> d.A = 1
    let mut d_data = vec![0.0; 8];
    d_data[1] = 1.0;
    let d = CausalMultiVector::new(d_data, metric).unwrap();

    let mut a_data = vec![0.0; 8];
    a_data[1] = 1.0;
    let a = CausalMultiVector::new(a_data, metric).unwrap();

    let div = MaxwellSolver::calculate_potential_divergence::<f64>(&d, &a).unwrap();
    assert!((div - 1.0).abs() < 1e-9);
}

#[test]
fn test_potential_divergence_non_finite_scalar_result() {
    // Both inputs are *pure grade-1* (only e1 populated), so they pass the
    // pure-grade validation, but their inner product e1·e1 = MAX*MAX overflows
    // to +inf, tripping the non-finite scalar guard at solver.rs:63-66.
    let metric = Metric::Euclidean(3);
    let mut d_data = vec![0.0; 8];
    d_data[1] = f64::MAX; // e1 only -> pure grade 1
    let d = CausalMultiVector::new(d_data, metric).unwrap();

    let mut a_data = vec![0.0; 8];
    a_data[1] = f64::MAX; // e1 only -> pure grade 1
    let a = CausalMultiVector::new(a_data, metric).unwrap();

    match MaxwellSolver::calculate_potential_divergence::<f64>(&d, &a) {
        Err(e) => match e.0 {
            PhysicsErrorEnum::NumericalInstability(_) => {}
            _ => panic!("Expected NumericalInstability, got {:?}", e),
        },
        Ok(v) => panic!("Expected non-finite divergence error, got {}", v),
    }
}

#[test]
fn test_potential_divergence_metric_mismatch() {
    let d = CausalMultiVector::new(vec![0.0; 16], Metric::Minkowski(4)).unwrap();
    let a = CausalMultiVector::new(vec![0.0; 8], Metric::Euclidean(3)).unwrap();
    assert!(
        matches!(
            MaxwellSolver::calculate_potential_divergence::<f64>(&d, &a)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_potential_divergence_non_finite() {
    let metric = Metric::Minkowski(4);
    let mut d_data = vec![0.0; 16];
    d_data[0] = f64::NAN;
    let d = CausalMultiVector::new(d_data, metric).unwrap();
    let a = CausalMultiVector::new(vec![1.0; 16], metric).unwrap();

    match MaxwellSolver::calculate_potential_divergence::<f64>(&d, &a) {
        Err(e) => match e.0 {
            // Either grade validation catches it as non-pure-vector or finiteness check catches NaN
            PhysicsErrorEnum::NumericalInstability(_)
            | PhysicsErrorEnum::PhysicalInvariantBroken(_) => {}
            _ => panic!(
                "Expected NumericalInstability or PhysicalInvariantBroken, got {:?}",
                e
            ),
        },
        Ok(_) => panic!("Should fail"),
    }
}

// ============================================================================
// Current Density Tests
// ============================================================================

#[test]
fn test_current_density_success() {
    let metric = Metric::Minkowski(4);
    // J = d . F with d = e1 (index 2) and F = e1 ^ e2 (index 2 | 4 = 6).

    let mut d_data = vec![0.0; 16];
    d_data[2] = 1.0;
    let d = CausalMultiVector::new(d_data, metric).unwrap();

    let mut f_data = vec![0.0; 16];
    f_data[6] = 1.0; // e12
    let f = CausalMultiVector::new(f_data, metric).unwrap();

    let j = MaxwellSolver::calculate_current_density::<f64>(&d, &f).unwrap();

    // J is the grade-1 part of `d.inner_product(F)`, the left contraction, with d = e1 and
    // F = e12:
    //
    //     e1 _| (e1 ^ e2) = (e1 . e1) e2 - (e1 . e2) e1 = (e1 . e1) e2
    //
    // `Metric::Minkowski` is west coast, (+ - - -): e0 squares to +1 and every spatial basis
    // vector squares to -1. So e1 . e1 = -1 and the answer is -e2, on blade index 4.
    //
    let d_out: &[f64] = j.data();
    assert!((d_out[4] + 1.0).abs() < 1e-9, "e2 component = {}", d_out[4]);
    for (i, v) in d_out.iter().enumerate() {
        if i != 4 {
            assert!(v.abs() < 1e-9, "blade {i} should vanish, got {v}");
        }
    }
}

#[test]
fn test_current_density_mismatch() {
    let d = CausalMultiVector::new(vec![0.0; 16], Metric::Minkowski(4)).unwrap();
    let f = CausalMultiVector::new(vec![0.0; 8], Metric::Euclidean(3)).unwrap();
    assert!(
        matches!(
            MaxwellSolver::calculate_current_density::<f64>(&d, &f)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

// ============================================================================
// Poynting Flux Tests
// ============================================================================

#[test]
fn test_poynting_flux_success() {
    let metric = Metric::Euclidean(3);
    // E ^ B = I (E x B). For E = (1, 2, 3) and B = (4, -5, 6), E x B = (27, 6, -13), so the
    // coefficients are e12 (3) = -13, e13 (5) = -6 and e23 (6) = 27.
    let e = CausalMultiVector::new(vec![0.0, 1.0, 2.0, 0.0, 3.0, 0.0, 0.0, 0.0], metric).unwrap();
    let b = CausalMultiVector::new(vec![0.0, 4.0, -5.0, 0.0, 6.0, 0.0, 0.0, 0.0], metric).unwrap();

    let s = MaxwellSolver::calculate_poynting_flux::<f64>(&e, &b).unwrap();
    assert_eq!(s.data(), &[0.0, 0.0, 0.0, -13.0, 0.0, -6.0, 27.0, 0.0]);
}

#[test]
fn test_poynting_flux_mismatch() {
    let e = CausalMultiVector::new(vec![0.0; 16], Metric::Minkowski(4)).unwrap();
    let b = CausalMultiVector::new(vec![0.0; 8], Metric::Euclidean(3)).unwrap();
    assert!(
        matches!(
            MaxwellSolver::calculate_poynting_flux::<f64>(&e, &b)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

// ============================================================================
// Pure-grade validation
// ============================================================================

#[test]
fn test_potential_divergence_grade_check_is_relative_to_the_largest_component() {
    let metric = Metric::Euclidean(3);
    let mixed = |vector: f32, scalar: f32| {
        CausalMultiVector::new(vec![scalar, vector, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], metric).unwrap()
    };
    let unit = mixed(1.0, 0.0);

    // One f32 rounding unit of a component of 1e6 is 0.06, a rounding residue.
    let residue = mixed(1.0e6, 0.06);
    let div = MaxwellSolver::calculate_potential_divergence::<f32>(&unit, &residue).unwrap();
    assert_eq!(div, 1.0e6);

    // A scalar part as large as the vector part is not a vector at any scale.
    for scale in [1.0_f32, 1.0e-12] {
        let err = MaxwellSolver::calculate_potential_divergence::<f32>(&unit, &mixed(scale, scale))
            .unwrap_err();
        assert!(
            matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m) if m.contains("grade 0")),
            "scale {scale}: {err:?}"
        );
    }
}

#[test]
fn test_potential_divergence_of_a_zero_potential_is_zero() {
    let metric = Metric::Euclidean(3);
    let unit = CausalMultiVector::new(vec![0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], metric);
    let zero = CausalMultiVector::new(vec![0.0; 8], metric).unwrap();
    let div = MaxwellSolver::calculate_potential_divergence::<f64>(&unit.unwrap(), &zero);
    assert_eq!(div.unwrap(), 0.0);
}

#[test]
fn test_potential_divergence_refuses_a_nan_component_of_any_grade() {
    let metric = Metric::Euclidean(3);
    let unit = CausalMultiVector::new(vec![0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], metric);
    let unit = unit.unwrap();
    // The bivector slot does not enter the scalar product, so only the check can see it.
    let bad = CausalMultiVector::new(vec![0.0, 1.0, 0.0, f64::NAN, 0.0, 0.0, 0.0, 0.0], metric);
    assert!(matches!(
        MaxwellSolver::calculate_potential_divergence::<f64>(&unit, &bad.unwrap())
            .unwrap_err()
            .0,
        PhysicsErrorEnum::NumericalInstability { .. }
    ));
}

fn is_unstable<T>(result: Result<T, PhysicsError>) -> bool {
    matches!(
        result.map(|_| ()).unwrap_err().0,
        PhysicsErrorEnum::NumericalInstability { .. }
    )
}

#[test]
fn test_potential_divergence_refuses_residues_whose_products_overflow() {
    // The bivector residue 1e284 is within rounding of 1e300. The scalar product of e1 and e2 is
    // zero, the product of e1 with the residue overflows.
    let metric = Metric::Euclidean(3);
    let d = CausalMultiVector::new(vec![0.0, 1e300, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], metric);
    let a = CausalMultiVector::new(vec![0.0, 0.0, 1e300, 1e284, 0.0, 0.0, 0.0, 0.0], metric);
    assert!(is_unstable(
        MaxwellSolver::calculate_potential_divergence::<f64>(&d.unwrap(), &a.unwrap())
    ));
}

#[test]
fn test_solver_refuses_a_non_finite_factor_of_a_zero_field() {
    let vector = |x: f64| {
        CausalMultiVector::new(
            vec![0.0, x, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            Metric::Euclidean(3),
        )
        .unwrap()
    };
    for bad in [f64::NAN, f64::INFINITY] {
        for (a, b) in [(bad, 0.0), (0.0, bad)] {
            let (a, b) = (vector(a), vector(b));
            assert!(is_unstable(MaxwellSolver::calculate_field_tensor(&a, &b)));
            assert!(is_unstable(MaxwellSolver::calculate_current_density(
                &a, &b
            )));
            assert!(is_unstable(MaxwellSolver::calculate_poynting_flux(&a, &b)));
            assert!(is_unstable(MaxwellSolver::calculate_potential_divergence(
                &a, &b
            )));
        }
    }
}
