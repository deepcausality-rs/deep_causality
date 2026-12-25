/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::fmt::Debug;
use deep_causality_algebra::RealField;
use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_num_complex::Complex;
use deep_causality_physics::{
    AbcdMatrix, ComplexBeamParameter, PhysicsErrorEnum, Wavelength, beam_spot_size_kernel,
    gaussian_q_propagation_kernel,
};
use deep_causality_tensor::CausalTensor;

#[test]
fn test_gaussian_propagation() {
    // Free space d=1. Matrix [1, 1; 0, 1]
    let m_data = vec![1.0, 1.0, 0.0, 1.0];
    let mat = AbcdMatrix::<f64>::new(CausalTensor::new(m_data, vec![2, 2]).unwrap());

    let q_in = ComplexBeamParameter::<f64>::new(Complex::new(0.0, 1.0)).unwrap(); // Waist at z=0, zR=1

    let res = gaussian_q_propagation_kernel(q_in, &mat);
    assert!(res.is_ok());
    let q_out = res.unwrap().value();

    // q_out = (1*i + 1)/(0*i + 1) = 1 + i
    assert!((q_out.re - 1.0).abs() < 1e-10);
    assert!((q_out.im - 1.0).abs() < 1e-10);
}

#[test]
fn test_beam_spot_size() {
    // q = i * zR. zR = pi w0^2 / lambda.
    // Let lambda = pi. Then zR = w0^2. Let w0 = 2. zR = 4.
    // q = 4i.

    let q = ComplexBeamParameter::<f64>::new(Complex::new(0.0, 4.0)).unwrap();
    let lambda = Wavelength::<f64>::new(std::f64::consts::PI).unwrap();

    let res = beam_spot_size_kernel(q, lambda);
    assert!(res.is_ok());
    let w = res.unwrap();
    assert!((w.value() - 2.0).abs() < 1e-10);
}

// ===========================================================================
// Error Path Tests
// ===========================================================================

