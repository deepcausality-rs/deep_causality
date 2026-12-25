/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for LinkVariable type.
//!
//! Covers constructors, matrix operations, and SU(N) projection.

use deep_causality_num_complex::Complex;
use deep_causality_topology::{LinkVariable, LinkVariableError, SU2, U1};

// ============================================================================
// Constructor Tests
// ============================================================================

#[test]
fn test_link_variable_try_identity_u1() {
    let link: LinkVariable<U1, Complex<f64>, f64> =
        LinkVariable::try_identity().expect("Should create U1 identity");
    // U1 is 1x1
    assert_eq!(link.as_slice().len(), 1);
    assert!((link.as_slice()[0] - 1.0).norm() < 1e-10);
}

#[test]
fn test_link_variable_try_identity_su2() {
    let link: LinkVariable<SU2, Complex<f64>, f64> =
        LinkVariable::try_identity().expect("Should create SU2 identity");
    // SU2 is 2x2
    assert_eq!(link.as_slice().len(), 4);
    // Diagonal elements = 1.0
    assert!((link.as_slice()[0] - Complex::new(1.0, 0.0)).norm() < 1e-10); // [0,0]
    assert!((link.as_slice()[3] - Complex::new(1.0, 0.0)).norm() < 1e-10); // [1,1]
    // Off-diagonal = 0.0
    assert!(link.as_slice()[1].norm() < 1e-10); // [0,1]
    assert!(link.as_slice()[2].norm() < 1e-10); // [1,0]
}

#[test]
fn test_link_variable_identity_convenience() {
    let link: LinkVariable<U1, Complex<f64>, f64> = LinkVariable::identity();
    assert!((link.as_slice()[0] - 1.0).norm() < 1e-10);
}

#[test]
fn test_link_variable_try_from_matrix_valid() {
    let link: Result<LinkVariable<U1, Complex<f64>, f64>, _> =
        LinkVariable::try_from_matrix(vec![Complex::new(1.0, 0.0)]);
    assert!(link.is_ok());
    assert_eq!(link.unwrap().as_slice(), [Complex::new(1.0, 0.0)]);
}

#[test]
fn test_link_variable_try_from_matrix_wrong_shape() {
    // U(1) is 1x1, so two elements cannot be a link. `got` reports the element count.
    let link: Result<LinkVariable<U1, Complex<f64>, f64>, _> =
        LinkVariable::try_from_matrix(vec![Complex::new(1.0, 0.0), Complex::new(2.0, 0.0)]);
    assert!(link.is_err());
    match link.unwrap_err() {
        LinkVariableError::ShapeMismatch { expected, got } => {
            assert_eq!(expected, vec![1, 1]);
            assert_eq!(got, vec![2]);
        }
        _ => panic!("Expected ShapeMismatch error"),
    }
}

#[test]
fn test_link_variable_from_matrix_unchecked() {
    let link: LinkVariable<SU2, Complex<f64>, f64> = LinkVariable::from_matrix_unchecked(vec![
        Complex::new(2.0, 0.0),
        Complex::new(0.0, 0.0),
        Complex::new(0.0, 0.0),
        Complex::new(2.0, 0.0),
    ]);
    assert_eq!(link.as_slice()[0], Complex::new(2.0, 0.0));
}

#[test]
fn test_link_variable_try_zero() {
    let link: LinkVariable<SU2, Complex<f64>, f64> =
        LinkVariable::try_zero().expect("Should create zero matrix");
    for val in link.as_slice() {
        assert!(val.norm() < 1e-10);
    }
}

// ============================================================================
// Getter Tests
// ============================================================================

#[test]
fn test_link_variable_matrix() {
    let link: LinkVariable<U1, Complex<f64>, f64> = LinkVariable::identity();
    // `matrix()` hands back the row-major elements. A U(1) link is 1x1, so that is one entry,
    // and the identity puts a one in it.
    let matrix = link.matrix();
    assert_eq!(matrix.len(), 1);
    assert_eq!(matrix[0], Complex::new(1.0, 0.0));
}

#[test]
fn test_link_variable_lie_dim() {
    assert_eq!(LinkVariable::<U1, Complex<f64>, f64>::lie_dim(), 1);
    assert_eq!(LinkVariable::<SU2, Complex<f64>, f64>::lie_dim(), 3);
}

// ============================================================================
// Operation Tests
// ============================================================================

#[test]
fn test_link_variable_ops_on_non_commuting_matrices() {
    // A = [[1+2i, 3], [4, 5-i]], B = [[i, 2], [1-i, 0]]: complex, non-symmetric, AB != BA.
    let a: LinkVariable<SU2, Complex<f64>, f64> = LinkVariable::try_from_matrix(vec![
        Complex::new(1.0, 2.0),
        Complex::new(3.0, 0.0),
        Complex::new(4.0, 0.0),
        Complex::new(5.0, -1.0),
    ])
    .unwrap();
    let b: LinkVariable<SU2, Complex<f64>, f64> = LinkVariable::try_from_matrix(vec![
        Complex::new(0.0, 1.0),
        Complex::new(2.0, 0.0),
        Complex::new(1.0, -1.0),
        Complex::new(0.0, 0.0),
    ])
    .unwrap();
    let alpha = Complex::new(2.0, -1.0);

    // AB, computed by hand.
    let ab = [
        Complex::new(1.0, -2.0),
        Complex::new(2.0, 4.0),
        Complex::new(4.0, -2.0),
        Complex::new(8.0, 0.0),
    ];
    assert_eq!(a.mul(&b).as_slice(), &ab);
    assert_ne!(b.mul(&a).as_slice(), &ab);

    // A + B and (2 - i) A, entry by entry.
    let sum = [
        Complex::new(1.0, 3.0),
        Complex::new(5.0, 0.0),
        Complex::new(5.0, -1.0),
        Complex::new(5.0, -1.0),
    ];
    assert_eq!(a.add(&b).as_slice(), &sum);
    let scaled = [
        Complex::new(4.0, 3.0),
        Complex::new(6.0, -3.0),
        Complex::new(8.0, -4.0),
        Complex::new(9.0, -7.0),
    ];
    assert_eq!(a.scale(&alpha).as_slice(), &scaled);

    // Tr A = 6 + i, and |1+2i|² + 9 + 16 + |5-i|² = 56.
    assert_eq!(a.trace(), Complex::new(6.0, 1.0));
    assert_eq!(a.re_trace(), 6.0);
    assert_eq!(a.frobenius_norm_sq(), 56.0);
}

// ============================================================================
// Error Case Tests
// ============================================================================

#[test]
fn test_link_variable_error_display() {
    let err = LinkVariableError::ShapeMismatch {
        expected: vec![2, 2],
        got: vec![3, 3],
    };
    let display = format!("{}", err);
    assert!(display.contains("Shape mismatch"));
}

#[test]
fn test_link_variable_error_invalid_dimension() {
    let err = LinkVariableError::InvalidDimension(0);
    let display = format!("{}", err);
    assert!(display.contains("Invalid matrix dimension"));
}

#[test]
fn test_link_variable_error_numerical() {
    let err = LinkVariableError::NumericalError("overflow".to_string());
    let display = format!("{}", err);
    assert!(display.contains("overflow"));
}

// ============================================================================
// Coverage Gap Tests
// ============================================================================

#[test]
fn test_link_variable_matrix_dim_static() {
    assert_eq!(LinkVariable::<U1, Complex<f64>, f64>::matrix_dim(), 1);
    assert_eq!(LinkVariable::<SU2, Complex<f64>, f64>::matrix_dim(), 2);
}

#[test]
fn test_link_variable_error_conversion() {
    let lv_err = LinkVariableError::InvalidDimension(7);
    let topo_err: deep_causality_topology::TopologyError = lv_err.into();
    let msg = format!("{}", topo_err);
    assert!(msg.contains("Invalid matrix dimension: 7"));
}

// ============================================================================
// try_from_phase Tests (constructor branch coverage)
// ============================================================================

#[test]
fn test_link_variable_try_from_phase_u1() {
    // n=1 branch: pure U(1) returns exp(i*phi)
    let link: LinkVariable<U1, Complex<f64>, f64> =
        LinkVariable::try_from_phase(0.5).expect("phase u1");
    let z = link.as_slice()[0];
    assert!((z.re - 0.5_f64.cos()).abs() < 1e-10);
    assert!((z.im - 0.5_f64.sin()).abs() < 1e-10);
}

#[test]
fn test_link_variable_try_from_phase_su2() {
    // n=2 branch: diag(exp(i*phi/2), exp(-i*phi/2))
    let phi = 0.4;
    let link: LinkVariable<SU2, Complex<f64>, f64> =
        LinkVariable::try_from_phase(phi).expect("phase su2");
    let s = link.as_slice();
    assert!((s[0].re - (phi / 2.0).cos()).abs() < 1e-10);
    assert!((s[0].im - (phi / 2.0).sin()).abs() < 1e-10);
    assert!((s[3].re - (phi / 2.0).cos()).abs() < 1e-10);
    assert!((s[3].im + (phi / 2.0).sin()).abs() < 1e-10);
    // off-diag zero
    assert!(s[1].norm() < 1e-10);
    assert!(s[2].norm() < 1e-10);
}