#[test]
fn test_gaussian_propagation_wrong_matrix_shape() {
    // Matrix must be 2x2, using 3x3 instead
    let m_data = vec![1.0; 9];
    let mat = AbcdMatrix::<f64>::new(CausalTensor::new(m_data, vec![3, 3]).unwrap());

    let q_in = ComplexBeamParameter::<f64>::new(Complex::new(0.0, 1.0)).unwrap();
    let res = gaussian_q_propagation_kernel(q_in, &mat);
    assert!(
        matches!(
            res.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_gaussian_propagation_singularity() {
    // The singularity guard fires when the denominator C q + D has zero norm. Writing
    // q = a + bi, that needs C a + D = 0 and C b = 0 at once. A valid `ComplexBeamParameter`
    // has b > 0, so C must be zero, and then D must be zero too. C = D = 0 is the only
    // singular ABCD matrix reachable from a well-formed q.
    let m_data = vec![1.0, 1.0, 0.0, 0.0]; // A = B = 1, C = D = 0
    let mat = AbcdMatrix::<f64>::new(CausalTensor::new(m_data, vec![2, 2]).unwrap());
    let q_in = ComplexBeamParameter::<f64>::new(Complex::new(0.0, 1.0)).unwrap();
    let res = gaussian_q_propagation_kernel(q_in, &mat);
    assert!(
        matches!(
            res.as_ref().unwrap_err().0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
}

#[test]
fn test_beam_spot_size_zero_q_error() {
    // q = 0 has norm_sqr() == 0, tripping the Singularity guard in
    // beam_spot_size_kernel (beam.rs:88-90). A valid ComplexBeamParameter
    // requires Im > 0, so we construct the degenerate q via new_unchecked.
    let q = ComplexBeamParameter::<f64>::new_unchecked(Complex::new(0.0, 0.0));
    let lambda = Wavelength::<f64>::new(1.0).unwrap();
    let res = beam_spot_size_kernel(q, lambda);
    assert!(
        matches!(
            res.as_ref().unwrap_err().0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
}

#[test]
fn test_complex_beam_parameter_new_non_positive_im_error() {
    // Test the ComplexBeamParameter constructor validation
    let res = ComplexBeamParameter::<f64>::new(Complex::new(1.0, 0.0));
    assert!(
        matches!(
            res.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );

    let res2 = ComplexBeamParameter::<f64>::new(Complex::new(1.0, -1.0));
    assert!(
        matches!(
            res2.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_gaussian_propagation_unphysical_output_error() {
    let q_in = ComplexBeamParameter::<f64>::new(Complex::new(0.0, 1.0)).unwrap();
    // Matrix [1, 0, 0, -1] -> q_out = -q_in = -i. Im = -1.
    let m = CausalTensor::new(vec![1.0, 0.0, 0.0, -1.0], vec![2, 2]).unwrap();
    let mat = AbcdMatrix::<f64>::new(m);

    let res = gaussian_q_propagation_kernel(q_in, &mat);
    assert!(
        matches!(
            res.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_beam_spot_size_invalid_q_error() {
    // beam_spot_size_kernel check: if im_inv_q >= 0.0
    // q = z + i z_R. inv_q = (z - i z_R) / (z^2 + z_R^2). Im(inv_q) = -z_R / (z^2 + z_R^2),
    // which is not negative only for z_R <= 0. The checked constructor refuses that.
    let q = ComplexBeamParameter::<f64>::new_unchecked(Complex::new(0.0, -1.0));
    let lambda = Wavelength::<f64>::new(1.0).unwrap();
    let res = beam_spot_size_kernel(q, lambda);
    assert!(
        matches!(
            res.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

fn check_gaussian_beam<R: RealField + FromPrimitive + Debug + Default>() {
    // q = 3 + 4i through (2, 1; 1/2, 3/4): AD - BC = 1, and
    //     q' = (7 + 8i) / (9/4 + 2i) = (4 / 145) (127 + 16i),
    // with Im(q') = Im(q) (AD - BC) / |Cq + D|^2.
    let r = |x: f64| R::from_f64(x).unwrap();
    let q = ComplexBeamParameter::new(Complex::new(r(3.0), r(4.0))).unwrap();
    let m = CausalTensor::new(vec![r(2.0), r(1.0), r(0.5), r(0.75)], vec![2, 2]).unwrap();
    let out = gaussian_q_propagation_kernel(q, &AbcdMatrix::new(m))
        .unwrap()
        .value();
    for (got, numerator) in [(out.re, 508.0), (out.im, 64.0)] {
        let want = r(numerator) / r(145.0);
        assert!(
            (got - want).abs() <= r(3.5) * R::epsilon() * r(8.0),
            "{got:?}, expected {want:?}"
        );
    }

    // w(z) = w0 sqrt(1 + (z / zR)^2) with w0^2 = lambda zR / pi. At lambda = pi / 4 and
    // q = 3 + 4i: w0 = 1 and w = sqrt(1 + 9/16) = 5/4.
    let w = beam_spot_size_kernel(q, Wavelength::new(R::pi() / r(4.0)).unwrap())
        .unwrap()
        .value();
    assert!((w - r(1.25)).abs() <= R::epsilon() * r(8.0), "w = {w:?}");
}

#[test]
fn test_gaussian_beam_away_from_the_waist() {
    check_gaussian_beam::<BFloat16>();
    check_gaussian_beam::<f32>();
    check_gaussian_beam::<f64>();
    check_gaussian_beam::<Float106>();
}

#[test]
fn test_gaussian_propagation_refuses_a_non_finite_result() {
    let huge =
        AbcdMatrix::new(CausalTensor::new(vec![1.0, f64::INFINITY, 0.0, 1.0], vec![2, 2]).unwrap());
    let q = ComplexBeamParameter::new(Complex::new(0.0, 1.0)).unwrap();
    assert!(matches!(
        gaussian_q_propagation_kernel(q, &huge).unwrap_err().0,
        PhysicsErrorEnum::NumericalInstability { .. }
    ));
}

#[test]
fn test_gaussian_propagation_refuses_an_overflowing_real_part() {
    // q' = q / 1e-10: the real part overflows, the imaginary part is 1e10.
    let m = CausalTensor::new(vec![1.0, 0.0, 0.0, 1e-10], vec![2, 2]).unwrap();
    let q = ComplexBeamParameter::<f64>::new(Complex::new(1e300, 1.0)).unwrap();
    assert!(matches!(
        gaussian_q_propagation_kernel(q, &AbcdMatrix::new(m))
            .unwrap_err()
            .0,
        PhysicsErrorEnum::NumericalInstability { .. }
    ));
}