/// SU(3) has no U(1) factor: `diag(e^{iφ}, e^{-iφ/2}, e^{-iφ/2})`, of determinant one.
#[test]
fn test_link_variable_try_from_phase_su3() {
    use deep_causality_topology::SU3;
    let phi = 0.7_f64;
    let link: LinkVariable<SU3, Complex<f64>, f64> =
        LinkVariable::try_from_phase(phi).expect("phase su3");
    for (i, angle) in [phi, -phi / 2.0, -phi / 2.0].into_iter().enumerate() {
        let got = link.as_slice()[i * 4];
        assert!((got - Complex::new(angle.cos(), angle.sin())).norm() < 1e-15);
    }
    assert!((link.determinant() - Complex::new(1.0, 0.0)).norm() < 1e-15);
}

/// The phase goes into the U(1) entry of the Standard Model group; both other factors are one.
#[test]
fn test_link_variable_try_from_phase_standard_model() {
    use deep_causality_topology::SU3_SU2_U1;
    let phi = 0.7_f64;
    let link: LinkVariable<SU3_SU2_U1, Complex<f64>, f64> =
        LinkVariable::try_from_phase(phi).expect("phase of the Standard Model group");
    let mut want: LinkVariable<SU3_SU2_U1, Complex<f64>, f64> = LinkVariable::identity();
    want.matrix_mut()[35] = Complex::new(phi.cos(), phi.sin());
    for (got, want) in link.as_slice().iter().zip(want.as_slice()) {
        assert!((*got - *want).norm() < 1e-15);
    }
}

#[test]
fn test_link_variable_try_from_phase_su2_u1() {
    // Identity in the 2x2 SU(2) block, the phase in the U(1) entry.
    use deep_causality_topology::SU2_U1;
    let phi = 0.7;
    let link: LinkVariable<SU2_U1, Complex<f64>, f64> =
        LinkVariable::try_from_phase(phi).expect("phase su2_u1");
    let s = link.as_slice();
    // First two diagonal: identity 1.0
    assert!((s[0] - Complex::new(1.0, 0.0)).norm() < 1e-10);
    assert!((s[4] - Complex::new(1.0, 0.0)).norm() < 1e-10);
    // Last diag = exp(i*phi)
    assert!((s[8].re - phi.cos()).abs() < 1e-10);
    assert!((s[8].im - phi.sin()).abs() < 1e-10);
}

/// SU(4) with every default of the trait.
#[derive(Debug, Clone)]
struct SU4;

impl deep_causality_topology::GaugeGroup for SU4 {
    const LIE_ALGEBRA_DIM: usize = 15;
    const IS_ABELIAN: bool = false;

    fn name() -> &'static str {
        "SU(4)"
    }
}

#[test]
fn test_link_variable_try_from_phase_n4() {
    // n=4 branch: general SU(n) diagonal encoding
    let phi = 0.2;
    let link: LinkVariable<SU4, Complex<f64>, f64> =
        LinkVariable::try_from_phase(phi).expect("phase su4");
    let s = link.as_slice();
    // First diag: exp(i*phi)
    assert!((s[0].re - phi.cos()).abs() < 1e-10);
    assert!((s[0].im - phi.sin()).abs() < 1e-10);
    // Other diagonals: exp(-i*phi/(n-1)) = exp(-i*phi/3)
    let comp = -phi / 3.0;
    assert!((s[5].re - comp.cos()).abs() < 1e-10);
    assert!((s[5].im - comp.sin()).abs() < 1e-10);
}

// Custom zero-dim group to hit InvalidDimension branches in try_identity, try_zero,
// try_random, try_from_phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct ZeroDimGroup;
impl deep_causality_topology::GaugeGroup for ZeroDimGroup {
    const LIE_ALGEBRA_DIM: usize = 0;
    const IS_ABELIAN: bool = true;
    fn matrix_dim() -> usize {
        0
    }
    fn name() -> &'static str {
        "ZeroDim"
    }
}

#[test]
fn test_link_variable_try_identity_zero_dim_errors() {
    let r: Result<LinkVariable<ZeroDimGroup, Complex<f64>, f64>, _> = LinkVariable::try_identity();
    assert!(matches!(
        r.unwrap_err(),
        LinkVariableError::InvalidDimension(0)
    ));
}

#[test]
fn test_link_variable_try_zero_zero_dim_errors() {
    let r: Result<LinkVariable<ZeroDimGroup, Complex<f64>, f64>, _> = LinkVariable::try_zero();
    assert!(matches!(
        r.unwrap_err(),
        LinkVariableError::InvalidDimension(0)
    ));
}

#[test]
fn test_link_variable_try_random_zero_dim_errors() {
    let mut rng = deep_causality_stats::rng();
    let r: Result<LinkVariable<ZeroDimGroup, Complex<f64>, f64>, _> =
        LinkVariable::try_random(&mut rng);
    assert!(matches!(
        r.unwrap_err(),
        LinkVariableError::InvalidDimension(0)
    ));
}

#[test]
fn test_link_variable_try_from_phase_zero_dim_errors() {
    let r: Result<LinkVariable<ZeroDimGroup, Complex<f64>, f64>, _> =
        LinkVariable::try_from_phase(0.5);
    assert!(matches!(
        r.unwrap_err(),
        LinkVariableError::InvalidDimension(0)
    ));
}

// ============================================================================
// Operations: non-identity matrix coverage
// ============================================================================

#[test]
fn test_link_variable_dagger_non_trivial() {
    // Construct [[1+2i, 3], [4, 5-i]], dagger should transpose + conjugate
    let data = vec![
        Complex::new(1.0, 2.0),
        Complex::new(3.0, 0.0),
        Complex::new(4.0, 0.0),
        Complex::new(5.0, -1.0),
    ];
    let link: LinkVariable<SU2, Complex<f64>, f64> = LinkVariable::from_matrix_unchecked(data);
    let d = link.dagger();
    let s = d.as_slice();
    // d[0,0] = conj(link[0,0]) = 1 - 2i
    assert!((s[0] - Complex::new(1.0, -2.0)).norm() < 1e-10);
    // d[0,1] = conj(link[1,0]) = 4
    assert!((s[1] - Complex::new(4.0, 0.0)).norm() < 1e-10);
    // d[1,0] = conj(link[0,1]) = 3
    assert!((s[2] - Complex::new(3.0, 0.0)).norm() < 1e-10);
    // d[1,1] = conj(link[1,1]) = 5 + i
    assert!((s[3] - Complex::new(5.0, 1.0)).norm() < 1e-10);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "LinkVariable data length must be N * N")]
fn test_link_variable_from_matrix_unchecked_asserts_length_in_debug() {
    let _link: LinkVariable<SU2, Complex<f64>, f64> =
        LinkVariable::from_matrix_unchecked(vec![Complex::new(1.0, 0.0); 3]);
}

#[test]
fn test_link_variable_project_sun_zero_matrix() {
    let zero: LinkVariable<SU2, Complex<f64>, f64> = LinkVariable::try_zero().unwrap();
    let projected = zero.project_sun().expect("zero projects to the identity");
    assert_eq!(projected, LinkVariable::identity());
}

#[test]
fn test_link_variable_matrix_mut_writes_the_element() {
    let mut link: LinkVariable<SU2, Complex<f64>, f64> = LinkVariable::identity();
    link.matrix_mut()[2] = Complex::new(0.0, 7.0);
    let want = [
        Complex::new(1.0, 0.0),
        Complex::new(0.0, 0.0),
        Complex::new(0.0, 7.0),
        Complex::new(1.0, 0.0),
    ];
    assert_eq!(link.matrix(), want);
    assert_eq!(link.as_slice(), want);
}

#[test]
fn test_link_variable_equality_compares_every_element() {
    let id: LinkVariable<SU2, Complex<f64>, f64> = LinkVariable::identity();
    assert_eq!(
        id,
        LinkVariable::from_matrix_unchecked(id.as_slice().to_vec())
    );
    for k in 0..4 {
        let mut other = id.clone();
        other.matrix_mut()[k] = Complex::new(0.5, 0.0);
        assert_ne!(id, other, "element {k}");
    }
}

#[test]
fn test_link_variable_from_phase_is_try_from_phase() {
    let link: LinkVariable<U1, Complex<f64>, f64> = LinkVariable::from_phase(-1.2);
    assert_eq!(link, LinkVariable::try_from_phase(-1.2).unwrap());
    let z = link.as_slice()[0];
    assert!((z - Complex::new(1.2_f64.cos(), -1.2_f64.sin())).norm() < 1e-15);
}

#[test]
fn test_link_variable_display() {
    let link: LinkVariable<U1, Complex<f64>, f64> = LinkVariable::identity();
    let want = format!("LinkVariable<U(1)>(N=1, data={:?})", link.as_slice());
    assert_eq!(link.to_string(), want);
}
